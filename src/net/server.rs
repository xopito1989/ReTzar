//! The room server: `retzar-server`, or a thread of the game for a game
//! on a local network (or a virtual one such as Hamachi or Radmin VPN).
use super::{
    CHECK_EVERY, FromServer, MAX_PLAYERS, Member, NAME_LENGTH, PROTOCOL, RoomInfo, RoomState,
    TURN_MS, ToServer, encode, read_line,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{BufReader, Write},
    net::{SocketAddr, TcpListener, TcpStream},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::{Sender, channel},
    },
    time::{Duration, Instant},
};

const MAX_CLIENTS: usize = 512;
const MAX_ROOMS: usize = 128;
/// The turns a game may fall behind before the others wait for it.
const LAG_LIMIT: u64 = 3 * CHECK_EVERY;
/// How long the others wait for a game that is still opening the map.
const LOAD_LIMIT: Duration = Duration::from_secs(180);

struct Client {
    name: String,
    version: String,
    room: Option<u32>,
    out: Sender<String>,
    greeted: bool,
}

enum Phase {
    Lobby,
    Loading {
        waiting: BTreeSet<u32>,
        since: Instant,
    },
    Running {
        next: u64,
        due: Instant,
        pending: Vec<(u32, serde_json::Value)>,
        done: BTreeMap<u32, u64>,
        /// The first fingerprint of each turn, and whether a difference was told.
        checks: BTreeMap<u64, (u64, bool)>,
    },
}

struct Room {
    name: String,
    password: String,
    host: u32,
    members: Vec<u32>,
    text: String,
    version: String,
    phase: Phase,
}

#[derive(Default)]
struct State {
    clients: BTreeMap<u32, Client>,
    rooms: BTreeMap<u32, Room>,
    next_id: u32,
}

