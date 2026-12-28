//! The screens of the online mode (an addition of this version): the choice
//! between the two ways to play with others, the search for online games and
//! the creation of one. The room and the settings of its game are those of
//! the TCP/IP mode (`room.rs`). They stand on the artwork of the original's
//! connection screen (`S_MULTISETUP`).
use super::{
    Action, Controls, Face, Menu, NetAction, NetField, ROW, Screen, Style, Text, color, r,
};
use crate::{
    assets::Ini,
    lang::{fill, t},
    net::{MAX_PLAYERS, RoomInfo},
};

/// The buttons in the four frames of the background.
const FRAMES: [i32; 4] = [361, 426, 490, 554];
const BUTTON: Style = Style::Button("S_MULTISETUP/BTN");
/// Rows of the list of games.
const GAME_ROWS: usize = 11;

fn state(room: &RoomInfo) -> &'static str {
    if room.players >= room.max {
        t("completa")
    } else {
        t("in attesa")
    }
}

impl Menu {
    /// Where a room is searched for in the way to play chosen.
    pub fn search_screen(&self) -> Screen {
        if self.net.online {
            Screen::Online
        } else {
            Screen::Multiplayer
        }
    }

    fn field(&self, c: &mut Controls, y: i32, field: NetField, text: String) {
        let w = c.add(
            r(70, y, 187, 33),
            text,
            Action::Net(NetAction::Edit(field)),
            Style::Field,
        );
        w.checked = Some(self.net.editing == Some(field));
    }

    pub(super) fn online_widgets(&self, screen: Screen, locale: &Ini, c: &mut Controls) {
        let net = &self.net;
        let button = |c: &mut Controls, y: i32, text: String, action: Action, on: bool| {
            c.add(r(73, y, 210, 27), text, action, BUTTON).enabled = on;
        };
        let back = || locale.label("mp_search", "back");
        let w = c.add(
            r(76, 79, 180, 16),
            self.draft.player_name.clone(),
            Action::EditName,
            Style::Name,
        );
        w.checked = Some(self.editing_name);
        match screen {
            Screen::Connection => {
                let way = |online| Action::Net(NetAction::Way(online));
                button(c, 278, t("ONLINE").into(), way(true), true);
                button(c, FRAMES[0], t("TCP/IP").into(), way(false), true);
                button(
                    c,
                    FRAMES[1],
                    t("CLASSIFICA").into(),
                    Action::Net(NetAction::Ladder(net.ranking.ladder)),
                    true,
                );
                button(
                    c,
                    FRAMES[2],
                    t("TORNA ALLA PARTITA").into(),
                    Action::Net(NetAction::Return),
                    net.kept_ticket.is_some(),
                );
                let history = Action::Net(NetAction::History);
                button(c, 232, t("STORICO").into(), history, true);
                button(c, FRAMES[3], back(), Action::Back, true);
            }
            Screen::Online => {
                self.field(c, 138, NetField::Code, net.code.clone());
                button(
                    c,
                    278,
                    t("ENTRA CON IL CODICE").into(),
                    Action::Net(NetAction::JoinCode),
                    !net.code.trim().is_empty(),
                );
                for (key, y, action, on) in [
                    ("create", FRAMES[0], NetAction::NewOnline, true),
                    ("search", FRAMES[1], NetAction::Refresh, true),
                    ("join", FRAMES[2], NetAction::Join, net.picked.is_some()),
                ] {
                    let text = if key == "search" {
                        t("AGGIORNA").into()
                    } else {
                        locale.label("mp_search", key)
                    };
                    button(c, y, text, Action::Net(action), on);
                }
                button(c, FRAMES[3], back(), Action::Back, true);
                for (i, room) in net.rooms.iter().take(GAME_ROWS).enumerate() {
                    let w = c.add(
                        r(430, 80 + i as i32 * ROW, 316, ROW),
                        format!(
                            "{}  ({}/{}, {})",
                            room.name,
                            room.players,
                            room.max,
                            state(room)
                        ),
                        Action::Net(NetAction::Pick(i)),
                        Style::Item,
                    );
                    w.checked = Some(net.picked == Some(i));
                }
            }
            Screen::OnlineCreate => {
                self.field(c, 138, NetField::GameName, net.game_name.clone());
                button(
                    c,
                    214,
                    fill("Giocatori: {}", &[&self.online_players()]),
                    Action::Net(NetAction::MorePlayers),
                    true,
                );
                button(
                    c,
                    278,
                    if net.private {
                        t("Partita privata")
                    } else {
                        t("Partita pubblica")
                    }
                    .into(),
                    Action::Net(NetAction::Private),
                    true,
                );
                button(
                    c,
                    FRAMES[0],
                    t("MAPPA E REGOLE").into(),
                    Action::Net(NetAction::Settings),
                    true,
                );
                button(
                    c,
                    FRAMES[1],
                    locale.label("mp_search", "create"),
                    Action::Net(NetAction::Create),
                    true,
                );
                button(c, FRAMES[3], back(), Action::Back, true);
            }
            _ => {}
        }
    }

