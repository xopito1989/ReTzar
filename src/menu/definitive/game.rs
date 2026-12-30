//! The pages that open over a game: the settings and the saves of its menu,
//! and the statistics at its end. They are windows smaller than the screen
//! ([`Stage::over`]), which the player may drag, with the game around them.
use super::super::stats::{RESOURCES, groups, places};
use super::*;
use crate::{gameplay::tally::TallyRow, lang::fill};

/// The pictures of these pages, drawn for them (`tools/icons.js`).
pub(super) const ICONS: [(&str, &[u8]); 14] = [
    (
        "actualizar",
        include_bytes!("../../../assets/icons/actualizar.png"),
    ),
    ("audio", include_bytes!("../../../assets/icons/audio.png")),
    ("corona", include_bytes!("../../../assets/icons/corona.png")),
    (
        "estrella",
        include_bytes!("../../../assets/icons/estrella.png"),
    ),
    (
        "graficos",
        include_bytes!("../../../assets/icons/graficos.png"),
    ),
    (
        "jugadores",
        include_bytes!("../../../assets/icons/jugadores.png"),
    ),
    ("mapa", include_bytes!("../../../assets/icons/mapa.png")),
    ("media", include_bytes!("../../../assets/icons/media.png")),
    (
        "monedas",
        include_bytes!("../../../assets/icons/monedas.png"),
    ),
    (
        "pantalla",
        include_bytes!("../../../assets/icons/pantalla.png"),
    ),
    (
        "partida",
        include_bytes!("../../../assets/icons/partida.png"),
    ),
    ("reloj", include_bytes!("../../../assets/icons/reloj.png")),
    ("teclas", include_bytes!("../../../assets/icons/teclas.png")),
    // The Tzar's crown, that of the game's own icon.
    ("tzar", include_bytes!("../../../assets/icons/tzar.png")),
];
/// The picture of a tab of the settings.
pub(super) fn tab_icon(tab: SettingsTab) -> &'static str {
    match tab {
        SettingsTab::Audio => "audio",
        SettingsTab::Game => "partida",
        SettingsTab::Display => "pantalla",
        SettingsTab::Graphics => "graficos",
        SettingsTab::Keys => "teclas",
    }
}

const GOLD: [u8; 3] = [214, 158, 62];
const EDGE_GOLD: [u8; 3] = [150, 112, 56];

/// How far the title stands out of a panel.
const TITLE_OUT: i32 = 44;
/// The panel of the settings, the column of its tabs, and its rows.
const OPTIONS: Rect = r(170, 74, 1580, 966);
const TABS: Rect = r(222, 168, 330, 92);
const TAB_STEP: i32 = 104;
const ROWS: Rect = r(600, 236, 1096, 606);
/// Where the controls begin in a row, and in the original's.
const CONTROLS: i32 = 470;
const OLD_CONTROLS: i32 = 420;
const OLD: Rect = r(90, 80, 650, 414);
/// How much taller than the original's the rows may be.
const TALLEST: f32 = 1.75;

/// The panel of the saves, the list on it and the height of its rows.
const SAVES: Rect = r(420, 150, 1080, 780);
const LIST: Rect = r(476, 314, 916, SAVE_ROWS as i32 * SAVE_STEP);
const SAVE_STEP: i32 = 48;

/// The panel of the statistics, and its tables from edge to edge.
const STATS: Rect = r(90, 74, 1740, 966);
const LEFT: i32 = 142;
const RIGHT: i32 = 1778;
/// Where the numbers of the two tables begin.
const WAR_X: i32 = 640;
const ECONOMY_X: i32 = 420;
/// A column of the economy with a header of its own.
const WIDE: i32 = 98;
/// The icons of the resources beside their numbers.
const RESOURCE: i32 = 24;
const FACTS_Y: i32 = 146;
const TABLES_Y: i32 = 216;
const TABLES_FOOT: i32 = 932;
/// The title of a table and the names of its columns.
const TITLE_H: i32 = 38;
const HEAD_H: i32 = 50;
const GAP: i32 = 14;

/// The window of a screen: its panel and the title that stands out above.
pub(super) fn window(menu: &Menu) -> Rect {
    let a = match menu.screen {
        Screen::Resign | Screen::Surrender | Screen::End => return dialogs::window(menu).1,
        Screen::Stats => STATS,
        Screen::Save | Screen::Load => SAVES,
        _ => OPTIONS,
    };
    r(a.x, a.y - TITLE_OUT, a.w, a.h + TITLE_OUT)
}