impl State {
    fn new_id(&mut self) -> u32 {
        self.next_id = self.next_id.wrapping_add(1).max(1);
        self.next_id
    }
    fn send(&self, id: u32, m: &FromServer) {
        if let Some(c) = self.clients.get(&id) {
            let _ = c.out.send(encode(m));
        }
    }
    fn name(&self, id: u32) -> String {
        self.clients
            .get(&id)
            .map(|c| c.name.clone())
            .unwrap_or_default()
    }
    fn members(&self, room: &Room) -> Vec<Member> {
        room.members
            .iter()
            .map(|&id| Member {
                id,
                name: self.name(id),
            })
            .collect()
    }
    fn room_state(&self, id: u32) -> Option<RoomState> {
        let r = self.rooms.get(&id)?;
        Some(RoomState {
            id,
            name: r.name.clone(),
            host: r.host,
            members: self.members(r),
            locked: !r.password.is_empty(),
            playing: !matches!(r.phase, Phase::Lobby),
            text: r.text.clone(),
        })
    }
    fn tell_room(&self, id: u32) {
        if let Some(state) = self.room_state(id) {
            for &m in &state.members.iter().map(|m| m.id).collect::<Vec<_>>() {
                self.send(
                    m,
                    &FromServer::Room {
                        room: state.clone(),
                    },
                );
            }
        }
    }
    fn broadcast(&self, room: u32, m: &FromServer) {
        if let Some(r) = self.rooms.get(&room) {
            let line = encode(m);
            for id in &r.members {
                if let Some(c) = self.clients.get(id) {
                    let _ = c.out.send(line.clone());
                }
            }
        }
    }
    fn rooms(&self) -> Vec<RoomInfo> {
        self.rooms
            .iter()
            .map(|(&id, r)| RoomInfo {
                id,
                name: r.name.clone(),
                host: self.name(r.host),
                players: r.members.len(),
                max: MAX_PLAYERS,
                locked: !r.password.is_empty(),
                playing: !matches!(r.phase, Phase::Lobby),
                text: r.text.clone(),
            })
            .collect()
    }
    /// Take `id` out of its room.
    fn leave(&mut self, id: u32, reason: &str) {
        let Some(room_id) = self.clients.get_mut(&id).and_then(|c| c.room.take()) else {
            return;
        };
        let name = self.name(id);
        let Some(room) = self.rooms.get_mut(&room_id) else {
            return;
        };
        room.members.retain(|&m| m != id);
        let empty = room.members.is_empty();
        if !empty && room.host == id {
            room.host = room.members[0];
        }
        let playing = match &mut room.phase {
            Phase::Lobby => false,
            Phase::Loading { waiting, .. } => {
                waiting.remove(&id);
                true
            }
            Phase::Running { done, .. } => {
                done.remove(&id);
                true
            }
        };
        self.send(
            id,
            &FromServer::Left {
                reason: reason.to_owned(),
            },
        );
        if empty {
            self.rooms.remove(&room_id);
            return;
        }
        if playing {
            self.broadcast(room_id, &FromServer::Gone { id, name });
        }
        self.tell_room(room_id);
        self.check_loaded(room_id);
    }
    fn check_loaded(&mut self, room_id: u32) {
        let Some(room) = self.rooms.get_mut(&room_id) else {
            return;
        };
        if let Phase::Loading { waiting, since } = &room.phase
            && (waiting.is_empty() || since.elapsed() > LOAD_LIMIT)
        {
            room.phase = Phase::Running {
                next: 0,
                due: Instant::now(),
                pending: Vec::new(),
                done: room.members.iter().map(|&m| (m, 0)).collect(),
                checks: BTreeMap::new(),
            };
            self.broadcast(room_id, &FromServer::Go);
        }
    }
    fn handle(&mut self, id: u32, m: ToServer) {
        let error = |s: &Self, text: &str| {
            s.send(
                id,
                &FromServer::Error {
                    text: text.to_owned(),
                },
            )
        };
        let greeted = self.clients.get(&id).is_some_and(|c| c.greeted);
        if !greeted && !matches!(m, ToServer::Hello { .. } | ToServer::Ping) {
            return;
        }
        match m {
            ToServer::Hello {
                name,
                protocol,
                version,
            } => {
                if protocol != PROTOCOL {
                    error(
                        self,
                        "Versione del gioco diversa da quella del server: aggiorna il gioco o il server.",
                    );
                    return;
                }
                let name: String = name
                    .trim()
                    .chars()
                    .filter(|c| !c.is_control())
                    .take(NAME_LENGTH)
                    .collect();
                if let Some(c) = self.clients.get_mut(&id) {
                    c.name = if name.is_empty() {
                        format!("Giocatore {id}")
                    } else {
                        name
                    };
                    c.version = version;
                    c.greeted = true;
                }
                self.send(
                    id,
                    &FromServer::Welcome {
                        id,
                        server: format!("retzar-server {}", env!("CARGO_PKG_VERSION")),
                    },
                );
            }
            ToServer::List => self.send(
                id,
                &FromServer::Rooms {
                    rooms: self.rooms(),
                },
            ),
            ToServer::Create { name, password } => {
                self.leave(id, "");
                if self.rooms.len() >= MAX_ROOMS {
                    error(self, "Il server ha troppe stanze aperte");
                    return;
                }
                let name: String = name
                    .trim()
                    .chars()
                    .filter(|c| !c.is_control())
                    .take(40)
                    .collect();
                let room = self.new_id();
                let version = self.clients[&id].version.clone();
                self.rooms.insert(
                    room,
                    Room {
                        name: if name.is_empty() {
                            format!("Partita di {}", self.name(id))
                        } else {
                            name
                        },
                        password: password.chars().take(40).collect(),
                        host: id,
                        members: vec![id],
                        text: String::new(),
                        version,
                        phase: Phase::Lobby,
                    },
                );
                self.clients.get_mut(&id).unwrap().room = Some(room);
                self.tell_room(room);
            }
            ToServer::Join { room, password } => {
                if self.clients[&id].room == Some(room) {
                    return;
                }
                let Some(r) = self.rooms.get(&room) else {
                    error(self, "La stanza non esiste più");
                    return;
                };
                if !matches!(r.phase, Phase::Lobby) {
                    error(self, "La partita di questa stanza è già cominciata");
                } else if r.members.len() >= MAX_PLAYERS {
                    error(self, "La stanza è piena");
                } else if r.password != password {
                    error(self, "Password sbagliata");
                } else if r.version != self.clients[&id].version {
                    error(
                        self,
                        "L'ospite ha un'altra versione del gioco: dovete avere la stessa.",
                    );
                } else {
                    self.leave(id, "");
                    self.rooms.get_mut(&room).unwrap().members.push(id);
                    self.clients.get_mut(&id).unwrap().room = Some(room);
                    self.tell_room(room);
                }
            }
            ToServer::Leave | ToServer::Quit => self.leave(id, ""),
            ToServer::Describe { text } => {
                let Some(room) = self.clients[&id].room else {
                    return;
                };
                if let Some(r) = self.rooms.get_mut(&room)
                    && r.host == id
                {
                    r.text = text.chars().take(200).collect();
                    self.tell_room(room);
                }
            }
            ToServer::Start { game } => {
                let Some(room) = self.clients[&id].room else {
                    return;
                };
                let Some(r) = self.rooms.get(&room) else {
                    return;
                };
                if r.host != id || !matches!(r.phase, Phase::Lobby) {
                    return;
                }
                let seats = self.members(r);
                let r = self.rooms.get_mut(&room).unwrap();
                r.phase = Phase::Loading {
                    waiting: r.members.iter().copied().collect(),
                    since: Instant::now(),
                };
                self.broadcast(room, &FromServer::Start { game, seats });
                self.tell_room(room);
            }
            ToServer::Loaded => {
                let Some(room) = self.clients[&id].room else {
                    return;
                };
                if let Some(Room {
                    phase: Phase::Loading { waiting, .. },
                    ..
                }) = self.rooms.get_mut(&room)
                {
                    waiting.remove(&id);
                }
                self.check_loaded(room);
            }
            ToServer::Order { data } => {
                let Some(room) = self.clients[&id].room else {
                    return;
                };
                if let Some(Room {
                    phase: Phase::Running { pending, .. },
                    ..
                }) = self.rooms.get_mut(&room)
                    && pending.len() < 4096
                {
                    pending.push((id, data));
                }
            }
            ToServer::Check { turn, hash } => {
                let Some(room) = self.clients[&id].room else {
                    return;
                };
                let mut desync = false;
                if let Some(Room {
                    phase:
                        Phase::Running {
                            done, checks, next, ..
                        },
                    ..
                }) = self.rooms.get_mut(&room)
                {
                    if turn > *next {
                        return;
                    }
                    if let Some(d) = done.get_mut(&id) {
                        *d = (*d).max(turn);
                    }
                    match checks.get_mut(&turn) {
                        None => {
                            checks.insert(turn, (hash, false));
                        }
                        Some((first, told)) if *first != hash && !*told => {
                            *told = true;
                            desync = true;
                        }
                        _ => {}
                    }
                    let keep = next.saturating_sub(10 * LAG_LIMIT);
                    checks.retain(|&t, _| t >= keep);
                }
                if desync {
                    self.broadcast(room, &FromServer::Desync { turn });
                }
            }
            ToServer::Chat { text } => {
                let Some(room) = self.clients[&id].room else {
                    return;
                };
                let text: String = text.chars().filter(|c| !c.is_control()).take(200).collect();
                if !text.trim().is_empty() {
                    self.broadcast(
                        room,
                        &FromServer::Chat {
                            from: self.name(id),
                            text,
                        },
                    );
                }
            }
            ToServer::Ping => self.send(id, &FromServer::Pong),
        }
    }
    /// Hand out the turns that are due.
    fn tick(&mut self, now: Instant) {
        let mut out = Vec::new();
        let mut loading = Vec::new();
        for (&room_id, room) in &mut self.rooms {
            match &mut room.phase {
                Phase::Loading { .. } => loading.push(room_id),
                Phase::Running {
                    next,
                    due,
                    pending,
                    done,
                    ..
                } => {
                    let mut sent = 0;
                    while *due <= now && sent < 50 {
                        let slowest = done.values().copied().min().unwrap_or(*next);
                        if *next > slowest + LAG_LIMIT {
                            // Wait for the slowest game, without saving up turns.
                            *due = now + Duration::from_millis(TURN_MS);
                            break;
                        }
                        out.push((
                            room_id,
                            FromServer::Turn {
                                n: *next,
                                orders: std::mem::take(pending),
                            },
                        ));
                        *next += 1;
                        *due += Duration::from_millis(TURN_MS);
                        sent += 1;
                    }
                    if *due + Duration::from_secs(2) < now {
                        *due = now;
                    }
                }
                Phase::Lobby => {}
            }
        }
        for (room, m) in out {
            self.broadcast(room, &m);
        }
        for room in loading {
            self.check_loaded(room);
        }
    }
}