    /// The most players of the game being created, within its map's places.
    pub fn online_players(&self) -> usize {
        let places = self.room_game().places().clamp(2, MAX_PLAYERS);
        match self.net.max_players {
            0 => places,
            n => n.clamp(2, places),
        }
    }

    pub(super) fn online_texts(&self, locale: &Ini, out: &mut Vec<Text>) {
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
        let mut label = |x, y, words: String| {
            text(r(x, y, 330, 16), words, Face::Small, color::GOLD);
        };
        label(70, 52, locale.label("mp_search", "t_pl_name"));
        match self.screen {
            Screen::Connection => {
                label(70, 128, t("Come vuoi giocare?").into());
                label(424, 52, t("ONLINE").into());
                label(424, 294, t("TCP/IP").into());
                for (y, words) in [
                    (
                        80,
                        "Crea una partita o entra in quelle degli altri con un clic. Senza indirizzi IP, porte, Hamachi o Radmin VPN.",
                    ),
                    (
                        324,
                        "Rete locale, Hamachi, Radmin VPN o un indirizzo che conosci: uno avvia il server e gli altri scrivono il suo IP.",
                    ),
                ] {
                    text(
                        r(430, y, 310, 90),
                        t(words).into(),
                        Face::Small,
                        color::CREAM,
                    );
                }
                if let Some(kept) = &net.kept_ticket {
                    text(
                        r(70, 152, 340, 90),
                        fill(
                            "Hai una partita interrotta: «{}». Puoi tornarci finché gli altri giocano.",
                            &[&kept.title],
                        ),
                        Face::Small,
                        color::CREAM,
                    );
                }
            }
            Screen::Online => {
                label(70, 120, t("Codice d'invito").into());
                label(424, 52, locale.label("mp_search", "t_games"));
                label(424, 294, locale.label("mp_search", "t_inform"));
                if net.rooms.is_empty() {
                    text(
                        r(430, 80, 316, 32),
                        if net.connected {
                            t("Non ci sono partite disponibili: creane una")
                        } else {
                            t("Ricerca delle partite…")
                        }
                        .into(),
                        Face::Small,
                        color::DARK_GOLD,
                    );
                }
                if let Some(room) = net.picked.and_then(|i| net.rooms.get(i)) {
                    let mut lines = vec![
                        format!("{}: {}", locale.label("mp_search", "t_gamename"), room.name),
                        fill("Ospite: {}", &[&room.host]),
                        fill(
                            "Giocatori: {}",
                            &[&format!("{}/{} ({})", room.players, room.max, state(room))],
                        ),
                    ];
                    if let Some(age) = room.age {
                        lines.push(fill("Creata da {} min", &[&(age / 60)]));
                    }
                    lines.extend(self.short_lines(&room.game, locale));
                    for (i, line) in lines.into_iter().enumerate() {
                        text(
                            r(430, 324 + 16 * i as i32, 310, 16),
                            line,
                            Face::Small,
                            color::CREAM,
                        );
                    }
                }
            }
            Screen::OnlineCreate => {
                label(70, 120, t("Nome della partita").into());
                label(424, 52, t("Mappa e regole").into());
                label(424, 294, locale.label("mp_search", "t_inform"));
                for (i, line) in self
                    .short_lines(&self.room_game(), locale)
                    .into_iter()
                    .enumerate()
                {
                    text(
                        r(430, 80 + 16 * i as i32, 310, 16),
                        line,
                        Face::Small,
                        color::CREAM,
                    );
                }
                text(
                    r(430, 324, 310, 110),
                    if net.private {
                        t("Non compare nell'elenco: si entra solo con il codice d'invito, che vedrai nella stanza.")
                    } else {
                        t("Compare nell'elenco: può entrare chiunque finché c'è posto.")
                    }
                    .into(),
                    Face::Small,
                    color::CREAM,
                );
            }
            _ => {}
        }
        if !net.status.is_empty() {
            text(
                r(66, 316, 344, 34),
                net.status.clone(),
                Face::Small,
                color::GOLD,
            );
        }
    }
}
