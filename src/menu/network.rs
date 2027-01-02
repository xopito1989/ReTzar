//! The screens of the network games (an addition of this version), on the
//! original's own artwork: the search for games (`S_MULTISETUP`, the
//! original's connection screen) and the room (`S_MULTIPLAYER`), with the
//! labels of `[mp_search]`, `[mp_mplayer]` and `[mp_setupmap]`.
//!
//! The menu only shows them and notes what the player asked; the game
//! talks to the server ([`NetMenu::requests`]).
use super::{
    Action, ChatLine, Controls, Face, Menu, ROW, Result, RoomDraft, RoomOption, Screen, Style,
    Text, color, r,
};
use crate::{
    assets::Ini,
    net::{
        RoomGame, RoomInfo, RoomState, SeatChange,
        ranking::{Change, Ladder},
    },
};
use serde::{Deserialize, Serialize};

/// A text field of the network screens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NetField {
    Server,
    Password,
    Chat,
    /// An invitation code (online).
    Code,
    /// The name of the online game being created.
    GameName,
}

#[derive(Clone, Debug, PartialEq)]
pub enum NetAction {
    Edit(NetField),
    /// «CREAR»: a new room, with the password written.
    Create,
    /// «BUSCAR»: the rooms of the server again.
    Refresh,
    /// «UNIRSE»: into the room chosen in the list.
    Join,
    Pick(usize),
    /// Start or stop a server on this computer.
    LocalServer,
    /// «GIOCA».
    Start,
    /// «SONO PRONTO», on and off.
    Ready,
    /// A place of the room.
    Seat(usize, SeatChange),
    /// «DETTAGLI»: the settings of the room's game.
    Settings,
    /// Its map: an existing mission, or a random one.
    MapKind(bool),
    PickMap(usize),
    Set(RoomOption, i8),
    /// «ACCETTA» of the settings.
    Accept,
    /// The way to play with others: online, or TCP/IP.
    Way(bool),
    /// Back into the game that was cut short.
    Return,
    /// The screen that creates an online game.
    NewOnline,
    JoinCode,
    /// One player more at most, then from two again.
    MorePlayers,
    /// Public or by invitation.
    Private,
    /// A ladder of the ranking.
    Ladder(Ladder),
    /// The page of this player of the ranking.
    Player(String),
    /// The games played before, one of them, its statistics and its replay.
    History,
    PickGame(usize),
    GameStats,
    GameReplay,
}

/// What the player asked of the server, for the game to send.
#[derive(Clone, Debug, PartialEq)]
pub enum NetRequest {
    Refresh,
    Create,
    /// The server the next request is for: that of a game found nearby.
    At(String),
    Join(u32),
    JoinCode(String),
    /// Back to the game of [`NetMenu::kept_ticket`].
    Return,
    Leave,
    Disconnect,
    Chat(String),
    LocalServer,
    /// The host chose the room's game.
    Game(RoomGame),
    Seat(usize, SeatChange),
    Start,
    Ranking(Ladder),
    Profile(String),
}

