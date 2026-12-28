//! The room of a network game and the page of its settings (an addition of
//! this version, after the original's own): the places of the players on the
//! rows of `S_MULTIPLAYER`, the game chosen written beside them, and the
//! settings on the marble of `D_MAPSETTINGS`.
//!
//! The room itself is the server's ([`crate::net::RoomState`]): the screens
//! ask for changes and show what comes back.
use super::{
    ARROW, Action, ChooseAi, Controls, Face, Menu, MenuSkin, NetAction, NetField, NetRequest,
    RANDOM_SIDES, ROW, Rect, Result, Screen, ScrollTarget, Scrollbar, Selection, Style, Text, blit,
    color, column, r, random_kind_allowed, spin, veil, whole, write,
};
use crate::{
    assets::{Edition, Ini},
    bitmap::Bitmap,
    net::{RoomGame, RoomKingdom, RoomMap, RoomState, Seat, SeatChange, Who},
    world::{GameRules, GameSetup, KingdomChoice},
};

/// A setting of the room's game.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RoomOption {
    Side,
    Kind,
    Terrain,
    MapResources,
    Towers,
    Items,
    Animals,
    Cliffs,
    Gateways,
    /// «Dettagli predefiniti» of a mission.
    Details,
    GameType,
    Difficulty,
    Resources,
    Victory,
    VictoryLimit,
    Population,
    NoFog,
    Explored,
    AiResign,
    AiAssist,
    ShareResources,
    TowersPop,
    SiegeLimit,
    Magic,
    /// Whether spectators may come (TCP/IP).
    Spectators,
    /// «Dettagli predefiniti» of the rules, in a mission.
    Standard,
    /// The version of the data: only one is chosen.
    Edition(Edition),
}

/// The settings being written, until the host accepts them.
#[derive(Clone, Debug)]
pub struct RoomDraft {
    pub game: RoomGame,
    /// The other kind of map as it was left, to come back to it.
    other: Option<RoomMap>,
    /// The rules of the host's own while the mission's details are in use.
    own: GameRules,
    /// The rules of the room as the host had them before the usual ones.
    free: GameRules,
    /// Victory, type, difficulty and population a mission does not let
    /// change.
    locks: [bool; 4],
}

/// A line of the room's chat: who wrote it, or nobody for the news.
#[derive(Clone, Debug, PartialEq)]
pub struct ChatLine {
    pub from: Option<String>,
    pub text: String,
}

/// What the host sends to start the room's game.
pub struct RoomStart {
    pub selection: Selection,
    pub setup: GameSetup,
    /// Each player's number and kingdom (1–8).
    pub kingdoms: Vec<(u32, u8)>,
    pub title: String,
    pub mission: Option<String>,
}

/// The first row of the players, their distance and the columns of a row:
/// ready, colour, name, civilization, team.
pub(super) const ROWS: (i32, i32) = (42, 36);
const READY_X: i32 = 65;
const COLOR_X: i32 = 98;
const NAME_X: i32 = 132;
const RACE_X: i32 = 333;
const TEAM_X: i32 = 522;
/// The frames of the background of `S_MULTIPLAYER`.
const GAME_BOX: Rect = r(565, 98, 220, 433);
const CHAT_TEXT: Rect = r(74, 343, 440, 136);
const CHAT_BAR: Rect = r(521, 341, 26, 138);
/// The frame of the button under the game's box, cut out for the others.
const BUTTON_FRAME: Rect = r(561, 542, 229, 46);
const UPPER_BUTTONS: [i32; 2] = [4, 50];
/// Where «GIOCA» stands, under the chat, and the line beside it.
const PLAY_X: i32 = 60;
const STATUS: Rect = r(296, 547, 258, 36);
const STATUS_ALONE: Rect = r(70, 545, 480, 34);

/// The columns of the settings and what they hold.
const COLUMNS: [i32; 3] = [60, 301, 542];
const COLUMN_W: i32 = 233;
const COLUMN_TOP: i32 = 50;
const COLUMN_BOTTOM: i32 = 484;
const HELP_BOX: Rect = r(60, 494, 468, 90);
const MAP_ROWS: usize = 13;
const DESCRIPTION: Rect = r(74, 342, 178, 132);
pub(super) const RED: [u8; 3] = [0xe0, 0x22, 0x12];
const GREEN: [u8; 3] = [0x3c, 0xc8, 0x28];

pub(super) fn yes_no(on: bool) -> String {
    crate::lang::t(if on { "Sì" } else { "No" }).into()
}

impl Menu {
    /// The game a new room starts with: the one kept from the last, if its
    /// map is still here.
    pub fn room_game(&self) -> RoomGame {
        let kept = self.net.kept_game.clone().filter(|g| match &g.map {
            RoomMap::Random { side, .. } => RANDOM_SIDES.contains(side),
            RoomMap::Mission { id, .. } => self.catalog.missions.iter().any(|m| &m.id == id),
        });
        // What this copy no longer has goes back to the usual.
        let kept = kept.map(|mut g| {
            if !self.revised_offered {
                g.rules.edition = Edition::Original;
            }
            if let RoomMap::Random { terrain, .. } = &mut g.map
                && !self.random_terrains.iter().any(|t| t.0 == *terrain)
            {
                terrain.clear();
            }
            g
        });
        kept.unwrap_or_else(|| RoomGame {
            map: self.random_room_map(),
            // Those people play with: nothing seen from the start.
            rules: GameRules {
                difficulty: 1,
                no_fog: false,
                explored: false,
                resource_level: 1,
                ai_assist: false,
                ..GameRules::default()
            },
            spectators: true,
        })
    }
    fn random_room_map(&self) -> RoomMap {
        let mut options = self.random_options.clone();
        if !random_kind_allowed(self.random_side, options.kind) {
            options.kind = 0;
        }
        RoomMap::Random {
            side: self.random_side,
            terrain: self
                .random_terrain
                .checked_sub(1)
                .and_then(|i| self.random_terrains.get(i))
                .map_or_else(String::new, |t| t.0.clone()),
            options,
        }
    }
    /// The seat of this player.
    fn my_seat(&self) -> Option<usize> {
        self.net.room.as_ref()?.seat_of(self.net.me)
    }
    fn ask_seat(&mut self, seat: usize, change: SeatChange) {
        self.net.requests.push(NetRequest::Seat(seat, change));
    }

