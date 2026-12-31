//! The relay of the online mode: it carries the games the lobby opened on
//! it, each on a [`Table`], between players who only ever connect outwards.
//! It knows nothing of rooms: a game exists because the lobby said so
//! ([`ToRelay::Open`]) and a player enters it with the lobby's pass. If the
//! lobby stops, the games go on.
use super::{
    FromServer, PROTOCOL, ToServer, encode,
    lobby::{Settings, limits},
    pass::{FromRelay, Keys, ToRelay, random},
    ranking::{Contest, Judge, Outcome, Verdict},
    read_line,
    serve::{Handle, Out, Service, log, spawn},
    table::Table,
    wire::{Reader, Wire},
};
use std::{
    collections::BTreeMap,
    io::BufReader,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{RecvTimeoutError, Sender, channel},
    },
    time::{Duration, Instant},
};

pub const PORT: u16 = 47_611;
/// The games a relay takes unless told otherwise.
pub const GAMES: usize = 200;
/// How often the lobby is told the results it has not noted.
const TELL_AGAIN: Duration = Duration::from_secs(60);

struct Conn {
    out: Out,
    /// The game and the player.
    who: Option<(String, u32)>,
    heard: Instant,
}
struct Seat {
    conn: Option<u64>,
    /// What only this player knows, to come back.
    token: String,
    /// The passes already used.
    passes: Vec<String>,
}
struct Session {
    table: Table,
    seats: BTreeMap<u32, Seat>,
    /// While the game counts for the ranking and is not decided.
    judge: Option<Judge>,
}

