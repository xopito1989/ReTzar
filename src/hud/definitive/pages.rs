//! The windows of a mission on the pictures of the new menus: the objectives
//! (`D_QUESTS`), the message (`D_MESSAGE`), the story (`S_SCRPLAY`), whose
//! book fills the screen, and the conversations (`D_DIALOG`), in the place
//! of the bubbles; and the wait for the players of a network game
//! (`D_WAIT4PLAYERS`). A folder of pictures from before them leaves the
//! original's.
use super::*;
use crate::menu::definitive::windows::Art;

/// What the windows of a mission show, besides the state of the interface.
#[derive(Clone, Copy)]
pub struct Told<'a> {
    pub title: &'a str,
    pub description: &'a str,
    pub portraits: &'a HashMap<String, Bitmap>,
}
impl Told<'_> {
    fn portrait(&self, path: &str) -> Option<&Bitmap> {
        let key = path.replace('\\', "/").to_ascii_uppercase();
        self.portraits.get(&key)
    }
}

pub(super) const QUESTS: [i32; 2] = [1173, 864];
pub(super) const NOTE: [i32; 2] = [1250, 800];
pub(super) const TALK: [i32; 2] = [1250, 800];
pub(super) const BOOK: [i32; 2] = [2048, 864];
pub(super) const WAIT: [i32; 2] = [960, 1052];
/// The part of the book's picture that is the design; what is on its right
/// only fills wide screens.
const BOOK_DESIGN: i32 = 1152;

const INK: [u8; 3] = [44, 27, 14];
const PORTRAIT: Rect = at(120, 125, 222, 222);
const SPEAKER_ICON: Rect = at(161, 166, 140, 140);
const NAME: Rect = at(114, 404, 236, 64);
const QUEST_PORTRAITS: [Rect; 2] = [at(113, 143, 209, 209), at(113, 448, 209, 209)];
const QUEST_TEXTS: [Rect; 2] = [at(414, 128, 634, 240), at(414, 454, 634, 200)];
const QUEST_CLOSE: Rect = at(579, 713, 502, 67);
const QUEST_BACK: Rect = at(92, 717, 59, 59);
const QUEST_NEXT: Rect = at(449, 717, 61, 59);
const NOTE_TEXT: Rect = at(440, 132, 640, 430);
const NOTE_BAR: Rect = at(1106, 142, 14, 404);
const NOTE_CLOSE: Rect = at(514, 641, 528, 71);
const NOTE_SIZE: f32 = 29.;
const NOTE_STEP: i32 = 37;
const TALK_TEXT: Rect = at(440, 128, 674, 318);
const TALK_ROWS: Rect = at(130, 532, 990, 156);
const TALK_VOICE: Rect = at(312, 315, 32, 32);
const STORY_TEXT: Rect = at(474, 238, 324, 562);
const STORY_PICTURE: Rect = at(125, 404, 295, 320);
const STORY_CLOSE: Rect = at(160, 731, 220, 42);
const WAIT_TITLE: Rect = at(110, 104, 740, 150);
const WAIT_ROWS: Rect = at(120, 280, 720, 520);
const WAIT_QUIT: Rect = at(236, 841, 487, 90);

/// Whether `panel` is one of these windows.
pub(super) fn is(panel: Panel) -> bool {
    matches!(
        panel,
        Panel::Quests | Panel::Story | Panel::Narration | Panel::Say
    )
}