/// What the network screens show, kept by the game from the server's
/// messages, and what they ask.
#[derive(Default)]
pub struct NetMenu {
    pub server: String,
    pub password: String,
    pub chat_line: String,
    pub editing: Option<NetField>,
    pub rooms: Vec<RoomInfo>,
    /// The games found on the local network, with their servers' addresses
    /// ([`crate::net::discovery`]).
    pub near: Vec<(String, RoomInfo)>,
    /// The search for them is on its way.
    pub searching: bool,
    /// The one picked of [`NetMenu::listed`].
    pub picked: Option<usize>,
    pub room: Option<RoomState>,
    /// This player's number on the server.
    pub me: u32,
    pub connected: bool,
    /// The address of the server this game runs, when it runs one.
    pub local_server: Option<String>,
    pub status: String,
    pub chat: Vec<ChatLine>,
    /// The first row of the chat shown; beyond the last, the newest ones.
    pub chat_scroll: usize,
    /// The settings the host is changing.
    pub draft: Option<RoomDraft>,
    /// The game of this player's last room, for the next one.
    pub kept_game: Option<RoomGame>,
    /// A network game is open.
    pub playing: bool,
    /// The way to play: online, or TCP/IP.
    pub online: bool,
    pub code: String,
    pub game_name: String,
    pub private: bool,
    /// The most players of an online game, 0 for as many as the map has.
    pub max_players: usize,
    /// A game this player was in when the program closed.
    pub kept_ticket: Option<KeptTicket>,
    /// The player was already asked whether to go back to it.
    asked: bool,
    pub ranking: super::ranking::RankingMenu,
    /// What the last game that counted gave.
    pub counted: Option<Change>,
    pub requests: Vec<NetRequest>,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Kept {
    server: String,
    #[serde(skip_serializing_if = "Option::is_none", deserialize_with = "readable")]
    game: Option<RoomGame>,
}
/// A game written by another version is forgotten, not the rest with it.
fn readable<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> std::result::Result<Option<RoomGame>, D::Error> {
    let value = serde_json::Value::deserialize(d)?;
    Ok(serde_json::from_value(value).ok())
}
const FILE: &str = "multiplayer.json";

/// The way back to a game, kept while it is played: it outlives a program
/// that closes in the middle of it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct KeptTicket {
    pub ticket: crate::net::client::Ticket,
    pub title: String,
    /// When the game was last being played, in seconds since 1970.
    pub at: u64,
}
impl KeptTicket {
    const FILE: &str = "partida-en-curso.json";
    /// Nobody plays on for longer than this.
    const LIFE: u64 = 12 * 3600;
    /// Nor is it likely that somebody still plays after this.
    const LIKELY: u64 = 3 * 3600;
    fn now() -> u64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs())
    }
    pub fn new(ticket: crate::net::client::Ticket, title: String) -> Self {
        Self {
            ticket,
            title,
            at: Self::now(),
        }
    }
    pub fn load(root: &std::path::Path) -> Option<Self> {
        let bytes = std::fs::read(root.join(Self::FILE)).ok()?;
        let kept: Self = serde_json::from_slice(&bytes).ok()?;
        (Self::now().saturating_sub(kept.at) < Self::LIFE).then_some(kept)
    }
    pub fn save(&self, root: &std::path::Path) {
        if let Ok(bytes) = serde_json::to_vec_pretty(self) {
            let _ = crate::write_atomic(&root.join(Self::FILE), &bytes);
        }
    }
    pub fn forget(root: &std::path::Path) {
        let _ = std::fs::remove_file(root.join(Self::FILE));
    }
}

impl NetMenu {
    pub fn load(root: &std::path::Path) -> Self {
        let kept: Kept = std::fs::read(root.join(FILE))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        Self {
            server: kept.server,
            kept_game: kept.game,
            chat_scroll: usize::MAX,
            kept_ticket: KeptTicket::load(root),
            ..Default::default()
        }
    }
    pub fn save(&self, root: &std::path::Path) {
        let kept = Kept {
            server: self.server.clone(),
            game: self.kept_game.clone(),
        };
        if let Ok(bytes) = serde_json::to_vec_pretty(&kept) {
            let _ = crate::write_atomic(&root.join(FILE), &bytes);
        }
    }
    /// The rooms of the list: those of the server, and those of the servers
    /// found nearby, with their addresses.
    pub fn listed(&self) -> Vec<(Option<&str>, &RoomInfo)> {
        let own = crate::net::with_port(&self.server);
        let same = |a: &RoomInfo, b: &RoomInfo| (a.id, &a.name, &a.host) == (b.id, &b.name, &b.host);
        let near = self.near.iter().filter(|(address, room)| {
            !self.online
                && !(self.connected && *address == own)
                && !self.rooms.iter().any(|r| same(r, room))
        });
        (self.rooms.iter().map(|r| (None, r)))
            .chain(near.map(|(address, r)| (Some(address.as_str()), r)))
            .collect()
    }
    pub fn picked_room(&self) -> Option<&RoomInfo> {
        Some(self.listed().get(self.picked?)?.1)
    }
    /// Change the lists; the room picked stays picked.
    pub fn relist(&mut self, change: impl FnOnce(&mut Self)) {
        let key = |r: &RoomInfo| (r.id, r.name.clone(), r.host.clone());
        let picked = self.picked_room().map(key);
        change(self);
        self.picked = picked.and_then(|p| self.listed().iter().position(|(_, r)| key(r) == p));
    }
    pub fn is_host(&self) -> bool {
        self.room.as_ref().is_some_and(|r| r.host == self.me)
    }
    pub fn field(&mut self, f: NetField) -> &mut String {
        match f {
            NetField::Server => &mut self.server,
            NetField::Password => &mut self.password,
            NetField::Chat => &mut self.chat_line,
            NetField::Code => &mut self.code,
            NetField::GameName => &mut self.game_name,
        }
    }
    /// Characters typed into the field being written.
    pub fn type_text(&mut self, text: &str) {
        let Some(f) = self.editing else {
            return;
        };
        let limit = match f {
            NetField::Chat => 120,
            NetField::Code => 12,
            NetField::GameName => 40,
            _ => 60,
        };
        let s = self.field(f);
        for c in text.chars().filter(|c| !c.is_control()) {
            if s.chars().count() < limit {
                s.push(c);
            }
        }
    }
    pub fn erase(&mut self) {
        if let Some(f) = self.editing {
            self.field(f).pop();
        }
    }
    /// Enter: a chat line is sent, another field is left.
    pub fn enter(&mut self) {
        if self.editing == Some(NetField::Chat) {
            let line = std::mem::take(&mut self.chat_line);
            if !line.trim().is_empty() {
                self.requests.push(NetRequest::Chat(line));
            }
        } else {
            if self.editing == Some(NetField::Code) && !self.code.trim().is_empty() {
                self.requests.push(NetRequest::JoinCode(self.code.clone()));
            }
            self.editing = None;
        }
    }
    /// A line of the room's chat (`from` who wrote it) or of its news, the
    /// last kept; the chat goes to it.
    pub fn say(&mut self, from: Option<String>, text: String) {
        self.chat.push(ChatLine { from, text });
        let n = self.chat.len();
        if n > 200 {
            self.chat.drain(..n - 200);
        }
        self.chat_scroll = usize::MAX;
    }
}

