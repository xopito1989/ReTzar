//! The diplomacy, the tribute and the chat on the pictures of the new menus
//! (`Interfaz DE/ventanas`), in the place of the original's windows: the
//! same controls and the same orders. They are drawn apart from the rest of
//! the interface, at the size of the screen's own pixels, as the menus are.
use super::*;
use crate::menu::definitive::{
    Definitive,
    paint::{Align, Ink, LIGHT, Light, Painter, Type, measure, wrap},
};

pub mod pages;
use pages::Told;

/// The colours of the texts of the designs, from above to below.
const STONE: Ink = Ink::Fade([222, 192, 140], [190, 156, 108]);
const BRIGHT: Ink = Ink::Fade([255, 246, 214], [246, 214, 150]);
const GOLD: Ink = Ink::Fade([253, 222, 140], [214, 150, 66]);
const DIM: Ink = Ink::Flat([112, 102, 84]);
/// The height of an interface without room to spare: on a taller one the
/// windows grow with it.
const HEIGHT: f32 = 600.;

/// The picture of a window and its size, on which every place is given.
fn pane(panel: Panel) -> Option<(&'static str, [i32; 2])> {
    Some(match panel {
        Panel::Diplomacy => ("diplomacia", [1088, 926]),
        Panel::Tribute => ("recursos", [1269, 800]),
        Panel::Chat(false) => ("mensaje", [1868, 544]),
        Panel::Chat(true) => ("mensaje_grande", [1868, 1196]),
        Panel::Quests => ("misiones", pages::QUESTS),
        Panel::Story => ("nota", pages::NOTE),
        Panel::Say => ("dialogo", pages::TALK),
        Panel::Narration => ("libro", pages::BOOK),
        _ => return None,
    })
}
/// How much the windows grow on an interface with room to spare.
fn room(layout: Layout) -> f32 {
    (layout.width as f32 / 640.)
        .min(layout.height as f32 / HEIGHT)
        .max(1.)
}
/// The size of a window on the interface, a little under the original's: what
/// is on it goes with it, all of its places being parts of its picture.
pub(super) fn size(layout: Layout, panel: Panel) -> Option<(i32, i32)> {
    let (_, [w, h]) = pane(panel)?;
    let width = match panel {
        // They take the whole screen.
        Panel::Say | Panel::Narration => return None,
        Panel::Tribute => 516.,
        Panel::Quests | Panel::Story => 500.,
        _ => 430.,
    };
    let wide = width * room(layout);
    let size = (wide.round(), wide * h as f32 / w as f32);
    Some((size.0 as i32, size.1.round() as i32))
}
/// Where the windows stand in the place of the original's.
pub(super) fn on(state: &HudState, panel: Panel) -> bool {
    state.definitive && pane(panel).is_some() && (state.stories || !pages::is(panel))
}
/// Where the picture of a window lies on the interface: that of the story
/// and that of a conversation are not the whole of theirs.
fn place(state: &HudState, layout: Layout, panel: Panel) -> Rect {
    pages::whole(state, layout, panel).unwrap_or_else(|| state.window(layout, panel))
}
/// A place of a picture `wide` pixels wide that lies at `w`.
fn placed(a: Rect, w: Rect, wide: i32) -> Rect {
    let v = |v: i32| (v as f32 * w.w as f32 / wide as f32).round() as i32;
    Rect {
        x: w.x + v(a.x),
        y: w.y + v(a.y),
        w: v(a.x + a.w) - v(a.x),
        h: v(a.y + a.h) - v(a.y),
    }
}
/// How far the message window scrolls, and where its bar lies.
pub(super) fn note_scroll(state: &HudState, text: &str) -> Option<usize> {
    on(state, Panel::Story).then(|| pages::note_limit(text))
}
pub(super) fn note_track(state: &HudState, layout: Layout) -> Option<Rect> {
    on(state, Panel::Story).then(|| pages::note_track(state.window(layout, Panel::Story)))
}
/// The thumb of a scroll bar `high` pixels high: its place in it and its
/// height.
pub(super) fn thumb(high: i32, at: usize, most: usize) -> (i32, i32) {
    let h = (high as f32 * 12. / (most + 12) as f32).round() as i32;
    let y = (high - h) as f32 * at as f32 / most.max(1) as f32;
    (y.round() as i32, h)
}
/// The wait for the players: its window and its button, over all the rest.
pub(super) use pages::{wait_button, waiting};

