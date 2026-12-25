//! Network games (an addition of this version): a room server that lists
//! the games, lets players meet in a room and then relays their orders, and
//! the connection a game keeps with it.
//!
//! Every computer runs the whole simulation. The server gathers the orders
//! the players give and hands them out in turns of [`TURN_MS`]; each game
//! carries out a turn's orders at the start of that turn, so all of them
//! reach the same state. Now and then they send the server a fingerprint
//! of that state, and the server reports when two differ.
//!
//! The messages are JSON, one per line, over TCP.
pub mod server;

use serde::{Deserialize, Serialize};
use std::{
    io::{BufRead, BufReader, Write},
    net::{TcpStream, ToSocketAddrs},
    sync::{
        Arc, Mutex,
        mpsc::{Receiver, TryRecvError, channel},
    },
    time::Duration,
};

/// Changes whenever the messages or the simulation change in a way that
/// makes two versions unable to play together.
pub const PROTOCOL: u32 = 12;
/// The server's port when the address names none.
pub const DEFAULT_PORT: u16 = 47_600;
/// Real time between two turns.
pub const TURN_MS: u64 = 100;
/// Every this many turns each game sends its fingerprint.
pub const CHECK_EVERY: u64 = 20;
/// The longest line either side accepts.
pub const MAX_LINE: usize = 256 * 1024;
pub const MAX_PLAYERS: usize = 8;
pub const NAME_LENGTH: usize = 24;

/// Every so often a game tells the server it is still there, whatever its
/// window does: a player may wait in a room for hours without a word.
pub const KEEP_ALIVE: Duration = Duration::from_secs(15);

/// What a game asks of the server.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "t")]
pub enum ToServer {
    Hello {
        name: String,
        protocol: u32,
        /// The game's version: only equal ones play together.
        version: String,
    },
    /// The rooms open on the server.
    List,
    Create {
        name: String,
        /// Empty for a room anyone may enter.
        password: String,
        game: Box<RoomGame>,
    },
    Join {
        room: u32,
        password: String,
    },
    Leave,
    /// The host chose another map or other rules for the room's game.
    Game {
        game: Box<RoomGame>,
    },
    /// A place of the room changes: a player's own, or for the host one
    /// nobody has.
    Seat {
        seat: usize,
        change: SeatChange,
    },
    /// The host starts the game: what every computer needs to open it.
    Start {
        game: serde_json::Value,
    },
    /// The game is open and waits for the first turn.
    Loaded,
    /// An order for the next turn.
    Order {
        data: serde_json::Value,
    },
    /// Turn `turn` was carried out and left this fingerprint.
    Check {
        turn: u64,
        hash: u64,
    },
    Chat {
        text: String,
    },
    /// The game ends for this player; the others play on.
    Quit,
    Ping,
}