impl Page {
    /// A page over the game: its panel, with the title on the upper edge.
    fn over(panel: Rect, title: String, widgets: Vec<Widget>) -> Self {
        let mut p = Self::new("opciones", widgets);
        p.over = Some(panel);
        let plate = r(panel.x + panel.w / 2 - 330, panel.y - TITLE_OUT, 660, 92);
        p.mark(plate, Mark::Plate);
        p.head(plate, title, 40., Centre);
        p
    }
    fn mark(&mut self, a: Rect, mark: Mark) {
        self.marks.push((a, mark));
    }
}

impl MenuSkin {
    /// The settings opened from the menu of a game: the tabs in a column,
    /// the rows of the one open beside them.
    pub(super) fn game_options_page(&self, menu: &Menu, widgets: Vec<Widget>) -> Page {
        let mut p = Page::over(OPTIONS, self.locale.label("mainscr", "pref"), widgets);
        let keys = menu.tab == SettingsTab::Keys;
        // As tall as the rows of the tab let them be.
        let foot = p.widgets.iter().filter(|w| {
            !matches!(
                w.action,
                Action::Tab(_) | Action::Defaults | Action::Back | Action::Apply
            ) && !matches!(
                w.style,
                Style::Hidden | Style::HelpBall(_) | Style::DropItem
            )
        });
        let foot = foot.map(|w| w.rect.y + w.rect.h).max().unwrap_or(OLD.y);
        let tall = (ROWS.h as f32 / (foot - OLD.y).max(1) as f32).min(TALLEST);
        let x = |v: i32| {
            let (from, to) = if keys {
                ([OLD.x, OLD.x + OLD.w], [0, ROWS.w])
            } else if v < OLD_CONTROLS {
                ([OLD.x, OLD_CONTROLS], [0, CONTROLS])
            } else {
                ([OLD_CONTROLS, OLD.x + OLD.w], [CONTROLS, ROWS.w])
            };
            let k = (to[1] - to[0]) as f32 / (from[1] - from[0]) as f32;
            ROWS.x + to[0] + ((v - from[0]) as f32 * k).round() as i32
        };
        let y = |v: i32| ROWS.y + ((v - OLD.y) as f32 * tall).round() as i32;
        let mut odd = false;
        let mut bands = Vec::new();
        for w in &mut p.widgets {
            let a = w.rect;
            w.rect = match w.action {
                _ if matches!(w.style, Style::HelpBall(_) | Style::Hidden) => continue,
                Action::Tab(tab) => {
                    let i = SettingsTab::ALL.iter().position(|&t| t == tab).unwrap_or(0) as i32;
                    r(TABS.x, TABS.y + i * TAB_STEP, TABS.w, TABS.h)
                }
                Action::Defaults => r(TABS.x, 934, TABS.w, 66),
                Action::Back => r(976, 934, 344, 66),
                Action::Apply => r(1352, 934, 344, 66),
                _ => {
                    let mut to = r(x(a.x), y(a.y), x(a.x + a.w) - x(a.x), y(a.y + a.h) - y(a.y));
                    match &mut w.style {
                        Style::Switch => to.w = to.w.min(116),
                        Style::Row { band, .. } => {
                            *band = x(a.x + *band) - to.x;
                            odd = !odd;
                            if odd || keys {
                                bands.push(Rect { w: *band, ..to });
                            }
                        }
                        Style::Heading => odd = false,
                        // One under another, they keep apart.
                        Style::Segment | Style::KeyBox | Style::Edit | Style::Field => {
                            let less = (to.h / 10).max(2);
                            to = r(to.x, to.y + less, to.w, to.h - 2 * less);
                        }
                        _ => {}
                    }
                    to
                }
            };
        }
        // The column of the tabs, and the line that parts it from the rows.
        p.mark(
            r(TABS.x - 14, 152, TABS.w + 28, 762),
            Mark::Fill([0, 0, 0], 0.32),
        );
        p.mark(
            r(TABS.x + TABS.w + 14, 152, 2, 762),
            Mark::Fill(EDGE_GOLD, 0.7),
        );
        for a in bands {
            p.mark(a, Mark::Fill(GOLD, if keys { 0.03 } else { 0.07 }));
        }
        p.mark(r(ROWS.x, 158, 52, 52), Mark::Icon(tab_icon(menu.tab)));
        p.head(r(ROWS.x + 70, 158, 700, 52), t(menu.tab.title()), 36., Left);
        p.mark(r(ROWS.x, 218, ROWS.w, 2), Mark::Fill(EDGE_GOLD, 0.8));
        let strip = r(ROWS.x, 852, ROWS.w, 66);
        p.notice = strip;
        p.mark(strip, Mark::Groove);
        let hint = self.settings_hint(menu, &p.widgets);
        let lines = wrap(Body, 23., &hint, (strip.w - 36) as f32);
        let n = lines.len().min(2) as i32;
        p.lines(
            r(
                strip.x + 18,
                strip.y + (strip.h - 28 * n) / 2,
                strip.w - 36,
                28 * n,
            ),
            &hint,
            23.,
            28,
            TEXT,
        );
        p
    }