/// Where the picture of a window that takes the whole screen lies.
pub(super) fn whole(state: &HudState, layout: Layout, panel: Panel) -> Option<Rect> {
    match panel {
        // The book as high as the screen and at its left; a narrow screen
        // has the design whole, between two black bands.
        Panel::Narration => {
            let [w, h] = BOOK.map(|v| v as f32);
            let k = (layout.height as f32 / h).min(layout.width as f32 / BOOK_DESIGN as f32);
            let tall = (h * k).round() as i32;
            Some(at(
                0,
                (layout.height - tall) / 2,
                (w * k).round() as i32,
                tall,
            ))
        }
        // Low on the screen, or high when who speaks is there.
        Panel::Say => {
            let [w, h] = TALK.map(|v| v as f32);
            let wide = (500. * room(layout)).round();
            let tall = (wide * h / w).round() as i32;
            let edge = layout.height / 40;
            let first = state.say.first();
            let high = first
                .and_then(|b| b.speaker)
                .is_some_and(|[_, y]| y > layout.height / 2);
            let y = if high {
                edge
            } else {
                layout.height - tall - edge
            };
            let wide = wide as i32;
            Some(at((layout.width - wide) / 2, y.max(0), wide, tall))
        }
        _ => None,
    }
}
/// The wait for the players, in the middle of the screen; at the top of the
/// map once the game had begun.
pub(in crate::hud) fn waiting(state: &HudState, layout: Layout) -> Option<Rect> {
    let wait = state.awaited.as_ref()?;
    if !(state.definitive && state.stories) {
        return None;
    }
    let wide = (300. * room(layout)).round();
    let tall = (wide * WAIT[1] as f32 / WAIT[0] as f32).round() as i32;
    let wide = wide as i32;
    let y = match wait.playing {
        true => layout.play().y + 8,
        false => (layout.height - tall) / 2,
    };
    Some(at((layout.width - wide) / 2, y, wide, tall))
}
/// The button of the wait, on the interface.
pub(in crate::hud) fn wait_button(state: &HudState, layout: Layout) -> Option<HudButton> {
    let w = waiting(state, layout)?;
    Some(HudButton {
        rect: placed(WAIT_QUIT, w, WAIT[0]),
        label: String::new(),
        action: HudAction::LeaveGame,
        active: false,
    })
}

/// A text in lines, in the greatest size that leaves it inside its place.
fn fitted(face: Type, text: &str, a: Rect, from: f32, least: f32) -> (f32, i32, Vec<String>) {
    let mut size = from;
    loop {
        let lines = wrap(face, size, text, a.w as f32);
        let step = (size * 1.28).round() as i32;
        if lines.len() as i32 * step <= a.h || size <= least {
            return (size, step, lines);
        }
        size -= 1.;
    }
}
/// The lines of the message, as many as its text has.
fn note(text: &str) -> Vec<String> {
    wrap(Type::Body, NOTE_SIZE, text, NOTE_TEXT.w as f32)
}
/// How far the message scrolls.
pub fn note_limit(text: &str) -> usize {
    note(text).len().saturating_sub(note_rows())
}
fn note_rows() -> usize {
    (NOTE_TEXT.h / NOTE_STEP) as usize
}
/// The place of the message's scroll bar, on the interface.
pub fn note_track(w: Rect) -> Rect {
    placed(NOTE_BAR, w, NOTE[0])
}

/// A phrase offered in a conversation: its answer, its place and its lines.
type Row = (usize, Rect, Vec<String>);
/// The phrases offered, in the greatest size that leaves room for all.
fn rows(state: &HudState) -> (f32, i32, Vec<Row>) {
    let offered: Vec<&(usize, String)> = (state.say.iter())
        .filter(|b| !b.single)
        .flat_map(|b| &b.rows)
        .collect();
    let a = TALK_ROWS;
    let mut size = 28_f32;
    loop {
        let step = (size * 1.2).round() as i32;
        let gap = (size / 4.) as i32;
        let lines: Vec<Vec<String>> = offered
            .iter()
            .map(|(_, text)| wrap(Type::Body, size, text, (a.w - 40) as f32))
            .collect();
        let high = |l: &Vec<String>| l.len() as i32 * step + gap;
        let all: i32 = lines.iter().map(high).sum();
        if all <= a.h || size <= 13. {
            let mut y = a.y + ((a.h - all) / 2).max(0);
            let list = offered.iter().zip(lines).map(|(&&(answer, _), lines)| {
                let h = high(&lines);
                let row = (answer, at(a.x, y, a.w, h), lines);
                y += h;
                row
            });
            return (size, step, list.collect());
        }
        size -= 1.;
    }
}

