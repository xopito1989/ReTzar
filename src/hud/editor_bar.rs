//! The map editor's own frame, after the original editor's window: a bar
//! at the side of the map with the tools, the kingdoms' colours, the lists
//! of terrain, buildings, units and objects with their four tabs below, and
//! a status line under the map with the kingdom and the cell pointed at.

use super::cheat_panel::{
    CIVILIZATIONS, CheatControl, Item, Look, NATURE, about, civilization, kingdom_name, owner,
    spawn_kingdoms,
};
use super::*;
use crate::gameplay::cheats as commands;
use crate::lang::fill;

/// The bar's width and the status line's height.
pub const SIDE_W: i32 = 232;
pub const STATUS_H: i32 = 20;

/// The four lists of the bar, as the original's tabs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Category {
    #[default]
    Terrain,
    Buildings,
    Units,
    Objects,
}
pub const CATEGORIES: [(Category, &str, &str); 4] = [
    (
        Category::Terrain,
        "Terreno",
        "Terreni da dipingere e alberi",
    ),
    (
        Category::Buildings,
        "Edifici",
        "Edifici già costruiti del regno scelto",
    ),
    (Category::Units, "Unità", "Unità del regno scelto"),
    (Category::Objects, "Oggetti", "Oro, pietra, animali e pesci"),
];

/// Room for the minimap at the bar's top.
pub const MINIMAP_H: i32 = 140;

/// The bar at the window's left edge, down to the status line.
pub fn bar(layout: Layout) -> Rect {
    Rect {
        x: 0,
        y: 0,
        w: SIDE_W,
        h: layout.height - STATUS_H,
    }
}
/// The status line across the bottom of the window.
pub fn status(layout: Layout) -> Rect {
    Rect {
        x: 0,
        y: layout.height - STATUS_H,
        w: layout.width,
        h: STATUS_H,
    }
}
/// The minimap at the top of the bar.
pub fn minimap(_layout: Layout) -> Rect {
    Rect {
        x: (SIDE_W - 128) / 2,
        y: 6,
        w: 128,
        h: 128,
    }
}

fn r(x: i32, y: i32, w: i32, h: i32) -> Rect {
    Rect { x, y, w, h }
}
const ICON: i32 = 44;
const STEP: i32 = 50;
const COLUMNS: usize = 4;
/// The lists' top, under the tools and the colours.
const LIST_Y: i32 = 92;