/// A running server; dropping it does not stop it, [`Handle::stop`] does.
#[derive(Clone)]
pub struct Handle {
    pub address: SocketAddr,
    stop: Arc<AtomicBool>,
}
impl Handle {
    pub fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
        // Wake the listener.
        let _ = TcpStream::connect_timeout(&self.address, Duration::from_millis(200));
    }
}

/// Listen on `bind` (such as `0.0.0.0:47600`) on threads of their own.
pub fn spawn(bind: &str) -> crate::Result<Handle> {
    let listener = TcpListener::bind(bind)?;
    let address = listener.local_addr()?;
    let state = Arc::new(Mutex::new(State::default()));
    let stop = Arc::new(AtomicBool::new(false));
    {
        let state = state.clone();
        let stop = stop.clone();
        std::thread::Builder::new()
            .name("Turni".into())
            .spawn(move || {
                while !stop.load(Ordering::Relaxed) {
                    state.lock().unwrap().tick(Instant::now());
                    std::thread::sleep(Duration::from_millis(5));
                }
            })?;
    }
    {
        let stop = stop.clone();
        std::thread::Builder::new()
            .name("Server".into())
            .spawn(move || {
                for stream in listener.incoming() {
                    if stop.load(Ordering::Relaxed) {
                        break;
                    }
                    let Ok(stream) = stream else {
                        continue;
                    };
                    let state = state.clone();
                    let _ = std::thread::Builder::new()
                        .name("Cliente".into())
                        .spawn(move || serve(state, stream));
                }
            })?;
    }
    Ok(Handle { address, stop })
}

