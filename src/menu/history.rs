//! The history of the games against other people (an addition of this
//! version): the list of [`crate::history`], what is known of the game
//! chosen in it, its statistics and its replay.
use super::{
    Action, Bitmap, Controls, Face, Menu, NetAction, Screen, ScrollTarget, Scrollbar, Style, Text,
    color, r, settings,
};
use crate::{
    assets::Ini,
    history::{self, Game},
    lang::{fill, t},
};

/// What the history's screen shows.
#[derive(Default)]
pub struct HistoryMenu {
    pub games: Vec<Game>,
    pub picked: usize,
    /// The chosen game has its replay.
    pub replay: bool,
    /// The statistics open are those of a game of the history.
    pub(super) stats: bool,
    /// Where the list was when they opened.
    scroll: i32,
}

const LEFT: i32 = 52;
const RIGHT: i32 = 772;
const HEAD: i32 = 56;
const TOP: i32 = 76;
const STEP: i32 = 20;
const ROWS: usize = 14;
/// The date, the way, the map, the players, how long, how it ended.
const DATE: (i32, i32) = (58, 130);
const WAY: (i32, i32) = (190, 58);
const MAP: (i32, i32) = (250, 236);
const PLAYERS: (i32, i32) = (488, 76);
const LENGTH: (i32, i32) = (566, 74);
const END: (i32, i32) = (642, 96);
/// The game chosen, under the list.
const CHOSEN: i32 = TOP + ROWS as i32 * STEP + 14;
const LINE: i32 = 17;

/// How a game ended for this player.
fn ending(g: &Game) -> &'static str {
    match (g.finished, g.won) {
        (_, Some(true)) => t("Vittoria"),
        (_, Some(false)) => t("Sconfitta"),
        (true, None) => t("Finita"),
        (false, None) => t("Interrotta"),
    }
}
fn race(civilization: u8, locale: &Ini) -> String {
    match civilization {
        1..=3 => locale.label("mp_mplayer", &format!("race_{civilization}")),
        _ => "–".into(),
    }
}

impl Menu {
    pub(super) fn open_history(&mut self) {
        self.history.games = history::list(&self.root);
        self.open(Screen::History);
        self.pick_game(0);
    }
    pub(super) fn pick_game(&mut self, i: usize) {
        self.history.picked = i;
        self.history.replay =
            (self.history.games.get(i)).is_some_and(|g| g.replay(&self.root).is_file());
    }
    /// The statistics of the game chosen, on the page of the end of a game.
    pub(super) fn history_stats(&mut self) {
        if let Some(g) = self.history.games.get(self.history.picked) {
            self.stats = Some(g.report.clone());
            let scroll = self.scroll;
            self.open(Screen::Stats);
            self.history.stats = true;
            self.history.scroll = scroll;
        }
    }
    /// Back to the list, as it was.
    pub(super) fn leave_history_stats(&mut self) {
        self.stats = None;
        let scroll = self.history.scroll;
        self.open(Screen::History);
        self.scroll = scroll;
    }
    /// The map of the statistics open, when they are of the history.
    pub(super) fn history_map(&self) -> Option<String> {
        let g = self.history.games.get(self.history.picked)?;
        self.history.stats.then(|| g.title.clone())
    }
    /// The first row shown.
    fn history_top(&self) -> usize {
        let last = self.history.games.len().saturating_sub(ROWS);
        (self.scroll.max(0) as usize).min(last)
    }
    pub(super) fn history_bar(&self) -> Option<Scrollbar> {
        (self.screen == Screen::History).then(|| Scrollbar {
            target: ScrollTarget::List,
            track: r(745, TOP, 26, ROWS as i32 * STEP),
            total: self.history.games.len(),
            visible: ROWS,
            offset: self.history_top(),
            shown: self.history.games.len() > ROWS,
            end: super::ARROW,
        })
    }

    pub(super) fn history_widgets(&self, locale: &Ini, c: &mut Controls) {
        const STONE: Style = Style::Button("D_MSGWND/BTN");
        let first = self.history_top();
        for (i, g) in (self.history.games.iter().enumerate())
            .skip(first)
            .take(ROWS)
        {
            let w = c.add(
                r(MAP.0, TOP + STEP * (i - first) as i32, MAP.1, STEP),
                g.title.clone(),
                Action::Net(NetAction::PickGame(i)),
                Style::Item,
            );
            w.checked = Some(i == self.history.picked);
        }
        let any = !self.history.games.is_empty();
        for (x, label, action, on) in [
            (100, "STATISTICHE", NetAction::GameStats, any),
            (
                306,
                "GUARDA LA REPLICA",
                NetAction::GameReplay,
                self.history.replay,
            ),
        ] {
            c.add(
                r(x, 556, 189, 27),
                t(label).into(),
                Action::Net(action),
                STONE,
            )
            .enabled = on;
        }
        c.add(
            r(512, 556, 189, 27),
            locale.label("mp_search", "back"),
            Action::Back,
            STONE,
        );
    }