/// The items of the bar, relative to its top-left corner.
pub fn items(
    skin: &HudSkin,
    locale: &Ini,
    state: &HudState,
    mission: &MissionWorld,
    library: &ObjectLibrary,
    layout: Layout,
) -> Vec<Item> {
    let e = &state.editor;
    let height = bar(layout).h - MINIMAP_H;
    let mut out = Vec::new();
    let mut put = |rect, look, control: Option<CheatControl>, hint: &str| {
        out.push(Item {
            rect,
            look,
            control,
            enabled: true,
            hint: hint.into(),
        })
    };
    // The tools.
    put(
        r(8, 6, 104, 24),
        Look::Tab("Seleziona", e.tool.is_none()),
        Some(CheatControl::Select),
        "Seleziona gli oggetti della mappa. Maiusc e trascina un oggetto per copiarlo; R lo gira",
    );
    put(
        r(120, 6, 104, 24),
        Look::Tab("Cancella", e.tool == Some(CheatControl::Erase)),
        Some(CheatControl::Erase),
        "Toglie dalla mappa gli oggetti che clicchi: unità, edifici, oro, pietra… (anche il tasto Canc toglie quelli selezionati)",
    );
    // The kingdoms' colours and Nature.
    let current = owner(state, mission);
    put(
        r(8, 36, 216, 16),
        Look::Label(fill(
            "Regno: {}",
            &[&kingdom_name(mission, locale, current)],
        )),
        None,
        "Il regno a cui va quello che metti sulla mappa",
    );
    for (n, k) in spawn_kingdoms(mission).into_iter().enumerate() {
        put(
            r(8 + n as i32 * 24, 56, 20, 20),
            Look::Swatch(mission.color_slot(k), k == current),
            Some(CheatControl::Swatch(k)),
            &kingdom_name(mission, locale, k),
        );
    }
    // The bottom: the windows, then the four tabs.
    let tabs_y = height - 2 * 26 - 6;
    let windows_y = tabs_y - 34;
    put(
        r(8, windows_y, 104, 26),
        Look::Button("Regole".into()),
        Some(CheatControl::OpenRules),
        "Regole, eventi e azioni della mappa",
    );
    put(
        r(120, windows_y, 104, 26),
        Look::Button("Mappa".into()),
        Some(CheatControl::OpenMap),
        "Il nome della mappa e il salvataggio",
    );
    for (n, &(c, words, hint)) in CATEGORIES.iter().enumerate() {
        put(
            r(
                8 + (n % 2) as i32 * 112,
                tabs_y + (n / 2) as i32 * 26,
                104,
                24,
            ),
            Look::Tab(words, e.category == c),
            Some(CheatControl::Category(n as u8)),
            hint,
        );
    }
    // The list of the tab shown, scrolled by rows.
    let bottom = windows_y - 6;
    let rows = ((bottom - LIST_Y) / STEP).max(1) as usize;
    match e.category {
        Category::Terrain => {
            let mut y = LIST_Y;
            for (kind, name) in &e.kinds {
                put(
                    r(8, y, 216, 22),
                    Look::Check(e.tool == Some(CheatControl::Paint(*kind)), name.clone()),
                    Some(CheatControl::Paint(*kind)),
                    &fill("Dipingi «{}» sulla mappa", &[name]),
                );
                y += 24;
            }
            y += 6;
            for (control, words, hint) in [
                (
                    CheatControl::Trees(true),
                    "Pianta alberi",
                    "Pianta alberi dove passi col tasto sinistro",
                ),
                (
                    CheatControl::Trees(false),
                    "Togli alberi",
                    "Toglie gli alberi dove passi col tasto sinistro",
                ),
            ] {
                put(
                    r(8, y, 216, 22),
                    Look::Check(e.tool == Some(control), words.into()),
                    Some(control),
                    hint,
                );
                y += 24;
            }
            y += 6;
            put(
                r(8, y, 70, 20),
                Look::Label("Pennello".into()),
                None,
                "Quante caselle tocca il pennello",
            );
            let name = super::cheat_panel::BRUSHES[e.brush.min(4)].1;
            put(
                r(84, y, 22, 20),
                Look::Arrow(false),
                Some(CheatControl::Brush(-1)),
                "Pennello più piccolo",
            );
            put(
                r(108, y, 92, 20),
                Look::Value(fill("{} × {}", &[&name, &name])),
                None,
                "Quante caselle tocca il pennello",
            );
            put(
                r(202, y, 22, 20),
                Look::Arrow(true),
                Some(CheatControl::Brush(1)),
                "Pennello più grande",
            );
        }
        Category::Buildings | Category::Units => {
            let civ = civilization(state, mission);
            for (k, words) in CIVILIZATIONS.iter().enumerate() {
                put(
                    r(8 + k as i32 * 72, LIST_Y, 70, 22),
                    Look::Tab(words, usize::from(civ) == k + 1),
                    Some(CheatControl::Civilization(k as u8 + 1)),
                    &fill(
                        "Crea le unità e gli edifici della civiltà {}",
                        &[&crate::lang::tr(&words.to_lowercase())],
                    ),
                );
            }
            let buildings = e.category == Category::Buildings;
            let classes: Vec<usize> = commands::spawn_classes(library, civ)
                .into_iter()
                .filter(|&k| crate::gameplay::ai::tree::probe(k, civ).building() == buildings)
                .collect();
            let rows = rows.saturating_sub(1).max(1);
            let first = e
                .scroll
                .min(classes.len().div_ceil(COLUMNS).saturating_sub(rows));
            for (n, &class) in classes
                .iter()
                .enumerate()
                .skip(first * COLUMNS)
                .take(rows * COLUMNS)
            {
                let n = n - first * COLUMNS;
                let (name, what, _) = about(skin, library, class, civ);
                let hint = if what.is_empty() {
                    name
                } else {
                    format!("{name}: {what}")
                };
                put(
                    r(
                        12 + (n % COLUMNS) as i32 * STEP,
                        LIST_Y + 30 + (n / COLUMNS) as i32 * STEP,
                        ICON,
                        ICON,
                    ),
                    Look::Icon(class, civ, current),
                    Some(CheatControl::Spawn(class)),
                    &hint,
                );
            }
        }
        Category::Objects => {
            for (n, &(class, owned)) in NATURE.iter().enumerate() {
                let probe = crate::gameplay::ai::tree::probe(class, 1);
                let name = library.class_label(&probe);
                put(
                    r(
                        12 + (n % COLUMNS) as i32 * STEP,
                        LIST_Y + (n / COLUMNS) as i32 * STEP,
                        ICON,
                        ICON,
                    ),
                    Look::Icon(class, 1, if owned == 1 { current } else { 0 }),
                    Some(CheatControl::Place(class)),
                    &fill(
                        "{}: clicca, poi il punto della mappa dove metterlo",
                        &[&name],
                    ),
                );
            }
        }
    }
    // Everything under the minimap.
    for item in &mut out {
        item.rect.y += MINIMAP_H;
    }
    out
}