fn serve(state: Arc<Mutex<State>>, stream: TcpStream) {
    let _ = stream.set_nodelay(true);
    let peer = stream.peer_addr().ok();
    let Ok(mut writer) = stream.try_clone() else {
        return;
    };
    let (out, lines) = channel::<String>();
    let id = {
        let mut s = state.lock().unwrap();
        if s.clients.len() >= MAX_CLIENTS {
            let _ = writer.write_all(
                encode(&FromServer::Error {
                    text: "Il server è pieno".into(),
                })
                .as_bytes(),
            );
            return;
        }
        let id = s.new_id();
        s.clients.insert(
            id,
            Client {
                name: format!("Giocatore {id}"),
                version: String::new(),
                room: None,
                out,
                greeted: false,
            },
        );
        id
    };
    log(&format!("{id} entra ({peer:?})"));
    let _ = std::thread::Builder::new()
        .name("Invio".into())
        .spawn(move || {
            for line in lines {
                if writer.write_all(line.as_bytes()).is_err() {
                    let _ = writer.shutdown(std::net::Shutdown::Both);
                    break;
                }
            }
        });
    let _ = stream.set_read_timeout(Some(Duration::from_secs(120)));
    let mut reader = BufReader::new(stream);
    let mut buf = Vec::new();
    while read_line(&mut reader, &mut buf).is_some() {
        if buf.iter().all(u8::is_ascii_whitespace) {
            continue;
        }
        let Ok(m) = serde_json::from_slice::<ToServer>(&buf) else {
            break;
        };
        state.lock().unwrap().handle(id, m);
    }
    let mut s = state.lock().unwrap();
    s.leave(id, "");
    s.clients.remove(&id);
    log(&format!("{id} esce"));
    let _ = reader.get_ref().shutdown(std::net::Shutdown::Both);
}

