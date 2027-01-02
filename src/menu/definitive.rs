//! The high-definition menus, «Tzar Definitive Edition»: the same controls
//! as the original screens (`Menu::widgets`), laid out on a 1920×1080 page
//! over new pictures and drawn at the size of the screen's own pixels.
//!
//! The pictures are a folder beside the game ([`FOLDER`]), as they are not
//! part of the program; without it, or with the original menus chosen in the
//! settings, the screens of `MenuSkin::render` stay. Of what opens over a
//! game only the settings, the statistics and the saves have pages here ([`game`]): its
//! panels and dialogs are the original's.
use super::{
    Action, Menu, MenuSkin, NetAction, RandomOption, Rect, RoomOption, SAVE_ROWS, Screen,
    ScrollTarget, Scrollbar, SettingsTab, SetupOption, Style, Text, Widget, color, column, r,
};
use crate::{
    Result,
    assets::GameAssets,
    bitmap::Bitmap,
    invalid,
    lang::{Language, t},
    map::MapGrid,
    net::RoomMap,
    scenario::Scenario,
    terrain::{Terrain, biome_of},
};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
};

mod dialogs;
mod downloads;
mod game;
pub mod paint;
pub mod windows;
use paint::{
    Align::{self, *},
    Cache, FAINT, GREEN, Ink, LIGHT, Light, Painter, RED, SOFT, TEXT,
    Type::{self, *},
    framed, measure, wrap,
};
pub use paint::{PAGE, Stage};

/// The folder of the pictures, beside the game.
pub const FOLDER: &str = "Interfaz DE";
const BACKGROUNDS: [&str; 13] = [
    "principal",
    "un_jugador",
    "campana",
    "mapas",
    "ajustes",
    "multijugador",
    "sala",
    "cargar",
    "opciones",
    "intro",
    "carga1",
    "carga2",
    "carga3",
];
const PIECES: [&str; 9] = [
    "boton_principal",
    "boton",
    "selector",
    "flecha",
    "barra",
    "barra_arriba",
    "barra_abajo",
    "luz_roja",
    "luz_verde",
];
/// The panel of `cargar`, cut out for the dialogs.
const PANEL: Rect = r(330, 170, 1360, 760);
const EDGE: i32 = 46;
/// Side of the arrows and thumbs of the scroll bars.
const BAR: i32 = 30;
/// Where the notices are written when a screen has no line for them.
const NOTICE: Rect = r(420, 1042, 1080, 34);