    /// The saves of the game's menu, to load one or to write one.
    pub(super) fn saves_page(&self, menu: &Menu, widgets: Vec<Widget>) -> Page {
        let load = menu.screen == Screen::Load;
        // As the buttons that open them.
        let title = if load { "load" } else { "save" };
        let mut p = Page::over(SAVES, self.locale.label("menu", title), widgets);
        p.notice = r(LIST.x, 854, 968, 34);
        p.mark(
            r(LIST.x - 4, LIST.y - 4, LIST.w + 8, LIST.h + 8),
            Mark::Groove,
        );
        for w in &mut p.widgets {
            if w.style == Style::Name {
                w.rect = r(LIST.x, 236, 880, 54);
            }
        }
        p.place(r(904, 238, 452, 50), |a| matches!(a, Action::LoadType(_)));
        p.place(r(LIST.x, 230, 400, 66), |a| *a == Action::KeepReplay);
        p.rows(LIST, SAVE_STEP, |w| w.style == Style::Item);
        p.areas.push((ScrollTarget::List, LIST));
        let total = menu.listed_saves().len();
        p.bar(
            ScrollTarget::List,
            r(LIST.x + LIST.w + 18, LIST.y, BAR, LIST.h),
            total + usize::from(!load),
            SAVE_ROWS,
            menu.scroll.max(0) as usize,
        );
        if load && total == 0 {
            p.label(LIST, t("Non c'è niente da caricare qui"), 28., SOFT, Centre);
        }
        let button = |i: i32| r(LIST.x + i * 328, 774, 308, 66);
        p.place(button(0), |a| {
            matches!(a, Action::LoadSlot | Action::SaveSlot)
        });
        p.place(button(1), |a| *a == Action::DeleteSlot);
        p.place(button(2), |a| *a == Action::Back);
        p
    }

    /// The colour of a kingdom, light enough to be seen on the panel.
    fn kingdom_ink(&self, row: &TallyRow) -> [u8; 3] {
        let bars = &self.art["COMMON/COLOR BARS"];
        let a = column(bars, 8, i32::from(row.color.max(1)) - 1);
        let at = ((a.y + a.h / 2) as usize * bars.width as usize + (a.x + a.w / 2) as usize) * 4;
        let c = bars
            .rgba
            .get(at..at + 3)
            .map_or([200; 3], |c| [c[0], c[1], c[2]]);
        // A dark blue weighs little to the eye, however full.
        let seen = (c[0] as u32 * 3 + c[1] as u32 * 6 + c[2] as u32) / 10;
        let white = 90u32.saturating_sub(seen);
        c.map(|v| (v as u32 + (255 - v as u32) * white / 200) as u8)
    }