const fn at(x: i32, y: i32, w: i32, h: i32) -> Rect {
    Rect { x, y, w, h }
}
// The places, on the pictures.
const ATTITUDES: [(i32, u32, &str, &str); 3] = [
    (468, diplomacy::ALLY, "D_ALLIES", "aliados"),
    (538, diplomacy::NEUTRAL, "D_NEUTRAL", "neutrales"),
    (610, diplomacy::ENEMY, "D_ENEMIES", "enemigos"),
];
const SHARES: [(i32, u32, &str, &str); 3] = [
    (724, diplomacy::VISION, "D_SHARED VISION", "vision"),
    (
        794,
        diplomacy::RESOURCES,
        "D_SHARED RESOURCES",
        "comparte_recursos",
    ),
    (
        864,
        diplomacy::UNITS,
        "D_SHARED UNIT CONTROL",
        "comparte_unidades",
    ),
];
const RECIPIENTS: [(i32, Recipients, &str, &str); 4] = [
    (138, Recipients::All, "CH_ALL", "a_todos"),
    (348, Recipients::Allies, "CH_ALLIES", "a_aliados"),
    (558, Recipients::Enemies, "CH_ENEMIES", "a_enemigos"),
    (1593, Recipients::Custom, "CH_CUSTOM", "a_elegidos"),
];
const AMOUNTS: [(i32, &str); 4] = [
    (437, "cantidad_oro"),
    (631, "cantidad_piedra"),
    (825, "cantidad_comida"),
    (1020, "cantidad_madera"),
];
const WRITING: Rect = at(172, 220, 1514, 66);
/// A kingdom of the large chat: two columns of four.
fn chosen(i: usize) -> Rect {
    let (column, row) = (i as i32 / 4, i as i32 % 4);
    at(140 + 800 * column, 490 + 140 * row, 100, 100)
}
fn toggle(x: i32, row: usize) -> Rect {
    at(x, 144 + 70 * row as i32, 61, 61)
}
fn amount(res: usize, row: usize) -> Rect {
    at(AMOUNTS[res].0, 131 + 68 * row as i32, 181, 60)
}

