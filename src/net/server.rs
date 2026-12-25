//! The room server: `retzar-server`, or a thread of the game for a game
//! on a local network (or a virtual one such as Hamachi or Radmin VPN).
use super::{
    CHECK_EVERY, FromServer, MAX_PLAYERS, Member, NAME_LENGTH, PROTOCOL, RoomGame, RoomInfo,
    RoomMap, RoomState, Seat, SeatChange, TURN_MS, ToServer, Who, encode, read_line,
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
/// How long a game may say nothing before it is taken for lost: many times
/// [`super::KEEP_ALIVE`], for a bad line or a computer that dozes.
const SILENCE: Duration = Duration::from_secs(300);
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
    game: RoomGame,
    seats: Vec<Seat>,
    version: String,
    phase: Phase,
}

/// The places of a new room: one team against another, all open.
fn empty_seats() -> Vec<Seat> {
    (0..MAX_PLAYERS as u8)
        .map(|i| Seat {
            who: Who::Open,
            color: i + 1,
            team: if i == 0 { 1 } else { 2 },
            race: 0,
            ready: false,
            ai: String::new(),
        })
        .collect()
}

impl Room {
    fn places(&self) -> usize {
        self.game.places().min(self.seats.len())
    }
    /// The host's new game: whether every player has a place in it. Who had
    /// said to be ready has to look at it again.
    fn set_game(&mut self, game: RoomGame) -> bool {
        let places = game.places();
        if self.members.len() > places {
            return false;
        }
        // Whose place the new map does not have moves to another.
        for i in places..self.seats.len() {
            if matches!(self.seats[i].who, Who::Player(_)) {
                let free = |who: Who| self.seats[..places].iter().position(|s| s.who == who);
                let Some(to) = free(Who::Open)
                    .or_else(|| free(Who::Closed))
                    .or_else(|| free(Who::Computer))
                else {
                    return false;
                };
                self.seats.swap(i, to);
                self.seats[i].who = Who::Open;
            }
        }
        let mission = |g: &RoomGame| match &g.map {
            RoomMap::Mission { id, details, .. } => Some((id.clone(), *details)),
            RoomMap::Random { .. } => None,
        };
        let (old, new) = (mission(&self.game), mission(&game));
        if old != new {
            if let RoomMap::Mission { kingdoms, .. } = &game.map {
                for (seat, k) in self.seats.iter_mut().zip(kingdoms) {
                    seat.color = k.color.clamp(1, 8);
                    seat.race = k.race.min(3);
                }
            }
            if old.map(|o| o.0) != new.as_ref().map(|n| n.0.clone()) {
                for (i, seat) in self.seats.iter_mut().enumerate() {
                    seat.team = match (&new, i) {
                        (Some(_), _) => 0,
                        (None, 0) => 1,
                        (None, _) => 2,
                    };
                }
            }
            // Outside the map's own details no two places share a colour.
            if !game.fixed() {
                for i in 1..self.seats.len() {
                    let color = self.seats[i].color;
                    if self.seats[..i].iter().any(|s| s.color == color)
                        && let Some(free) =
                            (1..=8).find(|&c| self.seats.iter().all(|s| s.color != c))
                    {
                        self.seats[i].color = free;
                    }
                }
            }
        }
        if self.game != game {
            for seat in &mut self.seats {
                seat.ready = false;
            }
        }
        self.game = game;
        true
    }
    /// A change of place `at` asked by player `id`; whether it was theirs
    /// to make.
    fn change_seat(&mut self, id: u32, at: usize, change: SeatChange) -> bool {
        if at >= self.places() || !matches!(self.phase, Phase::Lobby) {
            return false;
        }
        let host = self.host == id;
        let own = self.seats[at].who == Who::Player(id);
        let player = matches!(self.seats[at].who, Who::Player(_));
        let turn = |v: u8, d: i8, n: i8| (v as i8 + d.clamp(-1, 1)).rem_euclid(n) as u8;
        let editable = own || (host && !player);
        match change {
            SeatChange::Take => {
                let Some(from) = self.seats.iter().position(|s| s.who == Who::Player(id)) else {
                    return false;
                };
                if self.seats[at].who != Who::Open {
                    return false;
                }
                // The map's colours and civilizations stay with the places.
                let fixed = self.game.fixed();
                self.seats.swap(from, at);
                if fixed {
                    let (a, b) = (self.seats[from].clone(), self.seats[at].clone());
                    (self.seats[from].color, self.seats[from].race) = (b.color, b.race);
                    (self.seats[at].color, self.seats[at].race) = (a.color, a.race);
                }
            }
            SeatChange::Ready(on) if own => self.seats[at].ready = on,
            SeatChange::Color(d) if editable && !self.game.fixed() => {
                let old = self.seats[at].color;
                let mut next = old;
                for _ in 0..8 {
                    next = turn(next - 1, d, 8) + 1;
                    let holder = self.seats.iter().position(|s| s.color == next);
                    // A colour of a place nobody plays is free to take.
                    match holder {
                        Some(j) if j == at => return false,
                        Some(j)
                            if j < self.places()
                                && matches!(self.seats[j].who, Who::Player(_) | Who::Computer) => {}
                        Some(j) => {
                            self.seats[j].color = old;
                            self.seats[at].color = next;
                            return true;
                        }
                        None => {
                            self.seats[at].color = next;
                            return true;
                        }
                    }
                }
                return false;
            }
            SeatChange::Team(d) if editable => {
                self.seats[at].team = turn(self.seats[at].team, d, 5)
            }
            SeatChange::Race(d) if editable && !self.game.fixed() => {
                self.seats[at].race = turn(self.seats[at].race, d, 4)
            }
            SeatChange::Who(who @ (Who::Open | Who::Closed | Who::Computer)) if host && !player => {
                self.seats[at].who = who;
                self.seats[at].ready = false;
            }
            SeatChange::Ai(ai) if host && self.seats[at].who == Who::Computer => {
                self.seats[at].ai = ai.chars().take(200).collect()
            }
            _ => return false,
        }
        true
    }
    fn all_ready(&self) -> bool {
        super::everybody_ready(&self.seats)
    }
    /// The kingdoms somebody plays.
    fn playing(&self) -> usize {
        self.seats[..self.places()]
            .iter()
            .filter(|s| matches!(s.who, Who::Player(_) | Who::Computer))
            .count()
    }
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
            game: r.game.clone(),
            seats: r.seats.clone(),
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
                max: r.members.len()
                    + r.seats[..r.places()]
                        .iter()
                        .filter(|s| s.who == Who::Open)
                        .count(),
                locked: !r.password.is_empty(),
                playing: !matches!(r.phase, Phase::Lobby),
                game: r.game.clone(),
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
        for seat in room.seats.iter_mut().filter(|s| s.who == Who::Player(id)) {
            seat.who = Who::Open;
            seat.ready = false;
        }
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
            ToServer::Create {
                name,
                password,
                game,
            } => {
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
                let mut seats = empty_seats();
                seats[0].who = Who::Player(id);
                let mut new = Room {
                    name: if name.is_empty() {
                        format!("Partita di {}", self.name(id))
                    } else {
                        name
                    },
                    password: password.chars().take(40).collect(),
                    host: id,
                    members: vec![id],
                    game: RoomGame::default(),
                    seats,
                    version,
                    phase: Phase::Lobby,
                };
                new.set_game(*game);
                self.rooms.insert(room, new);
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
                } else if !r.seats[..r.places()].iter().any(|s| s.who == Who::Open) {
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
                    // Leaving another room may have changed nothing here.
                    let r = self.rooms.get_mut(&room).unwrap();
                    let places = r.places();
                    if let Some(seat) = r.seats[..places].iter_mut().find(|s| s.who == Who::Open) {
                        seat.who = Who::Player(id);
                        seat.ready = false;
                    }
                    r.members.push(id);
                    self.clients.get_mut(&id).unwrap().room = Some(room);
                    self.tell_room(room);
                }
            }
            ToServer::Leave | ToServer::Quit => self.leave(id, ""),
            ToServer::Game { game } => {
                let Some(room) = self.clients[&id].room else {
                    return;
                };
                let Some(r) = self.rooms.get_mut(&room) else {
                    return;
                };
                if r.host != id || !matches!(r.phase, Phase::Lobby) {
                    return;
                }
                if !r.set_game(*game) {
                    error(
                        self,
                        "La mappa scelta ha meno regni dei giocatori della stanza",
                    );
                }
                self.tell_room(room);
            }
            ToServer::Seat { seat, change } => {
                let Some(room) = self.clients[&id].room else {
                    return;
                };
                if self
                    .rooms
                    .get_mut(&room)
                    .is_some_and(|r| r.change_seat(id, seat, change))
                {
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
                // The lights of the room say who is missing.
                if !r.all_ready() {
                    self.tell_room(room);
                    return;
                }
                if r.playing() < r.game.least() {
                    error(
                        self,
                        "Servono più giocatori: apri un posto o aggiungi il computer",
                    );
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
    spawn_with(bind, SILENCE)
}
fn spawn_with(bind: &str, silence: Duration) -> crate::Result<Handle> {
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
                        .spawn(move || serve(state, stream, silence));
                }
            })?;
    }
    Ok(Handle { address, stop })
}

