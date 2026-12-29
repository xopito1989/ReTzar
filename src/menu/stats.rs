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

/// A column of a table.
pub(super) struct Column {
    /// Its header. Columns of resources that stand together share one.
    pub name: &'static str,
    value: fn(&TallyRow) -> u64,
    /// Whether the highest number is worth showing (not so for the losses).
    pub prize: bool,
    /// What it counts and of which resource, by its icon and by its name when
    /// the pointer is over it.
    pub resource: Option<(usize, &'static str)>,
    /// Counted since version 21: unknown in the games of older ones.
    fresh: bool,
}
impl Column {
    const fn new(name: &'static str, value: fn(&TallyRow) -> u64, prize: bool) -> Self {
        Self {
            name,
            value,
            prize,
            resource: None,
            fresh: false,
        }
    }
    const fn of(
        name: &'static str,
        resource: usize,
        tip: &'static str,
        value: fn(&TallyRow) -> u64,
    ) -> Self {
        Self {
            resource: Some((resource, tip)),
            ..Self::new(name, value, true)
        }
    }
    const fn fresh(self) -> Self {
        Self {
            fresh: true,
            ..self
        }
    }
    /// The number of a kingdom, when it was counted.
    pub fn value(&self, report: &Report, row: &TallyRow) -> Option<u64> {
        (report.full || !self.fresh).then(|| (self.value)(row))
    }
    pub fn best(&self, report: &Report) -> u64 {
        let all = report.rows.iter().filter_map(|k| self.value(report, k));
        all.max().unwrap_or(0)
    }
}
pub(super) const WAR: [Column; 9] = [
    Column::new("Punti", |k| k.score, true),
    Column::new("Danni inflitti", |k| k.tally.damage_dealt, true),
    Column::new("Danni subiti", |k| k.tally.damage_taken, false),
    Column::new("Unità create", |k| k.tally.units_created.into(), true).fresh(),
    Column::new("Unità uccise", |k| k.tally.units_killed.into(), true),
    Column::new("Unità perse", |k| k.tally.units_lost.into(), false),
    Column::new(
        "Edifici costruiti",
        |k| k.tally.buildings_built.into(),
        true,
    )
    .fresh(),
    Column::new(
        "Edifici distrutti",
        |k| k.tally.buildings_destroyed.into(),
        true,
    ),
    Column::new("Edifici persi", |k| k.tally.buildings_lost.into(), false),
];
const GATHERED: &str = "Risorse ottenute";
const SPENT: &str = "Risorse spese";
pub(super) const ECONOMY: [Column; 13] = [
    Column::new(
        "Massimo di contadini",
        |k| k.tally.max_peasants.into(),
        true,
    ),
    Column::new("Massimo di torri", |k| k.tally.max_towers.into(), true),
    Column::new("Torri di pietra", |k| k.tally.max_stone_towers.into(), true),
    Column::of(GATHERED, 0, "Oro estratto", |k| k.tally.gathered[0]),
    Column::of(GATHERED, 1, "Pietra estratta", |k| k.tally.gathered[1]),
    Column::of(GATHERED, 3, "Legna tagliata", |k| k.tally.gathered[3]),
    Column::of(GATHERED, 2, "Cibo raccolto", |k| k.tally.gathered[2]),
    Column::of(SPENT, 0, "Oro speso", |k| k.tally.spent[0]).fresh(),
    Column::of(SPENT, 1, "Pietra spesa", |k| k.tally.spent[1]).fresh(),
    Column::of(SPENT, 3, "Legna spesa", |k| k.tally.spent[3]).fresh(),
    Column::of(SPENT, 2, "Cibo speso", |k| k.tally.spent[2]).fresh(),
    Column::of("Commercio", 0, "Oro dal commercio", |k| k.tally.gold_traded),
    Column::of("Cambio", 0, "Oro dal cambio", |k| k.tally.gold_converted),
];
/// The art of the resources' icons, in the order of the game's four numbers.
pub(super) const RESOURCES: [&str; 4] = ["RES/GOLD", "RES/STONE", "RES/FOOD", "RES/WOOD"];
/// The corners of what several pictures of one size have drawn.
pub(super) fn drawn(all: &[Bitmap]) -> [Option<[u32; 2]>; 2] {
    let mut seen: [Option<[u32; 2]>; 2] = [None; 2];
    for b in all {
        for (i, _) in b.rgba.chunks(4).enumerate().filter(|(_, p)| p[3] != 0) {
            let at = [i as u32 % b.width, i as u32 / b.width];
            let ([from, to], one) = (seen, at);
            seen = [
                Some(from.map_or(one, |f| [f[0].min(at[0]), f[1].min(at[1])])),
                Some(to.map_or(one, |f| [f[0].max(at[0]), f[1].max(at[1])])),
            ];
        }
    }
    seen
}
/// Where the columns of a table begin and how wide they are, from `x` to
/// `right`: `wide` for those with a header of their own, the resources that
/// share one take what is left alike.
pub(super) fn places(columns: &[Column], x: i32, right: i32, wide: i32) -> Vec<(i32, i32)> {
    let shares = |c: &Column| columns.iter().filter(|o| o.name == c.name).count() > 1;
    let narrow = columns.iter().filter(|c| shares(c)).count() as i32;
    let own = columns.len() as i32 - narrow;
    let wide = if narrow == 0 { (right - x) / own } else { wide };
    let less = if narrow == 0 {
        0
    } else {
        (right - x - wide * own) / narrow
    };
    let mut at = x;
    columns
        .iter()
        .map(|c| {
            let w = if shares(c) { less } else { wide };
            at += w;
            (at - w, w)
        })
        .collect()
}
/// The columns under each header: the first, and how many.
pub(super) fn groups(columns: &[Column]) -> Vec<(usize, usize)> {
    let mut out: Vec<(usize, usize)> = Vec::new();
    for (i, c) in columns.iter().enumerate() {
        match out.last_mut() {
            Some((first, n)) if columns[*first].name == c.name => *n += 1,
            _ => out.push((i, 1)),
        }
    }
    out
}
/// The name of a civilization of [`TallyRow::civilization`].
pub(super) fn race_name(race: u8) -> &'static str {
    t(["Europea", "Araba", "Asiatica"][usize::from(race.min(2))])
}