/// The bar's ground and items, and the status line: the hint or the tool's
/// words on the left, the kingdom and the cell on the right.
pub(super) fn draw(
    skin: &MenuSkin,
    classic: &HudSkin,
    b: &mut Bitmap,
    v: &HudView,
    layout: Layout,
    buttons: &[HudButton],
) {
    let w = bar(layout);
    super::fill(b, w, [24, 20, 14, 255]);
    frame(b, w, [0x8a, 0x6a, 0x2a, 255]);
    // The minimap shows through.
    let m = minimap(layout);
    frame(
        b,
        Rect {
            x: m.x - 2,
            y: m.y - 2,
            w: m.w + 4,
            h: m.h + 4,
        },
        [0x8a, 0x6a, 0x2a, 255],
    );
    super::fill(b, m, [0; 4]);
    let list = items(classic, &skin.locale, v.state, v.mission, v.library, layout);
    super::cheat_panel::draw_items(skin, classic, b, v, w, &list, buttons);
    let s = status(layout);
    super::fill(b, s, [24, 20, 14, 255]);
    frame(b, s, [0x8a, 0x6a, 0x2a, 255]);
    let current = owner(v.state, v.mission);
    let place = match v.state.editor.cursor {
        Some([x, y]) => fill("Posizione ({}, {})", &[&x, &y]),
        None => String::new(),
    };
    let right = format!(
        "{}    {place}",
        kingdom_name(v.mission, &skin.locale, current)
    );
    let width = skin.small.measure(&right) as i32 + 12;
    text(
        &skin.small,
        b,
        &right,
        Rect {
            x: s.x + s.w - width,
            y: s.y + 3,
            w: width - 6,
            h: 14,
        },
        color::CREAM,
        false,
    );
    if let Some((from, at)) = v.state.editor.marking {
        let words = match (from, at) {
            (Some([x1, y1]), Some([x2, y2])) => fill(
                "Zona: da ({}, {}) a ({}, {})",
                &[&x1.min(x2), &y1.min(y2), &x1.max(x2), &y1.max(y2)],
            ),
            _ => {
                crate::lang::t("Trascina sulla mappa la zona col tasto sinistro (destro: annulla)")
                    .into()
            }
        };
        text(
            &skin.small,
            b,
            &words,
            Rect {
                x: s.x + 8,
                y: s.y + 3,
                w: s.w - width - 16,
                h: 14,
            },
            color::GOLD,
            false,
        );
    }
}
