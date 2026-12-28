//! The statistics of a finished game (an addition of this version), opened
//! by a button of the end window: what each kingdom did in war and in its
//! economy, on a page of the original's marble.
use super::{
    Bitmap, Controls, Face, Menu, MenuSkin, Rect, Screen, Selection, Style, Text, blit, color,
    column, r, settings, write,
};
use crate::{
    assets::Ini,
    gameplay::{
        mvp::mvp,
        tally::{Report, TallyRow},
    },
    lang::{fill, t},
};

/// A column of a table: its header, its value, and whether the highest one
/// is worth showing (not so for the losses).
pub(super) type Column = (&'static str, fn(&TallyRow) -> u64, bool);
pub(super) const WAR: [Column; 7] = [
    ("Punti", |k| k.score, true),
    ("Danni inflitti", |k| k.tally.damage_dealt, true),
    ("Danni subiti", |k| k.tally.damage_taken, false),
    ("Unità uccise", |k| k.tally.units_killed.into(), true),
    ("Unità perse", |k| k.tally.units_lost.into(), false),
    (
        "Edifici distrutti",
        |k| k.tally.buildings_destroyed.into(),
        true,
    ),
    ("Edifici persi", |k| k.tally.buildings_lost.into(), false),
];
pub(super) const ECONOMY: [Column; 9] = [
    (
        "Massimo di contadini",
        |k| k.tally.max_peasants.into(),
        true,
    ),
    ("Massimo di torri", |k| k.tally.max_towers.into(), true),
    ("Torri di pietra", |k| k.tally.max_stone_towers.into(), true),
    ("Oro estratto", |k| k.tally.gathered[0], true),
    ("Pietra estratta", |k| k.tally.gathered[1], true),
    ("Legna tagliata", |k| k.tally.gathered[3], true),
    ("Cibo raccolto", |k| k.tally.gathered[2], true),
    ("Oro dal commercio", |k| k.tally.gold_traded, true),
    ("Oro dal cambio", |k| k.tally.gold_converted, true),
];

/// Edges of the tables, and where their numbers begin.
const LEFT: i32 = 52;
const RIGHT: i32 = 772;
const WAR_X: i32 = 282;
const ECONOMY_X: i32 = 196;
/// Tops of the two tables' titles, and of the headers and rows under them.
const WAR_Y: i32 = 82;
const ECONOMY_Y: i32 = 316;
const HEAD: i32 = 22;
const ROWS: i32 = 54;
const STEP: i32 = 21;

/// Game time as minutes and seconds, with the hours of a long game.
pub(super) fn clock(ms: u64) -> String {
    let s = ms / 1000;
    let (h, m, s) = (s / 3600, s / 60 % 60, s % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

/// The numbers of a table under their headers, a row for each kingdom.
fn table(report: &Report, columns: &[Column], x: i32, y: i32, out: &mut Vec<Text>) {
    let width = (RIGHT - x) / columns.len() as i32;
    for (i, (name, value, prize)) in columns.iter().enumerate() {
        let x = x + i as i32 * width;
        out.push(Text {
            rect: r(x + 2, y + HEAD, width - 4, 30),
            text: t(name).into(),
            face: Face::Small,
            color: color::GOLD,
            centered: true,
        });
        let best = report.rows.iter().map(value).max().unwrap_or(0);
        for (k, row) in report.rows.iter().enumerate() {
            let n = value(row);
            out.push(Text {
                rect: r(x + 2, y + ROWS + k as i32 * STEP, width - 4, 16),
                text: n.to_string(),
                face: Face::Small,
                color: if *prize && n > 0 && n == best {
                    color::WHITE
                } else {
                    color::GOLD
                },
                centered: true,
            });
        }
    }
}

impl Menu {
    /// What was played: the map's name, or a random map.
    fn stats_map(&self) -> String {
        if let Some(title) = self.history_map() {
            return title;
        }
        match &self.selection {
            Some(Selection::Random { side, .. }) => fill("Mappa casuale {}×{}", &[side, side]),
            Some(s) => self
                .scenario(s)
                .map_or_else(String::new, |s| s.title.clone()),
            None => String::new(),
        }
    }
    /// The facts of the game, each with the icon the new page gives it.
    pub(super) fn stats_facts(
        &self,
        report: &Report,
        number: fn(u64) -> String,
    ) -> Vec<(&'static str, String)> {
        let players = report.rows.len();
        let total: u64 = report.rows.iter().map(|k| k.score).sum();
        let mut facts = vec![
            ("reloj", fill("Durata: {}", &[&clock(report.time_ms)])),
            ("jugadores", fill("Giocatori: {}", &[&players])),
            ("estrella", fill("Punti totali: {}", &[&number(total)])),
            (
                "media",
                fill("Punti medi: {}", &[&number(total / players.max(1) as u64)]),
            ),
        ];
        if let Some((best, _)) = mvp(report) {
            facts.push(("tzar", fill("MVP: {}", &[&report.rows[best].name])));
        }
        let map = self.stats_map();
        if !map.is_empty() {
            facts.insert(0, ("mapa", map));
        }
        facts
    }
    pub(super) fn stats_widgets(&self, locale: &Ini, c: &mut Controls) {
        c.add(
            r(306, 556, 189, 27),
            locale.label("general", "close"),
            super::Action::Back,
            Style::Button("D_MSGWND/BTN"),
        );
    }
    pub(super) fn stats_texts(&self, out: &mut Vec<Text>) {
        let mut line = |rect, text: String, face, color, centered| {
            out.push(Text {
                rect,
                text,
                face,
                color,
                centered,
            })
        };
        line(
            r(LEFT, 14, RIGHT - LEFT, 29),
            t("STATISTICHE DELLA PARTITA").into(),
            Face::Title,
            color::WHITE,
            true,
        );
        let Some(report) = &self.stats else {
            return;
        };
        let facts: Vec<_> = self
            .stats_facts(report, |n| n.to_string())
            .into_iter()
            .map(|(_, t)| t)
            .collect();
        line(
            r(LEFT, 50, RIGHT - LEFT, 16),
            facts.join("   ·   "),
            Face::Small,
            color::GOLD,
            true,
        );
        // What the game did to the points in the ranking.
        if let Some(c) = &self.net.counted {
            line(
                r(LEFT + 310, WAR_Y, RIGHT - LEFT - 316, 16),
                fill(
                    "Classifica: {} ({})",
                    &[&c.points, &format!("{:+}", c.change)],
                ),
                Face::Small,
                color::WHITE,
                true,
            );
        }
        for (y, title) in [(WAR_Y, "STATISTICHE MILITARI"), (ECONOMY_Y, "ECONOMIA")] {
            line(
                r(LEFT + 6, y, 300, 18),
                t(title).into(),
                Face::Big,
                color::WHITE,
                false,
            );
        }
        for (k, row) in report.rows.iter().enumerate() {
            let (text, color) = match row.won {
                Some(true) => ("Vittoria", color::WHITE),
                Some(false) => ("Sconfitta", color::DARK_GOLD),
                None => ("In gioco", color::GOLD),
            };
            line(
                r(WAR_X - 68, WAR_Y + ROWS + k as i32 * STEP, 64, 16),
                t(text).into(),
                Face::Small,
                color,
                false,
            );
        }
        table(report, &WAR, WAR_X, WAR_Y, out);
        table(report, &ECONOMY, ECONOMY_X, ECONOMY_Y, out);
    }
}

/// Where the end window has the slots of its four buttons, and the bare
/// marble above them, under the title.
const SLOTS: Rect = r(222, 103, 232, 192);
const MARBLE: i32 = 78;

impl MenuSkin {
    /// Five buttons do not stand in the four slots painted on the end window
    /// at `(x, y)`: its own marble, mirrored down, goes over them.
    pub(super) fn cover_slots(&self, out: &mut Bitmap, window: &str, (x, y): (i32, i32)) {
        for dy in 0..SLOTS.h {
            let k = dy % (2 * MARBLE);
            let from = if k < MARBLE { k } else { 2 * MARBLE - 1 - k };
            blit(
                out,
                &self.art[window],
                r(SLOTS.x, SLOTS.y - 1 - from, SLOTS.w, 1),
                r(x + SLOTS.x, y + SLOTS.y + dy, SLOTS.w, 1),
            );
        }
    }
    /// The game menu at `(x, y)` without the slot of the instructions, which
    /// have no button in it: the marble above and below it, mirrored, meets
    /// in its place.
    pub(super) fn cover_instructions(&self, out: &mut Bitmap, (x, y): (i32, i32)) {
        const SLOT: Rect = r(60, 44, 157, 31);
        let art = &self.art["D_MENU"];
        let back = |k: i32, rows: i32| {
            let k = k % (2 * rows);
            if k < rows { k } else { 2 * rows - 1 - k }
        };
        for dy in 0..SLOT.h {
            let above = SLOT.y - 1 - back(dy, 15);
            let below = SLOT.y + SLOT.h + back(SLOT.h - 1 - dy, 9);
            for dx in 0..SLOT.w {
                let from = |row: i32| ((row * art.width as i32 + SLOT.x + dx) * 4) as usize;
                let (a, b) = (from(above), from(below));
                let at = ((y + SLOT.y + dy) * out.width as i32 + x + SLOT.x + dx) * 4;
                for c in 0..3 {
                    let (a, b) = (art.rgba[a + c] as i32, art.rgba[b + c] as i32);
                    out.rgba[at as usize + c] = ((a * (SLOT.h - dy) + b * dy) / SLOT.h) as u8;
                }
            }
        }
    }
    /// Under the texts: the two tables darkened on the marble, every other
    /// row a little more, and each kingdom's colour and team.
    pub(super) fn stats_backdrop(&self, out: &mut Bitmap, menu: &Menu) {
        let Some(report) = menu.stats.as_ref().filter(|_| menu.screen == Screen::Stats) else {
            return;
        };
        let rows = report.rows.len() as i32;
        // The crown of the Tzar, beside the best player's name alone.
        let best = mvp(report).map(|(best, _)| best);
        let crown = Bitmap::decode_picture(include_bytes!("../../assets/icons/tzar-18.png")).ok();
        for (y, x) in [(WAR_Y, WAR_X - 72), (ECONOMY_Y, ECONOMY_X)] {
            let area = Rect {
                x: LEFT,
                y: y - 5,
                w: RIGHT - LEFT,
                h: ROWS + rows * STEP + 6,
            };
            settings::tint(out, area, color::BLACK, 0.45);
            for (k, row) in report.rows.iter().enumerate() {
                let y = y + ROWS + k as i32 * STEP;
                if k % 2 == 0 {
                    settings::tint(out, r(LEFT, y - 3, RIGHT - LEFT, STEP), color::GOLD, 0.07);
                }
                let mut icon = |key: &str, count, frame: u8, x| {
                    let b = &self.art[key];
                    let from = column(b, count, frame.into());
                    blit(out, b, from, r(x, y + 1, from.w, from.h));
                };
                icon("COMMON/COLOR BARS", 8, row.color.max(1) - 1, LEFT + 6);
                if (1..=crate::world::TEAMS).contains(&row.team) {
                    icon("COMMON/TEAMS", 5, row.team - 1, LEFT + 22);
                }
                // A long name is narrowed, never cut.
                let crown = crown.as_ref().filter(|_| best == Some(k));
                let room = crown.map_or(0, |c| c.width as i32 + 4);
                let name = r(LEFT + 40, y, x - LEFT - 44 - room, 16);
                write(&self.small, out, &row.name, name, color::CREAM, false);
                if let Some(c) = crown {
                    let long = (self.small.measure(&row.name) as i32).min(name.w);
                    let at = [name.x + long + 4, y - 2];
                    super::pixels(out, r(at[0], at[1], c.width as i32, c.height as i32), {
                        // Its soft edges are mixed with the page.
                        let mut from = c.rgba.chunks(4);
                        move |to| {
                            let Some(from) = from.next() else { return };
                            let k = u32::from(from[3]);
                            for (to, &from) in to.iter_mut().zip(&from[..3]) {
                                let mixed = u32::from(from) * k + u32::from(*to) * (255 - k);
                                *to = (mixed / 255) as u8;
                            }
                        }
                    });
                }
            }
        }
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    #[test]
    fn game_time_reads_as_a_clock() {
        assert_eq!(clock(0), "0:00");
        assert_eq!(clock(29 * 60_000 + 54_999), "29:54");
        assert_eq!(clock(3_600_000 + 5 * 60_000 + 7_000), "1:05:07");
    }

    #[test]
    fn eight_kingdoms_fit_between_the_title_and_the_button() {
        let end = |y: i32| y + ROWS + 8 * STEP;
        assert!(end(WAR_Y) + 6 <= ECONOMY_Y - 5);
        assert!(end(ECONOMY_Y) < 556);
    }

    /// A game of `n` kingdoms that ended.
    pub fn report(n: u8) -> Report {
        Report {
            time_ms: 1_794_000,
            rows: (1..=n)
                .map(|k| TallyRow {
                    player: k,
                    name: format!("Giocatore {k}"),
                    color: k,
                    team: 1 + k % 2,
                    won: Some(k <= n / 2),
                    score: 1000 + u64::from(k),
                    tally: crate::gameplay::tally::Tally {
                        damage_dealt: 45_000 + u64::from(k),
                        gathered: [31_000, 9_500, 48_000, 27_250],
                        max_peasants: 40 + u32::from(k),
                        ..Default::default()
                    },
                })
                .collect(),
        }
    }

    #[test]
    #[ignore = "Requires the installed original game archives"]
    fn the_end_window_opens_the_statistics_and_they_lead_back() {
        use super::super::Action;
        let root = std::env::temp_dir().join(format!("retzar-menu-stats-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let language = crate::lang::Language::Spanish.index();
        std::fs::write(
            root.join("settings.json"),
            format!("{{\"language\": {language}}}"),
        )
        .unwrap();
        let assets = crate::assets::GameAssets::open(crate::vfs::test_root()).unwrap();
        let mut menu = Menu::new(crate::vfs::test_root(), &root).unwrap();
        let skin = MenuSkin::load(&assets).unwrap();
        menu.selection = Some(Selection::Random { side: 128, seed: 7 });
        menu.ending = Some((true, false));
        let open = Action::Open(Screen::Stats);
        // A campaign's end has the four buttons of the original.
        menu.open(Screen::End);
        let plain = skin.widgets(&menu);
        assert!(plain.len() == 4 && plain.iter().all(|w| w.action != open));
        // Any other has a fifth, and none lies over another.
        menu.stats = Some(report(8));
        let five = skin.widgets(&menu);
        assert_eq!(five.len(), 5);
        assert!(five.windows(2).all(|w| {
            let (a, b) = (w[0].rect.y.min(w[1].rect.y), w[0].rect.y.max(w[1].rect.y));
            b - a >= 27
        }));
        menu.activate(open).unwrap();
        assert_eq!(menu.screen, Screen::Stats);
        let page = skin.render(&menu);
        // The page is whole: nothing of the map shows through.
        assert!(page.rgba.chunks(4).all(|p| p[3] == 255));
        menu.activate(Action::Back).unwrap();
        assert_eq!(menu.screen, Screen::End);
        // Every header keeps to the two lines over its numbers.
        for language in crate::lang::Language::ALL {
            for (columns, x) in [(&WAR[..], WAR_X), (&ECONOMY[..], ECONOMY_X)] {
                let width = (RIGHT - x) / columns.len() as i32 - 4;
                for (name, ..) in columns {
                    let text = crate::lang::t_in(language, name);
                    let lines = skin.small.wrap(text, width as usize);
                    assert!(lines.len() <= 2, "{language:?}: {lines:?}");
                }
            }
        }
        // What the ranking says stands whole beside the first title.
        menu.open(Screen::Stats);
        menu.net.counted = Some(crate::net::ranking::Change {
            ladder: crate::net::ranking::Ladder::Duel,
            points: 1216,
            change: 16,
        });
        let texts = menu.texts(&skin.locale);
        let said = texts.iter().find(|t| t.text.contains("(+16)")).unwrap();
        for language in crate::lang::Language::ALL {
            let text = crate::lang::t_in(language, "Classifica: {} ({})").replace("{}", "1216");
            assert!(skin.small.measure(&text) as i32 <= said.rect.w, "{text}");
        }
        let _ = std::fs::remove_dir_all(&root);
    }
}