/// The controls of a window: their places on its picture, their hints (the
/// keys of `LOCAL/HELP.INI`), and whether they are on.
type Control = (Rect, &'static str, HudAction, bool);
fn controls(state: &HudState, mission: &MissionWorld, panel: Panel) -> Vec<Control> {
    let mut out: Vec<Control> = Vec::new();
    let kingdoms = other_kingdoms(mission);
    let shared = mission.game_rules.share_resources;
    match panel {
        Panel::Diplomacy => {
            for (row, &owner) in kingdoms.iter().enumerate() {
                for (x, bit, hint, _) in ATTITUDES {
                    out.push((toggle(x, row), hint, HudAction::Relation(owner, bit), false));
                }
                for (x, bit, hint, _) in SHARES {
                    if share_offered(state, mission, owner, bit) {
                        out.push((toggle(x, row), hint, HudAction::Share(owner, bit), false));
                    }
                }
            }
            let light = at(73, 672, 57, 56);
            out.push((light, "D_SHARED_VICTORY", HudAction::SharedVictory, false));
            if shared {
                out.push((
                    at(585, 666, 412, 59),
                    "D_TRIBUTE",
                    HudAction::Tribute,
                    false,
                ));
            }
            out.push((at(84, 774, 412, 60), "D_ACCEPT", HudAction::Accept, false));
            out.push((at(585, 774, 412, 60), "D_CANCEL", HudAction::Close, false));
        }
        Panel::Tribute => {
            for (row, &owner) in kingdoms.iter().enumerate() {
                for res in 0..4 {
                    let action = HudAction::Amount(owner, res as u8);
                    out.push((amount(res, row), "T_AMOUNT", action, false));
                }
            }
            out.push((at(72, 668, 410, 60), "T_SEND", HudAction::Send, false));
            out.push((at(768, 668, 410, 60), "T_CANCEL", HudAction::Close, false));
        }
        Panel::Chat(large) => {
            out.push((WRITING, "CH_BOX", HudAction::Inert, false));
            for (x, to, hint, _) in RECIPIENTS {
                let on = state.chat.to == to;
                out.push((at(x, 330, 107, 107), hint, HudAction::Recipients(to), on));
            }
            if large {
                for (i, &owner) in kingdoms.iter().enumerate() {
                    let on = state.chat.custom[owner as usize - 1];
                    let action = HudAction::ChatTo(owner);
                    out.push((chosen(i), "CH_SELECT_PLAYER", action, on));
                }
            }
        }
        _ => {}
    }
    let side = match panel {
        Panel::Chat(_) => 125,
        Panel::Diplomacy => 72,
        _ => 66,
    };
    // The ball has no hint.
    out.push((
        at(0, 0, side, side),
        "",
        HudAction::Help,
        state.help.is_some(),
    ));
    out
}
/// The same as controls of the interface.
pub(super) fn widgets(
    skin: &HudSkin,
    locale: &Ini,
    state: &HudState,
    layout: Layout,
    mission: &MissionWorld,
    panel: Panel,
) -> Vec<HudButton> {
    let w = place(state, layout, panel);
    let wide = pane(panel).map_or(w.w, |(_, [w, _])| w);
    if pages::is(panel) {
        return pages::controls(locale, state, panel)
            .into_iter()
            .map(|(a, label, action, active)| HudButton {
                rect: placed(a, w, wide),
                label,
                action,
                active,
            })
            .collect();
    }
    controls(state, mission, panel)
        .into_iter()
        .map(|(a, hint, action, active)| HudButton {
            rect: placed(a, w, wide),
            label: if hint.is_empty() {
                String::new()
            } else {
                skin.hints.label("HELP", hint)
            },
            action,
            active,
        })
        .collect()
}

/// The windows open, in the screen's own pixels, and where their picture
/// lies: `factor` of them to a pixel of the interface. None without one.
#[allow(clippy::too_many_arguments)]
pub fn render(
    skin: &MenuSkin,
    classic: &HudSkin,
    hd: &Definitive,
    state: &HudState,
    mission: &MissionWorld,
    library: &ObjectLibrary,
    told: &Told,
    layout: Layout,
    factor: f32,
) -> Option<(Bitmap, [f32; 2])> {
    let panel = state.panel.filter(|&p| on(state, p));
    let (art, cache) = hd.windows()?;
    let wait = waiting(state, layout).filter(|_| art.stories());
    if panel.is_none() && wait.is_none() {
        return None;
    }
    // The diplomacy lies under the tributes, its buttons up.
    let mut open = Vec::new();
    if let Some(panel) = panel {
        open.push((panel, place(state, layout, panel), true));
    }
    if panel == Some(Panel::Tribute) {
        let under = Panel::Diplomacy;
        open.insert(0, (under, state.window(layout, under), false));
    }
    let buttons = super::widgets(classic, &skin.locale, state, layout, mission, library);
    let hint = panel.and_then(|p| helped(state, state.window(layout, p), &buttons));
    let hint = hint.map(|(text, [x, y])| {
        // As the original's, 20 pixels below the pointer, its width that of
        // the text, pushed left by the pointer's place on the screen.
        let w = measure(Type::Body, 15., text).ceil() as i32 + 20;
        let x = (x - x * w / layout.width.max(1)).max(0);
        (text, at(x, (y + 20).min(layout.height - 20), w, 20))
    });
    // All of them in one picture.
    let screen = (panel == Some(Panel::Narration)).then(|| at(0, 0, layout.width, layout.height));
    let all = (open.iter().map(|o| o.1))
        .chain(hint.iter().map(|h| h.1))
        .chain(wait)
        .chain(screen);
    let edges = all.fold([i32::MAX, i32::MAX, 0, 0], |[l, t, r, b], a| {
        let (right, foot) = (
            (a.x + a.w).min(layout.width),
            (a.y + a.h).min(layout.height),
        );
        [
            l.min(a.x.max(0)),
            t.min(a.y.max(0)),
            r.max(right),
            b.max(foot),
        ]
    });
    let [left, top, right, foot] = edges.map(|v| (v as f32 * factor).round());
    if right <= left || foot <= top {
        return None;
    }
    let mut out = Bitmap {
        width: (right - left) as u32,
        height: (foot - top) as u32,
        rgba: vec![0; ((right - left) * (foot - top)) as usize * 4],
    };
    if screen.is_some() {
        // Behind the book, black.
        for p in out.rgba.chunks_exact_mut(4) {
            p[3] = 255;
        }
    }
    let origin = |x: i32, y: i32| [x as f32 * factor - left, y as f32 * factor - top];
    for (panel, w, live) in open {
        let (_, [wide, _]) = pane(panel)?;
        let f = w.w as f32 * factor / wide as f32;
        let mut p = Painter::onto(out, f, origin(w.x, w.y), cache);
        draw(
            &mut p, skin, classic, hd, state, mission, library, told, panel, live, &buttons,
        );
        out = p.out;
    }
    if let Some(w) = wait {
        let f = w.w as f32 * factor / pages::WAIT[0] as f32;
        let mut p = Painter::onto(out, f, origin(w.x, w.y), cache);
        let light = lights(state, &buttons, true)(HudAction::LeaveGame);
        pages::draw_wait(&mut p, skin, classic, art, state, mission, light);
        out = p.out;
    }
    if let Some((text, a)) = hint {
        let mut p = Painter::onto(out, factor, origin(0, 0), cache);
        p.fill(a, [20, 16, 12], 0.96);
        p.rim(a, [206, 158, 80], 0.95);
        p.text(Type::Body, 15., text, a, LIGHT, Align::Centre);
        out = p.out;
    }
    Some((out, [left, top]))
}
/// The light of each control of a window, by what it does.
fn lights<'a>(
    state: &'a HudState,
    buttons: &'a [HudButton],
    live: bool,
) -> impl Fn(HudAction) -> Light + 'a {
    let under = state.hover.and_then(|i| buttons.get(i)).map(|b| b.action);
    let under = under.filter(|_| live && state.help.is_none());
    move |action| match (live && state.press == Some(action), under == Some(action)) {
        (true, true) => Light::Down,
        (_, true) => Light::Lit,
        _ => Light::Plain,
    }
}
/// The hint of the control under the pointer, with the help ball on.
fn helped<'a>(
    state: &HudState,
    window: Rect,
    buttons: &'a [HudButton],
) -> Option<(&'a str, [i32; 2])> {
    let p = state.help?;
    let button = buttons
        .iter()
        .rev()
        .find(|b| b.rect.has(p[0] as f32, p[1] as f32))?;
    (inside(button.rect, window) && !button.label.is_empty()).then_some((button.label.as_str(), p))
}