struct State {
    keys: Keys,
    capacity: usize,
    address: String,
    conns: BTreeMap<u64, Conn>,
    sessions: BTreeMap<String, Session>,
    /// To the lobby, while there is a link with it.
    lobby: Option<Sender<FromRelay>>,
    /// The results the lobby has not noted, and when they were last told.
    results: BTreeMap<String, Outcome>,
    told: Instant,
    swept: Instant,
}
impl State {
    fn tell_lobby(&self, m: FromRelay) {
        if let Some(l) = &self.lobby {
            let _ = l.send(m);
        }
    }
    fn open(
        &mut self,
        session: String,
        game: serde_json::Value,
        players: Vec<super::Member>,
        contest: Option<Contest>,
    ) {
        if self.sessions.contains_key(&session) {
            return;
        }
        if self.sessions.len() >= self.capacity
            || players.is_empty()
            || players.len() > super::MAX_PLAYERS
        {
            self.tell_lobby(FromRelay::Refused { session });
            return;
        }
        let seats = players
            .iter()
            .map(|p| {
                let seat = Seat {
                    conn: None,
                    token: random(18),
                    passes: Vec::new(),
                };
                (p.id, seat)
            })
            .collect();
        let players = players.into_iter().map(|p| (p.id, p.name, true)).collect();
        let table = Table::new(game, players, false, Instant::now());
        self.sessions.insert(
            session.clone(),
            Session {
                table,
                seats,
                judge: contest.map(Judge::new),
            },
        );
        log(&format!(
            "partita aperta ({} in tutto)",
            self.sessions.len()
        ));
        self.tell_lobby(FromRelay::Opened { session });
    }
    /// Whether a game that counts is decided; `over` when it ends anyway.
    fn settle(&mut self, session: &str, over: bool) {
        let Some(s) = self.sessions.get_mut(session) else {
            return;
        };
        let Some(judge) = &s.judge else {
            return;
        };
        match judge.verdict(over) {
            Verdict::Open => return,
            Verdict::Void(reason) => {
                let line: Arc<str> = encode(&FromServer::NotCounted {
                    reason: reason.into(),
                })
                .into();
                for c in s.seats.values().filter_map(|s| s.conn) {
                    if let Some(c) = self.conns.get(&c) {
                        c.out.send(line.clone());
                    }
                }
            }
            Verdict::Won(team) => {
                let outcome = judge.outcome(session, team);
                self.results.insert(session.into(), outcome.clone());
                s.judge = None;
                self.tell_lobby(FromRelay::Result(outcome));
                return;
            }
        }
        s.judge = None;
    }
    /// Send what a game has to say.
    fn flush(&mut self, session: &str) {
        let Some(s) = self.sessions.get_mut(session) else {
            return;
        };
        for (id, line) in s.table.take() {
            if let Some(c) = s
                .seats
                .get(&id)
                .and_then(|s| s.conn)
                .and_then(|c| self.conns.get(&c))
            {
                c.out.send(line);
            }
        }
    }
    /// The first word of a link: a pass, or the wish to come back.
    fn greet(&mut self, conn: u64, m: ToServer) {
        let Some(out) = self.conns.get(&conn).map(|c| c.out.clone()) else {
            return;
        };
        let refuse = |reason: &str| {
            let reason = reason.to_owned();
            out.send(encode(&FromServer::Lost { reason }).into());
            out.finish();
        };
        let (protocol, found, next) = match m {
            ToServer::Enter { protocol, pass } => {
                let Some(pass) = self.keys.open(&pass) else {
                    return refuse(
                        "Il permesso per entrare nella partita non è valido o è scaduto",
                    );
                };
                let seat = self
                    .sessions
                    .get_mut(&pass.session)
                    .and_then(|s| s.seats.get_mut(&pass.id));
                let Some(seat) = seat else {
                    return refuse("La partita è finita");
                };
                if seat.passes.contains(&pass.nonce) {
                    return refuse(
                        "Il permesso per entrare nella partita non è valido o è scaduto",
                    );
                }
                seat.passes.push(pass.nonce);
                (protocol, Some((pass.session, pass.id)), None)
            }
            ToServer::Hello {
                protocol,
                resume: Some(resume),
                ..
            } => {
                let found = self.sessions.iter().find_map(|(name, s)| {
                    let (&id, _) = s.seats.iter().find(|(_, s)| s.token == resume.token)?;
                    Some((name.clone(), id))
                });
                (protocol, found, resume.next)
            }
            _ => return out.finish(),
        };
        if protocol != PROTOCOL {
            return refuse(
                "Versione del gioco diversa da quella del server: aggiorna il gioco o il server.",
            );
        }
        let Some((name, id)) = found else {
            return refuse("La partita è finita");
        };
        let s = self.sessions.get_mut(&name).unwrap();
        if !s.table.has(id) {
            return refuse("La partita è finita");
        }
        let seat = s.seats.get_mut(&id).unwrap();
        if let Some(old) = seat.conn.replace(conn).and_then(|c| self.conns.get(&c)) {
            old.out.close();
        }
        out.send(
            encode(&FromServer::Welcome {
                id,
                server: format!("retzar-relay {}", env!("CARGO_PKG_VERSION")),
                resume: Some(seat.token.clone()),
            })
            .into(),
        );
        s.table.back(id, next, Instant::now());
        if let Some(j) = &mut s.judge {
            j.back(id);
        }
        self.conns.get_mut(&conn).unwrap().who = Some((name.clone(), id));
        self.flush(&name);
    }
    fn sweep(&mut self, now: Instant) {
        if now.duration_since(self.swept) < Duration::from_secs(1) {
            return;
        }
        self.swept = now;
        for c in self.conns.values() {
            if now.saturating_duration_since(c.heard) > super::GAME_SILENCE {
                c.out.close();
            }
        }
        let over: Vec<String> = self
            .sessions
            .iter()
            .filter(|(_, s)| s.table.over(now))
            .map(|(n, _)| n.clone())
            .collect();
        for session in over {
            self.settle(&session, true);
            self.sessions.remove(&session);
            for c in self.conns.values_mut() {
                if c.who.as_ref().is_some_and(|w| w.0 == session) {
                    c.who = None;
                    c.out.finish();
                }
            }
            log(&format!(
                "partita finita ({} in tutto)",
                self.sessions.len()
            ));
            self.tell_lobby(FromRelay::Ended { session });
        }
        if now.duration_since(self.told) > TELL_AGAIN {
            self.told = now;
            for o in self.results.values() {
                self.tell_lobby(FromRelay::Result(o.clone()));
            }
        }
    }
}