    /// The buttons of the room and of its settings.
    pub(super) fn room_action(&mut self, a: NetAction) -> Result<()> {
        match a {
            NetAction::Seat(i, change) => self.ask_seat(i, change),
            NetAction::Ready => {
                if let Some(i) = self.my_seat() {
                    let on = self.net.room.as_ref().is_some_and(|r| r.places()[i].ready);
                    self.ask_seat(i, SeatChange::Ready(!on));
                }
            }
            // The lights say who is missing.
            NetAction::Start if !self.net.room.as_ref().is_some_and(|r| r.all_ready()) => {}
            NetAction::Start => {
                if let Some(problem) = self.start_problem() {
                    self.net.status = problem;
                } else {
                    self.net.requests.push(NetRequest::Start);
                }
            }
            NetAction::Settings => {
                let game = match &self.net.room {
                    Some(r) if self.net.is_host() => r.game.clone(),
                    Some(_) => return Ok(()),
                    // The game of a room still to create.
                    None => self.room_game(),
                };
                self.net.status.clear();
                let mut draft = RoomDraft {
                    own: game.rules.clone(),
                    free: game.rules.clone(),
                    game,
                    other: None,
                    locks: [false; 4],
                };
                let mission = match &draft.game.map {
                    RoomMap::Mission { id, .. } => {
                        self.catalog.missions.iter().position(|m| &m.id == id)
                    }
                    RoomMap::Random { .. } => None,
                };
                if let Some(i) = mission {
                    draft.locks = self.mission_rules(i)?.1;
                    self.custom = i;
                }
                self.net.draft = Some(draft);
                self.open(Screen::RoomSetup);
                self.show_mission();
            }
            NetAction::MapKind(mission) => {
                let Some(d) = &self.net.draft else {
                    return Ok(());
                };
                if matches!(d.game.map, RoomMap::Mission { .. }) == mission {
                    return Ok(());
                }
                let other = d.other.clone();
                match (mission, other) {
                    (true, None) => {
                        if self.catalog.missions.is_empty() {
                            return Ok(());
                        }
                        let i = self.custom.min(self.catalog.missions.len() - 1);
                        self.pick_mission(i)?;
                        self.show_mission();
                    }
                    (true, Some(RoomMap::Mission { id, .. })) => {
                        let i = self.catalog.missions.iter().position(|m| m.id == id);
                        self.pick_mission(i.unwrap_or(0))?;
                        self.show_mission();
                    }
                    (_, other) => {
                        let map = match other {
                            Some(map @ RoomMap::Random { .. }) => map,
                            _ => self.random_room_map(),
                        };
                        if let Some(d) = &mut self.net.draft {
                            let rules = RoomGame {
                                rules: d.own.clone(),
                                map,
                                spectators: d.game.spectators,
                            };
                            let old = std::mem::replace(&mut d.game, rules);
                            keep_room_rules(&mut d.game.rules, &old.rules);
                            if old.standard() {
                                keep_free_rules(&mut d.game.rules, &d.free);
                            }
                            // «Predefinite» is only for the missions.
                            d.game.rules.resource_level = d.game.rules.resource_level.min(2);
                            d.other = Some(old.map);
                            d.locks = [false; 4];
                        }
                    }
                }
            }
            NetAction::PickMap(i) => self.pick_mission(i)?,
            NetAction::Set(option, d) => self.set_room_option(option, d)?,
            NetAction::Accept => {
                let Some(draft) = &self.net.draft else {
                    return Ok(());
                };
                let players = self.net.room.as_ref().map_or(1, |r| r.members.len());
                if draft.game.places() < players {
                    self.notice = crate::lang::fill(
                        "La mappa ha {} regni per {} giocatori: scegline un'altra",
                        &[&draft.game.places(), &players],
                    );
                    return Ok(());
                }
                let game = draft.game.clone();
                self.net.kept_game = Some(game.clone());
                self.net.save(&self.root);
                if self.net.room.is_some() {
                    self.net.requests.push(NetRequest::Game(game));
                }
                self.net.draft = None;
                self.open(self.settled_screen());
            }
            _ => {}
        }
        Ok(())
    }
    /// Where the settings of the game lead back to.
    pub(super) fn settled_screen(&self) -> Screen {
        if self.net.room.is_some() || !self.net.online {
            Screen::Lobby
        } else {
            Screen::OnlineCreate
        }
    }
    /// Why the host cannot start the game yet, apart from the lights.
    pub(super) fn start_problem(&self) -> Option<String> {
        let room = self.net.room.as_ref()?;
        let places = room.places();
        let playing = places
            .iter()
            .filter(|s| matches!(s.who, Who::Player(_) | Who::Computer))
            .count();
        (playing < room.game.least()).then(|| {
            crate::lang::fill(
                "Servono almeno {} regni: aspetta un giocatore o aggiungi il computer",
                &[&room.game.least()],
            )
        })
    }
    /// The rules a mission brings and which of them it does not let change.
    fn mission_rules(&self, i: usize) -> Result<(GameRules, [bool; 4])> {
        let m = self
            .catalog
            .missions
            .get(i)
            .ok_or("Nessuna missione selezionata")?;
        let header = m.container()?.get(&m.header)?;
        Ok((GameRules::from_header(&header), super::setup_locks(&header)))
    }
    /// The mission chosen in the list, with its own details.
    fn pick_mission(&mut self, i: usize) -> Result<()> {
        let (rules, locks) = self.mission_rules(i)?;
        let rows = self.mission_rows(i)?;
        let m = &self.catalog.missions[i];
        let map = RoomMap::Mission {
            id: m.id.clone(),
            title: m.title.clone(),
            least: (m.players[0] as usize).clamp(1, rows.len().max(1)),
            kingdoms: rows
                .iter()
                .map(|k| RoomKingdom {
                    record: k.record,
                    color: k.color,
                    race: k.race as u8,
                })
                .collect(),
            details: true,
            standard: self.net.draft.as_ref().is_some_and(|d| d.game.standard()),
        };
        self.custom = i;
        self.description_scroll[0] = 0;
        if let Some(d) = &mut self.net.draft {
            if !d.game.fixed() {
                d.own = d.game.rules.clone();
            }
            let spectators = d.game.spectators;
            let old = std::mem::replace(&mut d.game, RoomGame {
                map,
                rules,
                spectators,
            });
            keep_room_rules(&mut d.game.rules, &old.rules);
            if matches!(old.map, RoomMap::Random { .. }) {
                d.other = Some(old.map);
            }
            d.locks = locks;
        }
        Ok(())
    }
    /// The list opens at the mission chosen.
    fn show_mission(&mut self) {
        let last = self.catalog.missions.len().saturating_sub(MAP_ROWS);
        self.scroll = self.custom.saturating_sub(MAP_ROWS / 2).min(last) as i32;
    }
    /// Whether the settings let `option` change.
    fn room_option_enabled(&self, option: RoomOption) -> bool {
        use RoomOption as K;
        let Some(d) = &self.net.draft else {
            return false;
        };
        match option {
            K::GameType
            | K::Difficulty
            | K::Resources
            | K::Victory
            | K::VictoryLimit
            | K::Population => {
                let lock = match option {
                    K::GameType => d.locks[0],
                    K::Victory | K::VictoryLimit => d.locks[1],
                    K::Difficulty => d.locks[2],
                    K::Population => d.locks[3],
                    _ => false,
                };
                !d.game.fixed() && !lock
            }
            K::Terrain => !self.random_terrains.is_empty(),
            K::SiegeLimit
            | K::Magic
            | K::ShareResources
            | K::TowersPop
            | K::AiAssist
            | K::AiResign => !d.game.standard(),
            K::Edition(e) => e == Edition::Original || self.revised_offered,
            _ => true,
        }
    }
    fn set_room_option(&mut self, option: RoomOption, by: i8) -> Result<()> {
        use RoomOption as K;
        if !self.room_option_enabled(option) {
            return Ok(());
        }
        let cycle = |v: usize, n: usize| (v as i32 + by as i32).rem_euclid(n as i32) as usize;
        if option == K::Details {
            let rules = self.mission_rules(self.custom)?.0;
            let Some(d) = &mut self.net.draft else {
                return Ok(());
            };
            let RoomMap::Mission { details, .. } = &mut d.game.map else {
                return Ok(());
            };
            *details = !*details;
            let now = d.game.rules.clone();
            if *details {
                d.own = now.clone();
                d.game.rules = rules;
            } else {
                d.game.rules = d.own.clone();
            }
            keep_room_rules(&mut d.game.rules, &now);
            // Fog and exploration are the host's either way.
            d.game.rules.no_fog = now.no_fog;
            d.game.rules.explored = now.explored;
            return Ok(());
        }
        if option == K::Standard {
            if let Some(d) = &mut self.net.draft
                && let RoomMap::Mission { standard, .. } = &mut d.game.map
            {
                *standard = !*standard;
                if *standard {
                    d.free = d.game.rules.clone();
                    keep_free_rules(&mut d.game.rules, &RoomGame::default().rules);
                } else {
                    keep_free_rules(&mut d.game.rules, &d.free);
                }
            }
            return Ok(());
        }
        let terrains: Vec<String> = self.random_terrains.iter().map(|t| t.0.clone()).collect();
        let Some(d) = &mut self.net.draft else {
            return Ok(());
        };
        let mission = matches!(d.game.map, RoomMap::Mission { .. });
        let o = &mut d.game.rules;
        match option {
            K::GameType => o.game_type = cycle(o.game_type, 2),
            K::Difficulty => o.difficulty = cycle(o.difficulty, 3),
            K::Resources => {
                let n = if mission { 4 } else { 3 };
                o.resource_level = cycle(o.resource_level.min(n - 1), n)
            }
            K::Victory => {
                o.victory = cycle(o.victory, 4);
                o.victory_limit = if o.victory == 3 { 200 } else { 30 };
            }
            K::VictoryLimit if o.victory >= 2 => {
                let (step, count) = if o.victory == 2 { (30, 6) } else { (200, 10) };
                let at = (o.victory_limit as usize / step).saturating_sub(1);
                o.victory_limit = ((cycle(at, count) + 1) * step) as u32;
            }
            K::Population => {
                o.population = (cycle((o.population / 50).saturating_sub(1), 4) + 1) * 50
            }
            K::NoFog => o.no_fog = !o.no_fog,
            K::Explored => o.explored = !o.explored,
            K::AiResign => o.ai_resign = !o.ai_resign,
            K::AiAssist => o.ai_assist = !o.ai_assist,
            K::ShareResources => o.share_resources = !o.share_resources,
            K::TowersPop => o.towers_pop = !o.towers_pop,
            K::SiegeLimit => o.siege_limit = !o.siege_limit,
            K::Magic => o.magic = !o.magic,
            K::Edition(e) => o.edition = e,
            K::Spectators => d.game.spectators = !d.game.spectators,
            _ => {}
        }
        if let RoomMap::Random {
            side,
            terrain,
            options,
        } = &mut d.game.map
        {
            match option {
                K::Side => {
                    let at = RANDOM_SIDES.iter().position(|s| s == side).unwrap_or(1);
                    *side = RANDOM_SIDES[cycle(at, RANDOM_SIDES.len())];
                    if !random_kind_allowed(*side, options.kind) {
                        options.kind = 0;
                    }
                }
                K::Kind => {
                    options.kind = cycle(options.kind, 6);
                    while !random_kind_allowed(*side, options.kind) {
                        options.kind = cycle(options.kind, 6);
                    }
                }
                K::Terrain => {
                    let at = terrains.iter().position(|t| t == terrain);
                    let next = cycle(at.map_or(0, |i| i + 1), terrains.len() + 1);
                    *terrain = next
                        .checked_sub(1)
                        .map_or_else(String::new, |i| terrains[i].clone());
                }
                K::MapResources => options.map_resources = cycle(options.map_resources, 3),
                K::Towers => options.guarded = !options.guarded,
                K::Items => options.items = !options.items,
                K::Animals => options.animals = !options.animals,
                K::Cliffs => options.cliffs = !options.cliffs,
                K::Gateways => options.gateways = !options.gateways,
                _ => {}
            }
        }
        Ok(())
    }

    /// «COMPORTAMENTO IA» for the computer of a place.
    pub(super) fn room_ai_action(&mut self, action: &Action) -> bool {
        match action {
            Action::ChooseAi(i) => {
                let Some(seat) = self
                    .net
                    .room
                    .as_ref()
                    .filter(|_| self.net.is_host())
                    .and_then(|r| r.places().get(*i))
                    .filter(|s| s.who == Who::Computer)
                else {
                    return true;
                };
                let selected = self
                    .ai_scripts
                    .iter()
                    .position(|(path, _)| *path == seat.ai)
                    .unwrap_or(0);
                self.choose_ai = Some(ChooseAi { row: *i, selected });
                self.scroll = 0;
                self.focus = 0;
                self.hover = None;
            }
            Action::AiScript(k) => {
                if let Some(d) = self
                    .choose_ai
                    .as_mut()
                    .filter(|_| *k < self.ai_scripts.len())
                {
                    d.selected = *k;
                }
            }
            Action::AiAccept => {
                if let Some(d) = self.choose_ai.take()
                    && let Some((path, _)) = self.ai_scripts.get(d.selected)
                {
                    let path = path.clone();
                    self.ask_seat(d.row, SeatChange::Ai(path));
                }
                self.hover = None;
            }
            Action::AiCancel => {
                self.choose_ai = None;
                self.hover = None;
            }
            _ => return false,
        }
        true
    }

