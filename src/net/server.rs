//! The rooms where the players meet, for the two ways to play:
//!
//! - the room server of the TCP/IP mode, `retzar-server` or a thread of the
//!   game itself, for a local network (or a virtual one such as Hamachi or
//!   Radmin VPN) or a known address: the games are played on it too;
//! - the lobby of the online mode ([`super::lobby`]), which hands each game
//!   that starts to a relay ([`super::relay`]).
use super::{
    FromServer, MAX_PLAYERS, MAX_WATCHERS, Member, NAME_LENGTH, PROTOCOL, RoomGame, RoomInfo, RoomMap, RoomState,
    Seat, SeatChange, ToServer, Who, encode,
    lobby::Desk,
    pass::random,
    ranking::{self, Change, Rated},
    serve::{Limits, Out, Service, log},
    table::Table,
};
use std::{
    collections::BTreeMap,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

pub use super::serve::Handle;

const MAX_CLIENTS: usize = 512;
const MAX_ROOMS: usize = 128;
/// How long a game may say nothing before it is taken for lost: many times
/// [`super::KEEP_ALIVE`], for a bad line or a computer that dozes.
const SILENCE: Duration = Duration::from_secs(300);

struct Conn {
    out: Out,
    player: Option<u32>,
    heard: Instant,
    /// Rooms it asked for that do not exist.
    misses: u32,
}

struct Client {
    name: String,
    version: String,
    /// The room it plays in.
    room: Option<u32>,
    /// The room it sees as a spectator. Such a client has no `room`, and
    /// what a player may do to a room or a game asks for one.
    watching: Option<u32>,
    /// It can take a game up again ([`ToServer::Hello`]).
    able: bool,
    /// What only this player knows, to come back to its game.
    token: String,
    /// Its link, the last one.
    conn: u64,
    /// Who it is for the ranking, when it gave a key (lobby).
    account: Option<String>,
}

enum Phase {
    Lobby,
    /// The game is played here.
    Playing(Box<Table>),
    /// A relay plays it.
    Online(super::lobby::Match),
}

pub(super) struct Room {
    name: String,
    password: String,
    /// The invitation code and whether only it leads here (lobby).
    code: Option<String>,
    private: bool,
    created: Instant,
    host: u32,
    members: Vec<u32>,
    /// The spectators: no members, and with no seat.
    watchers: Vec<u32>,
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
    fn takes_watchers(&self) -> bool {
        self.game.spectators && !matches!(self.phase, Phase::Online(_))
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
pub(super) struct State {
    conns: BTreeMap<u64, Conn>,
    clients: BTreeMap<u32, Client>,
    pub(super) rooms: BTreeMap<u32, Room>,
    next_id: u32,
    /// The lobby's relays; none on a room server.
    pub(super) desk: Option<Desk>,
    swept: Option<Instant>,
}

impl State {
    pub(super) fn lobby(desk: Desk) -> Self {
        Self {
            desk: Some(desk),
            ..Default::default()
        }
    }
    fn new_id(&mut self) -> u32 {
        self.next_id = self.next_id.wrapping_add(1).max(1);
        self.next_id
    }
    /// The number of a new room: on the lobby one that says nothing.
    fn new_room_id(&mut self) -> u32 {
        if self.desk.is_none() {
            return self.new_id();
        }
        loop {
            let mut n = [0; 4];
            getrandom::fill(&mut n).expect("numeri casuali del sistema");
            let id = u32::from_ne_bytes(n) >> 1;
            if id != 0 && !self.rooms.contains_key(&id) {
                return id;
            }
        }
    }
    fn send_line(&self, id: u32, line: Arc<str>) {
        if let Some(c) = self
            .clients
            .get(&id)
            .and_then(|c| self.conns.get(&c.conn))
            .filter(|c| c.player == Some(id))
        {
            c.out.send(line);
        }
    }
    fn send(&self, id: u32, m: &FromServer) {
        self.send_line(id, encode(m).into());
    }
    pub(super) fn error(&self, id: u32, text: &str) {
        self.send(id, &FromServer::Error { text: text.into() });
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
            code: r.code.clone(),
            private: r.private,
            rated: self.desk.is_some().then(|| {
                match ranking::sides(&r.game, &r.seats[..r.places()], |id| self.account(id)) {
                    Ok((ladder, _)) => Rated::Counts(ladder),
                    Err(why) => Rated::No(why.into()),
                }
            }),
        })
    }
    /// Who a player is for the ranking.
    fn account(&self, id: u32) -> Option<String> {
        self.clients.get(&id)?.account.clone()
    }
    /// The players of a game that counted learn what it gave them.
    pub(super) fn tell_points(&self, changes: &[(String, Change)]) {
        for (account, change) in changes {
            for (&id, _) in self
                .clients
                .iter()
                .filter(|(_, c)| c.account.as_ref() == Some(account))
            {
                self.send(id, &FromServer::Counted(change.clone()));
            }
        }
    }
    pub(super) fn tell_room(&self, id: u32) {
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
    /// The rooms `asker` may see: on the lobby, those it could enter if
    /// there is a place.
    fn rooms(&self, asker: u32) -> Vec<RoomInfo> {
        let version = self.clients.get(&asker).map(|c| c.version.as_str());
        let online = self.desk.is_some();
        self.rooms
            .iter()
            .filter(|(_, r)| {
                !online
                    || !r.private
                        && matches!(r.phase, Phase::Lobby)
                        && version == Some(r.version.as_str())
            })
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
                watchers: r.watchers.len(),
                watch: !online && r.takes_watchers() && r.watchers.len() < MAX_WATCHERS,
                game: r.game.clone(),
                age: online.then(|| r.created.elapsed().as_secs()),
            })
            .collect()
    }
    /// Take `id` out of its room.
    fn leave(&mut self, id: u32, reason: &str) {
        self.stop_watching(id);
        let Some(room_id) = self.clients.get_mut(&id).and_then(|c| c.room.take()) else {
            return;
        };
        let online = self.desk.is_some();
        let Some(room) = self.rooms.get_mut(&room_id) else {
            return;
        };
        room.members.retain(|&m| m != id);
        for seat in room.seats.iter_mut().filter(|s| s.who == Who::Player(id)) {
            seat.who = Who::Open;
            seat.ready = false;
        }
        let empty = room.members.is_empty();
        let host = room.host == id;
        if !empty && host {
            room.host = room.members[0];
        }
        let waiting = matches!(room.phase, Phase::Lobby);
        let far = matches!(room.phase, Phase::Online(_));
        if let Phase::Playing(table) = &mut room.phase {
            table.quit(id, Instant::now());
        }
        self.send(
            id,
            &FromServer::Left {
                reason: reason.to_owned(),
            },
        );
        self.flush(room_id);
        if far {
            // The relay says when its game is over.
            return;
        }
        if empty {
            let reason = if waiting {
                "L'ospite ha chiuso la stanza"
            } else {
                "La partita è finita"
            };
            self.close_room(room_id, reason);
            return;
        }
        // Without its host a room of the lobby closes; elsewhere it passes
        // to another player.
        if online && host && waiting {
            self.close_room(room_id, "L'ospite ha chiuso la stanza");
            return;
        }
        self.tell_room(room_id);
    }
    pub(super) fn close_room(&mut self, room_id: u32, reason: &str) {
        self.end_watch(room_id, reason);
        let Some(room) = self.rooms.remove(&room_id) else {
            return;
        };
        for m in room.members {
            if let Some(c) = self.clients.get_mut(&m) {
                c.room = None;
            }
            self.send(
                m,
                &FromServer::Left {
                    reason: reason.into(),
                },
            );
        }
    }
    /// A spectator leaves; nobody else notices.
    fn stop_watching(&mut self, id: u32) {
        let Some(room) = self.clients.get_mut(&id).and_then(|c| c.watching.take()) else {
            return;
        };
        if let Some(r) = self.rooms.get_mut(&room) {
            r.watchers.retain(|&w| w != id);
            if let Phase::Playing(t) = &mut r.phase {
                t.unwatch(id);
            }
        }
    }
    /// The spectators of a room see it no longer.
    fn end_watch(&mut self, room: u32, reason: &str) {
        let watchers = self.rooms.get(&room).map(|r| r.watchers.clone());
        for id in watchers.unwrap_or_default() {
            self.stop_watching(id);
            self.send(
                id,
                &FromServer::WatchEnd {
                    reason: reason.into(),
                },
            );
        }
    }
    /// `id` asks to see the game of a room.
    fn watch(&mut self, id: u32, room: u32, password: &str) {
        // A player of a game under way has seen half of it.
        if self.table(id).is_some() || self.clients[&id].watching == Some(room) {
            return;
        }
        let refusal = match self.rooms.get(&room) {
            _ if self.desk.is_some() => "Le partite online non ammettono spettatori",
            None => "La stanza non esiste più",
            Some(r) if !r.takes_watchers() => "Questa partita non ammette spettatori",
            Some(r) if r.watchers.len() >= MAX_WATCHERS => {
                "Questa partita ha già tutti gli spettatori che ammette"
            }
            Some(r) if r.password != password => "Password sbagliata",
            Some(r) if r.version != self.clients[&id].version => {
                "L'ospite ha un'altra versione del gioco: dovete avere la stessa."
            }
            Some(_) => {
                self.leave(id, "");
                // It may have been the last player of that very room.
                let Some(r) = self.rooms.get_mut(&room) else {
                    return self.error(id, "La stanza non esiste più");
                };
                r.watchers.push(id);
                self.clients.get_mut(&id).unwrap().watching = Some(room);
                let r = &self.rooms[&room];
                self.send(
                    id,
                    &FromServer::Watching {
                        room,
                        name: r.name.clone(),
                        host: self.name(r.host),
                        playing: matches!(r.phase, Phase::Playing(_)),
                    },
                );
                self.see(id, |t| t.watch(id));
                return;
            }
        };
        self.error(id, refusal);
    }
    /// What a spectator's own game says of itself.
    fn see(&mut self, id: u32, f: impl FnOnce(&mut Table)) {
        let Some(room) = self.clients.get(&id).and_then(|c| c.watching) else {
            return;
        };
        if let Some(Room {
            phase: Phase::Playing(t),
            ..
        }) = self.rooms.get_mut(&room)
        {
            f(t);
            self.flush(room);
        }
    }
    /// Send what the game of a room has to say.
    fn flush(&mut self, room_id: u32) {
        let Some(Room {
            phase: Phase::Playing(table),
            ..
        }) = self.rooms.get_mut(&room_id)
        else {
            return;
        };
        for (id, line) in table.take() {
            self.send_line(id, line);
        }
    }
    /// The game `id` is playing here.
    fn table(&mut self, id: u32) -> Option<&mut Table> {
        let room = self.clients.get(&id)?.room?;
        match &mut self.rooms.get_mut(&room)?.phase {
            Phase::Playing(t) => Some(t),
            _ => None,
        }
    }
    /// Something the player's game has to know of.
    fn play(&mut self, id: u32, f: impl FnOnce(&mut Table)) {
        if let Some(t) = self.table(id) {
            f(t);
            if let Some(room) = self.clients[&id].room {
                self.flush(room);
            }
        }
    }
    /// The first word of a link: a new player, or one that comes back.
    fn greet(&mut self, conn: u64, m: ToServer) {
        let ToServer::Hello {
            name,
            protocol,
            version,
            able,
            resume,
            key,
        } = m
        else {
            return;
        };
        let Some(c) = self.conns.get(&conn) else {
            return;
        };
        let out = c.out.clone();
        if protocol != PROTOCOL {
            let text =
                "Versione del gioco diversa da quella del server: aggiorna il gioco o il server.";
            out.send(encode(&FromServer::Error { text: text.into() }).into());
            return;
        }
        if let Some(resume) = resume {
            let id = self
                .clients
                .iter()
                .find(|(_, c)| c.token == resume.token)
                .map(|(&id, _)| id)
                .filter(|&id| self.table(id).is_some_and(|t| t.has(id)));
            let Some(id) = id else {
                let reason = "La partita è finita".to_owned();
                out.send(encode(&FromServer::Lost { reason }).into());
                out.finish();
                return;
            };
            let old = std::mem::replace(&mut self.clients.get_mut(&id).unwrap().conn, conn);
            if let Some(old) = self.conns.get(&old).filter(|_| old != conn) {
                old.out.close();
            }
            self.conns.get_mut(&conn).unwrap().player = Some(id);
            self.welcome(id);
            let room = self.clients[&id].room.unwrap();
            self.play(id, |t| {
                t.back(id, resume.next, Instant::now());
            });
            self.tell_room(room);
            return;
        }
        let id = self.new_id();
        let name = clean(&name, NAME_LENGTH);
        self.clients.insert(
            id,
            Client {
                name: if name.is_empty() {
                    format!("Giocatore {id}")
                } else {
                    name
                },
                version,
                room: None,
                watching: None,
                able,
                token: random(18),
                conn,
                account: key
                    .filter(|_| self.desk.is_some())
                    .and_then(|k| ranking::account(&k)),
            },
        );
        self.conns.get_mut(&conn).unwrap().player = Some(id);
        self.welcome(id);
    }
    fn welcome(&self, id: u32) {
        let c = &self.clients[&id];
        // On the lobby no game is played: there is nothing to come back to.
        let resume = (c.able && self.desk.is_none()).then(|| c.token.clone());
        let server = if self.desk.is_some() {
            format!("retzar-lobby {}", env!("CARGO_PKG_VERSION"))
        } else {
            format!("retzar-server {}", env!("CARGO_PKG_VERSION"))
        };
        self.send(id, &FromServer::Welcome { id, server, resume });
    }
    /// Another player comes into a room with a place for it.
    fn enter(&mut self, id: u32, room: u32) {
        self.leave(id, "");
        // Leaving another room may have changed nothing here.
        let Some(r) = self.rooms.get_mut(&room) else {
            return;
        };
        let places = r.places();
        if let Some(seat) = r.seats[..places].iter_mut().find(|s| s.who == Who::Open) {
            seat.who = Who::Player(id);
            seat.ready = false;
        }
        r.members.push(id);
        self.clients.get_mut(&id).unwrap().room = Some(room);
        self.tell_relay(id);
        self.tell_room(room);
    }
    /// The way to the relays, for the player to try it.
    fn tell_relay(&self, id: u32) {
        if let Some(address) = self.desk.as_ref().and_then(|d| d.relay()) {
            self.send(id, &FromServer::Relays { address });
        }
    }
    /// The room `id` may not enter does not exist for it.
    fn missing(&mut self, id: u32, reason: &str) {
        self.error(id, reason);
        let conn = self.clients[&id].conn;
        if self.desk.is_some()
            && let Some(c) = self.conns.get_mut(&conn)
        {
            c.misses += 1;
            if c.misses > 20 {
                c.out.finish();
            }
        }
    }
    fn act(&mut self, id: u32, m: ToServer) {
        let error = |s: &Self, text: &str| {
            s.send(
                id,
                &FromServer::Error {
                    text: text.to_owned(),
                },
            )
        };
        match m {
            // Already greeted, or not for this server.
            ToServer::Hello { .. } | ToServer::Enter { .. } => {}
            ToServer::List => self.send(
                id,
                &FromServer::Rooms {
                    rooms: self.rooms(id),
                },
            ),
            ToServer::Create {
                name,
                password,
                game,
                private,
                max,
            } => {
                self.leave(id, "");
                let online = self.desk.is_some();
                if online && self.desk.as_ref().is_some_and(|d| d.relay().is_none()) {
                    error(
                        self,
                        "Il servizio delle partite (relay) non è disponibile: riprova più tardi",
                    );
                    return;
                }
                if self.rooms.len() >= MAX_ROOMS {
                    error(self, "Il server ha troppe stanze aperte");
                    return;
                }
                let name = clean(&name, 40);
                let room = self.new_room_id();
                let code = online.then(|| self.new_code());
                let version = self.clients[&id].version.clone();
                let mut seats = empty_seats();
                seats[0].who = Who::Player(id);
                let mut new = Room {
                    name: if name.is_empty() {
                        format!("Partita di {}", self.name(id))
                    } else {
                        name
                    },
                    password: if online {
                        String::new()
                    } else {
                        password.chars().take(40).collect()
                    },
                    code,
                    private: online && private,
                    created: Instant::now(),
                    host: id,
                    members: vec![id],
                    watchers: Vec::new(),
                    game: RoomGame::default(),
                    seats,
                    version,
                    phase: Phase::Lobby,
                };
                new.set_game(*game);
                if online && max > 0 {
                    for seat in new.seats.iter_mut().skip(max.max(2)) {
                        seat.who = Who::Closed;
                    }
                }
                self.rooms.insert(room, new);
                self.clients.get_mut(&id).unwrap().room = Some(room);
                self.tell_relay(id);
                self.tell_room(room);
            }
            ToServer::Join { room, password } => {
                if self.clients[&id].room == Some(room) {
                    return;
                }
                match self.rooms.get(&room) {
                    Some(r) if !r.private => self.join(id, room, &password),
                    _ => self.missing(id, "La stanza non esiste più"),
                }
            }
            ToServer::JoinCode { code } => {
                let code = clean_code(&code);
                let room = self
                    .rooms
                    .iter()
                    .find(|(_, r)| r.code.as_ref() == Some(&code))
                    .map(|(&id, _)| id);
                match room {
                    Some(room) if self.clients[&id].room == Some(room) => {}
                    Some(room) => self.join(id, room, ""),
                    None if self.desk.is_some() => {
                        self.missing(id, "Questo codice d'invito non è di nessuna partita");
                    }
                    None => {}
                }
            }
            ToServer::Watch { room, password } => self.watch(id, room, &password),
            ToServer::Leave | ToServer::Quit => self.leave(id, ""),
            // A spectator has a game to open and to keep right, its own, and
            // no other word: orders, chat, states, seats and the rest are
            // for the players of a room, and it is in none.
            ToServer::Loaded if self.clients[&id].watching.is_some() => {
                self.see(id, |t| t.loaded(id, Instant::now()))
            }
            ToServer::Check { turn, hash } if self.clients[&id].watching.is_some() => {
                self.see(id, |t| t.check(id, turn, hash, Instant::now()))
            }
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
                if !self.rooms[&room].game.spectators {
                    self.end_watch(room, "Questa partita non ammette spettatori");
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
                let players: Vec<(u32, String, bool)> = {
                    let mut ids = r.members.clone();
                    ids.sort_by_key(|&m| m != r.host);
                    ids.into_iter()
                        .map(|m| (m, self.name(m), self.clients[&m].able))
                        .collect()
                };
                let kingdoms: Vec<(u32, u8)> = game
                    .get("by_id")
                    .and_then(|v| serde_json::from_value(v.clone()).ok())
                    .unwrap_or_default();
                let contest = self.desk.as_ref().and_then(|_| {
                    ranking::contest(&r.game, &r.seats[..r.places()], &kingdoms, |id| {
                        Some((self.account(id)?, self.name(id)))
                    })
                });
                let phase = match &mut self.desk {
                    None => {
                        Phase::Playing(Box::new(Table::new(game, players, true, Instant::now())))
                    }
                    Some(desk) => {
                        let Some(game) = desk.begin(game, players, contest) else {
                            error(
                                self,
                                "Il servizio delle partite (relay) non è disponibile: riprova più tardi",
                            );
                            return;
                        };
                        Phase::Online(game)
                    }
                };
                let r = self.rooms.get_mut(&room).unwrap();
                r.phase = phase;
                if let Phase::Playing(t) = &mut r.phase {
                    for &w in &r.watchers {
                        t.watch(w);
                    }
                }
                self.flush(room);
                self.tell_room(room);
            }
            ToServer::Loaded => self.play(id, |t| t.loaded(id, Instant::now())),
            ToServer::Order { data } => self.play(id, |t| t.order(id, data)),
            ToServer::Check { turn, hash } => {
                self.play(id, |t| t.check(id, turn, hash, Instant::now()))
            }
            ToServer::State(part) => self.play(id, |t| t.state(id, part, Instant::now())),
            ToServer::Chat { text, to, place } => {
                let Some(room) = self.clients[&id].room else {
                    return;
                };
                if let Some(text) = super::clean_chat(&text) {
                    let from = self.name(id);
                    let side = to.as_ref().map(|t| t.side);
                    let line: Arc<str> = encode(&FromServer::Chat {
                        from,
                        text,
                        side,
                        place,
                    })
                    .into();
                    for &other in self.rooms.get(&room).iter().flat_map(|r| &r.members) {
                        if super::ChatTo::reaches(to.as_ref(), id, other) {
                            self.send_line(other, line.clone());
                        }
                    }
                }
            }
            ToServer::Ranking { ladder } => {
                if let Some(desk) = &self.desk {
                    let asker = self.clients[&id].account.as_deref();
                    self.send(id, &FromServer::Ranking(desk.board.ranking(ladder, asker)));
                }
            }
            ToServer::Profile { player } => {
                if let Some(desk) = &self.desk {
                    match desk.board.profile(&player) {
                        Some(p) => self.send(id, &FromServer::Profile(Box::new(p))),
                        None => error(self, "Questo giocatore non è in classifica"),
                    }
                }
            }
            // Only a relay counts the games.
            ToServer::Report(_) => {}
            ToServer::Ping => self.send(id, &FromServer::Pong),
        }
    }
    fn join(&mut self, id: u32, room: u32, password: &str) {
        let r = &self.rooms[&room];
        let refusal = if !matches!(r.phase, Phase::Lobby) {
            "La partita di questa stanza è già cominciata"
        } else if !r.seats[..r.places()].iter().any(|s| s.who == Who::Open) {
            "La stanza è piena"
        } else if r.password != password {
            "Password sbagliata"
        } else if r.version != self.clients[&id].version {
            "L'ospite ha un'altra versione del gioco: dovete avere la stessa."
        } else {
            return self.enter(id, room);
        };
        self.error(id, refusal);
    }
    /// An invitation code no other room has.
    fn new_code(&self) -> String {
        loop {
            let mut bytes = [0; CODE_LENGTH];
            getrandom::fill(&mut bytes).expect("numeri casuali del sistema");
            // 256 is a multiple of the 32 letters: all equally likely.
            let code: String = bytes
                .iter()
                .map(|&b| CODE_LETTERS[b as usize % CODE_LETTERS.len()] as char)
                .collect();
            if self.rooms.values().all(|r| r.code.as_ref() != Some(&code)) {
                return code;
            }
        }
    }
    /// The relay of a room's game answered, or gave it up.
    pub(super) fn with_match(&mut self, session: &str) -> Option<(u32, &mut super::lobby::Match)> {
        self.rooms
            .iter_mut()
            .find_map(|(&id, r)| match &mut r.phase {
                Phase::Online(m) if m.session == session => Some((id, m)),
                _ => None,
            })
    }
    pub(super) fn matches(&self) -> Vec<(u32, super::lobby::Match)> {
        self.rooms
            .iter()
            .filter_map(|(&id, r)| match &r.phase {
                Phase::Online(m) => Some((id, m.clone())),
                _ => None,
            })
            .collect()
    }
    /// The relay did not take the game: the room waits again.
    pub(super) fn call_off(&mut self, room_id: u32, text: &str) {
        let Some(room) = self.rooms.get_mut(&room_id) else {
            return;
        };
        room.phase = Phase::Lobby;
        if room.members.is_empty() {
            self.rooms.remove(&room_id);
            return;
        }
        for id in room.members.clone() {
            self.error(id, text);
        }
        self.tell_room(room_id);
    }
    /// The game is on its relay: the way in for each player.
    pub(super) fn hand_over(&self, room_id: u32, address: &str, pass: impl Fn(u32) -> String) {
        let Some(room) = self.rooms.get(&room_id) else {
            return;
        };
        for &id in &room.members {
            self.send(
                id,
                &FromServer::Relay {
                    address: address.into(),
                    pass: pass(id),
                },
            );
        }
    }

    /// Links that went quiet in the middle of a game, and games nobody plays
    /// any more.
    fn sweep(&mut self, now: Instant) {
        if self
            .swept
            .is_some_and(|t| now.duration_since(t) < Duration::from_secs(1))
        {
            return;
        }
        self.swept = Some(now);
        for c in self.conns.values() {
            let quiet = now.saturating_duration_since(c.heard) > super::GAME_SILENCE;
            let Some(client) = c.player.and_then(|p| self.clients.get(&p)) else {
                continue;
            };
            let playing = client.room.or(client.watching).and_then(|r| self.rooms.get(&r));
            if quiet && client.able && playing.is_some_and(|r| matches!(r.phase, Phase::Playing(_)))
            {
                c.out.close();
            }
        }
        let over: Vec<u32> = self
            .rooms
            .iter()
            .filter(|(_, r)| matches!(&r.phase, Phase::Playing(t) if t.over(now)))
            .map(|(&id, _)| id)
            .collect();
        for room in over {
            self.close_room(room, "La partita è finita");
        }
        // Players without a link are kept only for their game.
        let conns = &self.conns;
        self.clients
            .retain(|_, c| c.room.is_some() || conns.contains_key(&c.conn));
    }
}