/// The buttons of the search screen, in the original's four frames.
const SEARCH_BUTTONS: [i32; 4] = [361, 426, 490, 554];
/// Rows of the room list.
const ROOM_ROWS: usize = 11;

impl NetMenu {
    /// What the window says that asks whether to go back.
    pub(super) fn return_words(&self) -> (String, String) {
        let title = self.kept_ticket.as_ref().map_or("", |k| &k.title);
        (
            crate::lang::t("PARTITA INTERROTTA").into(),
            crate::lang::fill(
                "Hai una partita interrotta: «{}». Puoi tornarci finché gli altri giocano.",
                &[&title],
            ),
        )
    }
}

impl Menu {
    /// Whether to ask now, once, if the player goes back to the game that
    /// was being played when the program closed.
    pub fn return_to_ask(&self) -> bool {
        let likely = |k: &KeptTicket| KeptTicket::now().saturating_sub(k.at) < KeptTicket::LIKELY;
        !self.net.asked
            && self.screen == Screen::Main
            && self.selection.is_none()
            && !self.net.playing
            && self.net.kept_ticket.as_ref().is_some_and(likely)
    }
    pub fn ask_return(&mut self) {
        self.net.asked = true;
        self.open(Screen::Return);
    }
    pub(super) fn return_widgets(&self, c: &mut Controls) {
        let (x, y) = self.dialog_at();
        for (at, words, action) in [
            (50, "TORNA ALLA PARTITA", Action::Net(NetAction::Return)),
            (261, "PIÙ TARDI", Action::Back),
        ] {
            let style = Style::Button("D_MSGWND/BTN");
            let words = crate::lang::t(words).into();
            c.add(r(x + at, y + 258, 189, 27), words, action, style);
        }
    }
    pub(super) fn net_action(&mut self, a: NetAction) -> Result<()> {
        self.net.editing = None;
        match a {
            NetAction::Edit(f) => {
                self.stop_editing();
                self.net.editing = Some(f);
            }
            NetAction::Create => self.net.requests.push(NetRequest::Create),
            NetAction::Refresh => self.net.requests.push(NetRequest::Refresh),
            NetAction::Join => {
                let picked = self.net.picked.and_then(|i| {
                    let (at, room) = *self.net.listed().get(i)?;
                    Some((at.map(str::to_owned), room.id))
                });
                if let Some((at, room)) = picked {
                    self.net.requests.extend(at.map(NetRequest::At));
                    self.net.requests.push(NetRequest::Join(room));
                } else {
                    self.net.status = crate::lang::t("Scegli una partita dell'elenco").into();
                }
            }
            NetAction::Pick(i) => self.net.picked = Some(i),
            NetAction::LocalServer => self.net.requests.push(NetRequest::LocalServer),
            NetAction::Way(online) => {
                self.net.online = online;
                self.net.status.clear();
                self.net.rooms.clear();
                self.net.picked = None;
                self.open(self.search_screen());
                // The list of the online games is there without asking.
                if online {
                    self.net.requests.push(NetRequest::Refresh);
                }
            }
            NetAction::Return => {
                // How it goes shows there.
                if self.screen == Screen::Return {
                    self.open(Screen::Connection);
                }
                self.net.requests.push(NetRequest::Return);
            }
            NetAction::NewOnline => {
                if self.net.game_name.trim().is_empty() {
                    self.net.game_name =
                        crate::lang::fill("Partita di {}", &[&self.draft.player_name.trim()]);
                }
                self.net.status.clear();
                self.open(Screen::OnlineCreate);
            }
            NetAction::JoinCode => {
                let code = self.net.code.clone();
                self.net.requests.push(NetRequest::JoinCode(code));
            }
            NetAction::MorePlayers => {
                let places = self.room_game().places().clamp(2, crate::net::MAX_PLAYERS);
                let now = self.online_players();
                self.net.max_players = if now >= places { 2 } else { now + 1 };
            }
            NetAction::Private => self.net.private = !self.net.private,
            NetAction::Ladder(ladder) => self.open_ranking(ladder),
            NetAction::History => self.open_history(),
            NetAction::PickGame(i) => self.pick_game(i),
            NetAction::GameStats => self.history_stats(),
            // It leaves the menus: `Menu::act` sees to it.
            NetAction::GameReplay => {}
            NetAction::Player(player) => self.open_player(player),
            a => self.room_action(a)?,
        }
        Ok(())
    }