fn serve(state: Arc<Mutex<State>>, stream: TcpStream, silence: Duration) {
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
    let _ = stream.set_read_timeout(Some(silence));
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
            game: Default::default(),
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
        // The game does not start before everybody is ready, the host too:
        // the server only answers with the room as it is.
        b.send(&ToServer::Seat {
            seat: 1,
            change: SeatChange::Ready(true),
        });
        wait_for(
            &a,
            |m| matches!(m, FromServer::Room { room } if room.seats[1].ready),
        );
        a.send(&ToServer::Start {
            game: serde_json::json!({"map": 1}),
        });
        wait_for(
            &a,
            |m| matches!(m, FromServer::Room { room } if !room.playing && !room.all_ready()),
        );
        a.send(&ToServer::Seat {
            seat: 0,
            change: SeatChange::Ready(true),
        });
        wait_for(
            &a,
            |m| matches!(m, FromServer::Room { room } if room.all_ready()),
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

    /// Nobody writes or changes anything: the room stays while its host is
    /// there, and only a link that gives no signs of life is dropped.
    #[test]
    fn a_quiet_room_stays_open() {
        unsafe { std::env::set_var("RETZAR_SERVER_QUIET", "1") };
        let server = spawn_with("127.0.0.1:0", Duration::from_millis(400)).unwrap();
        let address = server.address.to_string();
        let open = |name, every| Connection::open_with(&address, name, "1", every).unwrap();
        let a = open("Ana", Duration::from_millis(50));
        a.send(&ToServer::Create {
            name: "Prova".into(),
            password: String::new(),
            game: Default::default(),
        });
        wait_for(&a, |m| matches!(m, FromServer::Room { .. }));
        let mute = open("Bea", Duration::from_secs(60));
        std::thread::sleep(Duration::from_millis(1500));
        assert!(mute.closed().is_some());
        assert!(a.closed().is_none());
        a.send(&ToServer::List);
        wait_for(
            &a,
            |m| matches!(m, FromServer::Rooms { rooms } if rooms.len() == 1),
        );
        server.stop();
    }

    fn room(players: u32) -> Room {
        let mut seats = empty_seats();
        for id in 1..=players {
            seats[id as usize - 1].who = Who::Player(id);
        }
        Room {
            name: String::new(),
            password: String::new(),
            host: 1,
            members: (1..=players).collect(),
            game: RoomGame::default(),
            seats,
            version: String::new(),
            phase: Phase::Lobby,
        }
    }
    fn colors(r: &Room) -> Vec<u8> {
        let mut c: Vec<u8> = r.seats.iter().map(|s| s.color).collect();
        c.sort();
        c
    }
    fn random(side: usize) -> RoomGame {
        RoomGame {
            map: RoomMap::Random {
                side,
                terrain: String::new(),
                options: Default::default(),
            },
            ..Default::default()
        }
    }

    #[test]
    fn players_change_only_their_own_place() {
        let mut r = room(2);
        assert!(r.change_seat(2, 1, SeatChange::Race(1)));
        assert_eq!(r.seats[1].race, 1);
        assert!(r.change_seat(2, 1, SeatChange::Race(-1)));
        assert!(r.change_seat(2, 1, SeatChange::Race(-1)));
        assert_eq!(r.seats[1].race, 3);
        // Neither the other player's, nor an empty one, which is the host's.
        assert!(!r.change_seat(2, 0, SeatChange::Team(1)));
        assert!(!r.change_seat(1, 1, SeatChange::Team(1)));
        assert!(!r.change_seat(1, 1, SeatChange::Who(Who::Closed)));
        assert!(!r.change_seat(2, 2, SeatChange::Who(Who::Computer)));
        assert!(!r.change_seat(1, 2, SeatChange::Who(Who::Player(9))));
        assert!(r.change_seat(1, 2, SeatChange::Who(Who::Computer)));
        assert!(r.change_seat(1, 2, SeatChange::Team(1)));
        assert_eq!(r.seats[2].team, 3);
        // A place beyond those of the map does not exist.
        assert!(!r.change_seat(1, 8, SeatChange::Team(1)));
    }

    #[test]
    fn no_two_places_share_a_colour() {
        let mut r = room(2);
        assert!(r.change_seat(1, 0, SeatChange::Color(1)));
        // Colour 2 is the other player's.
        assert_eq!(r.seats[0].color, 3);
        assert_eq!(colors(&r), (1..=8).collect::<Vec<_>>());
        assert!(r.change_seat(2, 1, SeatChange::Color(-1)));
        assert_eq!(r.seats[1].color, 1);
        assert_eq!(colors(&r), (1..=8).collect::<Vec<_>>());
        let mut full = room(8);
        assert!(!full.change_seat(3, 2, SeatChange::Color(1)));
        assert_eq!(colors(&full), (1..=8).collect::<Vec<_>>());
    }

    #[test]
    fn a_player_moves_to_an_open_place() {
        let mut r = room(2);
        assert!(r.change_seat(2, 5, SeatChange::Take));
        assert_eq!(r.seats[5].who, Who::Player(2));
        assert_eq!(r.seats[1].who, Who::Open);
        assert!(!r.change_seat(2, 0, SeatChange::Take));
    }

    #[test]
    fn a_smaller_map_finds_every_player_a_place() {
        let mut r = room(2);
        assert!(r.change_seat(2, 7, SeatChange::Take));
        r.seats[7].ready = true;
        assert!(r.set_game(random(64)));
        assert_eq!(r.places(), 4);
        let at = r
            .seats
            .iter()
            .position(|s| s.who == Who::Player(2))
            .unwrap();
        assert!(at < 4);
        assert!(!r.seats[at].ready, "le regole nuove si guardano di nuovo");
        let mut five = room(5);
        assert!(!five.set_game(random(64)));
        assert_eq!(five.places(), 8);
    }

    #[test]
    fn a_mission_brings_its_colours_and_civilizations() {
        let mut r = room(2);
        let kingdom = |record, color, race| crate::net::RoomKingdom {
            record,
            color,
            race,
        };
        let map = |details| RoomGame {
            map: RoomMap::Mission {
                id: "x".into(),
                title: "X".into(),
                kingdoms: vec![kingdom(0, 5, 2), kingdom(1, 5, 3), kingdom(4, 1, 1)],
                least: 2,
                details,
                standard: false,
            },
            ..Default::default()
        };
        assert!(r.set_game(map(true)));
        assert_eq!((r.seats[1].color, r.seats[1].race), (5, 3));
        assert!(!r.change_seat(2, 1, SeatChange::Race(1)));
        assert!(r.change_seat(2, 2, SeatChange::Take));
        assert_eq!((r.seats[2].color, r.seats[2].race), (1, 1));
        assert!(r.set_game(map(false)));
        assert_eq!(colors(&r), (1..=8).collect::<Vec<_>>());
        assert!(r.set_game(random(128)));
        assert_eq!(colors(&r), (1..=8).collect::<Vec<_>>());
        assert_eq!(r.seats[0].team, 1);
    }
}