    pub(super) fn history_texts(&self, locale: &Ini, out: &mut Vec<Text>) {
        out.push(Text {
            rect: r(LEFT, 14, RIGHT - LEFT, 29),
            text: t("STORICO DELLE PARTITE").into(),
            face: Face::Title,
            color: color::WHITE,
            centered: true,
        });
        let mut cell = |(x, w): (i32, i32), y, text: String, color, centered| {
            out.push(Text {
                rect: r(x, y, w, 16),
                text,
                face: Face::Small,
                color,
                centered,
            })
        };
        let whole = (LEFT, RIGHT - LEFT);
        if self.history.games.is_empty() {
            let text = t("Qui restano le partite contro altre persone, online e TCP/IP");
            cell(whole, 250, text.into(), color::CREAM, true);
            return;
        }
        for (at, name, centered) in [
            (DATE, "Data", false),
            (WAY, "Modo", true),
            (MAP, "Mappa", false),
            (PLAYERS, "Giocatori", true),
            (LENGTH, "Durata", true),
            (END, "Risultato", true),
        ] {
            cell(at, HEAD, t(name).into(), color::GOLD, centered);
        }
        let way = |g: &Game| if g.online { t("Online") } else { "TCP/IP" };
        let length = |g: &Game| super::stats::clock(g.report.time_ms);
        let first = self.history_top();
        for (i, g) in (self.history.games.iter().enumerate())
            .skip(first)
            .take(ROWS)
        {
            let y = TOP + STEP * (i - first) as i32 + 1;
            let c = if i == self.history.picked {
                color::WHITE
            } else {
                color::GOLD
            };
            cell(DATE, y, g.date.to_string(), c, false);
            cell(WAY, y, way(g).into(), c, true);
            cell(PLAYERS, y, g.players.len().to_string(), c, true);
            cell(LENGTH, y, length(g), c, true);
            let c = if g.finished { c } else { color::DARK_GOLD };
            cell(END, y, ending(g).into(), c, true);
        }
        let Some(g) = self.history.games.get(self.history.picked) else {
            return;
        };
        let state = if g.finished {
            t("Partita finita")
        } else {
            t("Partita interrotta prima della fine")
        };
        let replay = if self.history.replay {
            t("con replica")
        } else {
            t("senza replica")
        };
        let title = format!("{} · {} · {} · {state} · {replay}", g.title, g.date, way(g));
        cell((LEFT + 6, 704), CHOSEN, title, color::WHITE, false);
        for (k, p) in g.players.iter().take(8).enumerate() {
            // Two columns of four.
            let (column, row) = ((k / 4) as i32, (k % 4) as i32);
            let x = LEFT + 6 + column * 358;
            let y = CHOSEN + 24 + row * LINE;
            let seen = g.report.rows.iter().find(|r| r.player == p.kingdom);
            let who = match (p.kingdom == g.me, p.computer) {
                (true, _) => fill("{} (tu)", &[&p.name]),
                (_, true) => fill("{} (computer)", &[&p.name]),
                _ => p.name.clone(),
            };
            let how = match seen.and_then(|r| r.won) {
                Some(true) => t("Vittoria"),
                Some(false) => t("Sconfitta"),
                None => "–",
            };
            let c = if p.kingdom == g.me {
                color::WHITE
            } else {
                color::CREAM
            };
            cell((x, 140), y, who, c, false);
            cell(
                (x + 142, 66),
                y,
                race(p.civilization, locale),
                color::GOLD,
                false,
            );
            cell((x + 210, 66), y, how.into(), c, false);
            let score = seen.map_or_else(String::new, |r| fill("{} punti", &[&r.score]));
            cell((x + 278, 74), y, score, color::GOLD, false);
        }
    }
    /// Under the classic page: the list and the game chosen, darkened.
    pub(super) fn history_backdrop(&self, out: &mut Bitmap) {
        if self.screen != Screen::History || self.history.games.is_empty() {
            return;
        }
        let width = RIGHT - LEFT;
        let list = TOP - HEAD + 6 + ROWS as i32 * STEP;
        settings::tint(out, r(LEFT, HEAD - 4, width, list), color::BLACK, 0.45);
        let rows = self.history.games.len().min(ROWS) as i32;
        for row in (0..rows).step_by(2) {
            let band = r(LEFT, TOP - 1 + row * STEP, 690, STEP);
            settings::tint(out, band, color::GOLD, 0.07);
        }
        let chosen = r(LEFT, CHOSEN - 6, width, 24 + 4 * LINE + 10);
        settings::tint(out, chosen, color::BLACK, 0.45);
    }
}