/// What the server tells a game.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "t")]
pub enum FromServer {
    Welcome {
        id: u32,
        server: String,
    },
    Rooms {
        rooms: Vec<RoomInfo>,
    },
    /// The room the player is in, whenever it changes.
    Room {
        room: RoomState,
    },
    /// The player is no longer in a room.
    Left {
        reason: String,
    },
    /// The game starts: its description and the players, by seat.
    Start {
        game: serde_json::Value,
        seats: Vec<Member>,
    },
    /// Every player has opened the game: the turns follow.
    Go,
    Turn {
        n: u64,
        orders: Vec<(u32, serde_json::Value)>,
    },
    Chat {
        from: String,
        text: String,
    },
    /// A player left the game being played.
    Gone {
        id: u32,
        name: String,
    },
    /// The games' fingerprints of a turn differ.
    Desync {
        turn: u64,
    },
    Error {
        text: String,
    },
    Pong,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RoomInfo {
    pub id: u32,
    pub name: String,
    pub host: String,
    pub players: usize,
    pub max: usize,
    pub locked: bool,
    pub playing: bool,
    pub game: RoomGame,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Member {
    pub id: u32,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RoomState {
    pub id: u32,
    pub name: String,
    pub host: u32,
    pub members: Vec<Member>,
    pub locked: bool,
    pub playing: bool,
    /// The game the host chose, and the room's places ([`MAX_PLAYERS`]);
    /// only the first [`RoomGame::places`] take part.
    pub game: RoomGame,
    pub seats: Vec<Seat>,
}
impl RoomState {
    /// The places the game chosen has.
    pub fn places(&self) -> &[Seat] {
        &self.seats[..self.game.places().min(self.seats.len())]
    }
    pub fn seat_of(&self, id: u32) -> Option<usize> {
        self.places().iter().position(|s| s.who == Who::Player(id))
    }
    /// Whether everybody in the room, the host too, said to be ready.
    pub fn all_ready(&self) -> bool {
        everybody_ready(self.places())
    }
}

fn everybody_ready(places: &[Seat]) -> bool {
    places
        .iter()
        .all(|s| s.ready || !matches!(s.who, Who::Player(_)))
}

/// Who has a place of a room.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Who {
    /// It waits for a player; nobody plays it if none comes.
    Open,
    Closed,
    Computer,
    Player(u32),
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Seat {
    pub who: Who,
    /// Colour 1–8, each place its own.
    pub color: u8,
    /// Team 1–4, or 0 for none.
    pub team: u8,
    /// 0 random, 1 European, 2 Arab, 3 Asian.
    pub race: u8,
    pub ready: bool,
    /// The behaviour of a computer player, empty for the default one.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub ai: String,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum SeatChange {
    /// The next colour nobody has, forward or backward.
    Color(i8),
    Team(i8),
    Race(i8),
    Ready(bool),
    /// The host opens the place, closes it or gives it to the computer.
    Who(Who),
    /// The player moves to this open place.
    Take,
    Ai(String),
}

/// A kingdom of a mission, as its map has it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RoomKingdom {
    /// Index of its record (owner − 1).
    pub record: usize,
    pub color: u8,
    pub race: u8,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum RoomMap {
    Random {
        side: usize,
        /// The folder of the terrain, empty for a random one.
        terrain: String,
        options: crate::random_map::Options,
    },
    Mission {
        /// [`crate::scenario::Scenario::id`].
        id: String,
        title: String,
        kingdoms: Vec<RoomKingdom>,
        /// The players it needs.
        least: usize,
        /// «Dettagli predefiniti»: the map's own forces, scripts, colours
        /// and civilizations.
        details: bool,
        /// The same for the rules of the room, which no map brings: the
        /// usual ones, whatever the host had chosen.
        #[serde(default)]
        standard: bool,
    },
}
/// The game of a room: its map and its rules, as the host set them. Each
/// computer writes them in its own language.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RoomGame {
    pub map: RoomMap,
    pub rules: crate::world::GameRules,
}
impl Default for RoomGame {
    fn default() -> Self {
        Self {
            map: RoomMap::Random {
                side: 128,
                terrain: String::new(),
                options: Default::default(),
            },
            rules: crate::world::GameRules {
                resource_level: 1,
                ai_assist: false,
                ..Default::default()
            },
        }
    }
}
impl RoomGame {
    /// How many kingdoms the map has room for.
    pub fn places(&self) -> usize {
        match &self.map {
            RoomMap::Random { side, .. } => crate::random_map::player_limit(*side),
            RoomMap::Mission { kingdoms, .. } => kingdoms.len(),
        }
        .clamp(1, MAX_PLAYERS)
    }
    /// The fewest kingdoms a game may start with.
    pub fn least(&self) -> usize {
        match &self.map {
            RoomMap::Random { .. } => 2,
            RoomMap::Mission { least, .. } => (*least).clamp(1, self.places()),
        }
    }
    /// The rules of the room are the usual ones.
    pub fn standard(&self) -> bool {
        matches!(self.map, RoomMap::Mission { standard: true, .. })
    }
    /// The colours and civilizations are the map's.
    pub fn fixed(&self) -> bool {
        matches!(self.map, RoomMap::Mission { details: true, .. })
    }
}

/// `host`, `host:port` or `[v6]:port`, with [`DEFAULT_PORT`] when none.
pub fn with_port(address: &str) -> String {
    let a = address.trim();
    let has_port = match a.rsplit_once(':') {
        Some((host, port)) => {
            !port.is_empty()
                && port.bytes().all(|b| b.is_ascii_digit())
                && (!host.contains(':') || host.ends_with(']'))
        }
        None => false,
    };
    if has_port {
        a.to_owned()
    } else if a.contains(':') && !a.starts_with('[') {
        format!("[{a}]:{DEFAULT_PORT}")
    } else {
        format!("{a}:{DEFAULT_PORT}")
    }
}

/// A line of JSON with its end.
pub fn encode<T: Serialize>(message: &T) -> String {
    let mut s = serde_json::to_string(message).unwrap_or_default();
    s.push('\n');
    s
}

/// Reads lines up to [`MAX_LINE`]; None at the end of the stream or on an
/// error.
pub(crate) fn read_line(reader: &mut impl BufRead, buf: &mut Vec<u8>) -> Option<()> {
    buf.clear();
    loop {
        let available = match reader.fill_buf() {
            Ok(b) => b,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(_) => return None,
        };
        if available.is_empty() {
            return None;
        }
        match available.iter().position(|&b| b == b'\n') {
            Some(i) => {
                buf.extend_from_slice(&available[..i]);
                reader.consume(i + 1);
                return (buf.len() <= MAX_LINE).then_some(());
            }
            None => {
                let n = available.len();
                buf.extend_from_slice(available);
                reader.consume(n);
                if buf.len() > MAX_LINE {
                    return None;
                }
            }
        }
    }
}

/// A game's link to a room server. The messages arrive on a thread of
/// their own and wait for [`Connection::poll`].
pub struct Connection {
    stream: Arc<Mutex<TcpStream>>,
    inbox: Mutex<Receiver<FromServer>>,
    closed: Arc<Mutex<Option<String>>>,
    pub address: String,
}
impl Connection {
    /// Connect and introduce the player.
    pub fn open(address: &str, name: &str, version: &str) -> crate::Result<Self> {
        Self::open_with(address, name, version, KEEP_ALIVE)
    }
    fn open_with(
        address: &str,
        name: &str,
        version: &str,
        keep_alive: Duration,
    ) -> crate::Result<Self> {
        let address = with_port(address);
        let mut last = None;
        let mut stream = None;
        for a in address.to_socket_addrs()? {
            match TcpStream::connect_timeout(&a, Duration::from_secs(5)) {
                Ok(s) => {
                    stream = Some(s);
                    break;
                }
                Err(e) => last = Some(e),
            }
        }
        let stream = match (stream, last) {
            (Some(s), _) => s,
            (None, Some(e)) => return Err(e.into()),
            (None, None) => return Err(crate::invalid("Indirizzo non trovato")),
        };
        stream.set_nodelay(true)?;
        let reader = stream.try_clone()?;
        let (tx, inbox) = channel();
        let closed = Arc::new(Mutex::new(None));
        let gone = closed.clone();
        std::thread::Builder::new()
            .name("Rete".into())
            .spawn(move || {
                let mut reader = BufReader::new(reader);
                let mut buf = Vec::new();
                let reason = loop {
                    if read_line(&mut reader, &mut buf).is_none() {
                        break "Connessione chiusa dal server".to_owned();
                    }
                    if buf.iter().all(u8::is_ascii_whitespace) {
                        continue;
                    }
                    match serde_json::from_slice::<FromServer>(&buf) {
                        Ok(m) => {
                            if tx.send(m).is_err() {
                                break String::new();
                            }
                        }
                        Err(e) => break format!("Messaggio non valido dal server: {e}"),
                    }
                };
                *gone.lock().unwrap() = Some(reason);
            })?;
        let stream = Arc::new(Mutex::new(stream));
        let link = Arc::downgrade(&stream);
        std::thread::Builder::new()
            .name("Presenza".into())
            .spawn(move || {
                let line = encode(&ToServer::Ping);
                loop {
                    std::thread::sleep(keep_alive);
                    let Some(stream) = link.upgrade() else {
                        break;
                    };
                    let sent = stream
                        .lock()
                        .is_ok_and(|mut s| s.write_all(line.as_bytes()).is_ok());
                    if !sent {
                        break;
                    }
                }
            })?;
        let c = Self {
            stream,
            inbox: Mutex::new(inbox),
            closed,
            address,
        };
        c.send(&ToServer::Hello {
            name: name.to_owned(),
            protocol: PROTOCOL,
            version: version.to_owned(),
        });
        Ok(c)
    }
    pub fn send(&self, message: &ToServer) {
        let line = encode(message);
        if let Ok(mut s) = self.stream.lock()
            && s.write_all(line.as_bytes()).is_err()
        {
            let _ = s.shutdown(std::net::Shutdown::Both);
        }
    }
    /// The messages that arrived, in order.
    pub fn poll(&self) -> Vec<FromServer> {
        let mut out = Vec::new();
        let Ok(inbox) = self.inbox.lock() else {
            return out;
        };
        loop {
            match inbox.try_recv() {
                Ok(m) => out.push(m),
                Err(TryRecvError::Empty | TryRecvError::Disconnected) => break,
            }
        }
        out
    }
    /// Why the link ended, once it did and every message was read.
    pub fn closed(&self) -> Option<String> {
        self.closed.lock().unwrap().clone()
    }
}
impl Drop for Connection {
    fn drop(&mut self) {
        if let Ok(s) = self.stream.lock() {
            let _ = s.shutdown(std::net::Shutdown::Both);
        }
    }
}

/// What the host sends to open the game on every computer.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GameStart {
    pub selection: crate::menu::Selection,
    pub setup: Option<crate::world::GameSetup>,
    /// The kingdom (1–8) of each seat, in the order of the server's seats.
    pub kingdoms: Vec<u8>,
    pub speed: u8,
    pub title: String,
    /// The id of a single mission ([`crate::scenario::Scenario::id`]): the
    /// players' own maps make its number differ from computer to computer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mission: Option<String>,
}

/// An order of a player, carried out by every computer at the same turn.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum Order {
    Request(crate::gameplay::Request),
    /// A line of the chat with a command for the computer players.
    Command(String),
    /// The player's attitudes toward the other kingdoms: row `from` of the
    /// relations.
    Diplomacy([u32; 8]),
    /// The answer to the script's window that stops the game: a choice of
    /// a conversation, or 0 to close a story or a message.
    Reply(usize),
    /// The game stands still, or goes on: whoever asks, for everybody. The
    /// turns go on, but no order given meanwhile is carried out.
    Pause(bool),
    /// The player gives up: the game is lost for its kingdom, and goes on
    /// for the others. It works during a pause too.
    Resign,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn addresses_get_the_default_port() {
        assert_eq!(with_port("1.2.3.4"), "1.2.3.4:47600");
        assert_eq!(with_port(" example.org:99 "), "example.org:99");
        assert_eq!(with_port("::1"), "[::1]:47600");
        assert_eq!(with_port("[::1]:5"), "[::1]:5");
    }
}

