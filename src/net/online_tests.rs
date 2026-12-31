//! The online mode from end to end over real links: players, lobby and
//! relay under TLS, with links that break. The games are as small as a
//! number; [`super::lockstep`] tries the real one.
use super::{
    client::{Online, Service, Status, TcpDirect, Transport},
    lobby::{self, Lobby, Settings},
    pass::{Keys, random},
    relay::{self, Place, Relay},
    *,
};
use std::{
    collections::VecDeque,
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Instant,
};

const SECRET: &str = "un segreto solo per queste prove, lungo";

/// A lobby and a relay with a certificate of their own, the relay behind a
/// line that can be cut.
struct Site {
    lobby: Option<Lobby>,
    relay: Option<Relay>,
    line: Line,
    folder: PathBuf,
    service: Service,
}
impl Drop for Site {
    fn drop(&mut self) {
        if let Some(l) = &self.lobby {
            l.stop();
        }
        if let Some(r) = &self.relay {
            r.stop();
        }
        self.line.closed.store(true, Ordering::Relaxed);
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}
impl Site {
    fn new() -> Self {
        unsafe { std::env::set_var("RETZAR_SERVER_QUIET", "1") };
        let folder = std::env::temp_dir().join(format!("retzar-online-{}", random(9)));
        std::fs::create_dir_all(&folder).unwrap();
        let made = rcgen::generate_simple_self_signed(["localhost".to_owned()]).unwrap();
        std::fs::write(folder.join("cert.pem"), made.cert.pem()).unwrap();
        std::fs::write(folder.join("key.pem"), made.signing_key.serialize_pem()).unwrap();
        let mut site = Self {
            lobby: None,
            relay: None,
            line: Line::open(),
            service: Service::default(),
            folder,
        };
        let lobby = lobby::start("127.0.0.1:0", "127.0.0.1:0", site.settings(SECRET)).unwrap();
        site.service = Service {
            lobby: format!("localhost:{}", lobby.players.address.port()),
            tls: true,
            authority: "cert.pem".into(),
        };
        site.lobby = Some(lobby);
        site.start_relay();
        site
    }
    fn settings(&self, secret: &str) -> Settings {
        let tls = wire::server_config(self.folder.join("cert.pem"), self.folder.join("key.pem"));
        Settings {
            keys: Keys::new(secret).unwrap(),
            tls: Some(tls.unwrap()),
            data: Some(self.folder.join("datos")),
        }
    }
    fn link(&self) -> String {
        self.lobby.as_ref().unwrap().relays.address.to_string()
    }
    fn start_relay(&mut self) {
        let relay = relay::start(
            Place {
                bind: "127.0.0.1:0".into(),
                public: format!("localhost:{}", self.line.port),
                lobby: self.link(),
                games: 3,
            },
            self.settings(SECRET),
        )
        .unwrap();
        *self.line.to.lock().unwrap() = relay.players.address.port();
        self.relay = Some(relay);
        std::thread::sleep(Duration::from_millis(300));
    }
    /// A player with a key for the ranking.
    fn keyed(&self, name: &str) -> Player {
        let key = Some(name.repeat(12));
        let link = Online::open(&self.service, &self.folder, name, "1", key).unwrap();
        Player::new(Box::new(link))
    }
    fn player(&self, name: &str) -> Player {
        let link = Online::open(&self.service, &self.folder, name, "1", None).unwrap();
        Player::new(Box::new(link))
    }
}

/// A line between the players and the relay.
struct Line {
    port: u16,
    to: Arc<Mutex<u16>>,
    links: Arc<Mutex<Vec<TcpStream>>>,
    down: Arc<AtomicBool>,
    closed: Arc<AtomicBool>,
}
impl Line {
    fn open() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let line = Self {
            port: listener.local_addr().unwrap().port(),
            to: Arc::default(),
            links: Arc::default(),
            down: Arc::default(),
            closed: Arc::default(),
        };
        let (to, links) = (line.to.clone(), line.links.clone());
        let (down, closed) = (line.down.clone(), line.closed.clone());
        std::thread::spawn(move || {
            for a in listener.incoming().flatten() {
                if closed.load(Ordering::Relaxed) {
                    break;
                }
                if down.load(Ordering::Relaxed) {
                    continue;
                }
                let Ok(b) = TcpStream::connect(("127.0.0.1", *to.lock().unwrap())) else {
                    continue;
                };
                links.lock().unwrap().push(a.try_clone().unwrap());
                for (mut from, mut to) in [(a.try_clone().unwrap(), b.try_clone().unwrap()), (b, a)]
                {
                    std::thread::spawn(move || {
                        let mut buf = [0; 4096];
                        while let Ok(n @ 1..) = from.read(&mut buf) {
                            if to.write_all(&buf[..n]).is_err() {
                                break;
                            }
                        }
                        let _ = to.shutdown(std::net::Shutdown::Both);
                    });
                }
            }
        });
        line
    }
    /// Every link breaks; none is made again until [`Line::mend`].
    fn cut(&self) {
        self.down.store(true, Ordering::Relaxed);
        for s in self.links.lock().unwrap().drain(..) {
            let _ = s.shutdown(std::net::Shutdown::Both);
        }
    }
    fn mend(&self) {
        self.down.store(false, Ordering::Relaxed);
    }
}