type Ground = (&'static str, Stage, Arc<Bitmap>);
enum Shot {
    Waiting,
    Ready(Arc<Bitmap>),
    Missing,
}
/// The pictures, and what has been made of them.
pub struct Definitive {
    /// The large pictures as their files hold them: a dozen decoded would
    /// take a couple of hundred megabytes.
    backgrounds: BTreeMap<&'static str, Vec<u8>>,
    /// Those of the windows of a game, when the folder has them.
    windows: Option<windows::Art>,
    pictures: BTreeMap<&'static str, Bitmap>,
    cache: Cache,
    /// The last backgrounds shown, at the window's size.
    ground: Mutex<Vec<Ground>>,
    assets: GameAssets,
    /// The maps of the missions looked at, drawn aside.
    shots: Arc<Mutex<BTreeMap<String, Shot>>>,
    fresh: Arc<AtomicBool>,
}
impl Definitive {
    /// The folder of the pictures among the places where the game may lie.
    pub fn folder(places: &[PathBuf]) -> Option<PathBuf> {
        places
            .iter()
            .map(|p| p.join(FOLDER))
            .find(|p| p.join("principal.jpg").is_file())
    }
    pub fn load(folder: &Path, assets: GameAssets) -> Result<Self> {
        let file = |name: &str| {
            let path = folder.join(name);
            std::fs::read(&path).map_err(|e| invalid(format!("{}: {e}", path.display())))
        };
        let mut backgrounds = BTreeMap::new();
        for name in BACKGROUNDS {
            backgrounds.insert(name, file(&format!("{name}.jpg"))?);
        }
        // A folder from before this page has no picture of its own for it.
        let downloads = file("descargas.jpg").unwrap_or_else(|_| backgrounds["opciones"].clone());
        backgrounds.insert("descargas", downloads);
        let mut pictures = BTreeMap::new();
        for name in PIECES {
            let data = file(&format!("piezas/{name}.png"))?;
            pictures.insert(name, Bitmap::decode_picture(&data)?);
        }
        for (name, data) in game::ICONS {
            pictures.insert(name, Bitmap::decode_picture(data)?);
        }
        let map = file("mapa_aleatorio.jpg")?;
        pictures.insert("mapa_aleatorio", Bitmap::decode_picture(&map)?);
        // The panel of the dialogs is that of the page of the saves.
        let page = Bitmap::decode_picture(&backgrounds["cargar"])?;
        let k = page.width as f32 / PAGE[0] as f32;
        let [x, y, w, h] =
            [PANEL.x, PANEL.y, PANEL.w, PANEL.h].map(|v| (v as f32 * k).round() as u32);
        pictures.insert("panel", page.crop(x, y, w, h)?);
        Ok(Self {
            backgrounds,
            windows: windows::Art::load(&folder.join("ventanas")).ok(),
            pictures,
            cache: Cache::default(),
            ground: Default::default(),
            assets,
            shots: Default::default(),
            fresh: Default::default(),
        })
    }
    /// Whether the folder has the pictures of the windows of a game: one
    /// from before them leaves the original windows.
    pub fn has_windows(&self) -> bool {
        self.windows.is_some()
    }
    /// Whether it has those of a mission too: the book, the objectives, the
    /// message, the conversations and the wait for the players.
    pub fn has_stories(&self) -> bool {
        self.windows.as_ref().is_some_and(|art| art.stories())
    }
    /// Whether a picture asked for has arrived since the last call.
    pub fn fresh(&self) -> bool {
        self.fresh.swap(false, Ordering::Relaxed)
    }
    /// The map of a mission seen from above; drawn aside the first time.
    fn shot(&self, m: &Scenario) -> Option<Arc<Bitmap>> {
        let mut shots = self.shots.lock().unwrap();
        match shots.get(&m.id) {
            Some(Shot::Ready(b)) => return Some(b.clone()),
            Some(_) => return None,
            None => {}
        }
        shots.insert(m.id.clone(), Shot::Waiting);
        let (m, assets) = (m.clone(), self.assets.clone());
        let (shots, fresh) = (self.shots.clone(), self.fresh.clone());
        std::thread::spawn(move || {
            let draw = || -> Result<Bitmap> {
                let c = m.container()?;
                let grid = MapGrid::read(&c, &m.header)?;
                // Its colours alone: the coasts composed for the screen would
                // take hundreds of MB for a picture of the size of a stamp.
                let terrain = Terrain::load(&assets, &biome_of(&c.get(&m.header)?)?)?;
                terrain.minimap(&grid)
            };
            let shot = draw().map_or(Shot::Missing, |b| Shot::Ready(Arc::new(b)));
            shots.lock().unwrap().insert(m.id, shot);
            fresh.store(true, Ordering::Relaxed);
        });
        None
    }
    fn picture(&self, name: &str) -> Bitmap {
        Bitmap::decode_picture(&self.backgrounds[name]).unwrap_or_else(|_| Bitmap {
            width: 16,
            height: 9,
            rgba: [20, 18, 16, 255].repeat(16 * 9),
        })
    }
    /// A background over the whole window: the page in its place and, where
    /// the window has another shape, its colours dark around it.
    fn background(&self, name: &'static str, stage: Stage) -> Arc<Bitmap> {
        let mut ground = self.ground.lock().unwrap();
        if let Some((.., b)) = ground.iter().find(|(n, s, _)| (*n, *s) == (name, stage)) {
            return b.clone();
        }
        let mut out = framed(&self.picture(name), stage);
        for p in out.rgba.chunks_exact_mut(4) {
            p[3] = 255;
        }
        let out = Arc::new(out);
        // Those of another window size are of no more use.
        ground.retain(|(_, s, _)| *s == stage);
        if ground.len() >= 5 {
            ground.remove(0);
        }
        ground.push((name, stage, out.clone()));
        out
    }
    /// The picture of the start, over the whole window.
    pub fn intro(&self, stage: Stage) -> Bitmap {
        framed(&self.picture("intro"), stage)
    }
    /// One of the three pictures shown while a map is prepared, with its
    /// title, a piece of advice, and the groove of the bar ([`PROGRESS`]).
    pub fn loading(&self, stage: Stage, which: usize, title: &str, advice: &str) -> Bitmap {
        let name = ["carga1", "carga2", "carga3"][which % 3];
        let b = framed(&self.picture(name), stage);
        let mut p = Painter::new(b, stage, &self.cache);
        const STEPS: i32 = 40;
        for i in 0..STEPS {
            p.fill(
                r(
                    -2000,
                    800 + i * 7,
                    6000,
                    if i + 1 == STEPS { 900 } else { 7 },
                ),
                [0, 0, 0],
                0.86 * i as f32 / STEPS as f32,
            );
        }
        p.text(Head, 44., title, r(210, 896, 1500, 56), Ink::Gold, Centre);
        p.groove(
            r(
                PROGRESS.x - 5,
                PROGRESS.y - 5,
                PROGRESS.w + 10,
                PROGRESS.h + 10,
            ),
            false,
        );
        for (i, line) in wrap(Body, 25., advice, 1400.).iter().take(2).enumerate() {
            let at = r(210, 992 + 32 * i as i32, 1500, 32);
            p.text(Body, 25., line, at, TEXT, Centre);
        }
        p.out
    }
}
/// The bar of the loading screens when full, on the page.
pub const PROGRESS: Rect = r(560, 962, 800, 14);
/// Advice for the loading screens.
pub const ADVICE: [&str; 6] = [
    "I contadini senza lavoro cercano da soli qualcosa da fare vicino al magazzino appena costruito.",
    "Le mura e le torri fermano la cavalleria: porta le catapulte prima dell'assalto.",
    "I sacerdoti curano le truppe ferite: tienili dietro la prima linea.",
    "La nebbia nasconde i nemici: manda un esploratore prima dell'esercito.",
    "Ogni eroe può portare oggetti: raccogli quelli che trovi sulla mappa.",
    "Con Ctrl e un numero formi un gruppo; con il solo numero lo richiami.",
];

/// A piece of text of a page.
struct Label {
    rect: Rect,
    text: String,
    face: Type,
    size: f32,
    ink: Ink,
    align: Align,
}
/// A picture of a page.
enum View {
    /// The map of a mission.
    Mission(usize),
    /// The parchment that stands for a map still to be made.
    Random,
    /// The picture of something to download, by its hash.
    Shown(String, Arc<Bitmap>),
}
/// Something drawn under the texts of a page.
enum Mark {
    Fill([u8; 3], f32),
    Groove,
    /// The plate of a title.
    Plate,
    Icon(&'static str),
    /// The shield of a team.
    Team(u8),
    /// The game's own icon of a resource, and that of a civilization.
    Resource(usize),
    Race(u8),
}
/// A screen laid out.
struct Page {
    back: &'static str,
    widgets: Vec<Widget>,
    labels: Vec<Label>,
    bars: Vec<Scrollbar>,
    /// Where the wheel moves something other than under a bar.
    areas: Vec<(ScrollTarget, Rect)>,
    views: Vec<(Rect, View)>,
    marks: Vec<(Rect, Mark)>,
    /// The panel of a page over the game, in place of a picture behind it.
    over: Option<Rect>,
    /// A panel in front of the picture.
    panel: Option<Rect>,
    /// The window that is a picture of its own, in the place of the panel.
    window: Option<&'static str>,
    /// Where the notices are written, if not on the strip.
    notice: Rect,
    /// Where the words about the control under the pointer are written.
    strip: Option<Rect>,
}

/// The texts of the original screens in the inks of these.
fn ink(c: [u8; 3]) -> Ink {
    match c {
        color::GOLD => TEXT,
        color::DARK_GOLD => SOFT,
        color::CREAM | color::WHITE => LIGHT,
        color::DISABLED | color::GREY => FAINT,
        super::room::RED => RED,
        c => Ink::Flat(c),
    }
}
/// The place of one of the three parts of a selector (`super::spin`).
fn part(style: &Style, a: Rect) -> Rect {
    let end = a.h;
    match style {
        Style::Arrow { right: false } => Rect { w: end, ..a },
        Style::Arrow { right: true } => r(a.x + a.w - end, a.y, end, a.h),
        _ => r(a.x + end, a.y, a.w - 2 * end, a.h),
    }
}
/// `a` from its place in `from` to the same place in `to`.
fn carried(a: Rect, from: Rect, to: Rect) -> Rect {
    let x = |v: i32| to.x + ((v - from.x) as f32 * to.w as f32 / from.w as f32).round() as i32;
    let y = |v: i32| to.y + ((v - from.y) as f32 * to.h as f32 / from.h as f32).round() as i32;
    r(x(a.x), y(a.y), x(a.x + a.w) - x(a.x), y(a.y + a.h) - y(a.y))
}

impl Page {
    fn new(back: &'static str, widgets: Vec<Widget>) -> Self {
        Self {
            back,
            widgets,
            labels: Vec::new(),
            bars: Vec::new(),
            areas: Vec::new(),
            views: Vec::new(),
            marks: Vec::new(),
            over: None,
            panel: None,
            window: None,
            notice: NOTICE,
            strip: None,
        }
    }
    fn label(&mut self, rect: Rect, text: impl Into<String>, size: f32, ink: Ink, align: Align) {
        self.labels.push(Label {
            rect,
            text: text.into(),
            face: Body,
            size,
            ink,
            align,
        });
    }
    fn head(&mut self, rect: Rect, text: impl Into<String>, size: f32, align: Align) {
        self.label(rect, text, size, Ink::Gold, align);
        self.labels.last_mut().unwrap().face = Head;
    }
    /// A text in lines, as many as there is room for.
    fn lines(&mut self, a: Rect, text: &str, size: f32, step: i32, ink: Ink) {
        let rows = (a.h / step).max(1) as usize;
        for (i, line) in wrap(Body, size, text, a.w as f32)
            .into_iter()
            .take(rows)
            .enumerate()
        {
            self.label(
                r(a.x, a.y + i as i32 * step, a.w, step),
                line,
                size,
                ink,
                Left,
            );
        }
    }
    fn bar(&mut self, target: ScrollTarget, track: Rect, total: usize, visible: usize, at: usize) {
        let mut bar = Scrollbar {
            target,
            track,
            total,
            visible,
            offset: at,
            shown: total > visible,
            end: BAR,
        };
        bar.offset = at.min(bar.max());
        self.bars.push(bar);
    }
    /// A description with its bar.
    fn describe(&mut self, skin: &MenuSkin, menu: &Menu, panel: usize, a: Rect) {
        let Some((text, ..)) = skin.description_text(menu, panel) else {
            return;
        };
        const STEP: i32 = 30;
        let lines = wrap(Body, 24., text.trim(), (a.w - BAR - 16) as f32);
        let rows = (a.h / STEP).max(1) as usize;
        let first = menu.description_scroll[panel].min(lines.len().saturating_sub(rows));
        let total = lines.len();
        for (i, line) in lines.into_iter().skip(first).take(rows).enumerate() {
            let at = r(a.x, a.y + i as i32 * STEP, a.w - BAR - 16, STEP);
            self.label(at, line, 24., TEXT, Left);
        }
        let track = r(a.x + a.w - BAR, a.y, BAR, a.h);
        self.bar(ScrollTarget::Description(panel), track, total, rows, first);
        self.areas.push((ScrollTarget::Description(panel), a));
    }
    /// The rows of a list `at` its place, `step` apart.
    fn rows(&mut self, at: Rect, step: i32, is: impl Fn(&Widget) -> bool) {
        let mut row = 0;
        for w in self.widgets.iter_mut().filter(|w| is(w)) {
            w.rect = r(at.x, at.y + row * step, at.w, step);
            row += 1;
        }
    }
    fn place(&mut self, at: Rect, is: impl Fn(&Action) -> bool) {
        for w in &mut self.widgets {
            if is(&w.action) && !matches!(w.style, Style::Item | Style::Map(_)) {
                w.rect = match w.style {
                    Style::Arrow { .. } | Style::Value => part(&w.style, at),
                    _ => at,
                };
            }
        }
    }
    /// A setting of a column: its name over its selector.
    fn cell(&mut self, at: Rect, name: String, is: impl Fn(&Action) -> bool) {
        self.label(r(at.x + 4, at.y, at.w - 8, 28), name, 23., SOFT, Left);
        self.place(r(at.x, at.y + 30, at.w, 44), is);
    }
    /// A light of a column, its name beside it.
    fn check(&mut self, at: Rect, name: String, is: impl Fn(&Action) -> bool) {
        self.place(r(at.x, at.y, 40, 40), is);
        self.label(r(at.x + 54, at.y, at.w - 54, 40), name, 24., TEXT, Left);
    }
}

/// The name before a value, in words that go on the same rows.
fn two_inks(name: &str, value: &str, inks: [Ink; 2], size: f32, width: f32) -> Vec<Vec<Word>> {
    let space = measure(Body, size, " ");
    let mut rows = vec![Vec::new()];
    let mut x = 0.;
    for (text, ink) in [(name, inks[0]), (value, inks[1])] {
        for word in text.split_whitespace() {
            let w = measure(Body, size, word);
            if x > 0. && x + w > width {
                rows.push(Vec::new());
                x = 0.;
            }
            rows.last_mut().unwrap().push((x, word.to_owned(), ink));
            x += w + space;
        }
    }
    rows
}
type Word = (f32, String, Ink);

impl MenuSkin {
    /// The high-definition menus when they are the ones shown.
    pub fn definitive(&self, menu: &Menu) -> Option<&Definitive> {
        self.definitive
            .as_deref()
            .filter(|_| menu.shows_definitive())
    }

    fn page(&self, menu: &Menu) -> Page {
        match &menu.choose_ai {
            Some(_) if matches!(menu.screen, Screen::Random | Screen::Lobby) => {
                self.choose_ai_page(menu)
            }
            _ if menu.asking_keys => self.keys_question_page(menu),
            _ => self.screen_page(menu),
        }
    }
    /// The screen's own page, also what lies behind the choice of a
    /// behaviour.
    fn screen_page(&self, menu: &Menu) -> Page {
        let widgets = menu.screen_widgets(menu.screen, &self.locale);
        let mut p = match menu.screen {
            Screen::Main | Screen::Quit | Screen::Updated | Screen::Return => self.main_page(menu, widgets),
            Screen::Single => Self::single_page(widgets),
            Screen::Campaign => self.campaign_page(menu, widgets),
            Screen::Missions => self.missions_page(menu, widgets),
            Screen::Setup | Screen::Random => self.setup_page(menu, widgets),
            Screen::RoomSetup => self.room_setup_page(menu, widgets),
            Screen::Lobby => self.lobby_page(menu, widgets),
            Screen::Connection | Screen::Multiplayer | Screen::Online | Screen::OnlineCreate => {
                self.network_page(menu, widgets)
            }
            Screen::Ranking | Screen::Player | Screen::History => {
                self.ranking_page_hd(menu, widgets)
            }
            Screen::Resign | Screen::Surrender => {
                self.question_page(menu, widgets, menu.texts(&self.locale))
            }
            Screen::End => self.end_page(menu, widgets),
            Screen::Save => self.saves_page(menu, widgets),
            Screen::Load if menu.over_map() => self.saves_page(menu, widgets),
            Screen::Load => self.load_page(menu, widgets),
            Screen::Options if menu.in_game() => self.game_options_page(menu, widgets),
            Screen::Stats => self.stats_page(menu, widgets),
            Screen::Options => self.options_page(menu, widgets),
            Screen::Credits => self.credits_page(menu, widgets),
            Screen::Downloads => self.downloads_page(menu, widgets),
            _ => self.plain_page(menu, widgets),
        };
        for w in &mut p.widgets {
            if matches!(w.style, Style::HelpBall(_)) {
                w.rect = match p.over {
                    Some(a) => r(a.x + a.w - 98, a.y + 88, 44, 44),
                    None => r(1862, 14, 44, 44),
                };
            } else if w.style == Style::Hidden {
                // The whole window, whatever its shape.
                w.rect = r(-4000, -4000, 10000, 10000);
            }
        }
        p
    }
    /// A screen without a layout of its own: the original's, enlarged.
    fn plain_page(&self, menu: &Menu, widgets: Vec<Widget>) -> Page {
        let mut p = Page::new("opciones", widgets);
        let (from, to) = (r(0, 0, 800, 600), r(260, 100, 1400, 960));
        for w in &mut p.widgets {
            w.rect = carried(w.rect, from, to);
        }
        for t in menu.texts(&self.locale) {
            Self::carry_text(&mut p, &t, from, to);
        }
        p
    }
    fn carry_text(p: &mut Page, t: &Text, from: Rect, to: Rect) {
        let a = carried(t.rect, from, to);
        if t.rect.h > 20 {
            p.lines(a, &t.text, 24., 30, ink(t.color));
        } else {
            let align = if t.centered { Centre } else { Left };
            p.label(a, t.text.clone(), 24., ink(t.color), align);
        }
    }

    /// Whether the keys go back to those of the game, over the settings.
    fn keys_question_page(&self, menu: &Menu) -> Page {
        let (widgets, texts) = (menu.widgets(&self.locale), menu.keys_question());
        if menu.windows {
            return self.question_page(menu, widgets, texts);
        }
        let mut p = Page::new("opciones", widgets);
        p.ask(texts[0].text.clone(), &texts[1].text);
        if menu.over_map() {
            p.over = p.panel.take();
        }
        p
    }
    fn main_page(&self, menu: &Menu, widgets: Vec<Widget>) -> Page {
        let asks = matches!(menu.screen, Screen::Quit | Screen::Updated | Screen::Return);
        if asks && menu.windows {
            return self.question_page(menu, widgets, menu.texts(&self.locale));
        }
        let mut p = Page::new("principal", widgets);
        if asks {
            let texts = menu.texts(&self.locale);
            p.ask(texts[0].text.clone(), &texts[1].text);
            return p;
        }
        let buttons = [485, 593, 700, 809, 916];
        for w in &mut p.widgets {
            let Action::Open(to) = w.action else {
                if w.style == Style::Round {
                    w.rect = r(1540, 962, 330, 52);
                }
                continue;
            };
            let row = match to {
                Screen::Single => 0,
                Screen::Connection | Screen::Multiplayer => 1,
                Screen::Downloads => 2,
                Screen::Options => 3,
                Screen::Quit => 4,
                _ => {
                    w.rect = r(1610, 920, 240, 34);
                    continue;
                }
            };
            w.rect = r(738, buttons[row], 445, 74);
            match row {
                0 => w.label = t("GIOCATORE SINGOLO").into(),
                1 => w.label = t("MULTIGIOCATORE").into(),
                _ => {}
            }
        }
        let version = format!(
            "{} {} ({})",
            self.locale.label("general", "version"),
            env!("CARGO_PKG_VERSION"),
            crate::downloads::update::build()
        );
        let state = menu.downloads.state();
        let (words, ink) = downloads::update_words(&state).unwrap_or((version, SOFT));
        p.lines(r(1604, 1016, 290, 52), &words, 20., 25, ink);
        if let Some(words) = downloads::newer_words(&state) {
            // Right above the button; the credits make room for it.
            p.place(r(1610, 848, 240, 34), |a| *a == Action::Open(Screen::Credits));
            p.lines(r(1540, 894, 350, 60), &words, 24., 29, GREEN);
        }
        p
    }
    fn single_page(widgets: Vec<Widget>) -> Page {
        let mut p = Page::new("un_jugador", widgets);
        let mut row = 0;
        for to in [
            Action::Open(Screen::Campaign),
            Action::Open(Screen::Missions),
            Action::Open(Screen::Random),
            Action::Editor(false),
            Action::Open(Screen::Load),
        ] {
            p.place(r(777, 405 + 92 * row, 456, 76), |a| *a == to);
            row += 1;
        }
        p.place(r(855, 925, 300, 68), |a| *a == Action::Open(Screen::Main));
        p
    }

    fn campaign_page(&self, menu: &Menu, widgets: Vec<Widget>) -> Page {
        let mut p = Page::new("campana", widgets);
        let l = |key: &str| self.locale.label("campaign", key);
        for (a, key) in [
            (r(162, 278, 616, 36), "t_cam"),
            (r(162, 638, 616, 36), "t_emiss"),
            (r(884, 64, 930, 36), "t_descr"),
        ] {
            p.head(a, l(key), 28., Centre);
        }
        let shown = menu.catalog.campaigns.len().clamp(8, 15) as i32;
        p.rows(r(162, 322, 616, 0), 264 / shown, |w| {
            matches!(w.action, Action::Campaign(_))
        });
        let list = r(162, 678, 574, 252);
        p.rows(list, 28, |w| matches!(w.action, Action::Mission(_)));
        let missions = menu.campaign_missions().len();
        p.bar(
            ScrollTarget::List,
            r(748, 678, BAR, 252),
            missions,
            9,
            menu.scroll.max(0) as usize,
        );
        p.areas.push((ScrollTarget::List, list));
        p.describe(self, menu, 0, r(884, 108, 942, 280));
        let title = menu
            .catalog
            .campaigns
            .get(menu.campaign)
            .and_then(|c| c.missions.get(menu.mission))
            .map_or_else(|| l("t_emisdes"), |m| m.title.clone());
        p.head(r(884, 712, 930, 36), title, 28., Centre);
        p.describe(self, menu, 1, r(884, 752, 942, 180));
        p.label(
            r(690, 952, 460, 28),
            self.locale.label("mp_setupmap", "t_diff_lvl"),
            23.,
            SOFT,
            Centre,
        );
        p.place(r(690, 984, 460, 48), |a| matches!(a, Action::Difficulty(_)));
        p.place(r(130, 962, 340, 76), |a| *a == Action::Back);
        p.place(r(1520, 962, 340, 76), |a| *a == Action::Play);
        p
    }
    fn missions_page(&self, menu: &Menu, widgets: Vec<Widget>) -> Page {
        let mut p = Page::new("mapas", widgets);
        let l = |key: &str| self.locale.label("sp_choosemap", key);
        p.head(r(540, 56, 290, 72), l("t_custommap"), 30., Centre);
        let list = r(162, 196, 654, 450);
        p.rows(list, 30, |w| {
            matches!(w.style, Style::Map(_)) || w.style == Style::Item
        });
        let missions = &menu.catalog.missions;
        p.bar(
            ScrollTarget::List,
            r(828, 196, BAR, 450),
            missions.len() + usize::from(menu.editing),
            15,
            menu.scroll.max(0) as usize,
        );
        p.areas.push((ScrollTarget::List, list));
        if let Some(m) = missions.get(menu.custom) {
            let name = if m.title.is_empty() {
                self.locale.label("defmsg", "nomaptitle")
            } else {
                m.title.clone()
            };
            p.head(r(964, 66, 862, 48), name, 36., Centre);
            p.views
                .push((r(1155, 124, 480, 480), View::Mission(menu.custom)));
            let players = self.locale.label("sp_setupmap", "t_num_players");
            p.label(
                r(964, 612, 862, 36),
                format!(
                    "{players}: {} - {}   ·   {} × {}",
                    m.players[0], m.players[1], m.side, m.side
                ),
                25.,
                TEXT,
                Centre,
            );
        }
        p.head(r(164, 708, 1650, 36), l("t_description"), 28., Centre);
        p.describe(self, menu, 1, r(164, 750, 1662, 180));
        p.place(r(130, 962, 340, 76), |a| *a == Action::Back);
        p.place(r(1520, 962, 340, 76), |a| {
            matches!(a, Action::Setup | Action::EditMap)
        });
        p
    }
    /// The setup of a mission and that of a random map.
    fn setup_page(&self, menu: &Menu, widgets: Vec<Widget>) -> Page {
        use SetupOption as K;
        let mut p = Page::new("ajustes", widgets);
        let random = menu.screen == Screen::Random;
        let s = if random { "sp_setuprnd" } else { "sp_setupmap" };
        let l = |key: &str| self.locale.label(s, key);
        let mission = menu.catalog.missions.get(menu.custom);
        let title = if random {
            self.locale.label("singlescr", "random")
        } else {
            mission.map(|m| m.title.clone()).unwrap_or_default()
        };
        p.head(r(664, 54, 852, 74), title, 36., Centre);
        for (x, w, key) in [
            (146, 720, t("GIOCATORI")),
            (942, 418, t("PARTITA")),
            (1436, 424, t("MAPPA")),
        ] {
            p.head(r(x, 176, w, 36), key, 28., Centre);
        }
        // The kingdoms.
        let mut row = 0;
        for w in &mut p.widgets {
            if let Action::SetupColor(i) = w.action {
                row = i as i32;
            }
            let y = 224 + 76 * row;
            match (&w.action, &w.style) {
                (Action::SetupColor(_), _) => w.rect = r(148, y + 7, 30, 30),
                (Action::ChooseAi(_), _) => w.rect = r(488, y + 2, 40, 40),
                (Action::SetupRace(..), style) => w.rect = part(style, r(544, y, 270, 44)),
                (Action::SetupTeam(_), _) => w.rect = r(826, y + 2, 40, 40),
                (_, Style::Name) => w.rect = r(192, y, if random { 286 } else { 336 }, 44),
                _ => {}
            }
        }
        let is = |k: K| move |a: &Action| matches!(a, Action::SetupOption(o, _) if *o == k);
        let players = if random {
            [2, crate::random_map::player_limit(menu.random_side)]
        } else {
            mission.map_or([1, 8], |m| m.players.map(usize::from))
        };
        p.label(
            r(150, 846, 380, 44),
            format!("{} ({} - {})", l("t_num_players"), players[0], players[1]),
            24.,
            SOFT,
            Left,
        );
        p.place(r(544, 846, 270, 44), is(K::Players));
        // The game.
        let rules = if random {
            &menu.random_rules
        } else {
            &menu.setup_options
        };
        let mut cells = vec![
            (K::GameType, "t_game_type"),
            (K::Difficulty, "t_diff_lvl"),
            (K::Resources, "t_st_res"),
            (K::Population, "t_poplimit"),
            (K::Victory, "t_vict_cond"),
        ];
        if rules.victory >= 2 {
            let key = if rules.victory == 2 {
                "t_time_lim"
            } else {
                "t_score_lim"
            };
            cells.push((K::VictoryLimit, key));
        }
        for (i, (k, key)) in cells.into_iter().enumerate() {
            p.cell(r(942, 224 + 92 * i as i32, 418, 74), l(key), is(k));
        }
        for (y, key, explored) in [(764, "t_fog", false), (806, "t_expolre", true)] {
            p.check(r(942, y, 418, 40), l(key), |a| match a {
                Action::RandomVisibility(e) => *e == explored,
                Action::SetupOption(K::NoFog, _) => !explored,
                Action::SetupOption(K::Explored, _) => explored,
                _ => false,
            });
        }
        // The map.
        if random {
            type Is = fn(&Action) -> bool;
            let spins: [(&str, Is); 4] = [
                ("t_map_size", |a| matches!(a, Action::RandomSize(_))),
                ("t_map_type", |a| {
                    matches!(a, Action::RandomOption(RandomOption::Kind, _))
                }),
                ("t_terrain", |a| matches!(a, Action::RandomTerrain(_))),
                ("t_map_res", |a| {
                    matches!(a, Action::RandomOption(RandomOption::Resources, _))
                }),
            ];
            for (i, (key, is)) in spins.into_iter().enumerate() {
                p.cell(r(1436, 224 + 92 * i as i32, 424, 74), l(key), is);
            }
            for (i, (key, o)) in [
                ("t_gslocations", RandomOption::Guarded),
                ("t_animals", RandomOption::Animals),
                ("t_mitems", RandomOption::Items),
                ("t_cliffs", RandomOption::Cliffs),
                ("t_gateways", RandomOption::Gateways),
            ]
            .into_iter()
            .enumerate()
            {
                let at = r(1436, 610 + 56 * i as i32, 424, 40);
                p.check(
                    at,
                    l(key),
                    |a| matches!(a, Action::RandomOption(k, _) if *k == o),
                );
            }
            if menu.ai_resign_offered {
                p.place(r(942, 848, 40, 40), |a| *a == Action::AiResign);
                p.label(r(996, 848, 364, 40), "Resa dell'IA", 24., TEXT, Left);
            }
        } else {
            if mission.is_some() {
                p.views
                    .push((r(1508, 222, 280, 280), View::Mission(menu.custom)));
            }
            p.describe(self, menu, 1, r(1436, 520, 432, 320));
            p.check(r(1436, 850, 424, 40), l("t_mapdef"), is(K::MapDefaults));
        }
        p.strip = Some(r(480, 962, 1060, 90));
        p.place(r(116, 962, 340, 76), |a| *a == Action::Back);
        p.place(r(1550, 962, 340, 76), |a| {
            matches!(a, Action::Play | Action::Generate)
        });
        p
    }

    fn network_page(&self, menu: &Menu, widgets: Vec<Widget>) -> Page {
        let mut p = Page::new("multijugador", widgets);
        p.head(r(710, 54, 720, 74), t("MULTIGIOCATORE"), 38., Centre);
        // The information of the TCP/IP mode has more lines.
        let near = menu.screen == Screen::Multiplayer;
        // The left side, and the two panels: the rows of each keep their
        // order and get the room there is.
        let place = |a: Rect| {
            if a.x < 400 {
                let y = 168 + (a.y - 52) * 163 / 100;
                r(130 + (a.x - 70) * 2, y, 0, 0)
            } else if a.y < 290 {
                let y = if a.y < 70 { 164 } else { 222 + (a.y - 80) * 2 };
                r(890, y, 950, 32)
            } else {
                let step = if near { 22 } else { 26 };
                let y = if a.y < 310 {
                    624
                } else {
                    672 + 4 * (!near) as i32 + (a.y - 324) * step / 16
                };
                r(890, y, 950, step + 2)
            }
        };
        for w in &mut p.widgets {
            let at = place(w.rect);
            w.rect = match w.style {
                Style::Button(_) => r(130, at.y - 14, 500, 72),
                Style::Field => r(130, at.y + 2, 640, 50),
                Style::Name => r(130, at.y - 8, 640, 50),
                _ => at,
            };
        }
        let picked = menu.net.picked_room();
        for text in menu.texts(&self.locale) {
            let a = place(text.rect);
            let c = ink(text.color);
            if text.rect.x < 400 {
                let at = r(134, a.y - 2, 690, if text.rect.h > 20 { 120 } else { 30 });
                p.lines(at, &text.text, 24., 30, c);
            } else if matches!(text.rect.y, 52 | 294) {
                p.head(r(a.x, a.y, a.w, 42), text.text, 28., Centre);
            } else if text.rect.h > 20 {
                p.lines(r(a.x, a.y, a.w, 330), &text.text, 25., 34, c);
            } else {
                let w = if picked.is_some() && a.y > 620 {
                    590
                } else {
                    a.w
                };
                let size = if near && a.y > 620 { 21. } else { 24. };
                p.label(Rect { w, ..a }, text.text, size, c, Left);
            }
        }
        let map = match menu.screen {
            Screen::OnlineCreate => Some(menu.room_game().map),
            _ => picked.map(|room| room.game.map.clone()),
        };
        if let Some(map) = map {
            let a = if menu.screen == Screen::OnlineCreate {
                r(1500, 236, 330, 330)
            } else if menu.screen == Screen::Multiplayer {
                r(1520, 688, 270, 270)
            } else {
                r(1500, 690, 330, 330)
            };
            p.views.push((a, Self::view(menu, &map)));
        }
        p
    }
    /// The ladders and the page of a player: the tables of the original
    /// screens' size on the panel of the settings.
    fn ranking_page_hd(&self, menu: &Menu, widgets: Vec<Widget>) -> Page {
        let mut p = Page::new("opciones", widgets);
        let (from, to) = (r(52, 48, 720, 500), r(272, 158, 1476, 792));
        for w in &mut p.widgets {
            w.rect = match (&w.style, &w.action) {
                (Style::Button(_), Action::Back) => r(1428, 996, 360, 70),
                (Style::Button(_), Action::Net(super::NetAction::GameReplay)) => {
                    r(612, 996, 440, 70)
                }
                (Style::Button(_), _) => r(232, 996, 360, 70),
                (Style::Tab, _) => {
                    let a = carried(w.rect, from, to);
                    r(a.x, 162, a.w, 48)
                }
                _ => carried(w.rect, from, to),
            };
        }
        if let Some(bar) = menu.ranking_bar().or_else(|| menu.history_bar()) {
            let a = carried(bar.track, from, to);
            let track = r(a.x + a.w - BAR, a.y, BAR, a.h);
            p.bar(bar.target, track, bar.total, bar.visible, bar.offset);
            p.areas.push((ScrollTarget::List, to));
        }
        for text in menu.texts(&self.locale) {
            if text.rect.y < 48 {
                p.head(r(664, 32, 752, 68), text.text, 36., Centre);
                continue;
            }
            let a = carried(text.rect, from, to);
            let align = if text.centered { Centre } else { Left };
            match text.face {
                super::Face::Big => p.head(a, text.text, 27., align),
                _ if text.rect.h > 20 => p.lines(a, &text.text, 26., 34, ink(text.color)),
                _ => p.label(a, text.text, 22., ink(text.color), align),
            }
        }
        p
    }
    fn view(menu: &Menu, map: &RoomMap) -> View {
        match map {
            RoomMap::Mission { id, .. } => menu
                .catalog
                .missions
                .iter()
                .position(|m| m.id == *id)
                .map_or(View::Random, View::Mission),
            RoomMap::Random { .. } => View::Random,
        }
    }

    fn lobby_page(&self, menu: &Menu, widgets: Vec<Widget>) -> Page {
        let mut p = Page::new("sala", widgets);
        let Some(room) = &menu.net.room else {
            return p;
        };
        for text in menu.texts(&self.locale) {
            if text.rect.y < 100 {
                p.head(r(544, 50, 782, 68), text.text, 32., Centre);
            } else {
                let a = r(716, 962, 548, 84);
                let lines = wrap(Body, 25., &text.text, a.w as f32);
                let n = lines.len().min(3) as i32;
                for (i, line) in lines.into_iter().take(3).enumerate() {
                    let y = a.y + (a.h - 28 * n) / 2 + 28 * i as i32;
                    p.label(r(a.x, y, a.w, 28), line, 25., ink(text.color), Centre);
                }
            }
        }
        for (a, words) in [
            (r(250, 156, 400, 40), t("GIOCATORI")),
            (r(700, 156, 410, 40), t("CIVILTÀ")),
            (r(1110, 156, 220, 40), t("SQUADRA")),
            (r(130, 640, 1204, 40), t("CHAT")),
        ] {
            p.head(a, words, 26., Centre);
        }
        for w in &mut p.widgets {
            // The original's rows, by where it has them (`room.rs`).
            let row = (w.rect.y - super::room::ROWS.0).div_euclid(super::room::ROWS.1);
            let y = 206 + 50 * row;
            w.rect = match (&w.style, &w.action) {
                (Style::Button(_), Action::Back) => r(112, 966, 270, 74),
                (Style::Button(_), Action::Net(NetAction::Settings)) => r(410, 966, 280, 74),
                (Style::Button(_), Action::Net(NetAction::Start)) => r(1622, 966, 270, 74),
                (Style::Button(_), _) => {
                    let x = if menu.net.is_host() { 1290 } else { 1572 };
                    r(x, 966, 320, 74)
                }
                (Style::Name, _) => r(134, 888, 1196, 44),
                (Style::Lamp, _) => r(140, y + 2, 38, 38),
                (Style::Swatch(_), _) => r(204, y + 6, 30, 30),
                (Style::AiIcon, _) => r(652, y + 2, 38, 38),
                (Style::Team(_), _) => r(1200, y, 42, 42),
                (Style::Arrow { .. }, Action::Net(NetAction::Seat(_, change)))
                    if matches!(change, crate::net::SeatChange::Take) =>
                {
                    r(138, y, 42, 42)
                }
                (Style::Slot { .. }, _) if w.rect.x < 330 => r(250, y, 394, 42),
                (Style::Slot { .. }, _) => r(706, y, 400, 42),
                (style, _) => part(style, r(706, y, 400, 42)),
            };
        }
        // The game.
        p.head(r(1390, 50, 484, 40), t("Mappa e regole"), 26., Centre);
        let mut lines = menu.room_lines(&room.game, &self.locale);
        lines.extend(menu.rated_line());
        p.views
            .push((r(1502, 104, 260, 260), Self::view(menu, &room.game.map)));
        p.head(r(1394, 372, 476, 36), lines[0].0.clone(), 27., Centre);
        let (size, width) = (22., 468.);
        let rows: Vec<_> = lines[1..]
            .iter()
            .flat_map(|(name, value)| {
                two_inks(&format!("{name}:"), value, [SOFT, LIGHT], size, width)
            })
            .collect();
        let step = (516 / rows.len().max(1) as i32).clamp(20, 29);
        for (i, row) in rows.into_iter().enumerate() {
            for (x, text, ink) in row {
                let at = r(1398 + x as i32, 416 + i as i32 * step, 476, step);
                p.label(at, text, size, ink, Left);
            }
        }
        // The chat.
        const STEP: i32 = 28;
        let area = r(140, 688, 1148, 7 * STEP);
        let rows: Vec<_> = menu
            .net
            .chat
            .iter()
            .flat_map(|line| {
                let (name, inks) = match &line.from {
                    Some(name) => (format!("{name}:"), [RED, LIGHT]),
                    None => (String::new(), [SOFT, SOFT]),
                };
                two_inks(&name, &line.text, inks, 24., area.w as f32)
            })
            .collect();
        let visible = (area.h / STEP) as usize;
        let first = menu.net.chat_scroll.min(rows.len().saturating_sub(visible));
        p.bar(
            ScrollTarget::Chat,
            r(1300, area.y, BAR, area.h),
            rows.len(),
            visible,
            first,
        );
        p.areas.push((ScrollTarget::Chat, area));
        for (i, row) in rows.into_iter().skip(first).take(visible).enumerate() {
            for (x, text, ink) in row {
                let at = r(area.x + x as i32, area.y + i as i32 * STEP, area.w, STEP);
                p.label(at, text, 24., ink, Left);
            }
        }
        p
    }
    fn room_setup_page(&self, menu: &Menu, widgets: Vec<Widget>) -> Page {
        use RoomOption as K;
        let mut p = Page::new("ajustes", widgets);
        let Some(d) = &menu.net.draft else {
            return p;
        };
        let l = |key: &str| self.locale.label("mp_setupmap", key);
        let is = |k: K| move |a: &Action| matches!(a, Action::Net(NetAction::Set(o, _)) if *o == k);
        let mission = matches!(d.game.map, RoomMap::Mission { .. });
        p.head(r(664, 54, 852, 74), t("MAPPA E REGOLE"), 36., Centre);
        for (x, on) in [(146, false), (512, true)] {
            p.place(r(x, 180, 354, 48), |a| {
                *a == Action::Net(NetAction::MapKind(on))
            });
        }
        p.head(r(942, 176, 418, 36), t("PARTITA"), 28., Centre);
        p.head(r(1436, 176, 424, 36), t("REGOLE"), 28., Centre);
        if mission {
            const STEP: i32 = 30;
            let list = r(146, 246, 400, 13 * STEP);
            p.rows(list, STEP, |w| matches!(w.style, Style::Map(_)));
            p.bar(
                ScrollTarget::List,
                r(552, list.y, BAR, list.h),
                menu.catalog.missions.len(),
                13,
                menu.scroll.max(0) as usize,
            );
            p.areas.push((ScrollTarget::List, list));
            p.views
                .push((r(600, 260, 264, 264), Self::view(menu, &d.game.map)));
            p.place(r(600, 560, 264, 70), is(K::Details));
            p.describe(self, menu, 0, r(150, 656, 716, 270));
        } else {
            for (i, (k, key)) in [
                (K::Side, "t_map_size"),
                (K::Kind, "t_map_type"),
                (K::Terrain, "t_terrain"),
                (K::MapResources, "t_map_res"),
            ]
            .into_iter()
            .enumerate()
            {
                let (x, y) = (146 + 366 * (i as i32 % 2), 250 + 96 * (i as i32 / 2));
                p.cell(r(x, y, 354, 74), l(key), is(k));
            }
            for (i, k) in [K::Towers, K::Items, K::Animals, K::Cliffs, K::Gateways]
                .into_iter()
                .enumerate()
            {
                p.place(r(146, 480 + 84 * i as i32, 330, 60), is(k));
            }
            p.views.push((r(500, 500, 366, 366), View::Random));
        }
        let mut cells = vec![
            (K::GameType, "t_game_type"),
            (K::Difficulty, "t_diff_lvl"),
            (K::Resources, "t_st_res"),
            (K::Population, "t_poplimit"),
            (K::Victory, "t_vict_cond"),
        ];
        match d.game.rules.victory {
            2 => cells.push((K::VictoryLimit, "t_time_lim")),
            3 => cells.push((K::VictoryLimit, "t_score_lim")),
            _ => {}
        }
        for (i, (k, key)) in cells.into_iter().enumerate() {
            p.cell(r(942, 218 + 88 * i as i32, 418, 74), l(key), is(k));
        }
        p.place(r(942, 754, 418, 50), is(K::NoFog));
        p.place(r(942, 812, 418, 50), is(K::Explored));
        for (x, e) in [
            (942, crate::assets::Edition::Original),
            (1156, crate::assets::Edition::Revised),
        ] {
            p.place(r(x, 878, 204, 46), is(K::Edition(e)));
        }
        let mut rules = vec![
            K::SiegeLimit,
            K::Magic,
            K::ShareResources,
            K::TowersPop,
            K::AiAssist,
            K::AiResign,
        ];
        if mission {
            rules.insert(0, K::Standard);
        }
        let step = if rules.len() > 7 { 86 } else { 96 };
        for (i, k) in rules.into_iter().enumerate() {
            p.place(r(1436, 232 + step * i as i32, 424, 70), is(k));
        }
        p.strip = Some(r(480, 962, 1060, 90));
        p.place(r(116, 962, 340, 76), |a| *a == Action::Back);
        p.place(r(1550, 962, 340, 76), |a| {
            *a == Action::Net(NetAction::Accept)
        });
        p
    }

    fn load_page(&self, menu: &Menu, widgets: Vec<Widget>) -> Page {
        let mut p = Page::new("cargar", widgets);
        p.head(
            r(664, 54, 752, 74),
            self.locale.label("load", "t_load"),
            38.,
            Centre,
        );
        p.place(r(1186, 202, 450, 50), |a| matches!(a, Action::LoadType(_)));
        p.place(r(770, 194, 390, 66), |a| *a == Action::KeepReplay);
        const STEP: i32 = 60;
        let list = r(380, 276, 1212, SAVE_ROWS as i32 * STEP);
        p.rows(list, STEP, |w| w.style == Style::Item);
        p.areas.push((ScrollTarget::List, list));
        let total = menu.listed_saves().len();
        p.bar(
            ScrollTarget::List,
            r(1606, list.y, BAR, list.h),
            total,
            SAVE_ROWS,
            menu.scroll.max(0) as usize,
        );
        if total == 0 {
            p.label(list, t("Non c'è niente da caricare qui"), 28., SOFT, Centre);
        }
        p.place(r(420, 826, 360, 70), |a| *a == Action::LoadSlot);
        p.place(r(820, 826, 360, 70), |a| *a == Action::DeleteSlot);
        p.place(r(1220, 826, 360, 70), |a| *a == Action::Back);
        p
    }
    fn options_page(&self, menu: &Menu, widgets: Vec<Widget>) -> Page {
        let mut p = Page::new("opciones", widgets);
        p.head(
            r(664, 32, 752, 68),
            self.locale.label("mainscr", "pref"),
            36.,
            Centre,
        );
        let from = r(75, 62, 680, 432);
        let to = r(262, 212, 1496, 668);
        for w in &mut p.widgets {
            if matches!(w.style, Style::HelpBall(_) | Style::Hidden) {
                continue;
            }
            w.rect = match w.action {
                Action::Tab(tab) => {
                    let i = SettingsTab::ALL.iter().position(|&t| t == tab).unwrap_or(0) as i32;
                    let n = SettingsTab::ALL.len() as i32;
                    r(270 + 1480 * i / n, 154, 1480 / n - 10, 50)
                }
                Action::Defaults => r(232, 996, 360, 70),
                Action::Back => r(1032, 996, 360, 70),
                Action::Apply => r(1428, 996, 360, 70),
                _ => {
                    let mut a = carried(w.rect, from, to);
                    if w.style == Style::Switch {
                        a.w = a.w.min(112);
                    }
                    if let Style::Row { band, .. } = &mut w.style {
                        *band = *band * to.w / from.w;
                    }
                    a
                }
            };
        }
        let text = self.settings_hint(menu, &p.widgets);
        p.lines(r(290, 894, 1440, 64), &text, 24., 30, TEXT);
        p
    }
    /// What the settings say about the control in hand.
    fn settings_hint(&self, menu: &Menu, widgets: &[Widget]) -> String {
        let hovered = menu
            .hover
            .filter(|_| !menu.keyboard_focus)
            .or(menu.keyboard_focus.then_some(menu.focus))
            .and_then(|i| widgets.get(i))
            .and_then(|w| menu.hint_key(w));
        if menu.capturing.is_some() {
            "Premi il nuovo tasto; Esc annulla.".to_owned()
        } else if menu.editing_fps.is_some() {
            "Scrivi il numero e premi Invio; 0 toglie il limite, Esc annulla.".to_owned()
        } else {
            self.hint_text(hovered.unwrap_or(menu.tab.hint()))
        }
    }
    fn credits_page(&self, menu: &Menu, widgets: Vec<Widget>) -> Page {
        let mut p = Page::new("opciones", widgets);
        p.head(
            r(664, 32, 752, 68),
            self.locale.label("mainscr", "credits"),
            36.,
            Centre,
        );
        let first = menu.scroll.max(0) as usize;
        for (i, (style, line)) in self.credit_lines.iter().skip(first).take(20).enumerate() {
            let at = r(280, 158 + 40 * i as i32, 1460, 40);
            match style {
                0 | 2 => p.head(at, line.clone(), 30., Centre),
                _ => p.label(at, line.clone(), 26., TEXT, Centre),
            }
        }
        p.bar(
            ScrollTarget::List,
            r(1710, 158, BAR, 800),
            self.credit_lines.len(),
            20,
            first,
        );
        p.areas.push((ScrollTarget::List, r(230, 130, 1470, 850)));
        p
    }
    fn choose_ai_page(&self, menu: &Menu) -> Page {
        let mut p = Page::new("ajustes", menu.widgets(&self.locale));
        let a = r(560, 200, 800, 640);
        p.panel = Some(a);
        let title = self.locale.label("chooseai", "title");
        p.head(r(a.x + 40, a.y + 34, a.w - 80, 46), title, 34., Centre);
        let list = r(a.x + 54, a.y + 100, 640, 9 * 44);
        p.rows(list, 44, |w| w.style == Style::Item);
        p.bar(
            ScrollTarget::List,
            r(a.x + 710, list.y, BAR, list.h),
            menu.ai_scripts.len(),
            9,
            menu.scroll.max(0) as usize,
        );
        p.areas.push((ScrollTarget::List, list));
        p.place(r(a.x + 60, a.y + 530, 320, 70), |a| *a == Action::AiAccept);
        p.place(r(a.x + 420, a.y + 530, 320, 70), |a| *a == Action::AiCancel);
        p
    }

    /// The controls of the page, its bars last as in the original screens.
    pub(super) fn definitive_widgets(&self, menu: &Menu) -> Vec<Widget> {
        let p = self.page(menu);
        let mut widgets = p.widgets;
        widgets.extend(super::bar_widgets(&p.bars));
        widgets
    }
    pub(super) fn definitive_bars(&self, menu: &Menu) -> Vec<Scrollbar> {
        self.page(menu).bars
    }
    /// What the wheel moves at a point of the page.
    pub(super) fn definitive_wheel(&self, menu: &Menu, [x, y]: [f32; 2]) -> Option<ScrollTarget> {
        self.page(menu)
            .areas
            .into_iter()
            .find(|(_, a)| a.has(x, y))
            .map(|(target, _)| target)
    }

    /// The whole window, in its own pixels.
    pub fn render_definitive(&self, hd: &Definitive, menu: &Menu, stage: Stage) -> Bitmap {
        let page = self.page(menu);
        if let Some(a) = page.over {
            // The same page from the menus, with no game under it (the save of
            // the last replay, the statistics of the history), is as large as
            // theirs: that is where the pointer looks for its controls.
            let mut p = if menu.over_map() {
                Painter::over(stage, &hd.cache)
            } else {
                Painter::new((*hd.background(page.back, stage)).clone(), stage, &hd.cache)
            };
            if menu.asking_keys {
                let under = self.screen_page(menu);
                if let Some(a) = under.over {
                    hd.pane(&mut p, &under, a);
                }
                self.draw_page(hd, &mut p, menu, &under, false);
            }
            // Its shadow on what is behind.
            for (out, alpha) in [(14, 0.16), (9, 0.2), (4, 0.3)] {
                let shade = r(a.x - out, a.y - out, a.w + 2 * out, a.h + 2 * out + 4);
                p.fill(shade, [0, 0, 0], alpha);
            }
            hd.pane(&mut p, &page, a);
            self.draw_page(hd, &mut p, menu, &page, true);
            return p.out;
        }
        let ground = hd.background(page.back, stage);
        let mut p = Painter::new((*ground).clone(), stage, &hd.cache);
        if (menu.choose_ai.is_some() || menu.asking_keys) && page.panel.is_some() {
            let mut under = self.screen_page(menu);
            if under.back != page.back {
                p.out = (*hd.background(under.back, stage)).clone();
            }
            under.strip = None;
            self.draw_page(hd, &mut p, menu, &under, false);
        }
        if let Some(a) = page.panel {
            p.veil(0.55);
            hd.pane(&mut p, &page, a);
        }
        self.draw_page(hd, &mut p, menu, &page, true);
        p.out
    }
    fn draw_page(&self, hd: &Definitive, p: &mut Painter, menu: &Menu, page: &Page, live: bool) {
        for (a, view) in &page.views {
            let (name, picture) = match view {
                View::Random => ("mapa_aleatorio".to_owned(), None),
                View::Mission(i) => {
                    let Some(m) = menu.catalog.missions.get(*i) else {
                        continue;
                    };
                    let Some(shot) = hd.shot(m) else {
                        p.groove(*a, false);
                        continue;
                    };
                    (format!("map {}", m.id), Some(shot))
                }
                View::Shown(name, picture) => (format!("download {name}"), Some(picture.clone())),
            };
            let framed = r(a.x - 5, a.y - 5, a.w + 10, a.h + 10);
            if let Some(shot) = &picture {
                p.fill(framed, [0, 0, 0], 0.8);
                p.sprite(&name, shot, *a, Light::Plain);
                p.rim(framed, [190, 146, 74], 0.9);
            } else {
                p.picture(&name, &hd.pictures["mapa_aleatorio"], *a, Light::Plain);
            }
        }
        for (a, mark) in &page.marks {
            self.draw_mark(hd, p, *a, mark);
        }
        for w in &page.widgets {
            if let Style::Row { band, .. } = w.style
                && w.checked == Some(true)
            {
                p.glow(Rect { w: band, ..w.rect }, 0.2);
            }
        }
        for l in &page.labels {
            p.text(l.face, l.size, &l.text, l.rect, l.ink, l.align);
        }
        // An open list goes over the rows under it.
        let open = page.widgets.iter().any(|w| w.style == Style::DropItem);
        for on_top in [false, true] {
            if on_top && open {
                let items = page.widgets.iter().filter(|w| w.style == Style::DropItem);
                let (top, foot) = items.fold((i32::MAX, 0), |(t, f), w| {
                    (t.min(w.rect.y), f.max(w.rect.y + w.rect.h))
                });
                let w = page.widgets.iter().find(|w| w.style == Style::DropItem);
                let a = w.map_or(PANEL, |w| w.rect);
                let a = r(a.x - 12, top - 12, a.w + 24, foot - top + 24);
                p.fill(a, [14, 12, 10], 0.97);
                p.rim(a, [206, 158, 80], 0.95);
            }
            for (i, w) in page.widgets.iter().enumerate() {
                if (w.style == Style::DropItem) != on_top {
                    continue;
                }
                let active = live && w.enabled && menu.allows_action(&w.action);
                let hovered = active && !menu.keyboard_focus && menu.hover == Some(i);
                let focused = active && menu.keyboard_focus && menu.focus == i;
                let down = active && menu.pressed == Some(i) && menu.hover == Some(i);
                self.draw_widget(hd, p, w, hovered || focused, down);
                if focused && w.style != Style::Hidden {
                    p.rim(w.rect, [255, 240, 200], 0.9);
                }
            }
        }
        for bar in page.bars.iter().filter(|b| b.shown) {
            let a = bar.track;
            p.fill(
                r(a.x + 4, a.y + BAR, a.w - 8, a.h - 2 * BAR),
                [0, 0, 0],
                0.6,
            );
            p.rim(
                r(a.x + 4, a.y + BAR, a.w - 8, a.h - 2 * BAR),
                [150, 112, 56],
                0.5,
            );
            for (name, at) in [
                ("barra_arriba", bar.up()),
                ("barra_abajo", bar.down()),
                ("barra", bar.thumb()),
            ] {
                p.sprite(name, &hd.pictures[name], at, Light::Plain);
            }
        }
        if !live {
            return;
        }
        let at = if menu.keyboard_focus {
            Some(menu.focus)
        } else {
            menu.hover
        };
        let mut notice = menu.notice.clone();
        if let Some(a) = page.strip {
            let hint = at.and_then(|i| page.widgets.get(i)).and_then(|w| {
                if matches!(w.style, Style::Map(_)) {
                    return Some(w.label.clone());
                }
                menu.hint_key(w).map(|key| self.hint_text(key))
            });
            let (text, c) = match (notice.is_empty(), hint) {
                (false, _) => (std::mem::take(&mut notice), LIGHT),
                (true, Some(hint)) => (hint, TEXT),
                _ => (
                    t("Passa il puntatore su un'opzione per sapere cosa fa").into(),
                    FAINT,
                ),
            };
            let lines = wrap(Body, 24., &text, a.w as f32);
            let n = lines.len().min(3) as i32;
            for (i, line) in lines.iter().take(3).enumerate() {
                let y = a.y + (a.h - 28 * n) / 2 + 28 * i as i32;
                p.text(Body, 24., line, r(a.x, y, a.w, 28), c, Centre);
            }
        }
        if !notice.is_empty() {
            let a = page.notice;
            p.fill(a, [0, 0, 0], 0.75);
            p.rim(a, [150, 112, 56], 0.7);
            let a = r(a.x + 12, a.y, a.w - 24, a.h);
            p.text(Body, 23., &notice, a, LIGHT, Centre);
        }
        // The hint beside the pointer, while the «?» is on; what the
        // statistics show by a picture, always.
        let tip = |w: &Widget| w.style == Style::Tip;
        let told = menu
            .hover
            .and_then(|i| page.widgets.get(i))
            .is_some_and(tip);
        if (menu.help || told)
            && let (Some(i), Some([px, py]), false) =
                (menu.hover, menu.pointer, menu.keyboard_focus)
            && let Some(w) = page.widgets.get(i)
            && let Some(key) = menu.hint_key(w)
        {
            let text = if told {
                w.label.clone()
            } else {
                self.hint_text(key)
            };
            let lines = wrap(Body, 23., &text, 620.);
            let width = lines
                .iter()
                .map(|l| measure(Body, 23., l))
                .fold(0., f32::max) as i32
                + 32;
            let height = 28 * lines.len() as i32 + 16;
            let x = (px as i32 + 18).min(PAGE[0] - width - 10);
            let y = (py as i32 + 30).min(PAGE[1] - height - 10);
            let a = r(x, y, width, height);
            p.fill(a, [20, 16, 12], 0.95);
            p.rim(a, [206, 158, 80], 0.95);
            for (i, line) in lines.iter().enumerate() {
                let at = r(x + 16, y + 8 + 28 * i as i32, width - 28, 28);
                p.text(Body, 23., line, at, LIGHT, Left);
            }
        }
    }

    /// A picture of the original at another size.
    fn old(&self, p: &mut Painter, key: &str, from: Rect, a: Rect, light: Light) {
        let Some(b) = self.art.get(key) else { return };
        let cut = b.crop(from.x as u32, from.y as u32, from.w as u32, from.h as u32);
        if let Ok(cut) = cut {
            p.sprite(&format!("{key} {} {}", from.x, from.y), &cut, a, light);
        }
    }
    fn draw_widget(&self, hd: &Definitive, p: &mut Painter, w: &Widget, lit: bool, down: bool) {
        let a = w.rect;
        let on = w.checked == Some(true);
        let light = match (w.enabled, down, lit) {
            (false, ..) => Light::Dim,
            (_, true, _) => Light::Down,
            (_, _, true) => Light::Lit,
            _ => Light::Plain,
        };
        let words = |chosen: bool| match (w.enabled, chosen || lit) {
            (false, _) => FAINT,
            (_, true) => LIGHT,
            _ => TEXT,
        };
        let size = (a.h as f32 * 0.6).min(25.);
        let inner = r(a.x + 12, a.y, a.w - 24, a.h);
        match w.style {
            // The small links of the first page.
            Style::Button(_) if a.h < 40 => {
                let c = if lit { Ink::Bright } else { SOFT };
                p.text(Head, 22., &w.label, a, c, Right);
            }
            Style::Button(kind) if dialogs::draw_button(hd, p, w, kind, light) => {}
            Style::Button(_) | Style::Strip(_) | Style::Plate => {
                let (name, cap) = if a.h >= 74 && a.w > 400 {
                    ("boton_principal", 60)
                } else {
                    ("boton", 72)
                };
                if a.h >= 60 {
                    p.plate(name, &hd.pictures[name], cap, a, light);
                } else {
                    p.sprite("selector", &hd.pictures["selector"], a, light);
                    p.rim(a, [180, 136, 70], if lit { 1. } else { 0.7 });
                }
                let d = 2 * i32::from(down);
                let ink = match (w.enabled, lit) {
                    (false, _) => FAINT,
                    (_, true) => Ink::Bright,
                    _ => Ink::Gold,
                };
                let side = (a.h * 2 / 5).min(a.w / 8);
                let at = r(a.x + side, a.y + d, a.w - 2 * side, a.h);
                let size = (a.h as f32 * 0.42).min(31.);
                p.text(Head, size, &w.label, at, ink, Centre);
            }
            Style::Tip => {}
            Style::Item | Style::Map(_) | Style::DropItem => {
                if on {
                    p.glow(a, 0.42);
                } else if lit {
                    p.glow(a, 0.2);
                }
                let mut at = r(a.x + 10, a.y, a.w - 16, a.h);
                if let Style::Map(kind) = w.style {
                    let icons = column(&self.art["COMMON/MAP TYPES"], 4, kind as i32);
                    let side = (a.h - 8).min(22);
                    let to = r(at.x, a.y + (a.h - side) / 2, side, side);
                    self.old(p, "COMMON/MAP TYPES", icons, to, Light::Plain);
                    at = r(at.x + side + 10, at.y, at.w - side - 10, at.h);
                }
                if let Some(flag) = super::settings::language_flag(w) {
                    let to = r(at.x, a.y + (a.h - 20) / 2, 30, 20);
                    p.sprite(&format!("flag {:?}", w.action), flag, to, Light::Plain);
                    at = r(at.x + 42, at.y, at.w - 42, at.h);
                }
                let c = if on || lit { LIGHT } else { TEXT };
                p.text(Body, (a.h as f32 * 0.82).min(25.), &w.label, at, c, Left);
            }
            Style::Arrow { right } => {
                p.fill(a, [34, 30, 24], 0.75);
                p.rim(a, [150, 112, 56], if lit { 1. } else { 0.6 });
                let side = a.h * 5 / 9;
                let at = r(a.x + (a.w - side) / 2, a.y + (a.h - side) / 2, side, side);
                let left = &hd.pictures["flecha"];
                if right {
                    let mut b = left.clone();
                    let row = b.width as usize * 4;
                    for line in b.rgba.chunks_exact_mut(row) {
                        let mut pixels: Vec<[u8; 4]> =
                            line.as_chunks::<4>().0.iter().copied().collect();
                        pixels.reverse();
                        line.copy_from_slice(pixels.as_flattened());
                    }
                    p.picture("flecha derecha", &b, at, light);
                } else {
                    p.picture("flecha", left, at, light);
                }
            }
            Style::Value => {
                p.groove(a, false);
                let c = if w.enabled { LIGHT } else { FAINT };
                let at = r(a.x + 6, a.y, a.w - 12, a.h);
                p.text(Body, size, &w.label, at, c, Centre);
            }
            Style::Check => self.light(hd, p, a, on, light),
            Style::Lamp => {
                let side = a.h.min(40);
                let at = r(a.x, a.y + (a.h - side) / 2, side, side);
                self.light(hd, p, at, on, light);
                if a.w <= side + 10 {
                    return;
                }
                let room = a.w - side - 66;
                let lines = wrap(Body, 24., &w.label, room as f32);
                let step = 27;
                let y = a.y + (a.h - step * lines.len() as i32) / 2;
                for (i, line) in lines.iter().enumerate() {
                    let at = r(a.x + side + 14, y + step * i as i32, room, step);
                    p.text(Body, 24., line, at, words(false), Left);
                }
                let c = match (w.enabled, on) {
                    (false, _) => FAINT,
                    (_, true) => GREEN,
                    _ => RED,
                };
                let at = r(a.x + a.w - 48, a.y, 46, a.h);
                p.text(Body, 24., &super::room::yes_no(on), at, c, Right);
            }
            Style::Slot { bright } => {
                p.groove(a, lit && w.action != Action::Inert);
                p.text(Body, size, &w.label, inner, words(bright), Centre);
            }
            Style::Field | Style::Name => {
                p.groove(a, on || lit);
                let text = if on {
                    format!("{}|", w.label)
                } else {
                    w.label.clone()
                };
                p.text(Body, 25., &text, inner, words(on), Left);
            }
            Style::KeyBox | Style::Edit => {
                p.groove(a, on || lit);
                let at = r(a.x + 5, a.y, a.w - 10, a.h);
                p.text(Body, size.min(22.), &w.label, at, words(on), Centre);
            }
            Style::Swatch(frame) => {
                let b = &self.art["COMMON/COLOR BARS"];
                let cell = column(b, 8, frame as i32);
                self.old(p, "COMMON/COLOR BARS", cell, a, light);
                p.rim(a, [206, 158, 80], if lit { 1. } else { 0.8 });
            }
            Style::Team(frame) => {
                p.groove(a, lit);
                let team = ["1", "2", "3", "4"].get(frame as usize).unwrap_or(&"–");
                p.text(Head, 28., team, a, words(true), Centre);
            }
            Style::AiIcon => {
                p.groove(a, lit);
                let cell = column(&self.art["COMMON/AI"], 2, i32::from(on));
                let at = r(a.x + 4, a.y + 4, a.w - 8, a.h - 8);
                self.old(p, "COMMON/AI", cell, at, light);
            }
            Style::AiResign => {
                let Some(b) = self.art.get("AIRESIGN") else {
                    return;
                };
                let (fw, fh) = (b.width as i32 / 2, b.height as i32 / 2);
                let cell = r(i32::from(lit) * fw, i32::from(!on) * fh, fw, fh);
                self.old(p, "AIRESIGN", cell, a, Light::Plain);
            }
            Style::Round => {
                let ball = r(a.x, a.y + (a.h - 52) / 2, 52, 52);
                let c = [44, 40, 34].map(|v| if lit { v + 26 } else { v });
                p.disc(ball, c);
                let icon = &hd.pictures["actualizar"];
                let turn = r(ball.x + 8, ball.y + 8, 36, 36);
                p.picture("actualizar", icon, turn, light);
                let at = r(a.x + 64, a.y, a.w - 64, a.h);
                p.text(Body, 24., &w.label, at, words(false), Left);
            }
            Style::HelpBall(_) => {
                let c = if on { [150, 34, 24] } else { [44, 40, 34] };
                p.disc(a, if lit { c.map(|v| v + 26) } else { c });
                let ink = if lit || on { Ink::Bright } else { Ink::Gold };
                p.text(Head, 30., "?", a, ink, Centre);
            }
            // The tabs in a column, over a game.
            Style::Tab if a.h > 60 => {
                let icon = match w.action {
                    Action::Tab(tab) => game::tab_icon(tab),
                    _ => "partida",
                };
                p.sprite("selector", &hd.pictures["selector"], a, light);
                if on {
                    p.glow(a, 0.5);
                    p.fill(r(a.x, a.y, 7, a.h), [255, 214, 120], 1.);
                }
                p.rim(a, [206, 158, 80], if on || lit { 1. } else { 0.4 });
                let look = if on { Light::Lit } else { light };
                p.picture(
                    icon,
                    &hd.pictures[icon],
                    r(a.x + 24, a.y + 18, 56, 56),
                    look,
                );
                let c = if on || lit { Ink::Bright } else { TEXT };
                let at = r(a.x + 100, a.y, a.w - 112, a.h);
                p.text(Head, 29., &w.label, at, c, Left);
            }
            Style::Tab | Style::Segment => {
                let stone = &hd.pictures["selector"];
                p.sprite("selector", stone, a, if on { Light::Lit } else { light });
                if on {
                    p.glow(a, 0.34);
                }
                p.rim(a, [206, 158, 80], if on || lit { 1. } else { 0.45 });
                let c = match (w.enabled, on, lit) {
                    (false, ..) => FAINT,
                    (_, true, _) => Ink::Bright,
                    (_, _, true) => LIGHT,
                    _ => TEXT,
                };
                let at = r(a.x + 6, a.y, a.w - 12, a.h);
                if w.style == Style::Tab {
                    p.text(Head, 25., &w.label, at, c, Centre);
                } else {
                    p.text(Body, 23., &w.label, at, c, Centre);
                }
            }
            Style::Row { dim, .. } => {
                let c = match (dim, on || lit) {
                    (true, _) => FAINT,
                    (_, true) => LIGHT,
                    _ => TEXT,
                };
                p.text(Body, 25., &w.label, inner, c, Left);
            }
            Style::Heading => {
                p.text(Head, 26., &w.label, a, Ink::Gold, Left);
                let used = measure(Head, 26., &crate::lang::tr(&w.label)) as i32 + 18;
                if used < a.w {
                    let y = a.y + a.h / 2;
                    p.fill(r(a.x + used, y, a.w - used, 2), [150, 112, 56], 0.7);
                }
            }
            Style::Note => {
                for (i, line) in wrap(Body, 22., &w.label, a.w as f32)
                    .iter()
                    .take(2)
                    .enumerate()
                {
                    let at = r(a.x, a.y + 27 * i as i32, a.w, 27);
                    p.text(Body, 22., line, at, SOFT, Left);
                }
            }
            Style::Switch => {
                let a = r(a.x, a.y + (a.h - 36) / 2, a.w, 36);
                p.groove(a, lit);
                let half = a.w / 3;
                let x = if on { a.x + a.w - half - 3 } else { a.x + 3 };
                let thumb = r(x, a.y + 3, half, a.h - 6);
                if on && w.enabled {
                    p.fill(r(a.x + 3, a.y + 3, a.w - 6, a.h - 6), [196, 138, 48], 0.3);
                }
                p.sprite("barra", &hd.pictures["barra"], thumb, light);
                let x = if on { a.x } else { a.x + half };
                let at = r(x, a.y, a.w - half, a.h);
                p.text(Body, 22., &w.label, at, words(on), Centre);
            }
            Style::Slider => {
                // The thumb is as wide as `menu_ui::slider_target` takes it.
                let y = a.y + a.h / 2;
                let v = w.value.unwrap_or(0) as i32;
                let x = a.x + (a.w - super::ARROW) * v / 100;
                p.groove(r(a.x, y - 8, a.w, 16), lit);
                if w.enabled {
                    p.fill(r(a.x + 3, y - 5, x - a.x, 10), [206, 150, 58], 0.75);
                }
                let thumb = r(x, y - 18, super::ARROW, 36);
                p.sprite("barra", &hd.pictures["barra"], thumb, light);
                // A value with a field of its own is not written beside.
                if !on {
                    let from = a.x + a.w + 66;
                    let at = r(from, a.y, 1750 - from, a.h);
                    p.text(Body, 24., &w.label, at, words(false), Left);
                }
            }
            Style::Dropdown => {
                p.groove(a, on || lit);
                let mut at = r(a.x + 14, a.y, a.w - a.h - 20, a.h);
                if let Some(flag) = super::settings::language_flag(w) {
                    let to = r(at.x, a.y + (a.h - 20) / 2, 30, 20);
                    p.sprite(&format!("flag {}", w.label), flag, to, Light::Plain);
                    at = r(at.x + 42, at.y, at.w - 42, at.h);
                }
                p.text(Body, size, &w.label, at, words(on), Left);
                let side = a.h - 10;
                let to = r(a.x + a.w - side - 5, a.y + 5, side, side);
                p.sprite("barra_abajo", &hd.pictures["barra_abajo"], to, light);
            }
            Style::Hidden if w.action == Action::Back => {
                // The credits end with a click anywhere; this says so.
                let a = r(790, 996, 340, 70);
                p.plate("boton", &hd.pictures["boton"], 72, a, Light::Plain);
                p.text(Head, 29., &w.label, a, Ink::Gold, Centre);
            }
            Style::Scroll | Style::Hidden => {}
        }
    }
    fn light(&self, hd: &Definitive, p: &mut Painter, a: Rect, on: bool, light: Light) {
        let name = if on { "luz_verde" } else { "luz_roja" };
        p.picture(name, &hd.pictures[name], a, light);
    }
}

impl Menu {
    /// The page open over a game, with its title: its place when it opens.
    pub fn page_over_game(&self) -> Option<Rect> {
        (self.over_map() && self.shows_definitive()).then(|| game::window(self))
    }
    /// Whether the windows of a game are those of the new pictures: they go
    /// with the menus, by the same choice.
    pub fn shows_windows(&self) -> bool {
        self.definitive
            && self.windows
            && !self.current_settings().original_menus
            && crate::lang::current() != Language::Chinese
    }
    /// Whether the screen open is one of the high-definition ones: those
    /// of the menus, and some of those that open over a game. The
    /// Chinese has none: their fonts lack its characters.
    pub fn shows_definitive(&self) -> bool {
        self.definitive
            && !self.current_settings().original_menus
            && (!self.over_map()
                || self.in_game()
                || matches!(self.screen, Screen::Stats | Screen::Save | Screen::Load)
                || self.windows)
            && !matches!(self.screen, Screen::Pause | Screen::Help)
            && (self.windows
                || !matches!(
                    self.screen,
                    Screen::Resign | Screen::Surrender | Screen::End
                ))
            && crate::lang::current() != Language::Chinese
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// Every control of the original screen is there, whole, inside the page
    /// and apart from the others.
    pub fn check(skin: &MenuSkin, menu: &Menu) {
        let screen = menu.screen;
        let page = skin.page(menu);
        let classic = menu.widgets(&skin.locale);
        let actions = |w: &[Widget]| w.iter().map(|w| w.action.clone()).collect::<Vec<_>>();
        assert!(actions(&classic) == actions(&page.widgets), "{screen:?}");
        let mut widgets = page.widgets;
        widgets.extend(super::super::bar_widgets(&page.bars));
        widgets.retain(|w| !matches!(w.style, Style::Hidden | Style::Row { .. }));
        for (i, w) in widgets.iter().enumerate() {
            let a = w.rect;
            assert!(
                a.x >= 0 && a.y >= 0 && a.x + a.w <= 1920 && a.y + a.h <= 1080,
                "{screen:?}: {:?} at {a:?}",
                w.action
            );
            assert!(a.w > 0 && a.h > 0, "{screen:?}: {:?} at {a:?}", w.action);
            for o in &widgets[..i] {
                let b = o.rect;
                assert!(
                    a.x >= b.x + b.w || b.x >= a.x + a.w || a.y >= b.y + b.h || b.y >= a.y + a.h,
                    "{screen:?}: {:?} at {a:?} over {:?} at {b:?}",
                    w.action,
                    o.action
                );
            }
        }
    }

    #[test]
    #[ignore = "Requires the game data (TZAR_DATA_ROOT: the installation or ReTzar.dat)"]
    fn every_control_has_its_place() {
        let root = std::env::temp_dir().join(format!("retzar-hd-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let assets = GameAssets::open(crate::vfs::test_root()).unwrap();
        let mut menu = Menu::new(crate::vfs::test_root(), &root).unwrap();
        menu.definitive = true;
        let skin = MenuSkin::load(&assets).unwrap();
        for screen in [
            Screen::Main,
            Screen::Quit,
            Screen::Updated,
            Screen::Return,
            Screen::Single,
            Screen::Campaign,
            Screen::Missions,
            Screen::Setup,
            Screen::Random,
            Screen::Load,
            Screen::Credits,
            Screen::Downloads,
            Screen::Connection,
            Screen::Multiplayer,
            Screen::Online,
            Screen::OnlineCreate,
        ] {
            menu.open(screen);
            check(&skin, &menu);
        }
        super::super::ranking::tests::fill_in(&mut menu, 60);
        for screen in [Screen::Ranking, Screen::Player] {
            menu.open(screen);
            check(&skin, &menu);
        }
        menu.open_history();
        check(&skin, &menu);
        for tab in SettingsTab::ALL {
            menu.open(Screen::Options);
            menu.activate(Action::Tab(tab)).unwrap();
            check(&skin, &menu);
        }
        let _ = std::fs::remove_dir_all(&root);
    }
}