/// Letters and figures that are not taken for one another.
const CODE_LETTERS: &[u8; 32] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
pub const CODE_LENGTH: usize = 6;
/// An invitation code as it may have been written: small letters, spaces.
pub fn clean_code(text: &str) -> String {
    text.chars()
        .filter(char::is_ascii_alphanumeric)
        .take(2 * CODE_LENGTH)
        .collect::<String>()
        .to_ascii_uppercase()
}
fn clean(text: &str, length: usize) -> String {
    text.trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(length)
        .collect()
}

impl Service for State {
    type In = ToServer;
    fn open(&mut self, conn: u64, out: Out) {
        self.conns.insert(
            conn,
            Conn {
                out,
                player: None,
                heard: Instant::now(),
                misses: 0,
            },
        );
    }
    fn handle(&mut self, conn: u64, m: ToServer) {
        let Some(c) = self.conns.get_mut(&conn) else {
            return;
        };
        c.heard = Instant::now();
        match (c.player, m) {
            (_, ToServer::Ping) => c.out.send(encode(&FromServer::Pong).into()),
            (None, m) => self.greet(conn, m),
            // An older link of a player who came back on another.
            (Some(id), _) if self.clients.get(&id).is_none_or(|c| c.conn != conn) => {}
            (Some(id), m) => self.act(id, m),
        }
    }
    fn gone(&mut self, conn: u64) {
        let Some(id) = self.conns.remove(&conn).and_then(|c| c.player) else {
            return;
        };
        let Some(client) = self.clients.get(&id).filter(|c| c.conn == conn) else {
            return;
        };
        if client.able && self.table(id).is_some() {
            log(&format!("{id} ha perso il collegamento"));
            self.play(id, |t| t.lost(id, Instant::now()));
            return;
        }
        self.leave(id, "");
        self.clients.remove(&id);
    }
    fn tick(&mut self, now: Instant) {
        let playing: Vec<u32> = self
            .rooms
            .iter_mut()
            .filter_map(|(&id, r)| match &mut r.phase {
                Phase::Playing(t) => {
                    t.tick(now);
                    Some(id)
                }
                _ => None,
            })
            .collect();
        for room in playing {
            self.flush(room);
        }
        self.sweep(now);
        if self.desk.is_some() {
            self.watch_relays(now);
        }
    }
}