    pub(super) fn net_widgets(&self, screen: Screen, locale: &Ini, c: &mut Controls) {
        let net = &self.net;
        match screen {
            Screen::Multiplayer => {
                let w = c.add(
                    r(76, 79, 180, 16),
                    self.draft.player_name.clone(),
                    Action::EditName,
                    Style::Name,
                );
                w.checked = Some(self.editing_name);
                for (field, y, text) in [
                    (NetField::Server, 138, net.server.clone()),
                    (
                        NetField::Password,
                        214,
                        "*".repeat(net.password.chars().count()),
                    ),
                ] {
                    let w = c.add(
                        r(70, y, 187, 33),
                        text,
                        Action::Net(NetAction::Edit(field)),
                        Style::Field,
                    );
                    w.checked = Some(net.editing == Some(field));
                }
                c.add(
                    r(73, 278, 210, 27),
                    if net.local_server.is_some() {
                        crate::lang::t("SERVER ATTIVO").into()
                    } else {
                        crate::lang::t("SERVER IN QUESTO PC").into()
                    },
                    Action::Net(NetAction::LocalServer),
                    Style::Button("S_MULTISETUP/BTN"),
                );
                for (key, y, action) in [
                    ("create", SEARCH_BUTTONS[0], Action::Net(NetAction::Create)),
                    ("search", SEARCH_BUTTONS[1], Action::Net(NetAction::Refresh)),
                    ("join", SEARCH_BUTTONS[2], Action::Net(NetAction::Join)),
                    ("back", SEARCH_BUTTONS[3], Action::Back),
                ] {
                    let w = c.add(
                        r(73, y, 210, 27),
                        locale.label("mp_search", key),
                        action.clone(),
                        Style::Button("S_MULTISETUP/BTN"),
                    );
                    if action == Action::Net(NetAction::Join) {
                        w.enabled = net.picked_room().is_some_and(|r| !r.playing);
                    }
                }
                for (i, (_, room)) in net.listed().into_iter().take(ROOM_ROWS).enumerate() {
                    let state = if room.playing {
                        crate::lang::t("in corso")
                    } else if room.locked {
                        crate::lang::t("privata")
                    } else {
                        crate::lang::t("aperta")
                    };
                    let w = c.add(
                        r(430, 80 + i as i32 * ROW, 316, ROW),
                        format!("{}  ({}/{}, {})", room.name, room.players, room.max, state),
                        Action::Net(NetAction::Pick(i)),
                        Style::Item,
                    );
                    w.checked = Some(net.picked == Some(i));
                }
            }
            Screen::Lobby => self.lobby_widgets(locale, c),
            Screen::RoomSetup => self.room_setup_widgets(locale, c),
            _ => {}
        }
    }