#[allow(clippy::too_many_arguments)]
fn draw(
    p: &mut Painter,
    skin: &MenuSkin,
    classic: &HudSkin,
    hd: &Definitive,
    state: &HudState,
    mission: &MissionWorld,
    library: &ObjectLibrary,
    told: &Told,
    panel: Panel,
    live: bool,
    buttons: &[HudButton],
) {
    let (Some((name, [w, h])), Some((art, _))) = (pane(panel), hd.windows()) else {
        return;
    };
    let sans = Type::Sans;
    let label = |key: &str, name: &str| skin.locale.label(key, name);
    p.file(&format!("ventana {name}"), at(0, 0, w, h), || {
        art.pane(name)
    });
    let light = lights(state, buttons, live);
    if pages::is(panel) {
        pages::draw(
            p, skin, classic, art, state, mission, library, told, panel, &light,
        );
        return;
    }
    // One of the two states of a piece, side by side: on and off.
    let half = |p: &mut Painter, name: &str, on: bool, a: Rect, light: Light| {
        let b = art.piece(name);
        let wide = b.width / 2;
        if let Ok(cut) = b.crop(if on { 0 } else { wide }, 0, wide, b.height) {
            p.sprite(&format!("{name} {on}"), &cut, a, light);
        }
    };
    let button = |p: &mut Painter, name: &str, a: Rect, text: String, light: Light| {
        p.sprite(name, art.piece(name), a, light);
        let d = 2 * i32::from(light == Light::Down);
        let to = at(a.x + 24 + d, a.y + d, a.w - 48, a.h);
        let ink = match light {
            Light::Dim => DIM,
            Light::Lit => BRIGHT,
            _ => STONE,
        };
        p.text(sans, a.h as f32 * 0.54, &text, to, ink, Align::Centre);
    };
    // The colour of a kingdom in the middle of its frame.
    let colour = |p: &mut Painter, owner: u8, a: Rect| {
        let Some(slot) = mission.color_slot(owner) else {
            return;
        };
        let c = classic.player_colors[slot];
        let tinted = tint(art.piece("fila_color"), c);
        p.sprite(&format!("fila_color {c:?}"), &tinted, a, Light::Plain);
    };
    let row = |p: &mut Painter, owner: u8, [square, x, y]: [i32; 3], wide: i32| {
        let kingdom = &mission.kingdoms[owner as usize - 1];
        colour(p, owner, at(square, y, 59, 62));
        let b = art.piece("fila_nombre");
        p.plate("fila_nombre", b, 14, at(x, y, wide, 62), Light::Plain);
        let race =
            ["raza_0", "raza_1", "raza_2"][kingdom_race(mission, owner).clamp(0, 2) as usize];
        p.picture(
            race,
            art.piece(race),
            at(x + 10, y + 9, 50, 44),
            Light::Plain,
        );
        let mut room = wide - 82;
        if kingdom.computer {
            room -= 42;
            let to = at(x + wide - 48, y + 13, 38, 35);
            p.picture("ordenador", art.piece("ordenador"), to, Light::Plain);
        }
        let to = at(x + 67, y, room, 60);
        p.text(sans, 31.5, &kingdom.name, to, STONE, Align::Left);
    };
    let kingdoms = other_kingdoms(mission);
    match panel {
        Panel::Diplomacy => {
            let title = label("diplomacy", "t_title");
            p.text(sans, 28., &title, at(87, 72, 900, 36), STONE, Align::Left);
            let player = mission.player();
            let d = state.diplomacy(mission);
            for (i, &owner) in kingdoms.iter().enumerate() {
                row(p, owner, [72, 142, 145 + 70 * i as i32], 302);
                let word = diplomacy_word(d, player, owner);
                for (x, bit, _, name) in ATTITUDES {
                    let on = word & diplomacy::ATTITUDE == bit
                        || (bit == diplomacy::ENEMY && word & diplomacy::ATTITUDE == 0);
                    let light = light(HudAction::Relation(owner, bit));
                    half(p, name, on, toggle(x, i), light);
                }
                for (x, bit, _, name) in SHARES {
                    let off = !share_offered(state, mission, owner, bit);
                    let light = match off {
                        true => Light::Dim,
                        false => light(HudAction::Share(owner, bit)),
                    };
                    half(p, name, word & bit != 0 && !off, toggle(x, i), light);
                }
            }
            let shared = kingdoms
                .iter()
                .all(|&owner| diplomacy_word(d, player, owner) & diplomacy::VICTORY != 0);
            let look = light(HudAction::SharedVictory);
            half(p, "luz", shared, at(73, 672, 57, 56), look);
            let text = label("diplomacy", "shvictory");
            p.text(sans, 28.5, &text, at(146, 672, 430, 56), STONE, Align::Left);
            let look = match mission.game_rules.share_resources {
                true => light(HudAction::Tribute),
                false => Light::Dim,
            };
            let text = label("diplomacy", "tribute");
            button(p, "boton_tributos", at(585, 666, 412, 59), text, look);
            for (x, key, action) in [
                (84, "accept", HudAction::Accept),
                (585, "cancel", HudAction::Close),
            ] {
                let text = label("diplomacy", key);
                button(
                    p,
                    "boton_diplomacia",
                    at(x, 774, 412, 60),
                    text,
                    light(action),
                );
            }
        }
        Panel::Tribute => {
            let title = label("tribute", "t_title");
            p.text(sans, 27., &title, at(58, 81, 900, 36), STONE, Align::Left);
            for (i, &owner) in kingdoms.iter().enumerate() {
                row(p, owner, [61, 130, 131 + 68 * i as i32], 293);
                for (res, (_, name)) in AMOUNTS.into_iter().enumerate() {
                    let a = amount(res, i);
                    let look = light(HudAction::Amount(owner, res as u8));
                    p.sprite(name, art.piece(name), a, look);
                    let n = state.tribute[owner as usize - 1][res].to_string();
                    let to = at(a.x + 60, a.y, 103, a.h);
                    let white = Ink::Flat([255, 255, 255]);
                    p.text(sans, 30., &n, to, white, Align::Right);
                }
            }
            for (x, key, action) in [
                (72, "send", HudAction::Send),
                (768, "cancel", HudAction::Close),
            ] {
                let text = label("tribute", key);
                button(
                    p,
                    "boton_recursos",
                    at(x, 668, 410, 60),
                    text,
                    light(action),
                );
            }
        }
        Panel::Chat(large) => {
            let title = label("chat", "t_chat");
            p.text(sans, 54., &title, at(145, 122, 1500, 64), GOLD, Align::Left);
            // The end of a line longer than its box is what is being
            // written, with the caret.
            let mut line = format!("{}|", state.chat.text);
            while measure(sans, 44., &line) > WRITING.w as f32 {
                line.remove(0);
            }
            p.text(sans, 44., &line, WRITING, GOLD, Align::Left);
            for (x, to, _, name) in RECIPIENTS {
                let look = light(HudAction::Recipients(to));
                half(p, name, state.chat.to == to, at(x, 330, 107, 107), look);
            }
            if large {
                for (i, &owner) in kingdoms.iter().enumerate() {
                    let a = chosen(i);
                    let on = state.chat.custom[owner as usize - 1];
                    half(p, "luz", on, a, light(HudAction::ChatTo(owner)));
                    colour(p, owner, at(a.x + 116, a.y, 95, 100));
                    let b = art.piece("fila_nombre");
                    let plate = at(a.x + 226, a.y, 510, 100);
                    p.plate("fila_nombre", b, 14, plate, Light::Plain);
                    let name = &mission.kingdoms[owner as usize - 1].name;
                    let to = at(plate.x + 26, a.y, 458, 98);
                    p.text(sans, 46., name, to, STONE, Align::Left);
                }
            }
        }
        _ => {}
    }
    // The ball: red while its mode is on.
    let (name, side) = match panel {
        Panel::Diplomacy => ("ayuda_diplomacia", 72),
        Panel::Tribute => ("ayuda", 66),
        _ => ("ayuda_mensaje", 125),
    };
    let on = live && state.help.is_some();
    half(p, name, on, at(0, 0, side, side), light(HudAction::Help));
}