    /// The game of the room, ready to open: a new random map, the places
    /// taken as kingdoms, the computers named after heroes.
    pub fn room_start(&self) -> Result<RoomStart> {
        let room = self.net.room.as_ref().ok_or("La stanza non esiste più")?;
        if !room.all_ready() {
            return Err("La partita comincia quando tutti sono pronti".into());
        }
        if let Some(problem) = self.start_problem() {
            return Err(problem.into());
        }
        let seed = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(1, |d| d.as_nanos() as u64 % 1_000_000_007 + 1);
        self.room_start_with(room, seed)
    }
    fn room_start_with(&self, room: &RoomState, seed: u64) -> Result<RoomStart> {
        let game = &room.game;
        let taken: Vec<(usize, &Seat)> = room
            .places()
            .iter()
            .enumerate()
            .filter(|(_, s)| matches!(s.who, Who::Player(_) | Who::Computer))
            .collect();
        let name_of = |id: u32| {
            room.members
                .iter()
                .find(|m| m.id == id)
                .map(|m| m.name.clone())
        };
        // The record of each place that plays: its order on a random map,
        // the map's own kingdom in a mission.
        let record = |order: usize, place: usize| match &game.map {
            RoomMap::Random { .. } => order,
            RoomMap::Mission { kingdoms, .. } => kingdoms[place].record,
        };
        let mut kingdoms = Vec::new();
        let mut people = Vec::new();
        let mut heroes = 0;
        for (order, &(place, seat)) in taken.iter().enumerate() {
            let record = record(order, place);
            let name = match seat.who {
                Who::Player(id) => {
                    people.push((id, record));
                    name_of(id)
                }
                _ if matches!(game.map, RoomMap::Random { .. }) => {
                    heroes += 1;
                    self.hero_names.get(heroes - 1).cloned()
                }
                _ => None,
            };
            let civilization = match &game.map {
                RoomMap::Random { .. } => Some(seat.race),
                RoomMap::Mission { kingdoms, .. }
                    if !game.fixed() && kingdoms[place].race != seat.race =>
                {
                    Some(match seat.race {
                        // Drawn here, so that every computer has the same.
                        0 => (seed.wrapping_mul(1664525).wrapping_add(record as u64) % 3 + 1) as u8,
                        race => race,
                    })
                }
                _ => None,
            };
            kingdoms.push(KingdomChoice {
                record,
                color: seat.color,
                team: seat.team,
                civilization,
                name,
                ai: if seat.who == Who::Computer {
                    seat.ai.clone()
                } else {
                    String::new()
                },
            });
        }
        let human = people
            .iter()
            .find(|(id, _)| *id == room.host)
            .map(|p| p.1)
            .ok_or("La stanza non esiste più")?;
        let mut setup = GameSetup {
            options: Some(game.rules.clone()),
            human: Some(human),
            humans: people.iter().map(|p| p.1).collect(),
            ai_resign: game.rules.ai_resign,
            heroes_taken: heroes,
            ..Default::default()
        };
        let (selection, title, mission) = match &game.map {
            RoomMap::Random {
                side,
                terrain,
                options,
            } => {
                setup.players = Some(taken.len());
                setup.random_generation = Some(options.clone());
                setup.random_biome = if terrain.is_empty() {
                    let n = self.random_terrains.len().max(1);
                    self.random_terrains
                        .get(seed as usize % n)
                        .map(|t| t.0.clone())
                } else {
                    Some(terrain.clone())
                };
                (
                    Selection::Random { side: *side, seed },
                    crate::lang::fill("Mappa casuale {}×{}", &[side, side]),
                    None,
                )
            }
            RoomMap::Mission {
                id, title, details, ..
            } => {
                setup.records = kingdoms.iter().map(|k| k.record).collect();
                setup.custom_start = !details;
                // As in the setup of a mission (0x4403cf).
                setup.resources = match (game.rules.game_type, game.rules.resource_level) {
                    (1, 1) => Some([5000; 4]),
                    (1, 2) => Some([0x1fff_ffff; 4]),
                    _ => None,
                };
                let mission = self
                    .catalog
                    .missions
                    .iter()
                    .position(|m| &m.id == id)
                    .ok_or("Nessuna missione selezionata")?;
                (
                    Selection::Scenario {
                        campaign: None,
                        mission,
                    },
                    title.clone(),
                    Some(id.clone()),
                )
            }
        };
        setup.kingdoms = kingdoms;
        Ok(RoomStart {
            selection,
            setup,
            kingdoms: people.iter().map(|&(id, r)| (id, r as u8 + 1)).collect(),
            title,
            mission,
        })
    }

    /// The game chosen, one setting a line as the original lists them: its
    /// title, then each setting with its value.
    pub(super) fn room_lines(&self, game: &RoomGame, locale: &Ini) -> Vec<(String, String)> {
        let s = "mp_setupmap";
        let label = |key: &str| locale.label(s, key);
        let mut lines = Vec::new();
        let mut line = |name: String, value: String| lines.push((name, value));
        match &game.map {
            RoomMap::Random {
                side,
                terrain,
                options: o,
            } => {
                line(label("t_random"), String::new());
                line(label("t_map_size"), self.side_name(*side, locale));
                line(label("t_map_type"), label(&format!("m_type_{}", o.kind)));
                line(label("t_terrain"), self.terrain_name(terrain, locale));
                line(
                    label("t_map_res"),
                    label(&format!("m_res_{}", o.map_resources)),
                );
                line(label("t_gslocations"), yes_no(o.guarded));
                line(label("t_mitems"), yes_no(o.items));
                line(label("t_animals"), yes_no(o.animals));
                line(label("t_cliffs"), yes_no(o.cliffs));
                line(label("t_gateways"), yes_no(o.gateways));
            }
            RoomMap::Mission { title, details, .. } => {
                line(label("t_custom"), String::new());
                line(crate::lang::t("Mappa").into(), title.clone());
                line(label("t_usemapset"), yes_no(*details));
            }
        }
        let o = &game.rules;
        line(
            crate::lang::t("Versione").into(),
            edition_name(o.edition).into(),
        );
        line(
            label("t_game_type"),
            label(&format!("g_type_{}", o.game_type)),
        );
        line(
            label("t_diff_lvl"),
            label(&format!("difflvl_{}", o.difficulty)),
        );
        line(
            label("t_st_res"),
            label(&format!("resurcs_{}", o.resource_level.min(3))),
        );
        line(label("t_vict_cond"), label(&format!("vcond_{}", o.victory)));
        if o.victory >= 2 {
            line(
                label(if o.victory == 2 {
                    "t_time_lim"
                } else {
                    "t_score_lim"
                }),
                o.victory_limit.to_string(),
            );
        }
        line(label("t_poplimit"), o.population.to_string());
        line(label("t_fog"), yes_no(o.no_fog));
        line(label("t_expolre"), yes_no(o.explored));
        line(label("ai_assist"), yes_no(o.ai_assist));
        line(label("sh_res"), yes_no(o.share_resources));
        line(label("towers_pop"), yes_no(o.towers_pop));
        if self.ai_resign_offered {
            line(crate::lang::t("Resa dell'IA").into(), yes_no(o.ai_resign));
        }
        line(
            crate::lang::t("Massimo 2 catapulte").into(),
            yes_no(o.siege_limit),
        );
        line(crate::lang::t("Magia").into(), yes_no(o.magic));
        lines
    }
    fn side_name(&self, side: usize, locale: &Ini) -> String {
        let i = RANDOM_SIDES.iter().position(|&v| v == side).unwrap_or(1);
        locale.label("mp_setupmap", &format!("m_size_{i}"))
    }
    fn terrain_name(&self, terrain: &str, locale: &Ini) -> String {
        self.random_terrains
            .iter()
            .find(|t| t.0 == terrain)
            .map_or_else(|| locale.label("mp_setupmap", "m_type_0"), |t| t.1.clone())
    }

    /// The controls of the room.
    pub(super) fn lobby_widgets(&self, locale: &Ini, c: &mut Controls) {
        let net = &self.net;
        let Some(room) = &net.room else {
            return;
        };
        let s = "mp_mplayer";
        let host = net.is_host();
        let mine = room.seat_of(net.me);
        for (i, seat) in room.places().iter().enumerate() {
            let y = ROWS.0 + ROWS.1 * i as i32;
            let own = mine == Some(i);
            let player = matches!(seat.who, Who::Player(_));
            let playing = player || seat.who == Who::Computer;
            let editable = own || (host && seat.who == Who::Computer);
            let seat_action = |change| Action::Net(NetAction::Seat(i, change));
            match seat.who {
                Who::Player(_) => {
                    let w = c.add(
                        r(READY_X, y, 31, 31),
                        crate::lang::t("PRONTO").into(),
                        if own {
                            Action::Net(NetAction::Ready)
                        } else {
                            Action::Inert
                        },
                        Style::Lamp,
                    );
                    w.checked = Some(seat.ready);
                    w.hint = Some("NR_READY");
                }
                Who::Computer => {
                    let w = c.add(
                        r(READY_X, y, 31, 31),
                        crate::lang::t("PRONTO").into(),
                        Action::Inert,
                        Style::Lamp,
                    );
                    w.checked = Some(true);
                    w.hint = Some("NR_READY");
                }
                Who::Open => {
                    let w = c.add(
                        r(READY_X + 2, y + 2, ARROW, ARROW),
                        crate::lang::t("Siediti qui").into(),
                        seat_action(SeatChange::Take),
                        Style::Arrow { right: true },
                    );
                    w.hint = Some("NR_TAKE");
                }
                Who::Closed => {}
            }
            if playing {
                let w = c.add(
                    r(COLOR_X + 9, y + 9, 13, 13),
                    String::new(),
                    if editable && !room.game.fixed() {
                        seat_action(SeatChange::Color(1))
                    } else {
                        Action::Inert
                    },
                    Style::Swatch(seat.color - 1),
                );
                w.hint = Some("RM_PLAYER_COLOR");
            }
            let name = match seat.who {
                Who::Player(id) => room
                    .members
                    .iter()
                    .find(|m| m.id == id)
                    .map_or_else(String::new, |m| m.name.clone()),
                Who::Computer => locale.label(s, "name_0"),
                Who::Closed => locale.label(s, "name_1"),
                Who::Open => locale.label(s, "name_2"),
            };
            let next = match seat.who {
                Who::Open => Who::Computer,
                Who::Computer => Who::Closed,
                _ => Who::Open,
            };
            let w = c.add(
                r(NAME_X + 8, y + 8, 158, 15),
                name,
                if host && !player {
                    seat_action(SeatChange::Who(next))
                } else {
                    Action::Inert
                },
                Style::Slot { bright: own },
            );
            w.enabled = playing || host;
            w.hint = Some(if player { "RM_PLAYER_NAME" } else { "NR_WHO" });
            if seat.who == Who::Computer {
                let w = c.add(
                    r(NAME_X + 170, y + 5, 20, 20),
                    locale.label("chooseai", "title"),
                    if host {
                        Action::ChooseAi(i)
                    } else {
                        Action::Inert
                    },
                    Style::AiIcon,
                );
                w.checked = Some(!seat.ai.is_empty());
                w.hint = Some("NR_AI");
            }
            if !playing {
                continue;
            }
            let race = locale.label(s, &format!("race_{}", seat.race));
            if editable && !room.game.fixed() {
                let first = c.0.len();
                spin(
                    c,
                    r(RACE_X + 2, y + 2, 180, ARROW),
                    race,
                    [
                        seat_action(SeatChange::Race(-1)),
                        seat_action(SeatChange::Race(1)),
                    ],
                    true,
                );
                for w in &mut c.0[first..] {
                    w.hint = Some("RM_PLAYER_CIVILIVIZATION");
                }
            } else {
                let w = c.add(
                    r(RACE_X + 8, y + 8, 168, 15),
                    race,
                    Action::Inert,
                    Style::Slot { bright: own },
                );
                w.hint = Some("RM_PLAYER_CIVILIVIZATION");
            }
            let w = c.add(
                r(TEAM_X + 9, y + 9, 13, 13),
                seat.team.to_string(),
                if editable {
                    seat_action(SeatChange::Team(1))
                } else {
                    Action::Inert
                },
                Style::Team((seat.team + 4) % 5),
            );
            w.hint = Some("RM_PLAYER_TEAM");
        }
        let w = c.add(
            r(74, 511, 472, 16),
            net.chat_line.clone(),
            Action::Net(NetAction::Edit(NetField::Chat)),
            Style::Name,
        );
        w.checked = Some(net.editing == Some(NetField::Chat));
        w.hint = Some("NR_CHAT");
        let button = |c: &mut Controls, at: [i32; 2], label: String, action: Action, hint| {
            c.add(
                r(at[0] + 10, at[1] + 9, 210, 27),
                label,
                action,
                Style::Button("S_MULTISETUP/BTN"),
            )
            .hint = Some(hint);
        };
        let right = BUTTON_FRAME.x;
        let ready = mine.is_some_and(|i| room.places()[i].ready);
        button(
            c,
            [right, UPPER_BUTTONS[usize::from(!host)]],
            crate::lang::t(if ready {
                "NON SONO PRONTO"
            } else {
                "SONO PRONTO"
            })
            .into(),
            Action::Net(NetAction::Ready),
            "NR_READY",
        );
        if host {
            button(
                c,
                [right, UPPER_BUTTONS[1]],
                locale.label(s, "settings"),
                Action::Net(NetAction::Settings),
                "NR_SETTINGS",
            );
            button(
                c,
                [PLAY_X, BUTTON_FRAME.y],
                locale.label(s, "play"),
                Action::Net(NetAction::Start),
                "NR_START",
            );
            // The lights say who is missing.
            if let Some(w) = c.0.last_mut() {
                w.enabled = room.all_ready() && self.start_problem().is_none();
            }
        }
        button(
            c,
            [right, BUTTON_FRAME.y],
            locale.label(s, "disconnect"),
            Action::Back,
            "NR_LEAVE",
        );
    }
    /// The room's name and what to do next.
    pub(super) fn lobby_texts(&self, out: &mut Vec<Text>) {
        let net = &self.net;
        let Some(room) = &net.room else {
            return;
        };
        out.push(Text {
            rect: r(66, 14, 486, 20),
            text: match &room.code {
                Some(code) => {
                    let name: String = room.name.chars().take(24).collect();
                    crate::lang::fill("{} (codice {})", &[&name, code])
                }
                None => room.name.clone(),
            },
            face: Face::Big,
            color: color::GOLD,
            centered: true,
        });
        let ready = room.seat_of(net.me).is_some_and(|i| room.places()[i].ready);
        let (text, c) = if !net.status.is_empty() {
            (net.status.clone(), color::CREAM)
        } else if ready && net.is_host() {
            match self.start_problem() {
                Some(problem) => (problem, color::DARK_GOLD),
                None if room.all_ready() => (
                    crate::lang::t("Tutti pronti: premi GIOCA per cominciare").into(),
                    color::GOLD,
                ),
                None => return,
            }
        } else if ready {
            (
                crate::lang::t("Aspetta che l'ospite cominci la partita").into(),
                color::DARK_GOLD,
            )
        } else if room.game.fixed() {
            (
                crate::lang::t("Scegli la squadra, poi premi SONO PRONTO").into(),
                color::GOLD,
            )
        } else {
            (
                crate::lang::t("Scegli colore, civiltà e squadra, poi premi SONO PRONTO").into(),
                color::GOLD,
            )
        };
        out.push(Text {
            rect: if net.is_host() { STATUS } else { STATUS_ALONE },
            text,
            face: Face::Small,
            color: c,
            centered: true,
        });
    }