    /// The game of a room in a few lines: the map and what changes a game
    /// most.
    pub(super) fn short_lines(&self, game: &RoomGame, locale: &Ini) -> Vec<String> {
        let lines = self.room_lines(game, locale);
        let short = [
            "t_map_size",
            "t_map_type",
            "t_terrain",
            "t_usemapset",
            "t_game_type",
            "t_st_res",
            "t_vict_cond",
            "t_poplimit",
        ]
        .map(|key| locale.label("mp_setupmap", key));
        let own = ["Mappa", "Massimo 2 catapulte", "Magia"].map(crate::lang::t);
        std::iter::once(lines[0].0.clone())
            .chain(
                lines
                    .iter()
                    .skip(1)
                    .filter(|(k, _)| short.contains(k) || own.contains(&k.as_str()))
                    .map(|(k, v)| format!("{k}: {v}")),
            )
            .collect()
    }

    pub(super) fn net_texts(&self, locale: &Ini, out: &mut Vec<Text>) {
        match self.screen {
            Screen::Lobby => return self.lobby_texts(out),
            Screen::RoomSetup => return self.room_setup_texts(locale, out),
            _ => {}
        }
        let net = &self.net;
        let mut text = |rect, text: String, face, color| {
            out.push(Text {
                rect,
                text,
                face,
                color,
                centered: false,
            })
        };
        match self.screen {
            Screen::Multiplayer => {
                text(
                    r(70, 52, 200, 16),
                    locale.label("mp_search", "t_pl_name"),
                    Face::Small,
                    color::GOLD,
                );
                text(
                    r(70, 120, 260, 16),
                    crate::lang::t("Server (indirizzo IP o nome)").into(),
                    Face::Small,
                    color::GOLD,
                );
                text(
                    r(70, 196, 260, 16),
                    crate::lang::t("Password (vuota: stanza aperta)").into(),
                    Face::Small,
                    color::GOLD,
                );
                if let Some(address) = &net.local_server {
                    text(
                        r(70, 310, 330, 16),
                        crate::lang::fill("Server in questo PC: porta {}", &[address]),
                        Face::Small,
                        color::CREAM,
                    );
                }
                text(
                    r(424, 52, 330, 16),
                    locale.label("mp_search", "t_games"),
                    Face::Small,
                    color::GOLD,
                );
                let listed = net.listed();
                if listed.is_empty() {
                    text(
                        r(430, 80, 316, 16),
                        if net.searching && !net.connected {
                            crate::lang::t("Si cercano partite nella rete locale…").into()
                        } else if net.connected {
                            crate::lang::t("Nessuna partita: creane una").into()
                        } else {
                            crate::lang::t("Scrivi il server e premi CERCA").into()
                        },
                        Face::Small,
                        color::DARK_GOLD,
                    );
                }
                text(
                    r(424, 294, 330, 16),
                    locale.label("mp_search", "t_inform"),
                    Face::Small,
                    color::GOLD,
                );
                let mut y = 324;
                if let Some(&(address, room)) = net.picked.and_then(|i| listed.get(i)) {
                    let state = if room.playing {
                        "La partita di questa stanza è già cominciata"
                    } else {
                        "Partita disponibile per giocare"
                    };
                    text(
                        r(430, y, 310, 16),
                        crate::lang::t(state).into(),
                        Face::Small,
                        color::GOLD,
                    );
                    y += 16;
                    let mut lines = vec![
                        format!("{}: {}", locale.label("mp_search", "t_gamename"), room.name),
                        crate::lang::fill("Ospite: {}", &[&room.host]),
                        crate::lang::fill(
                            "Giocatori: {}",
                            &[&format!("{}/{}", room.players, room.max)],
                        ),
                        if room.locked {
                            crate::lang::t("Con password").into()
                        } else {
                            crate::lang::t("Senza password").into()
                        },
                    ];
                    lines.extend(address.map(|a| {
                        crate::lang::fill("Trovata nella rete locale: {}", &[&a])
                    }));
                    lines.extend(self.short_lines(&room.game, locale));
                    for line in lines {
                        text(r(430, y, 310, 16), line, Face::Small, color::CREAM);
                        y += 16;
                    }
                }
                if !net.status.is_empty() {
                    text(
                        r(66, 326, 344, 34),
                        net.status.clone(),
                        Face::Small,
                        color::GOLD,
                    );
                }
            }
            _ => {}
        }
    }
}