    /// The statistics of the game that ended: its facts, and a table of the
    /// war over one of the economy, with a bar under every number.
    pub(super) fn stats_page(&self, menu: &Menu, widgets: Vec<Widget>) -> Page {
        let title = t("STATISTICHE DELLA PARTITA").to_owned();
        let mut p = Page::over(STATS, title, widgets);
        p.place(r(790, 946, 340, 66), |a| *a == Action::Back);
        let Some(report) = &menu.stats else {
            return p;
        };
        let mut facts: Vec<_> = menu
            .stats_facts(report, grouped)
            .into_iter()
            .map(|(icon, text)| (icon, text, TEXT))
            .collect();
        // What the game did to the points in the ranking.
        if let Some(c) = &menu.net.counted {
            let text = fill(
                "Classifica: {} ({})",
                &[&c.points, &format!("{:+}", c.change)],
            );
            facts.push(("corona", text, if c.change < 0 { RED } else { GREEN }));
        }
        // Each as wide as its text asks, all of them from edge to edge.
        let n = facts.len() as i32;
        const AROUND: f32 = 70.;
        let long: Vec<f32> = (facts.iter())
            .map(|(_, text, _)| measure(Body, 24., text) + 4.)
            .collect();
        let all: f32 = long.iter().sum();
        let room = (RIGHT - LEFT - (n - 1) * 12) as f32 - AROUND * n as f32;
        let small = (room / all).min(1.);
        let spare = (room - all * small) / n as f32;
        let mut x = LEFT as f32;
        for ((icon, text, ink), long) in facts.into_iter().zip(long) {
            let width = long * small + AROUND + spare;
            let a = r(x as i32, FACTS_Y, width as i32, 52);
            x += width + 12.;
            p.mark(a, Mark::Groove);
            p.mark(r(a.x + 12, a.y + 8, 36, 36), Mark::Icon(icon));
            p.label(
                r(a.x + 58, a.y, a.w - 62, a.h),
                text,
                24. * small,
                ink,
                Left,
            );
        }
        let in_team = |k: &TallyRow| (1..=crate::world::TEAMS).contains(&k.team);
        let teams = report.rows.iter().any(in_team);
        let economy = &super::super::stats::ECONOMY;
        let tipped = economy.iter().filter(|c| c.resource.is_some()).count();
        let mvp = crate::gameplay::mvp::mvp(report).map(|(best, _)| best);
        // Few kingdoms take taller rows, up to a point.
        let rows = report.rows.len().max(1) as i32;
        let half = (TABLES_FOOT - TABLES_Y - GAP) / 2;
        let step = ((half - TITLE_H - HEAD_H) / rows).min(70);
        let table = TITLE_H + HEAD_H + rows * step;
        // What is left over goes above, between and below them.
        let spare = (TABLES_FOOT - TABLES_Y - GAP - 2 * table) / 3;
        let first = TABLES_Y + spare;
        for (y, x, icon, title, columns) in [
            (
                first,
                WAR_X,
                "partida",
                "STATISTICHE MILITARI",
                &super::super::stats::WAR[..],
            ),
            (
                first + table + GAP + spare,
                ECONOMY_X,
                "monedas",
                "ECONOMIA",
                &super::super::stats::ECONOMY[..],
            ),
        ] {
            let all = r(LEFT, y, RIGHT - LEFT, table);
            p.mark(all, Mark::Fill([0, 0, 0], 0.4));
            p.mark(r(all.x, all.y, all.w, TITLE_H), Mark::Fill(GOLD, 0.16));
            p.mark(r(all.x + 10, y + 3, 32, 32), Mark::Icon(icon));
            p.head(r(all.x + 54, y, 900, TITLE_H), t(title), 27., Left);
            let names = y + TITLE_H;
            let top = names + HEAD_H;
            for (k, row) in report.rows.iter().enumerate() {
                let a = r(LEFT, top + k as i32 * step, RIGHT - LEFT, step);
                if k % 2 == 0 {
                    p.mark(a, Mark::Fill(GOLD, 0.06));
                }
                p.mark(
                    r(a.x, a.y + 2, 8, a.h - 4),
                    Mark::Fill(self.kingdom_ink(row), 1.),
                );
                let mut at = a.x + 20;
                if in_team(row) {
                    let side = (step - 6).min(26);
                    let to = r(at, a.y + (step - side) / 2, side, side);
                    p.mark(to, Mark::Team(row.team - 1));
                }
                // The names begin at one place, with a team or without.
                at += i32::from(teams) * 36;
                if let Some(race) = row.civilization.filter(|_| x == WAR_X) {
                    let side = (step - 6).min(30);
                    let to = r(at, a.y + (step - side) / 2, side, side);
                    p.mark(to, Mark::Race(race));
                    let tips = p.widgets.iter_mut().filter(|w| w.style == Style::Tip);
                    // Theirs come after those of the resources.
                    if let Some(w) = tips.skip(tipped + k).next() {
                        w.rect = Rect { w: 30, ..to };
                    }
                    at += 38;
                }
                let won = row.won == Some(true);
                let end = if x == WAR_X { x - 126 } else { x };
                let best = mvp == Some(k);
                let crown = i32::from(best) * 42;
                let ink = if won { LIGHT } else { TEXT };
                // Rows with room say the civilization in words too.
                let race = (row.civilization).filter(|_| x == WAR_X && step >= 52);
                let tall = if race.is_some() { step - 24 } else { step };
                let to = r(at, a.y, end - at - crown - 10, tall);
                if let Some(race) = race {
                    let name = super::super::stats::race_name(race);
                    let to = r(at, a.y + step - 30, to.w, 24);
                    p.label(to, name, 19., SOFT, Left);
                }
                // The one text that no language changes: a player's name.
                p.label(to, row.name.clone(), 26., ink, Left);
                if best {
                    let used = measure(Body, 26., &row.name).min(to.w as f32) as i32;
                    p.mark(
                        r(at + used + 8, a.y + (tall - 32) / 2, 32, 32),
                        Mark::Icon("tzar"),
                    );
                }
                if x == WAR_X {
                    let (text, ink) = match row.won {
                        Some(true) => ("Vittoria", GREEN),
                        Some(false) => ("Sconfitta", RED),
                        None => ("In gioco", TEXT),
                    };
                    p.label(r(end, a.y, 118, step), t(text), 22., ink, Left);
                }
            }
            let at = places(columns, x, RIGHT, WIDE);
            for (first, n) in groups(columns) {
                let x = at[first].0;
                let width: i32 = at[first..first + n].iter().map(|a| a.1).sum();
                p.mark(
                    r(x, names + 6, 1, table - TITLE_H - 12),
                    Mark::Fill(EDGE_GOLD, 0.35),
                );
                let lines = wrap(Body, 21., t(columns[first].name), (width - 12) as f32);
                let n = lines.len().min(2) as i32;
                for (l, line) in lines.into_iter().take(2).enumerate() {
                    let y = names + (HEAD_H - 22 * n) / 2 + 22 * l as i32;
                    p.label(r(x + 6, y, width - 12, 22), line, 21., SOFT, Centre);
                }
            }
            for (column, (x, width)) in columns.iter().zip(at) {
                let best = column.best(report);
                let tight = column.resource.is_some();
                let edge = if tight { 5 } else { 18 };
                if let Some((_, tip)) = column.resource {
                    let is = |w: &&mut Widget| w.style == Style::Tip && w.label == t(tip);
                    if let Some(w) = p.widgets.iter_mut().find(is) {
                        w.rect = r(x, top, width, rows * step);
                    }
                }
                for (k, row) in report.rows.iter().enumerate() {
                    let n = column.value(report, row);
                    let y = top + k as i32 * step;
                    let ink = match n {
                        None | Some(0) => FAINT,
                        Some(n) if column.prize && n == best => LIGHT,
                        _ => TEXT,
                    };
                    let text = n.map_or("–".into(), grouped);
                    if let Some((kind, _)) = column.resource {
                        // The icon and its number stand in the middle as one.
                        let room = width - 2 * edge - RESOURCE - 4;
                        let long = (measure(Body, 20., &text).ceil() as i32 + 2).min(room);
                        let x = x + (width - RESOURCE - 4 - long) / 2;
                        let icon = r(x, y + (step - 5 - RESOURCE) / 2, RESOURCE, RESOURCE);
                        p.mark(icon, Mark::Resource(kind));
                        let to = r(x + RESOURCE + 4, y, long, step - 5);
                        p.label(to, text, 20., ink, Left);
                    } else {
                        let to = r(x + 6, y, width - 12, step - 5);
                        p.label(to, text, 24., ink, Centre);
                    }
                    let bar = r(x + edge, y + step - 7, width - 2 * edge, 4);
                    p.mark(bar, Mark::Fill([255, 236, 196], 0.08));
                    if let Some(n) = n.filter(|&n| n > 0) {
                        let long = (bar.w as f64 * n as f64 / best as f64).round() as i32;
                        let c = self.kingdom_ink(row);
                        p.mark(
                            Rect {
                                w: long.max(2),
                                ..bar
                            },
                            Mark::Fill(c, 0.9),
                        );
                    }
                }
            }
        }
        p
    }