/// The frame of a colour, red in the design, with another in its place: the
/// light and the shade of the red go on.
fn tint(b: &Bitmap, c: [u8; 3]) -> Bitmap {
    let mut b = b.clone();
    for p in b.rgba.chunks_exact_mut(4) {
        let [red, green, blue] = [p[0], p[1], p[2]].map(i32::from);
        let grey = green.max(blue);
        let much = red - grey;
        if much < 24 {
            continue;
        }
        // How much of the pixel is the colour, over the grey of the stone.
        let k = (much as f32 / 200.).min(1.);
        for i in 0..3 {
            let full = c[i] as f32 * red as f32 / 250.;
            p[i] = (full * k + grey.min(red) as f32 * (1. - k)).min(255.) as u8;
        }
    }
    b
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::watching::tests::open;

    /// Every control of the original's windows is there with the same order,
    /// whole, within the window and apart from the others, on every screen.
    /// With `RETZAR_PICTURES` and `RETZAR_PICTURES_HD` (the folder of the
    /// pictures) the windows are kept as pictures.
    #[test]
    #[ignore = "Requires the game data (TZAR_DATA_ROOT: the installation or ReTzar.dat)"]
    fn the_windows_have_the_controls_of_the_original() {
        let assets = GameAssets::open(crate::vfs::test_root()).unwrap();
        let classic = HudSkin::load(&assets).unwrap();
        let mut skin = MenuSkin::load(&assets).unwrap();
        if let Some(folder) = std::env::var_os("RETZAR_PICTURES_HD") {
            let hd = Definitive::load(std::path::Path::new(&folder), assets.clone()).unwrap();
            assert!(hd.windows().is_some());
            skin.definitive = Some(std::sync::Arc::new(hd));
        }
        let mut w = open(&assets, 8, Default::default());
        w.m.simulation = Some(w.sim);
        w.m.kingdoms[2].name = "Un nombre bastante largo".into();
        let mut state = HudState::default();
        let portraits = HashMap::new();
        let told = Told {
            title: "",
            description: "",
            portraits: &portraits,
        };
        state.tribute[1] = [100, 25_000, 0, 1500];
        state.chat.text = "¿Atacamos juntos? ".repeat(8);
        state.chat.to = Recipients::Custom;
        state.chat.custom[1] = true;
        for shared in [true, false] {
            w.m.game_rules.share_resources = shared;
            for (width, height) in [(800, 600), (1067, 600), (1600, 900), (1920, 1080)] {
                let left = width != 1067;
                let layout = Layout {
                    width,
                    height,
                    left,
                };
                for panel in [
                    Panel::Diplomacy,
                    Panel::Tribute,
                    Panel::Chat(false),
                    Panel::Chat(true),
                ] {
                    state.panel = Some(panel);
                    let list = |state: &HudState| {
                        let all = widgets(&classic, &skin.locale, state, layout, &w.m, panel);
                        let frame = state.window(layout, panel);
                        assert!(all.iter().all(|b| inside(b.rect, frame)), "{panel:?}");
                        all
                    };
                    state.definitive = true;
                    let new = list(&state);
                    let every = |state: &HudState| -> Vec<HudAction> {
                        let frame = state.window(layout, panel);
                        super::super::widgets(&classic, &skin.locale, state, layout, &w.m, &w.lib)
                            .into_iter()
                            .filter(|b| inside(b.rect, frame))
                            .map(|b| b.action)
                            .collect()
                    };
                    let of_new = every(&state);
                    state.definitive = false;
                    assert_eq!(of_new, every(&state), "{panel:?} {width}");
                    state.definitive = true;
                    for (i, a) in new.iter().enumerate() {
                        let f = state.window(layout, panel);
                        assert!(f.x >= 0 && f.y >= 0 && f.x + f.w <= width && f.y + f.h <= height);
                        for b in &new[..i] {
                            let (a, b) = (a.rect, b.rect);
                            assert!(
                                a.x >= b.x + b.w
                                    || b.x >= a.x + a.w
                                    || a.y >= b.y + b.h
                                    || b.y >= a.y + a.h,
                                "{panel:?}: {a:?} {b:?}"
                            );
                        }
                    }
                    let (Some(hd), Some(to)) =
                        (&skin.definitive, std::env::var_os("RETZAR_PICTURES"))
                    else {
                        continue;
                    };
                    let (b, _) =
                        render(&skin, &classic, hd, &state, &w.m, &w.lib, &told, layout, 1.)
                            .unwrap();
                    if width == 1920 {
                        let name = format!("juego-{panel:?}-{shared}.png");
                        std::fs::write(std::path::Path::new(&to).join(name), b.to_png().unwrap())
                            .unwrap();
                    }
                }
            }
        }
    }

    /// A spectator changes how they see the players and gives no order.
    #[test]
    fn a_spectator_only_changes_their_own_view() {
        let mut state = HudState {
            watch: Some(Watch {
                live: true,
                ..Default::default()
            }),
            ..Default::default()
        };
        for action in [
            HudAction::WatchFog(2, true),
            HudAction::WatchExplored(2, false),
        ] {
            assert!(!state.blocked(action));
        }
        for action in [
            HudAction::Relation(2, diplomacy::ALLY),
            HudAction::Share(2, diplomacy::VISION),
            HudAction::SharedVictory,
            HudAction::Accept,
            HudAction::Tribute,
            HudAction::Amount(2, 0),
            HudAction::Send,
            HudAction::Chat,
            HudAction::Recipients(Recipients::All),
            HudAction::ChatTo(2),
            HudAction::Command(0),
            HudAction::ReplayStop,
            HudAction::ReplaySkip(30),
            HudAction::ReplaySeek,
            HudAction::ReplayExplore(true),
            HudAction::ReplayFog(false),
        ] {
            assert!(state.blocked(action), "{action:?}");
        }
        // Each player has their own choice, whoever is being looked at.
        let w = state.watch.as_mut().unwrap();
        w.looks.entry(2).or_default().fog = true;
        w.looks.entry(3).or_default().explored = true;
        assert!(w.look(2).fog && !w.look(2).explored);
        assert!(!w.look(3).fog && w.look(3).explored);
        assert!(w.look(1).whole());
    }
}
