//! Network games (an addition of this version), in two ways that share the
//! messages, the rooms and the game itself:
//!
//! - TCP/IP: a room server at an address the players know ([`server`]) lists
//!   the games, lets the players meet in a room and hands out their orders;
//! - online: a lobby ([`lobby`]) keeps the rooms and a relay ([`relay`])
//!   carries the games; the players only connect outwards and see no address.
//!
//! The game talks to either through a [`client::Transport`]; a game being
//! played is a [`table::Table`] on both.
//!
//! Every computer runs the whole simulation. The server gathers the orders
//! the players give and hands them out in turns of [`TURN_MS`]; each game
//! carries out a turn's orders at the start of that turn, so all of them
//! reach the same state. Now and then they send the server a fingerprint
//! of that state, and the server reports when two differ.
//!
//! The messages are JSON, one per line, over TCP; online, under TLS.
pub mod client;
pub mod discovery;
pub mod lobby;
pub mod pass;
pub mod ranking;
pub mod relay;
pub mod serve;
pub mod server;
pub mod state;
pub mod table;
pub mod wire;

#[cfg(test)]
mod online_tests;

use serde::{Deserialize, Serialize};
use std::{io::BufRead, time::Duration};

/// Changes whenever the messages or the simulation change in a way that
/// makes two versions unable to play together.
pub const PROTOCOL: u32 = 19;
/// The server's port when the address names none.
pub const DEFAULT_PORT: u16 = 47_600;
/// The most spectators of a game.
pub const MAX_WATCHERS: usize = 8;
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
/// During a game it does so more often, and either side takes the other for
/// lost after hearing nothing for [`GAME_SILENCE`]: the player comes back on
/// a new link.
pub const GAME_KEEP_ALIVE: Duration = Duration::from_secs(4);
pub const GAME_SILENCE: Duration = Duration::from_secs(15);