/// The controls of a window: their places on its picture.
pub(super) fn controls(locale: &Ini, state: &HudState, panel: Panel) -> Vec<Control> {
    let close = |section: &str| locale.label(section, "close");
    match panel {
        Panel::Quests => vec![
            (QUEST_CLOSE, close("wnd_quests"), HudAction::Close, false),
            (QUEST_BACK, String::new(), HudAction::Page(-1), false),
            (QUEST_NEXT, String::new(), HudAction::Page(1), false),
        ],
        Panel::Story => vec![(NOTE_CLOSE, close("wnd_message"), HudAction::Close, false)],
        Panel::Narration => vec![(STORY_CLOSE, close("general"), HudAction::Close, false)],
        Panel::Say => {
            let mut out = Vec::new();
            if state.say.iter().any(|b| b.voiced) {
                let on = !state.voices_off;
                out.push((TALK_VOICE, String::new(), HudAction::SayVoices, on));
            }
            if state.say.first().is_some_and(|b| b.speaker.is_some()) {
                out.push((PORTRAIT, String::new(), HudAction::SayEye(0), false));
            }
            for (answer, a, lines) in rows(state).2 {
                out.push((a, lines.join(" "), HudAction::Answer(answer), false));
            }
            // A line being said goes on with a click anywhere on the window.
            if state.say.iter().any(|b| b.single) {
                let all = at(0, 0, TALK[0], TALK[1]);
                out.push((all, String::new(), HudAction::Answer(0), false));
            }
            out
        }
        _ => Vec::new(),
    }
}
/// A control: its place, its hint, what it does and whether it is on.
type Control = (Rect, String, HudAction, bool);

/// The light of a control, by what it does.
type Lights<'a> = &'a dyn Fn(HudAction) -> Light;

fn button(p: &mut Painter, art: &Art, name: &'static str, a: Rect, text: &str, light: Light) {
    p.sprite(name, art.piece(name), a, light);
    let d = 2 * i32::from(light == Light::Down);
    let ink = if light == Light::Lit { BRIGHT } else { STONE };
    let size = (a.h as f32 * 0.5).min(34.);
    let to = at(a.x + 40 + d, a.y + d, a.w - 80, a.h);
    p.text(Type::Head, size, text, to, ink, Align::Centre);
}
fn portrait(p: &mut Painter, told: &Told, path: &str, a: Rect) {
    if let Some(image) = told.portrait(path) {
        let key = format!("retrato {}", path.to_ascii_uppercase());
        p.picture(&key, image, a, Light::Plain);
    }
}
fn paragraph(p: &mut Painter, a: Rect, text: &str, from: f32) {
    let (size, step, lines) = fitted(Type::Body, text, a, from, LEAST);
    for (i, line) in lines.iter().take((a.h / step) as usize).enumerate() {
        let to = at(a.x, a.y + i as i32 * step, a.w, step);
        p.text(Type::Body, size, line, to, PAPER, Align::Left);
    }
}
/// The smallest letters of their texts.
const LEAST: f32 = 12.;
/// The texts of these windows, light on the dark marble.
const PAPER: Ink = Ink::Flat([238, 218, 176]);