    /// What a page over the game lays under its texts.
    pub(super) fn draw_mark(&self, hd: &Definitive, p: &mut Painter, a: Rect, mark: &Mark) {
        match *mark {
            Mark::Fill(c, alpha) => p.fill(a, c, alpha),
            Mark::Groove => p.groove(a, false),
            Mark::Plate => {
                let name = "boton_principal";
                p.plate(name, &hd.pictures[name], 60, a, Light::Plain);
            }
            Mark::Icon(name) => p.picture(name, &hd.pictures[name], a, Light::Plain),
            Mark::Team(frame) => {
                let from = column(&self.art["COMMON/TEAMS"], 5, frame.into());
                self.old(p, "COMMON/TEAMS", from, a, Light::Plain);
            }
            Mark::Resource(kind) => {
                let key = RESOURCES[kind];
                if let Some(b) = self.art.get(key) {
                    // Whole and as wide or as tall as its place.
                    let (w, h) = (b.width as i32, b.height as i32);
                    let side = w.max(h);
                    let (tw, th) = (a.w * w / side, a.h * h / side);
                    let to = r(a.x + (a.w - tw) / 2, a.y + (a.h - th) / 2, tw, th);
                    self.old(p, key, super::super::whole(b), to, Light::Plain);
                }
            }
            Mark::Race(race) => {
                let name = ["raza_0", "raza_1", "raza_2"][usize::from(race.min(2))];
                if let Some(b) = hd.pictures.get(name) {
                    p.picture(name, b, a, Light::Plain);
                } else if let Some(b) = self.art.get("D_DIPLOMACY/RACE") {
                    let from = column(b, b.height as i32 / b.width as i32, race.into());
                    self.old(p, "D_DIPLOMACY/RACE", from, a, Light::Plain);
                }
            }
        }
    }
}