/// Listen on `bind` (such as `0.0.0.0:47600`) on threads of their own.
pub fn spawn(bind: &str) -> crate::Result<Handle> {
    spawn_with(bind, SILENCE)
}
fn spawn_with(bind: &str, silence: Duration) -> crate::Result<Handle> {
    let limits = Limits {
        links: MAX_CLIENTS,
        links_each_address: MAX_CLIENTS,
        silence,
        greeting: None,
        messages: None,
        bytes: None,
    };
    let full = encode(&FromServer::Error {
        text: "Il server è pieno".into(),
    });
    let server = super::serve::spawn(
        bind,
        Arc::new(Mutex::new(State::default())),
        None,
        limits,
        full.into(),
    )?;
    super::discovery::answer(&server);
    Ok(server)
}

#[cfg(test)]
mod tests {
    use super::super::{
        client::{Status, TcpDirect as Connection, Transport},
        *,
    };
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
            private: false,
            max: 0,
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
        // A line for others does not reach who is left out.
        for (text, players) in [("para nadie", vec![]), ("para Ana", vec![seats[0].id])] {
            b.send(&ToServer::Chat {
                text: text.into(),
                to: Some(super::super::ChatTo {
                    side: super::super::ChatSide::Enemies,
                    players,
                }),
                place: Some([4, 5]),
            });
        }
        for (c, first) in [(&a, "para Ana"), (&b, "para nadie")] {
            let FromServer::Chat { text, place, .. } =
                wait_for(c, |m| matches!(m, FromServer::Chat { .. }))
            else {
                unreachable!()
            };
            assert_eq!(text, first);
            // The spot of the map it points at comes along.
            assert_eq!(place, Some([4, 5]));
        }
        a.send(&ToServer::Check { turn: 1, hash: 5 });
        b.send(&ToServer::Check { turn: 1, hash: 6 });
        // The host's game is right: the other gets its state.
        wait_for(&a, |m| matches!(m, FromServer::StateWanted { .. }));
        wait_for(&b, |m| matches!(m, FromServer::Resync { .. }));
        let ticket = b.ticket().unwrap();
        assert!(!ticket.online);
        drop(b);
        wait_for(&a, |m| matches!(m, FromServer::Away { wait: 60, .. }));
        // Its program was closed: it opens the game again.
        let b = Connection::resume(&ticket).unwrap();
        wait_for(&b, |m| matches!(m, FromServer::Start { .. }));
        wait_for(&a, |m| matches!(m, FromServer::Back { .. }));
        b.send(&ToServer::Quit);
        wait_for(&a, |m| matches!(m, FromServer::Gone { .. }));
        let late = Connection::resume(&ticket).unwrap();
        let start = Instant::now();
        while !matches!(late.status(), Status::Closed { .. }) {
            late.poll();
            assert!(start.elapsed() < Duration::from_secs(5));
            std::thread::sleep(Duration::from_millis(5));
        }
        server.stop();
    }

    /// A link that keeps what came with the message waited for.
    struct Peer(Connection, std::cell::RefCell<Vec<FromServer>>);
    impl Peer {
        fn open(address: &str, name: &str) -> Self {
            let c = Connection::open(address, name, "1").unwrap();
            Self(c, Default::default())
        }
        fn send(&self, m: &ToServer) {
            self.0.send(m);
        }
    }
    fn hear(c: &Peer, mut test: impl FnMut(&FromServer) -> bool) -> FromServer {
        let start = Instant::now();
        loop {
            let mut kept = c.1.borrow_mut();
            kept.extend(c.0.poll());
            if let Some(i) = kept.iter().position(&mut test) {
                return kept.drain(..=i).next_back().unwrap();
            }
            kept.clear();
            assert!(start.elapsed() < Duration::from_secs(5), "nessuna risposta");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// A spectator before the start and another during the game: they get
    /// the players' turns, and nothing they send changes anything.
    #[test]
    fn spectators_see_the_game_and_cannot_touch_it() {
        unsafe { std::env::set_var("RETZAR_SERVER_QUIET", "1") };
        let server = spawn("127.0.0.1:0").unwrap();
        let address = server.address.to_string();
        let open = |name: &str| {
            let c = Peer::open(&address, name);
            hear(&c, |m| matches!(m, FromServer::Welcome { .. }));
            c
        };
        let (a, b) = (open("Ana"), open("Bea"));
        a.send(&ToServer::Create {
            name: "Prova".into(),
            password: "x".into(),
            game: Default::default(),
            private: false,
            max: 0,
        });
        let FromServer::Room { room } = hear(&a, |m| matches!(m, FromServer::Room { .. }))
        else {
            unreachable!()
        };
        let watch = |c: &Peer, password: &str| {
            c.send(&ToServer::Watch {
                room: room.id,
                password: password.into(),
            });
        };
        let early = open("Eva");
        watch(&early, "y");
        hear(&early, |m| matches!(m, FromServer::Error { .. }));
        watch(&early, "x");
        hear(
            &early,
            |m| matches!(m, FromServer::Watching { playing: false, .. }),
        );
        // It is no player of the room: the place stays, and is not its own.
        for m in [
            ToServer::Seat {
                seat: 1,
                change: SeatChange::Take,
            },
            ToServer::Game {
                game: Box::default(),
            },
            ToServer::Start {
                game: serde_json::json!({}),
            },
            ToServer::Chat {
                text: "ciao".into(),
                to: None,
                place: None,
            },
        ] {
            early.send(&m);
        }
        b.send(&ToServer::Join {
            room: room.id,
            password: "x".into(),
        });
        let mut said = false;
        hear(&a, |m| {
            said |= matches!(m, FromServer::Chat { .. });
            matches!(m, FromServer::Room { room } if room.members.len() == 2)
        });
        assert!(!said);
        for (seat, c) in [&a, &b].into_iter().enumerate() {
            c.send(&ToServer::Seat {
                seat,
                change: SeatChange::Ready(true),
            });
        }
        hear(
            &a,
            |m| matches!(m, FromServer::Room { room } if room.all_ready() && !room.playing),
        );
        a.send(&ToServer::Start {
            game: serde_json::json!({"map": 1}),
        });
        let FromServer::Start { seats, .. } =
            hear(&early, |m| matches!(m, FromServer::Start { .. }))
        else {
            unreachable!()
        };
        assert_eq!(seats.len(), 2);
        // The players do not wait for the spectator, who opens it later.
        a.send(&ToServer::Loaded);
        b.send(&ToServer::Loaded);
        hear(
            &b,
            |m| matches!(m, FromServer::Turn { n, .. } if *n == 5),
        );
        early.send(&ToServer::Loaded);
        hear(&early, |m| matches!(m, FromServer::Go));
        hear(
            &early,
            |m| matches!(m, FromServer::Turn { n, .. } if *n == 0),
        );
        // Its orders, chat, states and fingerprints go nowhere.
        early.send(&ToServer::Order {
            data: serde_json::json!({"Pause": true}),
        });
        early.send(&ToServer::Chat {
            text: "ciao".into(),
            to: None,
            place: Some([1, 1]),
        });
        early.send(&ToServer::Check { turn: 0, hash: 9 });
        early.send(&ToServer::State(StatePart {
            turn: 3,
            part: 0,
            parts: 1,
            data: "x".into(),
        }));
        b.send(&ToServer::Order {
            data: serde_json::json!("vero"),
        });
        let (mut orders, mut other) = (Vec::new(), 0);
        hear(&a, |m| {
            match m {
                FromServer::Turn { orders: o, .. } => orders.extend(o.clone()),
                FromServer::Chat { .. } | FromServer::StateWanted { .. } => other += 1,
                _ => {}
            }
            matches!(m, FromServer::Turn { n, .. } if *n == 25)
        });
        assert_eq!(orders, [(seats[1].id, serde_json::json!("vero"))]);
        assert_eq!(other, 0);
        // The players' chat is theirs too, and the list says how many watch.
        b.send(&ToServer::Chat {
            text: "tra noi".into(),
            to: None,
            place: None,
        });
        hear(&a, |m| matches!(m, FromServer::Chat { .. }));
        // The game takes so many; the one too many is told so.
        let more: Vec<Peer> = (1..MAX_WATCHERS)
            .map(|i| {
                let c = open(&format!("S{i}"));
                watch(&c, "x");
                hear(&c, |m| matches!(m, FromServer::Start { .. }));
                c
            })
            .collect();
        let extra = open("Zoe");
        watch(&extra, "x");
        hear(&extra, |m| matches!(m, FromServer::Error { .. }));
        extra.send(&ToServer::List);
        hear(&extra, |m| {
            matches!(m, FromServer::Rooms { rooms } if rooms[0].playing
                && rooms[0].watchers == MAX_WATCHERS && !rooms[0].watch && rooms[0].players == 2)
        });
        // One leaves: there is a place, and the players hear nothing.
        drop(more);
        std::thread::sleep(Duration::from_millis(200));
        watch(&extra, "x");
        hear(&extra, |m| matches!(m, FromServer::Watching { playing: true, .. }));
        // A player cannot turn into one in the middle of its game.
        b.send(&ToServer::Watch {
            room: room.id,
            password: "x".into(),
        });
        // The host leaves: the game goes on for the others.
        a.send(&ToServer::Quit);
        let mut heard = Vec::new();
        hear(&early, |m| {
            heard.push(m.clone());
            matches!(m, FromServer::Gone { .. })
        });
        assert!(!heard.iter().any(|m| matches!(m, FromServer::Chat { .. })));
        hear(&b, |m| {
            assert!(!matches!(m, FromServer::Watching { .. }));
            matches!(m, FromServer::Gone { .. })
        });
        // The last player leaves: it is over for the spectators.
        b.send(&ToServer::Quit);
        for c in [&early, &extra] {
            hear(c, |m| matches!(m, FromServer::WatchEnd { .. }));
        }
        server.stop();
    }

    /// The host may keep spectators out, also those already waiting, and
    /// one whose room closes is told.
    #[test]
    fn a_room_may_refuse_spectators() {
        unsafe { std::env::set_var("RETZAR_SERVER_QUIET", "1") };
        let server = spawn("127.0.0.1:0").unwrap();
        let address = server.address.to_string();
        let a = Peer::open(&address, "Ana");
        let s = Peer::open(&address, "Eva");
        let create = || {
            a.send(&ToServer::Create {
                name: "Prova".into(),
                password: String::new(),
                game: Default::default(),
                private: false,
                max: 0,
            });
            let FromServer::Room { room } =
                hear(&a, |m| matches!(m, FromServer::Room { .. }))
            else {
                unreachable!()
            };
            // Ana hears of no other change: the answer is that of this room.
            assert!(room.game.spectators);
            room.id
        };
        let watch = |room| {
            s.send(&ToServer::Watch {
                room,
                password: String::new(),
            })
        };
        let room = create();
        watch(room);
        hear(&s, |m| matches!(m, FromServer::Watching { .. }));
        a.send(&ToServer::Game {
            game: Box::new(RoomGame {
                spectators: false,
                ..Default::default()
            }),
        });
        hear(&s, |m| matches!(m, FromServer::WatchEnd { .. }));
        watch(room);
        hear(&s, |m| matches!(m, FromServer::Error { .. }));
        a.send(&ToServer::Leave);
        hear(&a, |m| matches!(m, FromServer::Left { .. }));
        let room = create();
        watch(room);
        hear(&s, |m| matches!(m, FromServer::Watching { .. }));
        a.send(&ToServer::Leave);
        hear(&s, |m| matches!(m, FromServer::WatchEnd { .. }));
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
            private: false,
            max: 0,
        });
        wait_for(&a, |m| matches!(m, FromServer::Room { .. }));
        let mute = open("Bea", Duration::from_secs(60));
        std::thread::sleep(Duration::from_millis(1500));
        mute.poll();
        assert!(matches!(mute.status(), Status::Closed { .. }));
        assert!(a.status() == Status::Up);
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
            code: None,
            private: false,
            created: Instant::now(),
            host: 1,
            members: (1..=players).collect(),
            watchers: Vec::new(),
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