#[allow(clippy::too_many_arguments)]
pub(super) fn draw(
    p: &mut Painter,
    skin: &MenuSkin,
    classic: &HudSkin,
    art: &Art,
    state: &HudState,
    mission: &MissionWorld,
    library: &ObjectLibrary,
    told: &Told,
    panel: Panel,
    light: Lights,
) {
    let label = |key: &str, name: &str| skin.locale.label(key, name);
    let message = mission.message.as_ref();
    match panel {
        Panel::Quests => {
            let title = label("wnd_quests", "curquest");
            let to = at(80, 57, 1013, 40);
            p.text(Type::Head, 32., &title, to, GOLD, Align::Centre);
            if mission.quests.is_empty() {
                paragraph(p, QUEST_TEXTS[0], &label("wnd_quests", "none"), 29.);
            }
            let page = state.scroll;
            for (i, quest) in mission.quests.iter().skip(page * 2).take(2).enumerate() {
                portrait(p, told, &quest.portrait, QUEST_PORTRAITS[i]);
                paragraph(p, QUEST_TEXTS[i], &quest.text, 29.);
            }
            for (name, a, n) in [
                ("flecha_izquierda", QUEST_BACK, -1),
                ("flecha_derecha", QUEST_NEXT, 1),
            ] {
                p.sprite(name, art.piece(name), a, light(HudAction::Page(n)));
            }
            let pages = mission.quests.len().div_ceil(2).max(1);
            let text = format!("{} {}/{pages}", label("wnd_quests", "page"), page + 1);
            let to = at(160, 717, 282, 59);
            p.text(Type::Body, 27., &text, to, STONE, Align::Centre);
            let text = label("wnd_quests", "close");
            let look = light(HudAction::Close);
            button(p, art, "boton_misiones", QUEST_CLOSE, &text, look);
        }
        Panel::Story => {
            let name = message.map(|m| m.title.as_str()).filter(|t| !t.is_empty());
            let text = story_text(mission, told.title, told.description);
            for (i, line) in note(&text)
                .iter()
                .skip(state.scroll)
                .take(note_rows())
                .enumerate()
            {
                let y = NOTE_TEXT.y + i as i32 * NOTE_STEP;
                let to = at(NOTE_TEXT.x, y, NOTE_TEXT.w + 16, NOTE_STEP);
                p.text(Type::Body, NOTE_SIZE, line, to, PAPER, Align::Left);
            }
            if let Some(m) = message {
                portrait(p, told, &m.portrait, PORTRAIT);
            }
            let name = name.unwrap_or(told.title);
            p.text(Type::Head, 27., name, NAME, GOLD, Align::Centre);
            if state.scroll_max > 0 {
                p.groove(NOTE_BAR, false);
                let (y, h) = thumb(NOTE_BAR.h, state.scroll, state.scroll_max);
                let a = at(NOTE_BAR.x + 2, NOTE_BAR.y + y + 2, NOTE_BAR.w - 4, h - 4);
                p.fill(a, [206, 158, 80], 0.9);
            }
            let text = label("wnd_message", "close");
            let look = light(HudAction::Close);
            button(p, art, "boton_nota", NOTE_CLOSE, &text, look);
        }
        Panel::Narration => {
            if let Some(image) = message.and_then(|m| told.portrait(&m.portrait)) {
                let key = format!("relato {}", message.map_or("", |m| m.portrait.as_str()));
                p.picture(&key, image, STORY_PICTURE, Light::Plain);
            }
            let text = message.map_or("", |m| m.text.as_str());
            story(p, text, state.crawl);
            let text = label("general", "close");
            let look = light(HudAction::Close);
            button(p, art, "boton_dialogo", STORY_CLOSE, &text, look);
        }
        Panel::Say => talk(p, skin, classic, state, mission, library, told, light),
        _ => {}
    }
}
/// The text of the book: over the story's time it goes up from under the
/// page to over it, its lines fading at both ends; without a time it stays,
/// in letters small enough to be all there.
fn story(p: &mut Painter, text: &str, crawl: Option<[u64; 2]>) {
    let a = STORY_TEXT;
    let (size, step, lines) = match crawl {
        Some(_) => {
            let size = 25.;
            let step = (size * 1.28_f32).round() as i32;
            (size, step, wrap(Type::Head, size, text, a.w as f32))
        }
        None => fitted(Type::Head, text, a, 25., 13.),
    };
    let top = match crawl {
        Some([gone, ms]) if ms > 0 => {
            let rise = (a.h + lines.len() as i32 * step) as f32;
            (a.y + a.h) as f32 - rise * (gone as f32 / ms as f32).min(1.)
        }
        _ => a.y as f32,
    };
    for (i, line) in lines.iter().enumerate() {
        let y = top + (i as i32 * step) as f32;
        let alpha = if crawl.is_some() {
            let below = (a.y + a.h) as f32 - (y + step as f32);
            let above = y - a.y as f32;
            (1. + above.min(below) / step as f32).clamp(0., 1.)
        } else {
            1.
        };
        p.ink(
            Type::Head,
            size,
            line,
            [a.x as f32, y + step as f32 * 0.76],
            INK,
            alpha,
        );
    }
}
#[allow(clippy::too_many_arguments)]
fn talk(
    p: &mut Painter,
    skin: &MenuSkin,
    classic: &HudSkin,
    state: &HudState,
    mission: &MissionWorld,
    library: &ObjectLibrary,
    told: &Told,
    light: Lights,
) {
    // While the answers are offered, what was said last stays above them.
    let single = state.say.iter().any(|b| b.single);
    let (message, by) = match &state.said {
        Some((said, by)) if !single => (Some(said), *by),
        _ => {
            let first = state.say.first();
            (mission.message.as_ref(), first.and_then(|b| b.object))
        }
    };
    if let Some(m) = message {
        // Without a portrait, the small one of the speaker or the icon of
        // its class.
        let speaker = by.and_then(|i| mission.objects.get(i));
        let small = speaker.map_or("", |o| o.portrait.as_str());
        if told.portrait(&m.portrait).is_some() {
            portrait(p, told, &m.portrait, PORTRAIT);
        } else if told.portrait(small).is_some() {
            portrait(p, told, small, SPEAKER_ICON);
        } else if let Some(o) = speaker
            && let Some(key) = library.icon_for(o)
            && let Some((image, r)) = classic.icon_for_color(key, mission.color_slot(o.owner))
            && let Ok(cut) = image.crop(r.x as u32, r.y as u32, r.w as u32, r.h as u32)
        {
            let name = format!("icono {key} {:?}", mission.color_slot(o.owner));
            p.picture(&name, &cut, SPEAKER_ICON, Light::Plain);
        }
        // Lines without a speaker are the player's own.
        let own = match speaker {
            Some(o) => library.label(o),
            None => (mission.kingdoms.get(mission.player() as usize - 1))
                .map_or_else(String::new, |k| k.name.clone()),
        };
        let name = if m.title.is_empty() { &own } else { &m.title };
        p.text(Type::Head, 27., name, NAME, GOLD, Align::Centre);
        paragraph(p, TALK_TEXT, &m.text, 30.);
    }
    if state.say.iter().any(|b| b.voiced) {
        let b = &classic.windows["say_speaker"];
        let y = if state.voices_off { 20 } else { 0 };
        if let Ok(cut) = b.crop(0, y, 20, 20) {
            let look = light(HudAction::SayVoices);
            p.sprite(&format!("voz {y}"), &cut, TALK_VOICE, look);
        }
    }
    if single {
        let to = TALK_ROWS;
        let look = light(HudAction::Answer(0));
        let ink = if look == Light::Plain { STONE } else { BRIGHT };
        let text = skin.locale.label(CONTINUE.0, CONTINUE.1);
        p.text(Type::Head, 32., &text, to, ink, Align::Centre);
        return;
    }
    let (size, step, list) = rows(state);
    for (answer, a, lines) in list {
        let look = light(HudAction::Answer(answer));
        if look != Light::Plain {
            p.glow(a, 0.4);
        }
        let ink = if look == Light::Plain { PAPER } else { BRIGHT };
        let top = a.y + (a.h - step * lines.len() as i32) / 2;
        for (i, line) in lines.iter().enumerate() {
            let to = at(a.x + 20, top + i as i32 * step, a.w - 40, step);
            p.text(Type::Body, size, line, to, ink, Align::Left);
        }
    }
}
/// «Continuar» of the original's texts.
const CONTINUE: (&str, &str) = ("msg", "sys_cont");