/// What a game asks of the server.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "t")]
pub enum ToServer {
    Hello {
        name: String,
        protocol: u32,
        /// The game's version: only equal ones play together.
        version: String,
        /// It can take a game up again: come back after losing the link, and
        /// give or receive the state of a game ([`table`]). Older games
        /// do not say it and are treated as they always were.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        able: bool,
        /// It comes back to the game it was playing.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        resume: Option<Resume>,
        /// The player's key for the ranking ([`ranking::own_key`]); only the
        /// lobby gets it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        key: Option<String>,
    },
    /// To a relay: into the game this pass of the lobby opens ([`pass`]).
    Enter {
        protocol: u32,
        pass: String,
    },
    /// The rooms open on the server.
    List,
    Create {
        name: String,
        /// Empty for a room anyone may enter.
        password: String,
        game: Box<RoomGame>,
        /// Out of the list: only its code leads to it (lobby).
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        private: bool,
        /// The most players that may come in, 0 for the map's (lobby).
        #[serde(default, skip_serializing_if = "is_zero")]
        max: usize,
    },
    /// Into the room of this invitation code (lobby).
    JoinCode {
        code: String,
    },
    Join {
        room: u32,
        password: String,
    },
    /// To see the game of a room as a spectator, once it starts or from
    /// where it is (room server only). It is no player of the room: whatever
    /// else it sends does not reach the game.
    Watch {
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
    /// A part of the state asked with [`FromServer::StateWanted`].
    State(StatePart),
    Chat {
        text: String,
        /// Only for these players, by number, and nobody else; none for
        /// everybody.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        to: Option<ChatTo>,
        /// The line is an alert for this cell of the map.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        place: Option<[u16; 2]>,
    },
    /// How a game that counts for the ranking goes (relay).
    Report(ranking::Report),
    /// A ladder of the ranking, and a player's page (lobby).
    Ranking {
        ladder: ranking::Ladder,
    },
    Profile {
        player: String,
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
        /// What lets this player, and nobody else, come back to its game.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        resume: Option<String>,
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
    /// The player is a spectator of this room; when its game already goes,
    /// [`FromServer::Start`] follows.
    Watching {
        room: u32,
        name: String,
        host: String,
        playing: bool,
    },
    /// It no longer is.
    WatchEnd {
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
        /// Whom it was written to, when not to everybody.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        side: Option<ChatSide>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        place: Option<[u16; 2]>,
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
    // What follows only goes to the games that said to be able.
    /// The game goes on for who came back to it. Without `open` its game is
    /// gone on this computer too and [`FromServer::Start`] follows.
    Resumed {
        open: bool,
    },
    /// There is no game to come back to.
    Lost {
        reason: String,
    },
    /// A player lost the link: the others wait `wait` seconds for it, or
    /// with 0 no longer.
    Away {
        name: String,
        wait: u64,
    },
    /// It is back.
    Back {
        name: String,
    },
    /// Send the state of the game before the orders of this turn.
    StateWanted {
        turn: u64,
    },
    /// The state of another computer's game before this turn is on its way:
    /// do not go past it; the turns from it follow.
    Resync {
        turn: u64,
    },
    /// No state comes after all: go on with the game as it is.
    Keep,
    State(StatePart),
    /// The game of the lobby's room is played on this relay.
    Relay {
        address: String,
        pass: String,
    },
    /// Where the games of this lobby are played, to try the way there.
    Relays {
        address: String,
    },
    // What follows only goes to who asked, or has a key for the ranking.
    Ranking(ranking::Ranking),
    Profile(Box<ranking::Profile>),
    /// The game counted for the ranking.
    Counted(ranking::Change),
    /// It did not, after all.
    NotCounted {
        reason: String,
    },
}

/// Who a line of the chat is for: the server hands it to nobody else.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatTo {
    pub side: ChatSide,
    pub players: Vec<u32>,
}
impl ChatTo {
    /// Whether player `id` reads the line that `from` wrote.
    pub(crate) fn reaches(to: Option<&Self>, from: u32, id: u32) -> bool {
        id == from || to.is_none_or(|t| t.players.contains(&id))
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChatSide {
    Allies,
    Enemies,
    /// Players picked one by one.
    Some,
}

/// Coming back to a game.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Resume {
    pub token: String,
    /// The first turn this game has not received; none when the program was
    /// closed and has to open the game again.
    pub next: Option<u64>,
}
/// A piece of a [`state::GameState`].
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct StatePart {
    pub turn: u64,
    pub part: u32,
    pub parts: u32,
    /// Base64.
    pub data: String,
}

fn is_zero(n: &usize) -> bool {
    *n == 0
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
    /// How many see the game as spectators, and whether one more may.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub watchers: usize,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub watch: bool,
    pub game: RoomGame,
    /// Seconds since it was created (lobby).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub age: Option<u64>,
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
    /// The invitation code (lobby).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub private: bool,
    /// Whether its game counts for the ranking (lobby).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rated: Option<ranking::Rated>,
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
    /// The host lets spectators in (room server only).
    #[serde(default = "yes")]
    pub spectators: bool,
}
fn yes() -> bool {
    true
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
            spectators: true,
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

/// A chat line as it is passed on, or none when nothing is left of it.
pub(crate) fn clean_chat(text: &str) -> Option<String> {
    let text: String = text.chars().filter(|c| !c.is_control()).take(200).collect();
    (!text.trim().is_empty()).then_some(text)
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

    fn data() -> (GameAssets, Catalog) {
        let assets = GameAssets::open(crate::vfs::test_root()).unwrap();
        let c = Catalog::load(&assets).unwrap();
        (assets, c)
    }

    /// A game taken up from another's state goes on as that one, whatever
    /// had become of it before.
    #[test]
    #[ignore = "Requires the game data (TZAR_DATA_ROOT: the installation or ReTzar.dat)"]
    fn a_game_goes_on_from_the_state_of_another() {
        let (assets, c) = data();
        for seed in [7, 21, 33] {
            let mut a = open(&assets, seed);
            for turn in 0..2400u64 {
                advance(&mut a, &c, 100);
                if turn % 800 != 400 {
                    continue;
                }
                let at = std::time::Instant::now();
                let state = super::state::GameState::take(
                    turn,
                    a.grid.clone(),
                    "grass",
                    a.mission.clone(),
                    a.sim.clone(),
                    None,
                    false,
                );
                let taken = at.elapsed();
                let bytes = state.encode().unwrap();
                let written = at.elapsed();
                let s = super::state::GameState::decode(&bytes).unwrap();
                eprintln!(
                    "seme {seed} turno {turn}: {} oggetti, {} KB, presa {taken:?}, scritta {written:?}, letta {:?}",
                    s.snapshot.mission.objects.len(),
                    bytes.len() / 1024,
                    at.elapsed()
                );
                let mut b = World {
                    grid: s.snapshot.grid,
                    mission: s.snapshot.mission,
                    library: ObjectLibrary::load(&assets, "grass").unwrap(),
                    sim: s.snapshot.simulation,
                };
                for after in 0..600 {
                    assert_eq!(
                        gameplay::fingerprint(&a.sim, &a.mission),
                        gameplay::fingerprint(&b.sim, &b.mission),
                        "seme {seed}, {after} turni dopo il {turn}"
                    );
                    advance(&mut a, &c, 100);
                    advance(&mut b, &c, 100);
                }
            }
        }
    }

    /// Two games of the same map, one run by whole turns and the other by
    /// uneven pieces of real time, as two computers' frames would, agree at
    /// every turn; an order carried out at the same turn keeps them so.
    #[test]
    #[ignore = "Requires the game data (TZAR_DATA_ROOT: the installation or ReTzar.dat)"]
    fn games_run_by_turns_stay_the_same() {
        let (assets, c) = data();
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
