//! The screens of the network games (an addition of this version), on the
//! original's own artwork: the search for games (`S_MULTISETUP`, the
//! original's connection screen) and the room (`S_MULTIPLAYER`), with the
//! labels of `[mp_search]`, `[mp_mplayer]` and `[mp_setupmap]`.
//!
//! The menu only shows them and notes what the player asked; the game
//! talks to the server ([`NetMenu::requests`]).
use super::{Action, Controls, Face, Menu, ROW, Screen, Selection, Style, Text, color, r};
use crate::{
    assets::Ini,
    net::{RoomInfo, RoomState},
    world::GameSetup,
};
use serde::{Deserialize, Serialize};

/// A text field of the network screens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NetField {
    Server,
    Password,
    Chat,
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
    /// The host goes to choose the map: random, or a mission.
    Random,
    Missions,
    /// «JUGAR».
    Start,
}

/// What the player asked of the server, for the game to send.
#[derive(Clone, Debug, PartialEq)]
pub enum NetRequest {
    Refresh,
    Create,
    Join(u32),
    Leave,
    Disconnect,
    Chat(String),
    LocalServer,
    /// The host chose a game: describe it to the room.
    Describe(String),
    Start,
}

/// The game the host chose for the room.
#[derive(Clone, Debug)]
pub struct NetChoice {
    pub selection: Selection,
    pub setup: Option<GameSetup>,
    pub title: String,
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
    pub picked: Option<usize>,
    pub room: Option<RoomState>,
    /// This player's number on the server.
    pub me: u32,
    pub connected: bool,
    /// The address of the server this game runs, when it runs one.
    pub local_server: Option<String>,
    pub status: String,
    pub chat: Vec<String>,
    pub choice: Option<NetChoice>,
    /// The host is on the map screens, choosing the room's game.
    pub choosing: bool,
    /// A network game is open.
    pub playing: bool,
    pub requests: Vec<NetRequest>,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Kept {
    server: String,
}
const FILE: &str = "multiplayer.json";

impl NetMenu {
    pub fn load(root: &std::path::Path) -> Self {
        let kept: Kept = std::fs::read(root.join(FILE))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        Self {
            server: kept.server,
            ..Default::default()
        }
    }
    pub fn save(&self, root: &std::path::Path) {
        let kept = Kept {
            server: self.server.clone(),
        };
        if let Ok(bytes) = serde_json::to_vec_pretty(&kept) {
            let _ = crate::write_atomic(&root.join(FILE), &bytes);
        }
    }
    pub fn is_host(&self) -> bool {
        self.room.as_ref().is_some_and(|r| r.host == self.me)
    }
    pub fn field(&mut self, f: NetField) -> &mut String {
        match f {
            NetField::Server => &mut self.server,
            NetField::Password => &mut self.password,
            NetField::Chat => &mut self.chat_line,
        }
    }
    /// Characters typed into the field being written.
    pub fn type_text(&mut self, text: &str) {
        let Some(f) = self.editing else {
            return;
        };
        let limit = if f == NetField::Chat { 120 } else { 60 };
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
            self.editing = None;
        }
    }
    /// A line of the room's chat or of the game's news, the last kept.
    pub fn say(&mut self, line: String) {
        self.chat.push(line);
        let n = self.chat.len();
        if n > 200 {
            self.chat.drain(..n - 200);
        }
    }
}

/// The buttons of the search screen, in the original's four frames.
const SEARCH_BUTTONS: [i32; 4] = [361, 426, 490, 554];
/// Rows of the room list and of the chat.
const ROOM_ROWS: usize = 11;
const CHAT_ROWS: usize = 8;