/// A number with its thousands apart.
fn grouped(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push('.');
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_numbers_are_read_by_thousands() {
        for (n, text) in [
            (0, "0"),
            (999, "999"),
            (1000, "1.000"),
            (1_234_567, "1.234.567"),
        ] {
            assert_eq!(grouped(n), text);
        }
    }

    /// Both pages: each control whole and in its place.
    /// With `RETZAR_PICTURES` and `RETZAR_PICTURES_HD` (the folder of the
    /// pictures) they are kept as pictures.
    #[test]
    #[ignore = "Requires the game data (TZAR_DATA_ROOT: the installation or ReTzar.dat)"]
    fn the_pages_over_a_game_have_every_control() {
        let root = std::env::temp_dir().join(format!("retzar-hd-game-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let language = Language::Spanish.index();
        let settings = format!("{{\"language\": {language}}}");
        std::fs::write(root.join("settings.json"), settings).unwrap();
        let assets = GameAssets::open(crate::vfs::test_root()).unwrap();
        let mut menu = Menu::new(crate::vfs::test_root(), &root).unwrap();
        menu.definitive = true;
        menu.selection = Some(super::super::super::Selection::Random { side: 128, seed: 7 });
        let mut skin = MenuSkin::load(&assets).unwrap();
        let folder = std::env::var_os("RETZAR_PICTURES_HD").map(PathBuf::from);
        if let Some(folder) = &folder {
            skin.definitive = Some(Arc::new(Definitive::load(folder, assets.clone()).unwrap()));
        }
        let draw = |menu: &Menu, name: String| {
            if let (Some(hd), Some(to)) = (&skin.definitive, std::env::var_os("RETZAR_PICTURES")) {
                let stage = Stage {
                    width: 1920,
                    height: 1080,
                };
                let b = skin.render_definitive(hd, menu, stage);
                std::fs::write(Path::new(&to).join(name), b.to_png().unwrap()).unwrap();
            }
        };
        for tab in SettingsTab::ALL {
            menu.return_options = Screen::Pause;
            menu.open(Screen::Options);
            menu.return_options = Screen::Pause;
            assert!(menu.in_game() && menu.shows_definitive());
            menu.activate(Action::Tab(tab)).unwrap();
            super::super::tests::check(&skin, &menu);
            draw(&menu, format!("partida-{tab:?}.png"));
        }
        // It is dragged whole, fifty pixels at least in sight, and opens
        // centred again; the original page stays where it was.
        let screen = r(-240, -135, 2400, 1350);
        let a = skin.drag_rect(&menu).unwrap();
        assert!(menu.drag_dialog((a.x + 60, a.y - 30), (a.w, a.h), screen));
        assert_eq!(menu.canvas_shift(), (60, -30));
        assert!(menu.drag_dialog((9000, a.y), (a.w, a.h), screen));
        assert_eq!(skin.drag_rect(&menu).unwrap().x, 2160 - 50);
        menu.definitive = false;
        assert!(skin.drag_rect(&menu).is_none() && menu.canvas_shift() == (0, 0));
        menu.definitive = true;
        menu.open(Screen::Pause);
        menu.open(Screen::Options);
        assert_eq!(menu.canvas_shift(), (0, 0));
        for (screen, kind) in [(Screen::Save, 0), (Screen::Load, 0), (Screen::Load, 2)] {
            menu.open(Screen::Pause);
            menu.open(screen);
            menu.load_type = kind;
            assert!(menu.page_over_game().is_some());
            super::super::tests::check(&skin, &menu);
            draw(&menu, format!("partida-{screen:?}-{kind}.png"));
        }
        for n in [2, 5, 8] {
            menu.stats = Some(super::super::super::stats::tests::report(n));
            menu.open(Screen::Stats);
            assert!(menu.shows_definitive());
            super::super::tests::check(&skin, &menu);
            let page = skin.page(&menu);
            for (a, _) in &page.marks {
                assert!(a.y + a.h <= 940, "{n}: {a:?}");
            }
            draw(&menu, format!("partida-stats-{n}.png"));
        }
        // The windows that ask and the end, each a picture of its own.
        menu.windows = true;
        for screen in [Screen::Resign, Screen::Surrender] {
            menu.open(Screen::Pause);
            menu.open(screen);
            super::super::tests::check(&skin, &menu);
            draw(&menu, format!("ventana-{screen:?}.png"));
            assert!(skin.drag_rect(&menu).is_some());
        }
        for (won, stats, replay, text, name) in [
            (true, true, true, "", "ganado"),
            (false, true, true, "", "derrotado"),
            (true, false, false, "", "ganado-4"),
            (
                false,
                false,
                false,
                "El reino ha caído. Vuelve a intentarlo.",
                "derrotado-texto",
            ),
        ] {
            menu.ending = Some((won, false));
            menu.stats = stats.then(|| super::super::super::stats::tests::report(2));
            menu.recorded = replay;
            menu.ending_text = text.into();
            menu.open(Screen::End);
            super::super::tests::check(&skin, &menu);
            // Both offer to load a game, as their pictures do.
            let widgets = skin.widgets(&menu);
            assert!(
                widgets
                    .iter()
                    .any(|w| w.enabled && w.action == Action::Open(Screen::Load)),
                "{name}"
            );
            draw(&menu, format!("ventana-{name}.png"));
        }
        menu.spectated = Some("Azul".into());
        draw(&menu, "ventana-espectador.png".into());
        menu.spectated = None;
        menu.ending = None;
        menu.ending_text = String::new();
        menu.stats = Some(super::super::super::stats::tests::report(3));
        // A folder of pictures from before them leaves the original's.
        menu.windows = false;
        assert!(!menu.shows_definitive());
        // From the menus, with no game under them, the same pages are as
        // large as the menus', where the pointer looks for their controls.
        menu.selection = None;
        if let Some(hd) = &skin.definitive {
            let stage = Stage {
                width: 1920,
                height: 1080,
            };
            for (screen, button) in [
                (Screen::Save, Action::SaveSlot),
                (Screen::Stats, Action::Back),
            ] {
                menu.open(screen);
                assert!(menu.shows_definitive() && !menu.over_map());
                let b = skin.render_definitive(hd, &menu, stage);
                assert_eq!(b.rgba[3], 255, "{screen:?}: the ground of the menus");
                let widgets = skin.widgets(&menu);
                let i = widgets.iter().position(|w| w.action == button).unwrap();
                menu.hover = Some(i);
                let lit = skin.render_definitive(hd, &menu, stage);
                menu.hover = None;
                // Only its own place lights up under the pointer.
                let a = widgets[i].rect;
                let changed = (0..1920 * 1080).filter(|p| {
                    let at = p * 4..p * 4 + 4;
                    b.rgba[at.clone()] != lit.rgba[at]
                });
                let mut seen = 0;
                for p in changed {
                    let (x, y) = ((p % 1920) as i32, (p / 1920) as i32);
                    seen += 1;
                    assert!((a.x - 9..a.x + a.w + 9).contains(&x), "{screen:?} {x}");
                    assert!((a.y - 9..a.y + a.h + 9).contains(&y), "{screen:?} {y}");
                }
                assert!(seen > 100);
            }
        }
        let _ = std::fs::remove_dir_all(&root);
    }
}