impl Service for State {
    type In = ToServer;
    fn open(&mut self, conn: u64, out: Out) {
        self.conns.insert(
            conn,
            Conn {
                out,
                who: None,
                heard: Instant::now(),
            },
        );
    }
    fn handle(&mut self, conn: u64, m: ToServer) {
        let Some(c) = self.conns.get_mut(&conn) else {
            return;
        };
        let now = Instant::now();
        c.heard = now;
        if matches!(m, ToServer::Ping) {
            c.out.send(encode(&FromServer::Pong).into());
            return;
        }
        let Some((name, id)) = c.who.clone() else {
            return self.greet(conn, m);
        };
        let Some(s) = self.sessions.get_mut(&name) else {
            return;
        };
        if s.seats.get(&id).and_then(|s| s.conn) != Some(conn) {
            return;
        }
        let table = &mut s.table;
        match m {
            ToServer::Loaded => table.loaded(id, now),
            ToServer::Order { seq, data } => table.order(id, seq, data),
            ToServer::Check { turn, hash } => table.check(id, turn, hash, now),
            ToServer::State(part) => table.state(id, part, now),
            ToServer::Chat { text, to, place } => table.chat(id, &text, to, place),
            ToServer::Report(report) => {
                if let Some(j) = &mut s.judge {
                    j.report(id, report);
                }
            }
            ToServer::Quit | ToServer::Leave => {
                table.quit(id, now);
                s.seats.remove(&id);
                if let Some(j) = &mut s.judge {
                    j.left(id, now);
                }
                let c = self.conns.get_mut(&conn).unwrap();
                c.who = None;
                c.out.finish();
            }
            _ => {}
        }
        self.flush(&name);
        self.settle(&name, false);
    }
    fn gone(&mut self, conn: u64) {
        let Some((name, id)) = self.conns.remove(&conn).and_then(|c| c.who) else {
            return;
        };
        let Some(s) = self.sessions.get_mut(&name) else {
            return;
        };
        let Some(seat) = s.seats.get_mut(&id).filter(|s| s.conn == Some(conn)) else {
            return;
        };
        seat.conn = None;
        s.table.lost(id, Instant::now());
        if let Some(j) = &mut s.judge {
            j.lost(id, Instant::now());
        }
        self.flush(&name);
    }
    fn tick(&mut self, now: Instant) {
        let names: Vec<String> = self.sessions.keys().cloned().collect();
        for name in names {
            self.sessions.get_mut(&name).unwrap().table.tick(now);
            self.flush(&name);
        }
        self.sweep(now);
    }
}

pub struct Relay {
    pub players: Handle,
    stop: Arc<AtomicBool>,
    link: Arc<Mutex<Option<Arc<Wire>>>>,
}
impl Relay {
    pub fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
        self.players.stop();
        if let Some(w) = self.link.lock().unwrap().as_ref() {
            w.close();
        }
    }
}

/// What a relay is told: where it listens, how the players reach it, the
/// lobby's port for relays, and how many games it takes.
pub struct Place {
    pub bind: String,
    /// Empty: `localhost` and the port it got, for tests.
    pub public: String,
    pub lobby: String,
    pub games: usize,
}