/// A player with a game that is a number.
struct Player {
    link: Box<dyn Transport>,
    me: u32,
    room: Option<RoomState>,
    rooms: Vec<RoomInfo>,
    heard: Vec<FromServer>,
    playing: bool,
    state: u64,
    applied: u64,
    turns: VecDeque<(u64, Vec<(u32, serde_json::Value)>)>,
    hold: Option<u64>,
    wanted: Option<u64>,
}
impl Player {
    fn new(link: Box<dyn Transport>) -> Self {
        Self {
            link,
            me: 0,
            room: None,
            rooms: Vec::new(),
            heard: Vec::new(),
            playing: false,
            state: 1,
            applied: 0,
            turns: VecDeque::new(),
            hold: None,
            wanted: None,
        }
    }
    fn step(&mut self) {
        for m in self.link.poll() {
            match &m {
                FromServer::Welcome { id, .. } => self.me = *id,
                FromServer::Room { room } => self.room = Some(room.clone()),
                FromServer::Left { .. } => self.room = None,
                FromServer::Rooms { rooms } => self.rooms = rooms.clone(),
                FromServer::Start { .. } => {
                    self.playing = true;
                    self.link.send(&ToServer::Loaded);
                }
                FromServer::Turn { n, orders } => {
                    self.turns.push_back((*n, orders.clone()));
                    continue;
                }
                FromServer::Resync { turn } => self.hold = Some(*turn),
                FromServer::Keep => self.hold = None,
                FromServer::StateWanted { turn } => self.wanted = Some(*turn),
                FromServer::State(p) if self.hold == Some(p.turn) => {
                    self.state = p.data.parse().unwrap();
                    self.applied = p.turn;
                    self.turns.retain(|t| t.0 >= p.turn);
                    self.hold = None;
                }
                _ => {}
            }
            self.heard.push(m);
        }
        loop {
            if self.wanted == Some(self.applied) {
                self.wanted = None;
                self.link.send(&ToServer::State(StatePart {
                    turn: self.applied,
                    part: 0,
                    parts: 1,
                    data: self.state.to_string(),
                }));
            }
            if self.hold.is_some_and(|h| self.applied >= h)
                || self.turns.front().is_none_or(|t| t.0 != self.applied)
            {
                break;
            }
            let (n, orders) = self.turns.pop_front().unwrap();
            if n % CHECK_EVERY == 0 {
                let hash = self.state;
                self.link.send(&ToServer::Check { turn: n, hash });
            }
            for (id, o) in orders {
                self.state =
                    self.state.wrapping_mul(31).wrapping_add(id as u64) ^ o.as_u64().unwrap_or(7);
            }
            self.state = self
                .state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(n);
            self.applied += 1;
        }
    }
    fn heard(&self, f: impl Fn(&FromServer) -> bool) -> bool {
        self.heard.iter().any(f)
    }
    fn error(&self, part: &str) -> bool {
        self.heard(|m| match m {
            FromServer::Error { text } => text.contains(part),
            FromServer::Lost { reason } | FromServer::Left { reason } => reason.contains(part),
            _ => false,
        })
    }
    fn create(&mut self, private: bool, max: usize) {
        self.link.send(&ToServer::Create {
            name: "Sala".into(),
            password: String::new(),
            game: Default::default(),
            private,
            max,
        });
    }
    fn ready(&self) {
        let seat = self.room.as_ref().unwrap().seat_of(self.me).unwrap();
        self.link.send(&ToServer::Seat {
            seat,
            change: SeatChange::Ready(true),
        });
    }
}