#[cfg(test)]
mod lockstep {
    use crate::{
        assets::GameAssets,
        game,
        gameplay::{self, Catalog},
        map::MapGrid,
        menu::Selection,
        simulation::Simulation,
        terrain::Climate,
        world::{GameSetup, MissionWorld, ObjectLibrary},
    };
    use std::time::Duration;

    struct World {
        grid: MapGrid,
        mission: MissionWorld,
        library: ObjectLibrary,
        sim: Simulation,
    }
    fn open(assets: &GameAssets, seed: u64) -> World {
        let selection = Selection::Random { side: 128, seed };
        let setup = GameSetup {
            players: Some(4),
            human: Some(0),
            humans: vec![0, 1],
            ..Default::default()
        };
        let opened = game::open(assets, &selection, None, Some(&setup)).unwrap();
        let library = ObjectLibrary::load(assets, &opened.biome).unwrap();
        let climate = Climate::load(assets, &opened.biome).unwrap();
        let mut mission = opened.mission;
        game::start(
            &mut mission,
            &opened.grid,
            &library,
            &opened.biome,
            &selection,
            Some(&setup),
            climate,
        )
        .unwrap();
        let mut sim = mission.simulation.take().unwrap();
        mission.network = true;
        assert!(
            !mission.kingdoms[1].computer,
            "il secondo regno è di una persona"
        );
        // Both people's kingdoms play by themselves, as computers would.
        for k in [1, 2] {
            gameplay::ai::command(&mut sim, &mission, k, "full");
        }
        World {
            grid: opened.grid,
            mission,
            library,
            sim,
        }
    }
    fn advance(w: &mut World, c: &Catalog, ms: u64) {
        gameplay::advance_with_diplomacy(
            &mut w.sim,
            &mut w.mission,
            &mut w.grid,
            &w.library,
            c,
            Duration::from_millis(ms),
            10,
            true,
            None,
        );
        w.sim.sounds.clear();
        w.sim.flashes.clear();
        w.sim.bolts.clear();
        w.sim.gameplay.notices.clear();
        w.sim.gameplay.script.outbox.0.clear();
    }