impl Menu {
    pub(super) fn net_action(&mut self, a: NetAction) {
        self.net.editing = None;
        match a {
            NetAction::Edit(f) => {
                self.stop_editing();
                self.net.editing = Some(f);
            }
            NetAction::Create => self.net.requests.push(NetRequest::Create),
            NetAction::Refresh => self.net.requests.push(NetRequest::Refresh),
            NetAction::Join => {
                if let Some(room) = self.net.picked.and_then(|i| self.net.rooms.get(i)) {
                    self.net.requests.push(NetRequest::Join(room.id));
                } else {
                    self.net.status = crate::lang::t("Scegli una partita dell'elenco").into();
                }
            }
            NetAction::Pick(i) => self.net.picked = Some(i),
            NetAction::LocalServer => self.net.requests.push(NetRequest::LocalServer),
            NetAction::Random => {
                self.net.choosing = true;
                self.open(Screen::Random);
            }
            NetAction::Missions => {
                self.net.choosing = true;
                self.open(Screen::Missions);
            }
            NetAction::Start => {
                if self.net.choice.is_some() {
                    self.net.requests.push(NetRequest::Start);
                } else {
                    self.net.status = crate::lang::t("Scegli prima la mappa").into();
                }
            }
        }
    }
    /// The host chose the map on the usual screens: it becomes the room's.
    pub(super) fn net_chosen(&mut self, selection: Selection) {
        let title = match &selection {
            Selection::Random { side, .. } => {
                crate::lang::fill("Mappa casuale {}×{}", &[side, side])
            }
            s => self
                .scenario(s)
                .map_or_else(String::new, |s| s.title.clone()),
        };
        let players = self
            .setup
            .as_ref()
            .and_then(|s| s.players.or(Some(s.kingdoms.len()).filter(|&n| n > 0)));
        let text = match players {
            Some(n) => format!("{title} ({})", crate::lang::fill("{} regni", &[&n])),
            None => title.clone(),
        };
        self.net.choice = Some(NetChoice {
            selection,
            setup: self.setup.clone(),
            title,
        });
        self.net.choosing = false;
        self.net.requests.push(NetRequest::Describe(text));
        self.open(Screen::Lobby);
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
                        w.enabled = net.picked.is_some();
                    }
                }
                for (i, room) in net.rooms.iter().take(ROOM_ROWS).enumerate() {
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
            Screen::Lobby => {
                let host = net.is_host();
                let chosen = net.choice.is_some();
                let w = c.add(
                    r(74, 511, 472, 16),
                    net.chat_line.clone(),
                    Action::Net(NetAction::Edit(NetField::Chat)),
                    Style::Name,
                );
                w.checked = Some(net.editing == Some(NetField::Chat));
                for (i, (key, action)) in [
                    ("t_random", NetAction::Random),
                    ("t_custom", NetAction::Missions),
                ]
                .into_iter()
                .enumerate()
                {
                    let w = c.add(
                        r(570, 440 + 34 * i as i32, 210, 27),
                        locale.label("mp_setupmap", key),
                        Action::Net(action),
                        Style::Button("S_MULTISETUP/BTN"),
                    );
                    w.enabled = host;
                }
                let w = c.add(
                    r(571, 551, 210, 27),
                    locale.label("mp_mplayer", "play"),
                    Action::Net(NetAction::Start),
                    Style::Button("S_MULTISETUP/BTN"),
                );
                w.enabled = host && chosen;
                c.add(
                    r(70, 551, 128, 27),
                    locale.label("mp_mplayer", "disconnect"),
                    Action::Back,
                    Style::Strip("S_MULTISETUP/BTN"),
                );
            }
            _ => {}
        }
    }

    pub(super) fn net_texts(&self, locale: &Ini, out: &mut Vec<Text>) {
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
                if net.rooms.is_empty() {
                    text(
                        r(430, 80, 316, 16),
                        if net.connected {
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
                if let Some(room) = net.picked.and_then(|i| net.rooms.get(i)) {
                    let lines = [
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
                        room.text.clone(),
                    ];
                    for line in lines.into_iter().filter(|l| !l.is_empty()) {
                        text(r(430, y, 344, 16), line, Face::Small, color::CREAM);
                        y += 20;
                    }
                }
                if !net.status.is_empty() {
                    text(
                        r(430, 520, 344, 40),
                        net.status.clone(),
                        Face::Small,
                        color::GOLD,
                    );
                }
            }
            Screen::Lobby => {
                let Some(room) = &net.room else {
                    return;
                };
                text(
                    r(70, 12, 480, 20),
                    room.name.clone(),
                    Face::Big,
                    color::GOLD,
                );
                for (i, m) in room.members.iter().enumerate() {
                    let y = 40 + 34 * i as i32;
                    text(
                        r(80, y + 9, 186, 16),
                        m.name.clone(),
                        Face::Small,
                        if m.id == net.me {
                            color::CREAM
                        } else {
                            color::GOLD
                        },
                    );
                    if m.id == room.host {
                        text(
                            r(280, y + 9, 200, 16),
                            crate::lang::t("Ospite della stanza").into(),
                            Face::Small,
                            color::DARK_GOLD,
                        );
                    }
                }
                let first = net.chat.len().saturating_sub(CHAT_ROWS);
                for (i, line) in net.chat[first..].iter().enumerate() {
                    text(
                        r(76, 344 + i as i32 * 17, 440, 16),
                        line.clone(),
                        Face::Small,
                        color::CREAM,
                    );
                }
                text(
                    r(572, 104, 204, 16),
                    locale.label("mp_search", "t_inform"),
                    Face::Small,
                    color::GOLD,
                );
                let mut lines = Vec::new();
                match &net.choice {
                    Some(c) if net.is_host() => lines.push(c.title.clone()),
                    _ if !room.text.is_empty() => lines.push(room.text.clone()),
                    _ => lines.push(if net.is_host() {
                        crate::lang::t("Scegli la mappa con i pulsanti qui sotto").into()
                    } else {
                        crate::lang::t("L'ospite sta scegliendo la mappa").into()
                    }),
                }
                lines.push(String::new());
                lines.push(if room.locked {
                    crate::lang::t("Con password").into()
                } else {
                    crate::lang::t("Senza password").into()
                });
                if !net.status.is_empty() {
                    lines.push(String::new());
                    lines.push(net.status.clone());
                }
                let mut y = 130;
                for line in lines {
                    for part in wrap(&line, 30) {
                        text(r(574, y, 204, 16), part, Face::Small, color::CREAM);
                        y += 17;
                    }
                }
            }
            _ => {}
        }
    }
}

/// Lines of at most `n` characters, broken between words.
fn wrap(text: &str, n: usize) -> Vec<String> {
    let mut out = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        if !line.is_empty() && line.chars().count() + 1 + word.chars().count() > n {
            out.push(std::mem::take(&mut line));
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(word);
    }
    if !line.is_empty() || out.is_empty() {
        out.push(line);
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn long_lines_break_between_words() {
        assert_eq!(super::wrap("uno due tre", 7), ["uno due", "tre"]);
        assert_eq!(super::wrap("", 5), [""]);
    }
}