pub fn start(place: Place, settings: Settings) -> crate::Result<Relay> {
    let state = Arc::new(Mutex::new(State {
        keys: settings.keys,
        capacity: place.games,
        address: place.public.clone(),
        conns: BTreeMap::new(),
        sessions: BTreeMap::new(),
        lobby: None,
        results: BTreeMap::new(),
        told: Instant::now(),
        swept: Instant::now(),
    }));
    let full = encode(&FromServer::Lost {
        reason: "Il server è pieno".into(),
    });
    let links = place.games * super::MAX_PLAYERS + 32;
    // A state of a game is some 250 KB; everything else is small.
    let players = spawn(
        &place.bind,
        state.clone(),
        settings.tls,
        limits(links, 256e3),
        full.into(),
    )?;
    if place.public.is_empty() {
        state.lock().unwrap().address = format!("localhost:{}", players.address.port());
    }
    let relay = Relay {
        players,
        stop: Arc::default(),
        link: Arc::default(),
    };
    let (stop, link) = (relay.stop.clone(), relay.link.clone());
    std::thread::Builder::new()
        .name("Lobby".into())
        .spawn(move || {
            let mut pause = 1;
            while !stop.load(Ordering::Relaxed) {
                match keep_link(&place.lobby, &state, &link) {
                    Ok(()) => pause = 1,
                    Err(e) => {
                        log(&format!("lobby {}: {e}", place.lobby));
                        pause = (pause * 2).min(15);
                    }
                }
                state.lock().unwrap().lobby = None;
                for _ in 0..pause * 5 {
                    if !stop.load(Ordering::Relaxed) {
                        std::thread::sleep(Duration::from_millis(200));
                    }
                }
            }
        })?;
    Ok(relay)
}

/// One link with the lobby, from its greeting to its end; an error when it
/// never came to know the relay.
fn keep_link(
    lobby: &str,
    state: &Arc<Mutex<State>>,
    kept: &Mutex<Option<Arc<Wire>>>,
) -> crate::Result<()> {
    let wire = Wire::dial(lobby, None, Duration::from_secs(5))?;
    wire.patience(Some(super::GAME_SILENCE));
    *kept.lock().unwrap() = Some(wire.clone());
    let mut reader = BufReader::new(Reader::new(&wire));
    let mut buf = Vec::new();
    let question = random(24);
    let mut known = false;
    let mut news = None;
    while read_line(&mut reader, &mut buf).is_some() {
        let Ok(m) = serde_json::from_slice::<ToRelay>(&buf) else {
            break;
        };
        match m {
            ToRelay::Question { nonce } => {
                let mut s = state.lock().unwrap();
                // What happens from here on is told after the greeting.
                let (tx, rx) = channel();
                for o in s.results.values() {
                    let _ = tx.send(FromRelay::Result(o.clone()));
                }
                s.lobby = Some(tx);
                news = Some(rx);
                let hello = FromRelay::Hello {
                    proof: s.keys.prove("relay", &nonce),
                    nonce: question.clone(),
                    address: s.address.clone(),
                    capacity: s.capacity,
                    sessions: s.sessions.keys().cloned().collect(),
                };
                drop(s);
                wire.write(encode(&hello).as_bytes())?;
            }
            ToRelay::Known { proof } => {
                let proved = {
                    let s = state.lock().unwrap();
                    s.keys.proves("lobby", &question, &proof)
                };
                let Some(rx) = news.take().filter(|_| proved) else {
                    break;
                };
                known = true;
                log(&format!("lobby {lobby}: collegato"));
                let wire = wire.clone();
                std::thread::Builder::new()
                    .name("Alla lobby".into())
                    .spawn(move || {
                        loop {
                            let m = match rx.recv_timeout(super::GAME_KEEP_ALIVE) {
                                Ok(m) => m,
                                Err(RecvTimeoutError::Timeout) => FromRelay::Ping,
                                Err(RecvTimeoutError::Disconnected) => break,
                            };
                            if wire.write(encode(&m).as_bytes()).is_err() {
                                break;
                            }
                        }
                        wire.close();
                    })?;
            }
            // Orders only from who proved to be the lobby.
            _ if !known => break,
            ToRelay::Open {
                session,
                game,
                players,
                contest,
            } => state.lock().unwrap().open(session, game, players, contest),
            ToRelay::Noted { session } => {
                state.lock().unwrap().results.remove(&session);
            }
            ToRelay::Ping => {}
        }
    }
    wire.close();
    if known {
        log(&format!("lobby {lobby}: collegamento perso"));
        Ok(())
    } else {
        Err(crate::invalid(
            "it did not accept this relay (same secret?)",
        ))
    }
}