    /// Two games of the same map, one run by whole turns and the other by
    /// uneven pieces of real time, as two computers' frames would, agree at
    /// every turn; an order carried out at the same turn keeps them so.
    #[test]
    #[ignore = "Requires the game data (TZAR_DATA_ROOT: the installation or ReTzar.dat)"]
    fn games_run_by_turns_stay_the_same() {
        let source = std::path::PathBuf::from(std::env::var_os("TZAR_DATA_ROOT").unwrap());
        if source.is_file() {
            crate::vfs::mount(&source).unwrap();
        }
        let assets = GameAssets::open(&source).unwrap();
        let c = Catalog::load(&assets).unwrap();
        let mut a = open(&assets, 7);
        let mut b = open(&assets, 7);
        let minutes: u64 = std::env::var("LOCKSTEP_MINUTES")
            .ok()
            .and_then(|m| m.parse().ok())
            .unwrap_or(3);
        let pieces = [13, 50, 37];
        for turn in 0..minutes * 600 {
            let (ha, hb) = (
                gameplay::fingerprint(&a.sim, &a.mission),
                gameplay::fingerprint(&b.sim, &b.mission),
            );
            assert_eq!(ha, hb, "turno {turn}");
            if turn == 300 {
                // Kingdom 2 sends its units somewhere, as a person would.
                let units: Vec<usize> = (0..a.mission.objects.len())
                    .filter(|&i| {
                        let o = &a.mission.objects[i];
                        o.owner == 2 && crate::selection::unit(o)
                    })
                    .collect();
                let req = gameplay::Request {
                    order: "move".into(),
                    selected: units,
                    cell: Some([64, 64]),
                    ..Default::default()
                };
                let json = serde_json::to_value(super::Order::Request(req)).unwrap();
                for w in [&mut a, &mut b] {
                    let super::Order::Request(req) = serde_json::from_value(json.clone()).unwrap()
                    else {
                        unreachable!()
                    };
                    w.mission.acting = Some(2);
                    let _ =
                        gameplay::issue(&mut w.sim, &mut w.mission, &w.grid, &w.library, &c, &req);
                    w.mission.acting = None;
                }
            }
            advance(&mut a, &c, 100);
            for ms in pieces {
                advance(&mut b, &c, ms);
            }
        }
        eprintln!(
            "impronta finale {:016x}, {} oggetti, risorse {:?}",
            gameplay::fingerprint(&a.sim, &a.mission),
            a.mission.objects.len(),
            a.mission
                .kingdoms
                .iter()
                .take(4)
                .map(|k| k.resources)
                .collect::<Vec<_>>()
        );
    }
}