/// Edges of the tables, and where their numbers begin.
const LEFT: i32 = 52;
/// The kingdoms' civilizations, in the table of the war.
const RACE_X: i32 = LEFT + 36;
const RIGHT: i32 = 772;
const WAR_X: i32 = 282;
const ECONOMY_X: i32 = 180;
/// A column of the economy with a header of its own.
const WIDE: i32 = 62;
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
    let at = places(columns, x, RIGHT, WIDE);
    for (first, n) in groups(columns) {
        // Over the icons there is one line.
        let one = columns[first].resource.is_some();
        let width: i32 = at[first..first + n].iter().map(|a| a.1).sum();
        out.push(Text {
            rect: r(
                at[first].0 + 2,
                y + HEAD,
                width - 4,
                if one { 14 } else { 30 },
            ),
            text: t(columns[first].name).into(),
            face: Face::Small,
            color: color::GOLD,
            centered: true,
        });
    }
    for (column, (x, width)) in columns.iter().zip(at) {
        let best = column.best(report);
        for (k, row) in report.rows.iter().enumerate() {
            let n = column.value(report, row);
            out.push(Text {
                rect: r(x + 1, y + ROWS + k as i32 * STEP, width - 2, 16),
                text: n.map_or("–".into(), |n| n.to_string()),
                face: Face::Small,
                color: if column.prize && n.is_some_and(|n| n > 0 && n == best) {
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
        let real = &clock(report.time_ms);
        let mut facts = match report.clock_ms {
            Some(own) => vec![
                ("reloj", fill("Tempo reale: {}", &[real])),
                ("reloj", fill("Tempo della partita: {}", &[&clock(own)])),
            ],
            None => vec![("reloj", fill("Durata: {}", &[real]))],
        };
        facts.extend([
            ("jugadores", fill("Giocatori: {}", &[&players])),
            ("estrella", fill("Punti totali: {}", &[&number(total)])),
            (
                "media",
                fill("Punti medi: {}", &[&number(total / players.max(1) as u64)]),
            ),
        ]);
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
        // What each icon stands for: over its whole column, and over the
        // civilization of each kingdom.
        let Some(report) = &self.stats else { return };
        let rows = report.rows.len() as i32;
        let mut tip = |rect, text: &str| {
            let w = c.add(rect, text.into(), super::Action::Inert, Style::Tip);
            (w.enabled, w.hint) = (false, Some("TIP"));
        };
        for (column, (x, w)) in (ECONOMY.iter()).zip(places(&ECONOMY, ECONOMY_X, RIGHT, WIDE)) {
            if let Some((_, name)) = column.resource {
                let tall = ROWS - HEAD + rows * STEP;
                tip(r(x, ECONOMY_Y + HEAD, w, tall), t(name));
            }
        }
        for (k, row) in report.rows.iter().enumerate() {
            if let Some(race) = row.civilization {
                let y = WAR_Y + ROWS + k as i32 * STEP;
                tip(r(RACE_X, y - 2, 20, 20), race_name(race));
            }
        }
    }
    /// Whether the statistics may be opened from the game's menu: the game is
    /// over and, among several players, over for all of them.
    pub(super) fn stats_ready(&self) -> bool {
        let settled = |s: &Report| s.rows.iter().any(|k| k.won == Some(true));
        self.over && (self.stats.as_ref()).is_some_and(|s| !self.net.playing || settled(s))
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
    /// The name of what is under the pointer, beside it.
    pub(super) fn stats_tip(&self, out: &mut Bitmap, menu: &Menu, widgets: &[super::Widget]) {
        let (Some(i), Some([px, py])) = (menu.hover, menu.pointer) else {
            return;
        };
        let Some(w) = widgets.get(i).filter(|w| w.style == Style::Tip) else {
            return;
        };
        let width = self.small.measure(&w.label) as i32 + 20;
        let x = (px as i32 + 12).min(800 - width - 4);
        let a = r(x, (py as i32 + 20).min(600 - 24), width, 20);
        super::pixels(out, a, |p| p.copy_from_slice(&[0, 0, 0, 255]));
        let inner = r(a.x + 1, a.y + 1, a.w - 2, a.h - 2);
        super::pixels(out, inner, |p| p.copy_from_slice(&[0xff, 0xf3, 0xd1, 255]));
        write(&self.small, out, &w.label, a, color::BLACK, true);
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
        // Resources by their icons, over their numbers.
        let icons = |out: &mut Bitmap| {
            for (column, (x, w)) in (ECONOMY.iter()).zip(places(&ECONOMY, ECONOMY_X, RIGHT, WIDE)) {
                if let Some((kind, _)) = column.resource
                    && let Some(b) = self.art.get(RESOURCES[kind])
                {
                    let (bw, bh) = (b.width as i32, b.height as i32);
                    let to = r(x + (w - bw) / 2, ECONOMY_Y + ROWS - 3 - bh, bw, bh);
                    blit(out, b, super::whole(b), to);
                }
            }
        };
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
                let race = row.civilization.filter(|_| y < ECONOMY_Y);
                if let Some(race) = race
                    && let Some(b) = self.art.get("D_DIPLOMACY/RACE")
                {
                    let from = column(b, b.height as i32 / b.width as i32, race.into());
                    blit(out, b, from, r(RACE_X, y - 2, from.w, from.h));
                }
                let begin = LEFT + if race.is_some() { 60 } else { 40 };
                // A long name is narrowed, never cut.
                let crown = crown.as_ref().filter(|_| best == Some(k));
                let room = crown.map_or(0, |c| c.width as i32 + 4);
                let name = r(begin, y, x - begin - 4 - room, 16);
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
        icons(out);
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
            clock_ms: Some(1_435_000),
            full: true,
            rows: (1..=n)
                .map(|k| TallyRow {
                    player: k,
                    name: format!("Giocatore {k}"),
                    color: k,
                    team: 1 + k % 2,
                    won: Some(k <= n / 2),
                    score: 1000 + u64::from(k),
                    civilization: Some(k % 3),
                    tally: crate::gameplay::tally::Tally {
                        damage_dealt: 45_000 + u64::from(k),
                        gathered: [31_000, 9_500, 48_000, 27_250],
                        max_peasants: 40 + u32::from(k),
                        spent: [128_400, 9_100, 45_310, 26_000],
                        units_created: 120 + u32::from(k),
                        buildings_built: 31,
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
        // So it does with its statistics, which open from the game's menu.
        menu.stats = Some(report(2));
        menu.plain_end = true;
        let plain = skin.widgets(&menu);
        assert!(plain.len() == 4 && plain.iter().all(|w| w.action != open));
        menu.plain_end = false;
        // The menu has them all the time, grey until the game is over: then
        // they open and lead back to it.
        for (over, network, won, ready) in [
            (false, false, Some(true), false),
            (false, true, Some(true), false),
            (true, true, None, false),
            (true, true, Some(true), true),
            (true, false, None, true),
        ] {
            menu.over = over;
            menu.net.playing = network;
            for (k, row) in menu.stats.as_mut().unwrap().rows.iter_mut().enumerate() {
                row.won = if k == 0 { won } else { Some(false) };
            }
            menu.open(Screen::Pause);
            if !ready {
                menu.activate(open.clone()).unwrap();
                assert_eq!(menu.screen, Screen::Pause);
            }
            let all = skin.widgets(&menu);
            let one: Vec<_> = all.iter().filter(|w| w.action == open).collect();
            assert!(one.len() == 1 && one[0].enabled == ready);
            assert_eq!(one[0].label, "ESTADÍSTICAS");
            // In the first slot, over the others, which stay where they were.
            let top = |w: &&super::super::Widget| w.rect.y;
            assert!(
                all.iter()
                    .filter(|w| w.action != open)
                    .all(|w| top(&w) > one[0].rect.y)
            );
        }
        menu.activate(open.clone()).unwrap();
        assert_eq!(menu.screen, Screen::Stats);
        menu.activate(Action::Back).unwrap();
        assert_eq!(menu.screen, Screen::Pause);
        menu.net.playing = false;
        menu.open(Screen::End);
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
                let at = places(columns, x, RIGHT, WIDE);
                assert!(at.last().unwrap().0 + at.last().unwrap().1 <= RIGHT);
                for (first, n) in groups(columns) {
                    let width: i32 = at[first..first + n].iter().map(|a| a.1).sum();
                    let text = crate::lang::t_in(language, columns[first].name);
                    let lines = skin.small.wrap(text, width as usize - 4);
                    let room = if columns[first].resource.is_some() {
                        1
                    } else {
                        2
                    };
                    assert!(lines.len() <= room, "{language:?}: {lines:?}");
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