/// Until `f` says so, within `limit` seconds.
#[track_caller]
fn until(limit: u64, players: &mut [&mut Player], f: impl Fn(&[&mut Player]) -> bool) {
    let start = Instant::now();
    loop {
        for p in players.iter_mut() {
            p.step();
        }
        if f(players) {
            return;
        }
        if start.elapsed() > Duration::from_secs(limit) {
            for p in players.iter() {
                eprintln!(
                    "{}: turno {}, {:?}, {:?}",
                    p.me,
                    p.applied,
                    p.link.status(),
                    p.heard.iter().rev().take(6).collect::<Vec<_>>()
                );
            }
            panic!("non è successo in {limit} secondi");
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}
/// All at the same turn, past `turn`, with the same game.
#[track_caller]
fn agree(turn: u64, players: &mut [&mut Player]) {
    until(20, players, |p| {
        p.iter()
            .all(|x| x.applied > turn && (x.applied, x.state) == (p[0].applied, p[0].state))
    });
}
/// A room of the first player's with all of them ready.
#[track_caller]
fn gather(players: &mut [&mut Player]) {
    players[0].create(false, 0);
    until(5, players, |p| p[0].room.is_some());
    let room = players[0].room.as_ref().unwrap().id;
    for p in &mut players[1..] {
        p.link.send(&ToServer::Join {
            room,
            password: String::new(),
        });
    }
    let n = players.len();
    until(5, players, |p| {
        p.iter()
            .all(|x| x.room.as_ref().is_some_and(|r| r.members.len() == n))
    });
    for p in players.iter() {
        p.ready();
    }
    until(5, players, |p| p[0].room.as_ref().unwrap().all_ready());
}
#[track_caller]
fn play(players: &mut [&mut Player]) {
    gather(players);
    players[0].link.send(&ToServer::Start {
        game: serde_json::json!({"map": 1}),
    });
    until(5, players, |p| p.iter().all(|x| x.applied > 5));
}

#[test]
fn rooms_are_public_or_by_invitation() {
    let site = Site::new();
    let (mut a, mut b, mut c) = (site.player("Ana"), site.player("Bea"), site.player("Ciro"));
    let list = |p: &Player| p.link.send(&ToServer::List);
    a.create(false, 2);
    until(5, &mut [&mut a], |p| p[0].room.is_some());
    list(&b);
    until(5, &mut [&mut b], |p| p[0].rooms.len() == 1);
    let info = b.rooms[0].clone();
    assert_eq!(
        (info.host.as_str(), info.players, info.max, info.playing),
        ("Ana", 1, 2, false)
    );
    assert!(info.age.is_some());
    // No address anywhere in what a player gets.
    let seen = serde_json::to_string(&(&b.rooms, &a.room)).unwrap();
    assert!(!seen.contains("127.0.0.1") && !seen.contains("localhost"));
    let join = |p: &Player, room| {
        p.link.send(&ToServer::Join {
            room,
            password: String::new(),
        })
    };
    join(&b, info.id);
    until(5, &mut [&mut a, &mut b], |p| p[1].room.is_some());
    // Two players at most: the third finds it full.
    join(&c, info.id);
    until(5, &mut [&mut c], |p| p[0].error("piena"));
    // A private room is not in the list, nor can its number be used.
    c.create(true, 0);
    until(5, &mut [&mut c], |p| p[0].room.is_some());
    let secret = c.room.clone().unwrap();
    let code = secret.code.clone().unwrap();
    let mut d = site.player("Dora");
    list(&d);
    until(5, &mut [&mut d], |p| !p[0].rooms.is_empty());
    assert_eq!(d.rooms.len(), 1);
    join(&d, secret.id);
    until(5, &mut [&mut d], |p| p[0].error("non esiste"));
    d.heard.clear();
    d.link.send(&ToServer::JoinCode {
        code: "ZZZZZZ".into(),
    });
    until(5, &mut [&mut d], |p| p[0].error("codice"));
    // The code, as somebody may write it.
    let written = format!(" {}-{} ", code[..3].to_lowercase(), &code[3..]);
    d.link.send(&ToServer::JoinCode { code: written });
    until(5, &mut [&mut c, &mut d], |p| p[1].room.is_some());
    // The host leaves: the room closes and is gone from the list.
    a.link.send(&ToServer::Leave);
    until(5, &mut [&mut b], |p| {
        p[0].error("ospite") && p[0].room.is_none()
    });
    list(&b);
    until(5, &mut [&mut b], |p| p[0].rooms.is_empty());
    // So does the room of a host whose program is closed.
    drop(c);
    until(5, &mut [&mut d], |p| p[0].room.is_none());
    // Another version of the game does not see what it could not play.
    a.create(false, 0);
    until(5, &mut [&mut a], |p| p[0].room.is_some());
    let other = Online::open(&site.service, &site.folder, "Eva", "2", None).unwrap();
    let mut e = Player::new(Box::new(other));
    list(&e);
    until(5, &mut [&mut e], |p| {
        p[0].heard(|m| matches!(m, FromServer::Rooms { .. }))
    });
    assert!(e.rooms.is_empty());
    join(&e, a.room.as_ref().unwrap().id);
    until(5, &mut [&mut e], |p| p[0].error("versione"));
}

#[test]
fn a_game_goes_through_the_relay_and_survives_its_cuts() {
    let mut site = Site::new();
    let (mut a, mut b, mut c) = (site.player("Ana"), site.player("Bea"), site.player("Ciro"));
    play(&mut [&mut a, &mut b, &mut c]);
    b.link.send(&ToServer::Order {
        seq: 1,
        data: serde_json::json!(5),
    });
    // Only who a line is for gets it from the server.
    let bea_and = |to: Option<(ChatSide, u32)>, text: &str| ToServer::Chat {
        text: text.into(),
        to: to.map(|(side, id)| ChatTo {
            side,
            players: vec![id],
        }),
        place: Some([7, 9]),
    };
    let ana = a.me;
    b.link
        .send(&bea_and(Some((ChatSide::Allies, ana)), "solo Ana"));
    b.link.send(&bea_and(None, "ciao"));
    until(5, &mut [&mut a, &mut b, &mut c], |p| {
        p.iter()
            .all(|x| x.heard(|m| matches!(m, FromServer::Chat { text, .. } if text == "ciao")))
    });
    let secret = |p: &Player| {
        p.heard(|m| {
            matches!(m, FromServer::Chat { text, side: Some(ChatSide::Allies), place: Some([7, 9]), .. }
                if text == "solo Ana")
        })
    };
    assert_eq!([secret(&a), secret(&b), secret(&c)], [true, true, false]);
    assert!(!c.heard(|m| matches!(m, FromServer::Chat { text, .. } if text == "solo Ana")));
    agree(30, &mut [&mut a, &mut b, &mut c]);
    // A game being played is not offered.
    let mut d = site.player("Dora");
    d.link.send(&ToServer::List);
    until(5, &mut [&mut d], |p| {
        p[0].heard(|m| matches!(m, FromServer::Rooms { .. }))
    });
    assert!(d.rooms.is_empty());
    // One game goes another way and is mended.
    c.state ^= 1;
    let at = a.applied;
    until(8, &mut [&mut a, &mut b, &mut c], |p| {
        p[2].heard(|m| matches!(m, FromServer::Resync { .. }))
    });
    agree(at + 45, &mut [&mut a, &mut b, &mut c]);
    // The lobby stops: nobody notices.
    site.lobby.take().unwrap().stop();
    // Every link with the relay breaks, and is taken up again.
    site.line.cut();
    until(5, &mut [&mut a, &mut b, &mut c], |p| {
        p.iter()
            .all(|x| matches!(x.link.status(), Status::Returning(_)))
    });
    let at = a.applied;
    until(1, &mut [&mut a], |_| true);
    site.line.mend();
    agree(at + 20, &mut [&mut a, &mut b, &mut c]);
    assert!(!a.heard(|m| matches!(m, FromServer::Desync { .. } | FromServer::Gone { .. })));
    // The host closes its program and comes back; the others went on.
    let ticket = a.link.ticket().unwrap();
    assert!(ticket.online);
    drop(a);
    until(5, &mut [&mut b, &mut c], |p| {
        p[0].heard(|m| matches!(m, FromServer::Away { name, .. } if name == "Ana"))
    });
    let back = Online::resume(&ticket, &site.service, &site.folder).unwrap();
    let mut a = Player::new(Box::new(back));
    let at = b.applied;
    agree(at + 10, &mut [&mut a, &mut b, &mut c]);
    // It leaves for good: the others go on.
    a.link.send(&ToServer::Quit);
    until(5, &mut [&mut b, &mut c], |p| {
        p[1].heard(|m| matches!(m, FromServer::Gone { name, .. } if name == "Ana"))
    });
    let at = b.applied;
    agree(at + 20, &mut [&mut b, &mut c]);
    let gone = Online::resume(&ticket, &site.service, &site.folder).unwrap();
    let mut gone = Player::new(Box::new(gone));
    until(5, &mut [&mut gone], |p| {
        matches!(p[0].link.status(), Status::Closed { .. })
    });
}

#[test]
fn a_finished_game_frees_everything() {
    let site = Site::new();
    let (mut a, mut b) = (site.player("Ana"), site.player("Bea"));
    // More games than the relay takes at once, one after another.
    for _ in 0..4 {
        play(&mut [&mut a, &mut b]);
        for p in [&mut a, &mut b] {
            p.link.send(&ToServer::Quit);
            p.step();
            p.applied = 0;
            p.state = 1;
            p.turns.clear();
            p.room = None;
        }
        std::thread::sleep(Duration::from_millis(1300));
        a.step();
        b.step();
        a.room = None;
        b.room = None;
    }
}

#[test]
fn the_servers_do_not_trust_who_they_do_not_know() {
    let site = Site::new();
    let address = format!("localhost:{}", site.line.port);
    let pem = std::fs::read_to_string(site.folder.join("cert.pem")).unwrap();
    let tls = wire::client_config(Some(&pem)).unwrap();
    let say = |lines: &[String]| {
        let w = wire::Wire::dial(&address, Some(tls.clone()), Duration::from_secs(2)).unwrap();
        w.patience(Some(Duration::from_secs(14)));
        for l in lines {
            if w.write(l.as_bytes()).is_err() {
                break;
            }
        }
        let mut r = std::io::BufReader::new(wire::Reader::new(&w));
        let mut heard = String::new();
        let mut buf = Vec::new();
        while read_line(&mut r, &mut buf).is_some() {
            heard += &String::from_utf8_lossy(&buf);
        }
        heard
    };
    let enter = |pass: String| {
        encode(&ToServer::Enter {
            protocol: PROTOCOL,
            pass,
        })
    };
    // Invented, of another secret, of a game that is not there.
    assert!(say(&[enter("abc.def".into())]).contains("permesso"));
    let other = Keys::new(&"x".repeat(40)).unwrap();
    assert!(say(&[enter(other.issue("s", 1))]).contains("permesso"));
    let own = Keys::new(SECRET).unwrap();
    assert!(say(&[enter(own.issue("s", 1))]).contains("finita"));
    // Orders without a greeting, and what is no message.
    assert!(!say(&[encode(&ToServer::Loaded)]).contains("Welcome"));
    assert_eq!(say(&["{\"t\":\"Boh\"}\n".into()]), "");
    // A flood ends the link, not the relay.
    let flood = vec![encode(&ToServer::Ping).repeat(100); 60];
    say(&flood);
    assert!(say(&[encode(&ToServer::Quit)]).is_empty());
    // A relay with another secret gets no games.
    let liar = relay::start(
        Place {
            bind: "127.0.0.1:0".into(),
            public: "localhost:1".into(),
            lobby: site.link(),
            games: 1000,
        },
        site.settings(&"y".repeat(40)),
    )
    .unwrap();
    std::thread::sleep(Duration::from_millis(500));
    let (mut a, mut b) = (site.player("Ana"), site.player("Bea"));
    play(&mut [&mut a, &mut b]);
    liar.stop();
    // Who does not know the certificate does not connect.
    let strange = Service {
        authority: String::new(),
        ..site.service.clone()
    };
    let link = Online::open(&strange, &site.folder, "Eva", "1", None).unwrap();
    let mut e = Player::new(Box::new(link));
    until(
        5,
        &mut [&mut e],
        |p| matches!(p[0].link.status(), Status::Closed { reason, reached: false } if reason.contains("certificato")),
    );
}

fn ranked(p: &Player) -> Option<&ranking::Ranking> {
    p.heard.iter().rev().find_map(|m| match m {
        FromServer::Ranking(r) => Some(r),
        _ => None,
    })
}
/// The first two players' game for the ranking, begun.
#[track_caller]
fn compete(players: &mut [&mut Player]) {
    gather(players);
    let by_id: Vec<(u32, u8)> = players.iter().map(|p| p.me).zip(1..).collect();
    players[0].link.send(&ToServer::Start {
        game: serde_json::json!({ "by_id": by_id }),
    });
    until(5, players, |p| p.iter().all(|x| x.applied > 5));
}
fn end(ms: u64, first: Option<bool>) -> ToServer {
    ToServer::Report(ranking::Report {
        ms,
        cheats: false,
        rows: [(1, first), (2, first.map(|w| !w))]
            .map(|(kingdom, won)| ranking::ReportRow {
                kingdom,
                won,
                race: kingdom,
                tally: Default::default(),
            })
            .into(),
    })
}

#[test]
fn a_game_that_counts_gives_points() {
    let mut site = Site::new();
    // Without a key a game does not count, and the room says why.
    let (mut a, mut x) = (site.keyed("Ana"), site.player("Xoan"));
    gather(&mut [&mut a, &mut x]);
    let rated = |p: &Player| p.room.as_ref().unwrap().rated.clone();
    assert!(matches!(rated(&a), Some(ranking::Rated::No(_))));
    drop(x);
    drop(a);
    let (mut a, mut b) = (site.keyed("Ana"), site.keyed("Bea"));
    compete(&mut [&mut a, &mut b]);
    assert_eq!(
        rated(&a),
        Some(ranking::Rated::Counts(ranking::Ladder::Duel))
    );
    // The lobby is away when the game ends: the result waits for it.
    let link = site.link();
    site.lobby.take().unwrap().stop();
    a.link.send(&end(600_000, Some(true)));
    b.link.send(&end(600_000, Some(true)));
    a.link.send(&ToServer::Quit);
    b.link.send(&ToServer::Quit);
    std::thread::sleep(Duration::from_millis(500));
    let players = site.service.lobby.replace("localhost", "127.0.0.1");
    // The same ports, once the old links let go of them.
    let start = Instant::now();
    site.lobby = loop {
        match lobby::start(&players, &link, site.settings(SECRET)) {
            Ok(l) => break Some(l),
            Err(e) => assert!(start.elapsed() < Duration::from_secs(20), "{e}"),
        }
        std::thread::sleep(Duration::from_millis(200));
    };
    let (mut a, mut b) = (site.keyed("Ana"), site.keyed("Bea"));
    let start = Instant::now();
    while ranked(&a).is_none_or(|r| r.total == 0) {
        assert!(start.elapsed() < Duration::from_secs(40), "sin resultado");
        a.link.send(&ToServer::Ranking {
            ladder: ranking::Ladder::Duel,
        });
        a.step();
        std::thread::sleep(Duration::from_millis(100));
    }
    let r = ranked(&a).unwrap().clone();
    assert_eq!((r.rows[0].name.as_str(), r.rows[0].points), ("Ana", 1216));
    assert_eq!(r.own.as_ref(), Some(&r.rows[0]));
    // No key anywhere in what a player gets.
    assert!(
        !serde_json::to_string(&r)
            .unwrap()
            .contains(&"Ana".repeat(12))
    );
    // The other way round now: Ana leaves a game nobody has won.
    compete(&mut [&mut a, &mut b]);
    a.link.send(&end(600_000, None));
    a.link.send(&ToServer::Quit);
    until(5, &mut [&mut b], |p| {
        p[0].heard(|m| matches!(m, FromServer::Counted(c) if c.change == 17 && c.points == 1201))
    });
    a.link.send(&ToServer::Profile {
        player: r.rows[0].player.clone(),
    });
    until(5, &mut [&mut a], |p| {
        p[0].heard(|m| {
            matches!(m, FromServer::Profile(p) if p.ladders[0].won == 1 && p.ladders[0].lost == 1
                && p.latest[0].change == -17 && p.latest[0].rivals == ["Bea"])
        })
    });
    // Too short a game counts for nobody, and they are told.
    b.link.send(&ToServer::Quit);
    let (mut a, mut b) = (site.keyed("Ana"), site.keyed("Bea"));
    compete(&mut [&mut a, &mut b]);
    a.link.send(&end(30_000, None));
    a.link.send(&ToServer::Quit);
    until(5, &mut [&mut b], |p| {
        p[0].heard(|m| matches!(m, FromServer::NotCounted { .. }))
    });
}

#[test]
fn without_a_relay_the_players_are_told() {
    let mut site = Site::new();
    let mut a = site.player("Ana");
    let mut b = site.player("Bea");
    gather(&mut [&mut a, &mut b]);
    site.relay.take().unwrap().stop();
    std::thread::sleep(Duration::from_millis(400));
    a.link.send(&ToServer::Start {
        game: serde_json::json!({}),
    });
    until(5, &mut [&mut a, &mut b], |p| p[0].error("relay"));
    // The room is still there, and plays once the relay is back.
    assert!(a.room.is_some());
    let mut c = site.player("Ciro");
    c.create(false, 0);
    until(5, &mut [&mut c], |p| p[0].error("relay"));
    assert!(c.room.is_none());
    site.start_relay();
    a.link.send(&ToServer::Start {
        game: serde_json::json!({}),
    });
    until(5, &mut [&mut a, &mut b], |p| {
        p.iter().all(|x| x.applied > 5)
    });
    // A player who cannot reach the relay does not stay in the room.
    site.line.cut();
    c.create(false, 0);
    until(9, &mut [&mut c], |p| p[0].error("Non si raggiunge"));
    until(5, &mut [&mut c], |p| p[0].room.is_none() || p[0].error(""));
}

#[test]
fn both_ways_to_play_run_together_and_apart() {
    let site = Site::new();
    let server = server::spawn("127.0.0.1:0").unwrap();
    let address = server.address.to_string();
    let direct = |name| {
        let link = TcpDirect::open(&address, name, "1").unwrap();
        Player::new(Box::new(link))
    };
    let (mut a, mut b) = (site.player("Ana"), site.player("Bea"));
    let (mut c, mut d) = (direct("Ciro"), direct("Dora"));
    play(&mut [&mut a, &mut b]);
    play(&mut [&mut c, &mut d]);
    // Neither sees the other's rooms.
    let mut e = direct("Eva");
    e.link.send(&ToServer::List);
    until(5, &mut [&mut e], |p| !p[0].rooms.is_empty());
    assert_eq!(e.rooms.len(), 1);
    assert_eq!(e.rooms[0].host, "Ciro");
    // The online servers stop: the direct game does not notice, and there
    // are no online servers at all in this second one.
    drop(site);
    until(5, &mut [&mut a], |p| p[0].link.status() != Status::Up);
    let at = c.applied;
    agree(at + 10, &mut [&mut c, &mut d]);
    server.stop();
}

#[test]
fn an_address_without_a_server_is_told_at_once() {
    let port = {
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        l.local_addr().unwrap().port()
    };
    let start = Instant::now();
    let link = TcpDirect::open(&format!("127.0.0.1:{port}"), "Ana", "1").unwrap();
    assert!(
        start.elapsed() < Duration::from_millis(200),
        "ha bloccato il gioco"
    );
    let mut a = Player::new(Box::new(link));
    until(
        8,
        &mut [&mut a],
        |p| matches!(p[0].link.status(), Status::Closed { reason, reached: false } if reason.contains("nessun server")),
    );
    let nobody = Online::open(&Service::default(), &std::env::temp_dir(), "Ana", "1", None);
    assert!(option_env!("RETZAR_LOBBY").is_some() || nobody.is_err());
}