/// The wait: who is waited for, and the way out.
pub(super) fn draw_wait(
    p: &mut Painter,
    skin: &MenuSkin,
    classic: &HudSkin,
    art: &Art,
    state: &HudState,
    mission: &MissionWorld,
    light: Light,
) {
    let Some(wait) = &state.awaited else {
        return;
    };
    p.file("ventana espera", at(0, 0, WAIT[0], WAIT[1]), || {
        art.pane("espera")
    });
    let (size, step, lines) = fitted(Type::Head, &wait.title, WAIT_TITLE, 46., 28.);
    let top = WAIT_TITLE.y + (WAIT_TITLE.h - step * lines.len() as i32) / 2;
    for (i, line) in lines.iter().enumerate() {
        let to = at(WAIT_TITLE.x, top + i as i32 * step, WAIT_TITLE.w, step);
        p.text(Type::Head, size, line, to, GOLD, Align::Centre);
    }
    for (i, (owner, name, note)) in wait.rows.iter().take(8).enumerate() {
        let a = at(WAIT_ROWS.x, WAIT_ROWS.y + 65 * i as i32, WAIT_ROWS.w, 62);
        if let Some(slot) = mission.color_slot(*owner) {
            let c = classic.player_colors[slot];
            let tinted = tint(art.piece("fila_color"), c);
            let to = at(a.x, a.y, 59, 62);
            p.sprite(&format!("fila_color {c:?}"), &tinted, to, Light::Plain);
        }
        let plate = at(a.x + 66, a.y, a.w - 66, 62);
        let b = art.piece("fila_nombre");
        p.plate("fila_nombre", b, 14, plate, Light::Plain);
        let room = if note.is_empty() { 0 } else { 150 };
        let to = at(plate.x + 22, plate.y, plate.w - 44 - room, 60);
        p.text(Type::Sans, 31., name, to, STONE, Align::Left);
        let to = at(plate.x + plate.w - 160, plate.y, 140, 60);
        p.text(Type::Sans, 29., note, to, BRIGHT, Align::Right);
    }
    let text = skin.locale.label("msg", "disconnect");
    button(p, art, "boton_espera", WAIT_QUIT, &text, light);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::script::{Action, Message, Quest};
    use crate::test_game::open;

    fn bubble(single: bool, rows: &[&str]) -> Bubble {
        Bubble {
            slot: 0,
            at: [0, 0],
            rows: (rows.iter().enumerate())
                .map(|(i, t)| (i, t.to_string()))
                .collect(),
            portrait: String::new(),
            speaker: None,
            object: None,
            voiced: true,
            single,
        }
    }

    /// The book fills every screen as wide as the design or more; a narrow
    /// one has it whole. The window of a conversation keeps clear of who
    /// speaks.
    #[test]
    fn the_whole_screens_are_filled() {
        for (width, height) in [
            (800, 600),
            (1067, 600),
            (1280, 720),
            (1920, 1080),
            (1400, 600),
        ] {
            let layout = Layout {
                width,
                height,
                panel: crate::hud::PanelSide::Left,
            };
            let mut state = HudState::default();
            let w = whole(&state, layout, Panel::Narration).unwrap();
            assert_eq!((w.x, w.y, w.h), (0, 0, height), "{width}");
            assert!(w.w >= width);
            state.say = vec![bubble(true, &["Hola"])];
            for y in [height / 5, height * 4 / 5] {
                state.say[0].speaker = Some([width / 2, y]);
                let w = whole(&state, layout, Panel::Say).unwrap();
                assert!(w.y >= 0 && w.y + w.h <= height && w.w <= width);
                assert!(y < w.y || y >= w.y + w.h, "{width} {y} {w:?}");
            }
        }
        let layout = Layout {
            width: 720,
            height: 600,
            panel: crate::hud::PanelSide::Left,
        };
        let w = whole(&HudState::default(), layout, Panel::Narration).unwrap();
        assert!(w.y > 0 && w.h < 600);
    }

    /// Each phrase offered has its place in the window, with its own answer.
    #[test]
    fn the_answers_do_not_overlap() {
        let long = "Una respuesta bastante larga que no cabe en una sola línea de la ventana. ";
        let state = HudState {
            say: vec![bubble(
                false,
                &["Sí", "No", &long.repeat(3), "Quizá", "Adiós"],
            )],
            ..Default::default()
        };
        let (_, _, list) = rows(&state);
        assert_eq!(
            list.iter().map(|r| r.0).collect::<Vec<_>>(),
            [0, 1, 2, 3, 4]
        );
        for (a, b) in list.iter().zip(&list[1..]) {
            assert!(a.1.y + a.1.h <= b.1.y);
        }
        let (first, last) = (list[0].1, list[4].1);
        assert!(first.y >= TALK_ROWS.y && last.y + last.h <= TALK_ROWS.y + TALK_ROWS.h);
    }

    /// The texts of every mission of the game fit in their windows, in every
    /// language of these.
    #[test]
    #[ignore = "Requires the game data (TZAR_DATA_ROOT: the installation or ReTzar.dat)"]
    fn the_texts_of_the_missions_fit() {
        let root = crate::vfs::test_root();
        let catalog = crate::scenario::ScenarioCatalog::load(root).unwrap();
        let mut seen = [0; 4];
        use crate::lang::Language::{English, German, Spanish};
        for language in [Spanish, German, English] {
            crate::lang::set(language);
            let assets = GameAssets::open_in(root, language).unwrap();
            let missions =
                (catalog.campaigns.iter().flat_map(|c| &c.missions)).chain(&catalog.missions);
            for (i, scenario) in missions.enumerate() {
                let selection = crate::menu::Selection::Scenario {
                    campaign: None,
                    mission: i,
                };
                let Ok(opened) =
                    crate::game::open(&assets, &selection, Some(scenario.clone()), None)
                else {
                    continue;
                };
                let m = opened.mission;
                for action in &m.script.actions {
                    if let Action::Story { text, time, .. } = &action.value {
                        seen[0] += 1;
                        let still = time.trim().is_empty() || time.trim() == "0";
                        let (_, step, lines) = fitted(Type::Head, text, STORY_TEXT, 25., 13.);
                        assert!(
                            !still || lines.len() as i32 * step <= STORY_TEXT.h,
                            "{text}"
                        );
                    }
                }
                for action in &m.script.actions {
                    let Action::AddQuest { text, .. } = &action.value else {
                        continue;
                    };
                    seen[1] += 1;
                    let (_, step, lines) = fitted(Type::Body, text, QUEST_TEXTS[1], 29., LEAST);
                    assert!(lines.len() as i32 * step <= QUEST_TEXTS[1].h, "{text}");
                }
                for c in &m.conversations {
                    for p in &c.phrases {
                        seen[2] += 1;
                        let (_, step, lines) = fitted(Type::Body, &p.text, TALK_TEXT, 30., LEAST);
                        assert!(lines.len() as i32 * step <= TALK_TEXT.h, "{}", p.text);
                        let offered: Vec<&str> = (p.next.iter())
                            .filter_map(|n| c.phrases.iter().find(|p| p.index == *n))
                            .map(|p| p.text.as_str())
                            .collect();
                        if offered.len() > 1 {
                            seen[3] += 1;
                            let state = HudState {
                                say: vec![bubble(false, &offered)],
                                ..Default::default()
                            };
                            let (size, _, list) = rows(&state);
                            let last = list.last().unwrap().1;
                            assert!(size >= 18. && last.y + last.h <= TALK_ROWS.y + TALK_ROWS.h);
                        }
                    }
                }
            }
        }
        assert!(seen.iter().all(|n| *n > 0), "{seen:?}");
    }

    /// The windows as pictures (`RETZAR_PICTURES`, `RETZAR_PICTURES_HD`).
    #[test]
    #[ignore = "Requires the game data (TZAR_DATA_ROOT: the installation or ReTzar.dat)"]
    fn the_windows_of_a_mission_are_drawn() {
        let folder = std::env::var_os("RETZAR_PICTURES_HD").expect("RETZAR_PICTURES_HD");
        let assets = GameAssets::open(crate::vfs::test_root()).unwrap();
        let classic = HudSkin::load(&assets).unwrap();
        let mut skin = MenuSkin::load(&assets).unwrap();
        let hd = Definitive::load(std::path::Path::new(&folder), assets.clone()).unwrap();
        assert!(hd.has_stories());
        skin.definitive = Some(std::sync::Arc::new(hd));
        let mut w = open(&assets, 8, Default::default());
        w.m.simulation = Some(w.sim);
        let face = Bitmap {
            width: 96,
            height: 96,
            rgba: [90, 120, 160, 255].repeat(96 * 96),
        };
        let portraits = HashMap::from([("USER/A.BMP".to_owned(), face)]);
        let told = Told {
            title: "Santiago",
            description: "",
            portraits: &portraits,
        };
        let text = "Los moros han cruzado el Duero y las aldeas del norte arden una tras otra. \
            Reúne a los hombres que queden y defiende el puente hasta que llegue el rey.";
        let quest = |n| Quest {
            id: n,
            text: text.repeat(n as usize),
            portrait: "USER\\A.BMP".into(),
        };
        w.m.quests = vec![quest(1), quest(3), quest(2)];
        w.m.message = Some(Message {
            title: "Alfonso el Casto".into(),
            text: text.repeat(4),
            portrait: "USER\\A.BMP".into(),
            choices: Vec::new(),
        });
        let said = w.m.message.clone();
        let base = HudState {
            definitive: true,
            stories: true,
            ..Default::default()
        };
        let many = &["Iremos contigo.", "Antes queremos oro.", "No."];
        let shots = [
            (
                "misiones",
                HudState {
                    panel: Some(Panel::Quests),
                    ..base.clone()
                },
            ),
            (
                "mensaje",
                HudState {
                    panel: Some(Panel::Story),
                    scroll_max: 9,
                    ..base.clone()
                },
            ),
            (
                "libro",
                HudState {
                    panel: Some(Panel::Narration),
                    ..base.clone()
                },
            ),
            (
                "libro-sube",
                HudState {
                    panel: Some(Panel::Narration),
                    crawl: Some([500, 1000]),
                    ..base.clone()
                },
            ),
            (
                "frase",
                HudState {
                    panel: Some(Panel::Say),
                    say: vec![bubble(true, &[text])],
                    ..base.clone()
                },
            ),
            (
                "respuestas",
                HudState {
                    panel: Some(Panel::Say),
                    say: vec![bubble(false, many)],
                    said: said.map(|m| (m, None)),
                    ..base.clone()
                },
            ),
            (
                "espera",
                HudState {
                    awaited: Some(Awaited {
                        title: skin.locale.label("viewmsg", "wait_players"),
                        rows: vec![
                            (1, "xoPo".into(), String::new()),
                            (2, "Heroesknekt".into(), "48 s".into()),
                        ],
                        playing: false,
                    }),
                    ..base.clone()
                },
            ),
        ];
        for (width, height) in [(800, 600), (1067, 600), (1920, 1080)] {
            let layout = Layout {
                width,
                height,
                panel: crate::hud::PanelSide::Left,
            };
            for (name, state) in &shots {
                let hd = skin.definitive.as_deref().unwrap();
                let list = super::super::super::widgets(
                    &classic,
                    &skin.locale,
                    state,
                    layout,
                    &w.m,
                    &w.lib,
                );
                let has = |a: HudAction| list.iter().any(|b| b.action == a);
                assert!(match state.panel {
                    None => has(HudAction::LeaveGame),
                    Some(Panel::Say) => has(HudAction::Answer(0)) && has(HudAction::SayVoices),
                    _ => has(HudAction::Close),
                });
                let (b, _) =
                    render(&skin, &classic, hd, state, &w.m, &w.lib, &told, layout, 1.).unwrap();
                if let Some(to) = std::env::var_os("RETZAR_PICTURES") {
                    let to = std::path::Path::new(&to).join(format!("{name}-{width}.png"));
                    std::fs::write(to, b.to_png().unwrap()).unwrap();
                }
            }
        }
    }
}