fn log(text: &str) {
    if std::env::var_os("RETZAR_SERVER_QUIET").is_none() {
        eprintln!("{text}");
    }
}

#[cfg(test)]
mod tests {
    use super::super::*;
    use super::*;

    fn wait_for(c: &Connection, mut test: impl FnMut(&FromServer) -> bool) -> FromServer {
        let start = Instant::now();
        loop {
            for m in c.poll() {
                if test(&m) {
                    return m;
                }
            }
            assert!(start.elapsed() < Duration::from_secs(5), "nessuna risposta");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn two_players_meet_and_get_the_same_turns() {
        unsafe { std::env::set_var("RETZAR_SERVER_QUIET", "1") };
        let server = spawn("127.0.0.1:0").unwrap();
        let address = server.address.to_string();
        let a = Connection::open(&address, "Ana", "1").unwrap();
        let b = Connection::open(&address, "Bea", "1").unwrap();
        wait_for(&a, |m| matches!(m, FromServer::Welcome { .. }));
        wait_for(&b, |m| matches!(m, FromServer::Welcome { .. }));
        a.send(&ToServer::Create {
            name: "Prova".into(),
            password: "x".into(),
        });
        wait_for(&a, |m| matches!(m, FromServer::Room { .. }));
        b.send(&ToServer::List);
        let FromServer::Rooms { rooms } = wait_for(&b, |m| matches!(m, FromServer::Rooms { .. }))
        else {
            unreachable!()
        };
        assert_eq!(rooms.len(), 1);
        assert!(rooms[0].locked);
        b.send(&ToServer::Join {
            room: rooms[0].id,
            password: "y".into(),
        });
        wait_for(&b, |m| matches!(m, FromServer::Error { .. }));
        b.send(&ToServer::Join {
            room: rooms[0].id,
            password: "x".into(),
        });
        wait_for(
            &b,
            |m| matches!(m, FromServer::Room { room } if room.members.len() == 2),
        );
        a.send(&ToServer::Start {
            game: serde_json::json!({"map": 1}),
        });
        let FromServer::Start { seats, .. } =
            wait_for(&b, |m| matches!(m, FromServer::Start { .. }))
        else {
            unreachable!()
        };
        assert_eq!(
            seats.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(),
            ["Ana", "Bea"]
        );
        a.send(&ToServer::Loaded);
        b.send(&ToServer::Loaded);
        wait_for(&a, |m| matches!(m, FromServer::Go));
        wait_for(&b, |m| matches!(m, FromServer::Go));
        b.send(&ToServer::Order {
            data: serde_json::json!("ciao"),
        });
        let turn = |c: &Connection| {
            let FromServer::Turn { n, .. } = wait_for(
                c,
                |m| matches!(m, FromServer::Turn { orders, .. } if !orders.is_empty()),
            ) else {
                unreachable!()
            };
            n
        };
        assert_eq!(turn(&a), turn(&b));
        a.send(&ToServer::Check { turn: 1, hash: 5 });
        b.send(&ToServer::Check { turn: 1, hash: 6 });
        wait_for(&a, |m| matches!(m, FromServer::Desync { turn: 1 }));
        drop(b);
        wait_for(&a, |m| matches!(m, FromServer::Gone { .. }));
        server.stop();
    }
}