    /// The controls of the settings.
    pub(super) fn room_setup_widgets(&self, locale: &Ini, c: &mut Controls) {
        use RoomOption as K;
        let Some(d) = &self.net.draft else {
            return;
        };
        let s = "mp_setupmap";
        let label = |key: &str| locale.label(s, key);
        let mission = matches!(d.game.map, RoomMap::Mission { .. });
        for (x, key, on, hint) in [
            (COLUMNS[0], "t_random", false, "MPS_RANDOM_MAP"),
            (COLUMNS[1], "t_custom", true, "MPS_CUSTOM_MAP"),
        ] {
            let w = c.add(
                r(x, 14, COLUMN_W, 30),
                label(key),
                Action::Net(NetAction::MapKind(on)),
                Style::Tab,
            );
            w.checked = Some(mission == on);
            w.enabled = !on || !self.catalog.missions.is_empty();
            w.hint = Some(hint);
        }
        let set = |option, by| Action::Net(NetAction::Set(option, by));
        let mut spins = Vec::new();
        let mut lamps = Vec::new();
        match &d.game.map {
            RoomMap::Random {
                side,
                terrain,
                options: o,
            } => {
                spins.extend([
                    (0, 0, self.side_name(*side, locale), K::Side, "MPS_MAP_SIZE"),
                    (
                        0,
                        1,
                        label(&format!("m_type_{}", o.kind)),
                        K::Kind,
                        "MPS_MAP_TYPE",
                    ),
                    (
                        0,
                        2,
                        self.terrain_name(terrain, locale),
                        K::Terrain,
                        "MPS_TERRAIN",
                    ),
                    (
                        0,
                        3,
                        label(&format!("m_res_{}", o.map_resources)),
                        K::MapResources,
                        "MPS_MAP_RESOURCES",
                    ),
                ]);
                lamps.extend(
                    [
                        ("t_gslocations", o.guarded, K::Towers, "MPS_TOWERS"),
                        ("t_mitems", o.items, K::Items, "MPS_MAGIC_ITEMS"),
                        ("t_animals", o.animals, K::Animals, "MPS_AMNIMALS"),
                        ("t_cliffs", o.cliffs, K::Cliffs, "MPS_CLIFFS"),
                        ("t_gateways", o.gateways, K::Gateways, "MPS_GATEWAYS"),
                    ]
                    .into_iter()
                    .enumerate()
                    .map(|(i, (key, on, option, hint))| {
                        (0, 284 + 38 * i as i32, label(key), on, option, hint)
                    }),
                );
            }
            RoomMap::Mission {
                details, standard, ..
            } => {
                let first = self.scroll.max(0) as usize;
                for (row, (i, m)) in self
                    .catalog
                    .missions
                    .iter()
                    .enumerate()
                    .skip(first)
                    .take(MAP_ROWS)
                    .enumerate()
                {
                    let w = c.add(
                        r(COLUMNS[0] + 10, 84 + row as i32 * ROW, 184, ROW),
                        format!("({}-{}) {}", m.players[0], m.players[1], m.title),
                        Action::Net(NetAction::PickMap(i)),
                        Style::Map(m.map_type),
                    );
                    w.checked = Some(i == self.custom);
                    w.hint = Some("MPS_MAPS_LIST");
                }
                lamps.push((
                    0,
                    302,
                    label("t_usemapset"),
                    *details,
                    K::Details,
                    "NR_DETAILS",
                ));
                lamps.push((
                    2,
                    0,
                    label("t_usemapset"),
                    *standard,
                    K::Standard,
                    "NR_STANDARD",
                ));
            }
        }
        let o = &d.game.rules;
        spins.extend([
            (
                1,
                0,
                label(&format!("g_type_{}", o.game_type)),
                K::GameType,
                "MPS_GAME_TYPE",
            ),
            (
                1,
                1,
                label(&format!("difflvl_{}", o.difficulty)),
                K::Difficulty,
                "MPS_DIFFICULTY_LEVEL",
            ),
            (
                1,
                2,
                label(&format!("resurcs_{}", o.resource_level.min(3))),
                K::Resources,
                "MPS_STARTING_RESOURCES",
            ),
            (
                1,
                3,
                o.population.to_string(),
                K::Population,
                "MPS_POP_LIMIT",
            ),
            (
                1,
                4,
                label(&format!("vcond_{}", o.victory)),
                K::Victory,
                "MPS_VICTORY_CONDITION",
            ),
        ]);
        if o.victory >= 2 {
            spins.push((
                1,
                5,
                o.victory_limit.to_string(),
                K::VictoryLimit,
                "MPS_VALUE",
            ));
        }
        lamps.extend([
            (1, 372, label("t_fog"), o.no_fog, K::NoFog, "NR_NO_FOG"),
            (
                1,
                406,
                label("t_expolre"),
                o.explored,
                K::Explored,
                "NR_EXPLORED",
            ),
            (
                2,
                0,
                crate::lang::t("Massimo 2 catapulte").into(),
                o.siege_limit,
                K::SiegeLimit,
                "NR_SIEGE",
            ),
            (
                2,
                1,
                crate::lang::t("Magia").into(),
                o.magic,
                K::Magic,
                "NR_MAGIC",
            ),
            (
                2,
                2,
                label("sh_res"),
                o.share_resources,
                K::ShareResources,
                "NR_SHARE",
            ),
            (
                2,
                3,
                label("towers_pop"),
                o.towers_pop,
                K::TowersPop,
                "NR_TOWERS_POP",
            ),
            (
                2,
                4,
                label("ai_assist"),
                o.ai_assist,
                K::AiAssist,
                "NR_AI_ASSIST",
            ),
        ]);
        if self.ai_resign_offered {
            lamps.push((
                2,
                5,
                crate::lang::t("Resa dell'IA").into(),
                o.ai_resign,
                K::AiResign,
                "NR_AI_RESIGN",
            ));
        }
        if !self.net.online {
            lamps.push((
                2,
                if self.ai_resign_offered { 6 } else { 5 },
                crate::lang::t("Ammetti spettatori").into(),
                d.game.spectators,
                K::Spectators,
                "NR_SPECTATORS",
            ));
        }
        for (col, row, value, option, hint) in spins {
            let first = c.0.len();
            let frame = spin_frame(col, row);
            spin(
                c,
                r(frame.x + 5, frame.y + 3, 181, ARROW),
                value,
                [set(option, -1), set(option, 1)],
                self.room_option_enabled(option),
            );
            for w in &mut c.0[first..] {
                w.hint = Some(hint);
            }
        }
        for (col, y, name, on, option, hint) in lamps {
            // The rules of the third column, under the light of the usual
            // ones in a mission.
            let y = match (col == 2, mission) {
                (false, _) => y,
                (true, false) => 90 + 62 * y,
                (true, true) if option == K::Standard => 86,
                (true, true) => 146 + 50 * y,
            };
            let w = c.add(
                r(COLUMNS[col] + 14, y, COLUMN_W - 28, 31),
                name,
                set(option, 1),
                Style::Lamp,
            );
            w.checked = Some(on);
            w.hint = Some(hint);
            w.enabled = self.room_option_enabled(option);
        }
        // The versions, one or the other.
        for (i, (edition, hint)) in [
            (Edition::Original, "NR_ORIGINAL"),
            (Edition::Revised, "NR_REVISED"),
        ]
        .into_iter()
        .enumerate()
        {
            let w = c.add(
                r(COLUMNS[1] + 14 + 105 * i as i32, 443, 100, 30),
                edition_name(edition).into(),
                set(K::Edition(edition), 1),
                Style::Tab,
            );
            w.checked = Some(o.edition == edition);
            w.enabled = self.room_option_enabled(K::Edition(edition));
            w.hint = Some(hint);
        }
        for (y, key, action, hint) in [
            (501, "accept", Action::Net(NetAction::Accept), "MPS_ACCEPT"),
            (555, "cancel", Action::Back, "MPS_CANCEL"),
        ] {
            c.add(
                r(545, y, 210, 27),
                label(key),
                action,
                Style::Button("S_MULTISETUP/BTN"),
            )
            .hint = Some(hint);
        }
    }
    pub(super) fn room_setup_texts(&self, locale: &Ini, out: &mut Vec<Text>) {
        let Some(d) = &self.net.draft else {
            return;
        };
        let label = |key: &str| locale.label("mp_setupmap", key);
        let mission = matches!(d.game.map, RoomMap::Mission { .. });
        for (x, text) in [
            (
                COLUMNS[0],
                if mission {
                    label("t_custom_list")
                } else {
                    crate::lang::t("MAPPA").into()
                },
            ),
            (COLUMNS[1], crate::lang::t("PARTITA").into()),
            (COLUMNS[2], crate::lang::t("REGOLE").into()),
        ] {
            out.push(Text {
                rect: r(x + 10, COLUMN_TOP + 10, COLUMN_W - 20, 18),
                text,
                face: Face::Big,
                color: color::GOLD,
                centered: true,
            });
        }
        let limit = match d.game.rules.victory {
            2 => Some("t_time_lim"),
            3 => Some("t_score_lim"),
            _ => None,
        };
        let map: &[&str] = if mission {
            &[]
        } else {
            &["t_map_size", "t_map_type", "t_terrain", "t_map_res"]
        };
        let game = [
            "t_game_type",
            "t_diff_lvl",
            "t_st_res",
            "t_poplimit",
            "t_vict_cond",
        ];
        for (col, keys) in [(0, map), (1, &game[..])] {
            let keys = keys.iter().copied();
            let more = limit.filter(|_| col == 1);
            for (row, key) in keys.chain(more).enumerate() {
                let frame = spin_frame(col, row as i32);
                out.push(Text {
                    rect: r(frame.x + 2, frame.y - 15, frame.w, 14),
                    text: label(key),
                    face: Face::Small,
                    color: color::DARK_GOLD,
                    centered: false,
                });
            }
        }
    }
}

/// The frame of a selector of the settings, its label above it.
fn spin_frame(col: usize, row: i32) -> Rect {
    r(COLUMNS[col] + 21, 96 + 48 * row, 191, 33)
}
fn edition_name(edition: Edition) -> &'static str {
    match edition {
        Edition::Original => "1.11",
        Edition::Revised => "1.13b",
    }
}
/// The rules a mission has no say in stay as the host left them.
fn keep_room_rules(rules: &mut GameRules, from: &GameRules) {
    rules.edition = from.edition;
    keep_free_rules(rules, from);
}
/// Those of the third column.
fn keep_free_rules(rules: &mut GameRules, from: &GameRules) {
    rules.siege_limit = from.siege_limit;
    rules.magic = from.magic;
    rules.ai_assist = from.ai_assist;
    rules.share_resources = from.share_resources;
    rules.towers_pop = from.towers_pop;
    rules.ai_resign = from.ai_resign;
}

/// The words of a chat line, each piece with its colour, in rows of the
/// chat's width.
type Rows = Vec<Vec<(String, [u8; 3])>>;

impl MenuSkin {
    /// `name` in one colour and `text` after it in another, wrapped.
    fn two_colours(
        &self,
        name: &str,
        text: &str,
        colors: [[u8; 3]; 2],
        width: i32,
        rows: &mut Rows,
    ) {
        let mut row: Vec<(String, [u8; 3])> = Vec::new();
        let mut used = 0;
        let space = self.small.measure(" ") as i32;
        let words = name
            .split_whitespace()
            .map(|w| (w, colors[0]))
            .chain(text.split_whitespace().map(|w| (w, colors[1])));
        for (word, c) in words {
            // A word longer than a row is broken.
            let mut rest: Vec<char> = word.chars().collect();
            while !rest.is_empty() {
                let mut n = rest.len();
                let piece = |n: usize| rest[..n].iter().collect::<String>();
                while n > 1 && self.small.measure(&piece(n)) as i32 > width {
                    n -= 1;
                }
                let piece = piece(n);
                let w = self.small.measure(&piece) as i32;
                if used > 0 && used + space + w > width {
                    rows.push(std::mem::take(&mut row));
                    used = 0;
                }
                if used > 0 {
                    used += space;
                }
                match row.last_mut() {
                    Some((t, last)) if *last == c => {
                        t.push(' ');
                        t.push_str(&piece);
                    }
                    _ => row.push((piece, c)),
                }
                used += w;
                rest.drain(..n);
            }
        }
        if !row.is_empty() {
            rows.push(row);
        }
    }
    fn draw_rows(&self, out: &mut Bitmap, rows: &[Vec<(String, [u8; 3])>], at: Rect, step: i32) {
        let space = self.small.measure(" ") as i32;
        for (i, row) in rows.iter().enumerate() {
            let y = at.y + i as i32 * step;
            if y + self.small.height as i32 > at.y + at.h {
                break;
            }
            let mut x = at.x;
            for (text, c) in row {
                self.small.draw(&mut out.rgba, 800, 600, text, x, y, *c);
                x += self.small.measure(text) as i32 + space;
            }
        }
    }
    fn chat_rows(&self, menu: &Menu) -> Rows {
        let mut rows = Vec::new();
        for line in &menu.net.chat {
            match &line.from {
                Some(name) => self.two_colours(
                    &format!("{name}:"),
                    &line.text,
                    [RED, color::GOLD],
                    CHAT_TEXT.w,
                    &mut rows,
                ),
                None => self.two_colours(
                    "",
                    &line.text,
                    [color::GOLD, color::DARK_GOLD],
                    CHAT_TEXT.w,
                    &mut rows,
                ),
            }
        }
        rows
    }
    fn chat_visible(&self) -> usize {
        (CHAT_TEXT.h / self.line()).max(1) as usize
    }
    /// The bars of the room's chat and of the list of the missions.
    pub(super) fn room_bars(&self, menu: &Menu, bars: &mut Vec<Scrollbar>) {
        match menu.screen {
            Screen::Lobby if menu.choose_ai.is_none() => {
                let mut bar = Scrollbar {
                    target: ScrollTarget::Chat,
                    track: CHAT_BAR,
                    total: self.chat_rows(menu).len(),
                    visible: self.chat_visible(),
                    offset: 0,
                    shown: true,
                    end: ARROW,
                };
                bar.offset = menu.net.chat_scroll.min(bar.max());
                bars.push(bar);
            }
            Screen::RoomSetup if matches!(&menu.net.draft, Some(d) if matches!(d.game.map, RoomMap::Mission { .. })) =>
            {
                bars.push(Scrollbar {
                    target: ScrollTarget::List,
                    track: r(COLUMNS[0] + 197, 82, 26, MAP_ROWS as i32 * ROW + 4),
                    total: menu.catalog.missions.len(),
                    visible: MAP_ROWS,
                    offset: menu.scroll.max(0) as usize,
                    shown: true,
                    end: ARROW,
                });
            }
            _ => {}
        }
    }
    /// The description of the mission chosen in the settings.
    pub(super) fn room_description<'a>(menu: &'a Menu) -> Option<(&'a str, Rect)> {
        let d = menu.net.draft.as_ref()?;
        let RoomMap::Mission { id, .. } = &d.game.map else {
            return None;
        };
        let m = menu.catalog.missions.iter().find(|m| &m.id == id)?;
        Some((m.description.as_str(), DESCRIPTION))
    }

    /// What lies under the controls of the room and of its settings.
    pub(super) fn room_backdrop(&self, out: &mut Bitmap, menu: &Menu) {
        match menu.screen {
            Screen::Lobby => self.lobby_backdrop(out, menu),
            Screen::RoomSetup => self.room_setup_backdrop(out, menu),
            _ => {}
        }
    }
    fn lobby_backdrop(&self, out: &mut Bitmap, menu: &Menu) {
        let Some(room) = &menu.net.room else {
            return;
        };
        // The other buttons stand in frames like the background's own.
        if let Some(back) = self.art.get("S_MULTIPLAYER") {
            let buttons = if menu.net.is_host() {
                &UPPER_BUTTONS[..]
            } else {
                &UPPER_BUTTONS[1..]
            };
            for &y in buttons {
                blit(out, back, BUTTON_FRAME, r(BUTTON_FRAME.x, y, 0, 0));
            }
            if menu.net.is_host() {
                blit(out, back, BUTTON_FRAME, r(PLAY_X, BUTTON_FRAME.y, 0, 0));
            }
        }
        let arts = (
            self.art.get("S_MULTIPLAYER/ROW TEXT"),
            self.art.get("S_MULTIPLAYER/ROW EDIT"),
            self.art.get("S_MULTIPLAYER/ROW NAME"),
        );
        let mine = room.seat_of(menu.net.me);
        if let (Some(text), Some(edit), Some(name)) = arts {
            for (i, seat) in room.places().iter().enumerate() {
                let y = ROWS.0 + ROWS.1 * i as i32;
                let editable = !room.game.fixed()
                    && (mine == Some(i) || (menu.net.is_host() && seat.who == Who::Computer));
                let cell = r(0, 0, 32, 33);
                blit(out, text, cell, r(READY_X, y, 0, 0));
                blit(out, text, cell, r(COLOR_X, y, 0, 0));
                blit(out, name, whole(name), r(NAME_X, y, 0, 0));
                let race = r(240, 0, 186, 33);
                blit(
                    out,
                    if editable { edit } else { text },
                    race,
                    r(RACE_X, y, 0, 0),
                );
                blit(out, text, r(431, 0, 32, 33), r(TEAM_X, y, 0, 0));
            }
        }
        // The game, as the original writes it: gold names and red values.
        let mut lines = menu.room_lines(&room.game, &self.locale);
        lines.extend(menu.rated_line());
        let mut rows: Rows = Vec::new();
        let width = GAME_BOX.w - 20;
        for (i, (name, value)) in lines.iter().enumerate() {
            if i == 0 {
                continue;
            }
            let name = format!("{name}:");
            self.two_colours(&name, value, [color::GOLD, RED], width, &mut rows);
        }
        write(
            &self.font,
            out,
            &lines[0].0,
            r(GAME_BOX.x + 10, GAME_BOX.y + 9, width, 18),
            color::GOLD,
            false,
        );
        // As far apart as they fit.
        let area = r(GAME_BOX.x + 10, GAME_BOX.y + 34, width, GAME_BOX.h - 42);
        let step = (area.h / rows.len().max(1) as i32).clamp(14, 17);
        self.draw_rows(out, &rows, area, step);
        // The chat.
        let rows = self.chat_rows(menu);
        let visible = self.chat_visible();
        let first = menu.net.chat_scroll.min(rows.len().saturating_sub(visible));
        let last = (first + visible).min(rows.len());
        self.draw_rows(out, &rows[first..last], CHAT_TEXT, self.line());
    }
    fn room_setup_backdrop(&self, out: &mut Bitmap, menu: &Menu) {
        let Some(d) = &menu.net.draft else {
            return;
        };
        for x in COLUMNS {
            self.stone_box(out, r(x, COLUMN_TOP, COLUMN_W, COLUMN_BOTTOM - COLUMN_TOP));
        }
        self.stone_box(out, HELP_BOX);
        let frame = &self.art["COMMON/SCROLL CTRL"];
        let mission = matches!(d.game.map, RoomMap::Mission { .. });
        let mut slots: Vec<(usize, i32)> = (0..5).map(|row| (1, row)).collect();
        if d.game.rules.victory >= 2 {
            slots.push((1, 5));
        }
        if !mission {
            slots.extend((0..4).map(|row| (0, row)));
        }
        for (col, row) in slots {
            blit(out, frame, whole(frame), spin_frame(col, row));
        }
    }
    /// A frame like that of the game's box of `S_MULTIPLAYER`, at any size,
    /// its inside a little darker than the marble around.
    fn stone_box(&self, out: &mut Bitmap, to: Rect) {
        const EDGE: i32 = 7;
        veil(
            out,
            r(to.x + EDGE, to.y + EDGE, to.w - 2 * EDGE, to.h - 2 * EDGE),
            60,
        );
        let Some(back) = self.art.get("S_MULTIPLAYER") else {
            return;
        };
        let from = GAME_BOX;
        let (fx, fy) = (from.x + from.w - EDGE, from.y + from.h - EDGE);
        let (tx, ty) = (to.x + to.w - EDGE, to.y + to.h - EDGE);
        // The sides, in pieces as long as the frame they come from.
        let mut x = EDGE;
        while x < to.w - EDGE {
            let w = (from.w - 2 * EDGE).min(to.w - EDGE - x);
            blit(
                out,
                back,
                r(from.x + EDGE, from.y, w, EDGE),
                r(to.x + x, to.y, 0, 0),
            );
            blit(
                out,
                back,
                r(from.x + EDGE, fy, w, EDGE),
                r(to.x + x, ty, 0, 0),
            );
            x += w;
        }
        let mut y = EDGE;
        while y < to.h - EDGE {
            let h = (from.h - 2 * EDGE).min(to.h - EDGE - y);
            blit(
                out,
                back,
                r(from.x, from.y + EDGE, EDGE, h),
                r(to.x, to.y + y, 0, 0),
            );
            blit(
                out,
                back,
                r(fx, from.y + EDGE, EDGE, h),
                r(tx, to.y + y, 0, 0),
            );
            y += h;
        }
        for (sx, dx) in [(from.x, to.x), (fx, tx)] {
            for (sy, dy) in [(from.y, to.y), (fy, ty)] {
                blit(out, back, r(sx, sy, EDGE, EDGE), r(dx, dy, 0, 0));
            }
        }
    }
    /// The line under the settings: what the control under the pointer does.
    pub(super) fn room_help(&self, out: &mut Bitmap, menu: &Menu, widgets: &[super::Widget]) {
        if menu.screen != Screen::RoomSetup {
            return;
        }
        let at = if menu.keyboard_focus {
            Some(menu.focus)
        } else {
            menu.hover
        };
        let hint = at.and_then(|i| widgets.get(i)).and_then(|w| {
            // The list cuts the long titles of the missions.
            if matches!(w.style, Style::Map(_)) {
                return Some(w.label.clone());
            }
            w.hint.map(|key| self.hint_text(key))
        });
        let (text, c) = if !menu.notice.is_empty() {
            (menu.notice.clone(), color::CREAM)
        } else {
            match hint {
                Some(text) => (text, color::GOLD),
                None => (
                    crate::lang::t("Passa il puntatore su un'opzione per sapere cosa fa").into(),
                    color::DARK_GOLD,
                ),
            }
        };
        let lines = self.small.wrap(&text, HELP_BOX.w as usize - 32);
        let step = self.line();
        let y = HELP_BOX.y + (HELP_BOX.h - step * lines.len() as i32) / 2;
        for (i, line) in lines.iter().enumerate() {
            write(
                &self.small,
                out,
                line,
                r(HELP_BOX.x + 16, y + i as i32 * step, HELP_BOX.w - 32, step),
                c,
                true,
            );
        }
    }
    /// `text` as far as it fits in `width`, with dots where it is cut.
    pub(super) fn cut(&self, text: &str, width: i32) -> String {
        let text = crate::lang::tr(text);
        if self.small.measure(&text) as i32 <= width {
            return text.into_owned();
        }
        let mut short: Vec<char> = text.chars().collect();
        loop {
            short.pop();
            let line = short.iter().collect::<String>().trim_end().to_owned() + "...";
            if short.is_empty() || self.small.measure(&line) as i32 <= width {
                return line;
            }
        }
    }
    /// A light, green or red, with what it is for beside it.
    pub(super) fn lamp(&self, out: &mut Bitmap, w: &super::Widget, lit: bool) {
        let b = &self.art["COMMON/CHK"];
        let on = w.checked == Some(true);
        blit(
            out,
            b,
            column(b, 2, i32::from(!on)),
            r(w.rect.x, w.rect.y, 31, 31),
        );
        let width = w.rect.w - 31;
        if width <= 0 {
            return;
        }
        // The answer in words too, at the end of the line.
        const ANSWER: i32 = 26;
        write(
            &self.small,
            out,
            &yes_no(on),
            r(w.rect.x + w.rect.w - ANSWER, w.rect.y, ANSWER, 31),
            match (w.enabled, on) {
                (false, _) => color::DISABLED,
                (true, true) => GREEN,
                (true, false) => RED,
            },
            true,
        );
        let lines = self.small.wrap(&w.label, (width - ANSWER - 12) as usize);
        let step = self.line();
        let y = w.rect.y + (31 - step * lines.len() as i32) / 2;
        for (i, line) in lines.iter().enumerate() {
            write(
                &self.small,
                out,
                line,
                r(w.rect.x + 39, y + i as i32 * step, width - ANSWER - 8, step),
                if !w.enabled {
                    color::DISABLED
                } else if lit {
                    color::CREAM
                } else {
                    color::GOLD
                },
                false,
            );
        }
    }
    /// The words of a cell of a player's row.
    pub(super) fn slot(&self, out: &mut Bitmap, w: &super::Widget, lit: bool, bright: bool) {
        let c = if !w.enabled {
            color::DISABLED
        } else if lit && w.action != Action::Inert {
            color::CREAM
        } else if bright {
            color::GOLD
        } else {
            color::DARK_GOLD
        };
        write(&self.small, out, &w.label, w.rect, c, true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{assets::GameAssets, net::Member};
    use std::path::PathBuf;

    fn seat(who: Who, color: u8, race: u8) -> Seat {
        Seat {
            who,
            color,
            race,
            team: 0,
            ready: false,
            ai: String::new(),
        }
    }
    /// A room of Daniel's with a friend, a computer and an open place.
    fn room(menu: &Menu) -> RoomState {
        let mut seats = vec![
            seat(Who::Player(1), 1, 1),
            seat(Who::Player(2), 2, 0),
            seat(Who::Open, 3, 0),
            seat(Who::Computer, 4, 3),
        ];
        seats.extend((5..=8).map(|c| seat(Who::Closed, c, 0)));
        RoomState {
            code: None,
            rated: None,
            private: false,
            id: 1,
            name: "Partita di Aruk".into(),
            host: 1,
            members: [(1, "Aruk"), (2, "Diana")]
                .map(|(id, name)| Member {
                    id,
                    name: name.into(),
                })
                .into(),
            locked: false,
            playing: false,
            game: menu.room_game(),
            seats,
        }
    }
    /// The language is the whole program's: one test at a time.
    static LANGUAGE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    fn alone() -> std::sync::MutexGuard<'static, ()> {
        LANGUAGE.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn open(name: &str, language: crate::lang::Language) -> (Menu, MenuSkin, PathBuf) {
        let root = std::env::temp_dir().join(format!("retzar-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(
            root.join("settings.json"),
            format!("{{\"language\": {}}}", language.index()),
        )
        .unwrap();
        let assets = GameAssets::open(crate::vfs::test_root()).unwrap();
        let mut menu = Menu::new(crate::vfs::test_root(), &root).unwrap();
        let skin = MenuSkin::load(&assets).unwrap();
        menu.net.me = 1;
        menu.net.room = Some(room(&menu));
        menu.open(Screen::Lobby);
        (menu, skin, root)
    }
    /// The page as it is drawn, kept as a picture when `RETZAR_PICTURES`
    /// names a folder.
    fn picture(skin: &MenuSkin, menu: &Menu, name: &str) {
        let page = skin.render(menu);
        assert!(page.rgba.chunks(4).all(|p| p[3] == 255));
        if let Some(folder) = std::env::var_os("RETZAR_PICTURES") {
            let path = PathBuf::from(folder).join(format!("{name}.png"));
            std::fs::write(path, page.to_png().unwrap()).unwrap();
        }
    }
    #[test]
    #[ignore = "Requires the game data (TZAR_DATA_ROOT: the installation or ReTzar.dat)"]
    fn the_high_definition_room_has_every_control() {
        let _alone = alone();
        let (mut menu, skin, root) = open("hd-room", crate::lang::Language::Spanish);
        menu.definitive = true;
        super::super::definitive::tests::check(&skin, &menu);
        press(&mut menu, NetAction::Settings);
        assert!(menu.screen == Screen::RoomSetup);
        super::super::definitive::tests::check(&skin, &menu);
        let _ = std::fs::remove_dir_all(&root);
    }
    fn press(menu: &mut Menu, action: NetAction) {
        menu.activate(Action::Net(action)).unwrap();
    }
    fn sent(menu: &mut Menu) -> Vec<NetRequest> {
        std::mem::take(&mut menu.net.requests)
    }

    #[test]
    #[ignore = "Requires the installed original game archives"]
    fn the_host_changes_the_game_and_the_room_gets_it_only_when_accepted() {
        let _alone = alone();
        use RoomOption as K;
        let (mut menu, skin, root) = open("room-settings", crate::lang::Language::Spanish);
        for i in 0..7 {
            let from = (i % 2 == 0).then(|| ["Aruk", "Diana"][i / 2 % 2].to_owned());
            menu.net.say(from, format!("Mensaje {i}: esta línea es lo bastante larga para no caber en una sola fila de la ventana"));
        }
        picture(&skin, &menu, "sala");
        // The chat follows its end and goes back by its bar.
        let bar = skin.scrollbars(&menu)[0];
        assert!(bar.target == ScrollTarget::Chat && bar.offset == bar.max() && bar.max() > 0);

        press(&mut menu, NetAction::Settings);
        assert_eq!(menu.screen, Screen::RoomSetup);
        picture(&skin, &menu, "parametros-aleatorio");
        press(&mut menu, NetAction::Set(K::SiegeLimit, 1));
        press(&mut menu, NetAction::Set(K::Magic, 1));
        // Cancel leaves the room's game alone.
        menu.activate(Action::Back).unwrap();
        assert_eq!(menu.screen, Screen::Lobby);
        assert!(sent(&mut menu).is_empty() && menu.net.draft.is_none());

        press(&mut menu, NetAction::Settings);
        let before = menu.net.draft.as_ref().unwrap().game.clone();
        assert!(before.rules.siege_limit && before.rules.magic);
        // Every option changes something and the lights come back.
        for option in [
            K::Side,
            K::Kind,
            K::Terrain,
            K::MapResources,
            K::Towers,
            K::Items,
            K::Animals,
            K::Cliffs,
            K::Gateways,
            K::GameType,
            K::Difficulty,
            K::Resources,
            K::Victory,
            K::Population,
            K::NoFog,
            K::Explored,
            K::AiResign,
            K::AiAssist,
            K::ShareResources,
            K::TowersPop,
            K::SiegeLimit,
            K::Magic,
        ] {
            let was = menu.net.draft.as_ref().unwrap().game.clone();
            press(&mut menu, NetAction::Set(option, 1));
            assert_ne!(menu.net.draft.as_ref().unwrap().game, was, "{option:?}");
            press(&mut menu, NetAction::Set(option, -1));
            assert_eq!(menu.net.draft.as_ref().unwrap().game, was, "{option:?}");
        }
        press(&mut menu, NetAction::Set(K::SiegeLimit, 1));
        press(&mut menu, NetAction::Set(K::Magic, 1));
        press(&mut menu, NetAction::Set(K::Victory, -1));
        // One version or the other, never both nor none.
        for edition in [Edition::Revised, Edition::Revised, Edition::Original] {
            let can = edition == Edition::Original || menu.revised_offered;
            press(&mut menu, NetAction::Set(K::Edition(edition), 1));
            let now = menu.net.draft.as_ref().unwrap().game.rules.edition;
            assert_eq!(now == edition, can);
            let chosen = skin
                .widgets(&menu)
                .iter()
                .filter(|w| matches!(w.hint, Some("NR_ORIGINAL" | "NR_REVISED")))
                .filter(|w| w.checked == Some(true))
                .count();
            assert_eq!(chosen, 1);
        }
        let magic = skin
            .widgets(&menu)
            .iter()
            .position(|w| w.hint == Some("NR_MAGIC"))
            .unwrap();
        menu.hover = Some(magic);
        picture(&skin, &menu, "parametros-sin-magia");
        press(&mut menu, NetAction::Accept);
        let [NetRequest::Game(game)] = &sent(&mut menu)[..] else {
            panic!("the game was not sent");
        };
        assert!(!game.rules.siege_limit && !game.rules.magic && game.rules.victory == 3);
        assert_eq!(menu.screen, Screen::Lobby);
        // The next room starts with it, also after closing the game.
        assert_eq!(
            super::super::NetMenu::load(&root).kept_game.as_ref(),
            Some(game)
        );
    }

    #[test]
    #[ignore = "Requires the installed original game archives"]
    fn a_mission_brings_its_rules_and_comes_back_to_the_random_map() {
        let _alone = alone();
        let (mut menu, skin, _) = open("room-mission", crate::lang::Language::Spanish);
        press(&mut menu, NetAction::Settings);
        press(&mut menu, NetAction::Set(RoomOption::Magic, 1));
        press(&mut menu, NetAction::Set(RoomOption::Population, 1));
        let random = menu.net.draft.as_ref().unwrap().game.clone();
        press(&mut menu, NetAction::MapKind(true));
        for i in 0..menu.catalog.missions.len() {
            press(&mut menu, NetAction::PickMap(i));
            let game = menu.net.draft.as_ref().unwrap().game.clone();
            assert!(game.fixed() && !game.rules.magic, "{i}");
            assert!(game.least() <= game.places() && game.places() <= 8, "{i}");
            // Its own rules do not move until its details are put aside.
            press(&mut menu, NetAction::Set(RoomOption::GameType, 1));
            assert_eq!(menu.net.draft.as_ref().unwrap().game, game, "{i}");
        }
        press(&mut menu, NetAction::PickMap(3));
        picture(&skin, &menu, "parametros-mision");
        press(&mut menu, NetAction::Set(RoomOption::Details, 1));
        assert!(!menu.net.draft.as_ref().unwrap().game.fixed());
        // The usual rules, that nothing changes but their own light, and
        // back to the host's.
        let own = menu.net.draft.as_ref().unwrap().game.rules.clone();
        press(&mut menu, NetAction::Set(RoomOption::Standard, 1));
        let game = menu.net.draft.as_ref().unwrap().game.clone();
        assert!(game.standard() && game.rules.magic && game.rules.siege_limit);
        press(&mut menu, NetAction::Set(RoomOption::Magic, 1));
        press(&mut menu, NetAction::Set(RoomOption::SiegeLimit, 1));
        assert_eq!(menu.net.draft.as_ref().unwrap().game, game);
        picture(&skin, &menu, "parametros-mision-reglas");
        press(&mut menu, NetAction::PickMap(2));
        assert!(menu.net.draft.as_ref().unwrap().game.standard());
        press(&mut menu, NetAction::PickMap(3));
        press(&mut menu, NetAction::Set(RoomOption::Details, 1));
        press(&mut menu, NetAction::Set(RoomOption::Standard, 1));
        assert_eq!(menu.net.draft.as_ref().unwrap().game.rules, own);
        press(&mut menu, NetAction::Set(RoomOption::Standard, 1));
        press(&mut menu, NetAction::MapKind(false));
        assert_eq!(menu.net.draft.as_ref().unwrap().game, random);
        press(&mut menu, NetAction::MapKind(true));
        let game = &menu.net.draft.as_ref().unwrap().game;
        assert!(
            matches!(&game.map, RoomMap::Mission { id, .. } if *id == menu.catalog.missions[3].id)
        );
    }

    #[test]
    #[ignore = "Requires the installed original game archives"]
    fn the_places_taken_are_the_kingdoms_of_the_game() {
        let _alone = alone();
        let (mut menu, skin, _) = open("room-start", crate::lang::Language::Spanish);
        let play = |menu: &Menu| {
            let widgets = skin.widgets(menu);
            let w = widgets.iter().find(|w| w.hint == Some("NR_START"));
            w.unwrap().enabled
        };
        // Everybody comes in with a red light, the host too, who puts their
        // own green; «GIOCA» waits for all of them.
        let lights = |menu: &Menu| -> Vec<bool> {
            let widgets = skin.widgets(menu);
            let lamps = widgets.iter().filter(|w| w.style == Style::Lamp);
            lamps.map(|w| w.checked == Some(true)).collect()
        };
        assert_eq!(lights(&menu), [false, false, true]);
        press(&mut menu, NetAction::Ready);
        assert_eq!(
            sent(&mut menu),
            [NetRequest::Seat(0, SeatChange::Ready(true))]
        );
        for seat in [1, 0] {
            assert!(!play(&menu) && menu.room_start().is_err());
            press(&mut menu, NetAction::Start);
            assert!(sent(&mut menu).is_empty());
            menu.net.room.as_mut().unwrap().seats[seat].ready = true;
        }
        assert!(play(&menu));
        picture(&skin, &menu, "sala-listos");
        press(&mut menu, NetAction::Start);
        assert!(matches!(sent(&mut menu)[..], [NetRequest::Start]));
        let start = menu.room_start().unwrap();
        assert_eq!(start.kingdoms, [(1, 1), (2, 2)]);
        assert_eq!(start.setup.players, Some(3));
        assert_eq!(start.setup.humans, [0, 1]);
        let rows: Vec<_> = start
            .setup
            .kingdoms
            .iter()
            .map(|k| (k.record, k.color, k.civilization))
            .collect();
        assert_eq!(rows, [(0, 1, Some(1)), (1, 2, Some(0)), (2, 4, Some(3))]);
        assert_eq!(start.setup.kingdoms[1].name.as_deref(), Some("Diana"));

        // Every mission of the list opens with the places its map has.
        press(&mut menu, NetAction::Settings);
        press(&mut menu, NetAction::MapKind(true));
        for i in 0..menu.catalog.missions.len() {
            for details in [true, false] {
                press(&mut menu, NetAction::PickMap(i));
                if !details {
                    press(&mut menu, NetAction::Set(RoomOption::Details, 1));
                }
                let game = menu.net.draft.as_ref().unwrap().game.clone();
                let RoomMap::Mission { kingdoms, .. } = &game.map else {
                    unreachable!()
                };
                if kingdoms.len() < 2 {
                    continue;
                }
                let mut state = menu.net.room.clone().unwrap();
                for (seat, k) in state.seats.iter_mut().zip(kingdoms) {
                    if !matches!(seat.who, Who::Player(_)) {
                        seat.who = Who::Computer;
                    }
                    (seat.color, seat.race) = (k.color, k.race);
                }
                state.game = game.clone();
                let start = menu.room_start_with(&state, 7).unwrap();
                assert_eq!(start.setup.kingdoms.len(), kingdoms.len(), "{i}");
                assert_eq!(start.setup.records.len(), kingdoms.len(), "{i}");
                assert_eq!(start.setup.custom_start, !details, "{i}");
                assert_eq!(start.kingdoms[1].1 as usize, kingdoms[1].record + 1, "{i}");
            }
        }
    }

    #[test]
    #[ignore = "Requires the installed original game archives"]
    fn the_room_reads_in_every_language() {
        let _alone = alone();
        for language in crate::lang::Language::ALL {
            let (mut menu, skin, _) = open("room-languages", language);
            let code = format!("{language:?}").to_lowercase();
            picture(&skin, &menu, &format!("sala-{code}"));
            menu.net.me = 2;
            picture(&skin, &menu, &format!("invitado-{code}"));
            menu.net.me = 1;
            press(&mut menu, NetAction::Settings);
            picture(&skin, &menu, &format!("parametros-{code}"));
            // The words of a light keep to its two lines, the help to its
            // window.
            for w in skin.widgets(&menu) {
                if w.style == Style::Lamp {
                    let lines = skin.small.wrap(&w.label, (w.rect.w - 31 - 38) as usize);
                    assert!(lines.len() <= 2, "{language:?}: {lines:?}");
                }
                if let Some(hint) = w.hint {
                    let text = skin.hint_text(hint);
                    let lines = skin.small.wrap(&text, HELP_BOX.w as usize - 32);
                    let room = (HELP_BOX.h - 16) / skin.line();
                    assert!(lines.len() as i32 <= room, "{language:?}: {lines:?}");
                }
            }
        }
    }

    /// The way to play is chosen first: TCP/IP asks nothing of the online
    /// service, and online shows no address.
    #[test]
    #[ignore = "Requires the installed original game archives"]
    fn online_and_tcp_ip_go_their_own_ways() {
        let _alone = alone();
        let (mut menu, skin, root) = open("online-ways", crate::lang::Language::Spanish);
        menu.net.room = None;
        menu.open(Screen::Main);
        menu.activate(Action::Open(Screen::Connection)).unwrap();
        assert!(sent(&mut menu).is_empty());
        press(&mut menu, NetAction::Way(false));
        assert_eq!(menu.screen, Screen::Multiplayer);
        assert!(!menu.net.online && sent(&mut menu).is_empty());
        menu.activate(Action::Back).unwrap();
        assert_eq!(menu.screen, Screen::Connection);
        assert_eq!(sent(&mut menu), [NetRequest::Disconnect]);
        press(&mut menu, NetAction::Way(true));
        assert_eq!(menu.screen, Screen::Online);
        assert_eq!(sent(&mut menu), [NetRequest::Refresh]);
        // Nothing here to write an address in.
        assert!(skin.widgets(&menu).iter().all(|w| !matches!(
            w.action,
            Action::Net(NetAction::Edit(NetField::Server) | NetAction::LocalServer)
        )));
        // By invitation, with the button or with Enter.
        press(&mut menu, NetAction::Edit(NetField::Code));
        menu.net.type_text("abc234");
        menu.net.enter();
        assert_eq!(sent(&mut menu), [NetRequest::JoinCode("abc234".into())]);
        // A new game: its map is chosen before there is a room.
        press(&mut menu, NetAction::NewOnline);
        assert_eq!(menu.screen, Screen::OnlineCreate);
        assert_eq!(menu.online_players(), 8);
        press(&mut menu, NetAction::MorePlayers);
        press(&mut menu, NetAction::MorePlayers);
        assert_eq!(menu.online_players(), 3);
        press(&mut menu, NetAction::Private);
        assert!(menu.net.private);
        press(&mut menu, NetAction::Settings);
        assert_eq!(menu.screen, Screen::RoomSetup);
        press(&mut menu, NetAction::Set(RoomOption::Magic, 1));
        press(&mut menu, NetAction::Accept);
        assert_eq!(menu.screen, Screen::OnlineCreate);
        assert!(!menu.room_game().rules.magic);
        assert!(sent(&mut menu).is_empty());
        press(&mut menu, NetAction::Settings);
        menu.activate(Action::Back).unwrap();
        assert_eq!(menu.screen, Screen::OnlineCreate);
        press(&mut menu, NetAction::Create);
        assert_eq!(sent(&mut menu), [NetRequest::Create]);
        menu.activate(Action::Back).unwrap();
        assert_eq!(menu.screen, Screen::Online);
        assert!(sent(&mut menu).is_empty());
        std::fs::remove_dir_all(root).unwrap();
    }

    /// The list tells the games to play from those to see, with the ones
    /// found nearby, and each button serves only its own.
    #[test]
    #[ignore = "Requires the installed original game archives"]
    fn a_game_is_seen_from_the_list() {
        let _alone = alone();
        for language in crate::lang::Language::ALL {
            let (mut menu, skin, _) = open("spectators", language);
            let code = format!("{language:?}").to_lowercase();
            let game = menu.room_game();
            menu.net.room = None;
            menu.net.connected = true;
            menu.net.server = "25.3.4.5".into();
            menu.draft.player_name = "Diana".into();
            let room = |id, name: &str, playing, watch| crate::net::RoomInfo {
                id,
                name: name.into(),
                host: "Aruk".into(),
                players: 2,
                max: 4,
                locked: false,
                playing,
                watchers: if watch { 3 } else { 0 },
                watch,
                game: game.clone(),
                age: None,
            };
            menu.net.rooms = vec![
                room(1, "Duelo", false, true),
                room(2, "Asedio", true, true),
                room(3, "Final", true, false),
            ];
            menu.net.near = vec![
                // The same game by another address, and one of a server
                // nobody wrote.
                ("192.168.1.7:47600".into(), room(2, "Asedio", true, true)),
                ("26.1.2.3:47600".into(), room(1, "Vecinos", true, true)),
            ];
            menu.open(Screen::Multiplayer);
            assert_eq!(menu.net.listed().len(), 4);
            for (pick, join, watch) in [
                (0, true, true),
                (1, false, true),
                (2, false, false),
                (3, false, true),
            ] {
                press(&mut menu, NetAction::Pick(pick));
                let widgets = skin.widgets(&menu);
                let on = |a: NetAction| {
                    let w = widgets.iter().find(|w| w.action == Action::Net(a.clone()));
                    w.unwrap().enabled
                };
                assert_eq!((on(NetAction::Join), on(NetAction::Watch)), (join, watch));
                if matches!(language, crate::lang::Language::Spanish) {
                    picture(&skin, &menu, &format!("observar-{pick}"));
                }
            }
            press(&mut menu, NetAction::Watch);
            assert_eq!(
                sent(&mut menu),
                [NetRequest::At("26.1.2.3:47600".into()), NetRequest::Watch(1)]
            );
            press(&mut menu, NetAction::Pick(1));
            press(&mut menu, NetAction::Watch);
            assert_eq!(sent(&mut menu), [NetRequest::Watch(2)]);
            // The room picked stays so when the list changes.
            menu.net.relist(|n| {
                n.rooms.remove(0);
            });
            assert_eq!(menu.net.picked_room().unwrap().name, "Asedio");
            // While it waits the same button leaves.
            menu.net.watching = Some("Asedio".into());
            picture(&skin, &menu, &format!("observando-{code}"));
            press(&mut menu, NetAction::Watch);
            assert_eq!(sent(&mut menu), [NetRequest::Leave]);
            for w in skin.widgets(&menu) {
                if matches!(w.style, Style::Button(_)) {
                    let width = skin.small.measure(&w.label) as i32;
                    assert!(width <= w.rect.w - 8, "{language:?}: {}", w.label);
                }
            }
        }
    }

    #[test]
    #[ignore = "Requires the installed original game archives"]
    fn the_online_screens_read_in_every_language() {
        let _alone = alone();
        for language in crate::lang::Language::ALL {
            let (mut menu, skin, _) = open("online-languages", language);
            let code = format!("{language:?}").to_lowercase();
            let game = menu.room_game();
            let mut room = menu.net.room.take().unwrap();
            menu.net.online = true;
            menu.net.connected = true;
            menu.draft.player_name = "Diana".into();
            menu.net.kept_ticket = Some(crate::menu::KeptTicket::new(
                crate::net::client::Ticket {
                    online: true,
                    address: String::new(),
                    token: String::new(),
                },
                "Aruk vs Diana".into(),
            ));
            menu.net.rooms = [("Aruk", 3, 8), ("Diana", 2, 2)]
                .map(|(name, players, max)| crate::net::RoomInfo {
                    id: 1,
                    name: format!("Sala de {name}"),
                    host: name.into(),
                    players,
                    max,
                    locked: false,
                    playing: false,
                    watchers: 0,
                    watch: false,
                    game: game.clone(),
                    age: Some(190),
                })
                .into();
            menu.net.picked = Some(0);
            menu.net.code = "K7QX2M".into();
            menu.net.status =
                crate::lang::t("Il servizio delle partite (relay) non risponde: riprova").into();
            for (screen, name) in [
                (Screen::Connection, "conexion"),
                (Screen::Online, "online"),
                (Screen::OnlineCreate, "crear-online"),
            ] {
                menu.open(screen);
                if screen == Screen::OnlineCreate {
                    menu.net.game_name = "Batalla del domingo".into();
                }
                picture(&skin, &menu, &format!("{name}-{code}"));
                // The words of a button fit in it.
                for w in skin.widgets(&menu) {
                    if matches!(w.style, Style::Button(_)) {
                        let width = skin.small.measure(&w.label) as i32;
                        assert!(width <= w.rect.w - 8, "{language:?}: {}", w.label);
                    }
                }
            }
            room.code = Some("K7QX2M".into());
            menu.net.room = Some(room);
            menu.net.status.clear();
            menu.open(Screen::Lobby);
            picture(&skin, &menu, &format!("sala-online-{code}"));
        }
    }

    /// Every text of the ranking in its place in each language; pictures of
    /// both looks with `RETZAR_PICTURES` and, for the high-definition one,
    /// its folder in `RETZAR_PICTURES_HD`.
    #[test]
    #[ignore = "Requires the installed original game archives"]
    fn the_ranking_reads_in_every_language() {
        use super::super::definitive::{Definitive, Stage};
        let _alone = alone();
        let hd = std::env::var_os("RETZAR_PICTURES_HD").map(PathBuf::from);
        for language in crate::lang::Language::ALL {
            let (mut menu, mut skin, root) = open("ranking-languages", language);
            if let Some(folder) = &hd {
                let assets = GameAssets::open(crate::vfs::test_root()).unwrap();
                skin.definitive = Some(Definitive::load(folder, assets).unwrap().into());
            }
            let code = format!("{language:?}").to_lowercase();
            super::super::ranking::tests::fill_in(&mut menu, 60);
            let room = menu.net.room.as_mut().unwrap();
            room.rated = Some(crate::net::ranking::Rated::No("gioca il computer".into()));
            for (screen, name) in [
                (Screen::Connection, "conexion"),
                (Screen::Ranking, "ranking"),
                (Screen::Player, "ficha"),
                (Screen::Lobby, "sala"),
            ] {
                menu.definitive = false;
                menu.open(screen);
                picture(&skin, &menu, &format!("{name}-{code}"));
                if !matches!(screen, Screen::Ranking | Screen::Player) {
                    continue;
                }
                for text in menu.texts(&skin.locale) {
                    // Names shrink to their column; the words never need to.
                    let font = match text.face {
                        Face::Small => &skin.small,
                        Face::Big => &skin.font,
                        Face::Title => &skin.title_font,
                    };
                    let width = font.measure(&text.text) as i32;
                    let room = text.rect.w * (text.rect.h / 16).max(1);
                    assert!(width <= room, "{language:?}: {width} {text:?}");
                }
            }
            if let (Some(hd), Some(folder)) =
                (&skin.definitive, std::env::var_os("RETZAR_PICTURES"))
            {
                menu.definitive = true;
                for (screen, name) in [
                    (Screen::Connection, "conexion"),
                    (Screen::Ranking, "ranking"),
                    (Screen::Player, "ficha"),
                    (Screen::Lobby, "sala"),
                ] {
                    menu.open(screen);
                    let stage = Stage {
                        width: 1920,
                        height: 1080,
                    };
                    let page = skin.render_definitive(hd, &menu, stage);
                    let path = PathBuf::from(&folder).join(format!("hd-{name}-{code}.png"));
                    std::fs::write(path, page.to_png().unwrap()).unwrap();
                }
            }
            let _ = std::fs::remove_dir_all(&root);
        }
    }
}
