//! The bar of a replay (an addition of this version): a button at the top of
//! the screen with the player the game is watched as, and the list of the
//! players it opens. A spectator of a network game has it too, without the
//! controls of the time.
use super::*;
use crate::{
    lang::{fill as say, t},
    watching::Look,
};

/// The bar while a replay is watched.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Watch {
    /// A game being played, seen as a spectator: nothing of it is theirs
    /// to change ([`HudState::halted`]).
    pub live: bool,
    /// The kingdoms that can be watched, in the order of the list.
    pub kingdoms: Vec<u8>,
    pub open: bool,
    /// How far the replay is, in thousandths, and the time it shows of the
    /// whole.
    pub at: u16,
    pub clock: String,
    pub length: String,
    pub stopped: bool,
    /// Where it is on its way to, in thousandths.
    pub seeking: Option<u16>,
    /// The whole land shown as explored, and the fog of war over it.
    pub explored: bool,
    pub fog: bool,
    /// How a spectator sees each kingdom's game, once they chose.
    pub looks: BTreeMap<u8, Look>,
}
impl Watch {
    pub fn look(&self, kingdom: u8) -> Look {
        self.looks.get(&kingdom).copied().unwrap_or_default()
    }
}
/// What a spectator sees of a kingdom with `look`, in words.
fn told(look: Look) -> &'static str {
    t(match (look.fog, look.explored) {
        (true, true) => {
            "Si vede quello che vede adesso e, sotto la nebbia, quello che ha esplorato"
        }
        (false, true) => "Si vede senza nebbia tutto quello che ha esplorato",
        (true, false) => "Si vede solo quello che vede adesso",
        (false, false) => "Si vede tutta la mappa",
    })
}
/// The hints of a spectator's gems, for a kingdom called `name`.
fn fog_hint(name: &str, look: Look) -> String {
    let words = if look.fog {
        "Nebbia di guerra di {}: sì. {}"
    } else {
        "Nebbia di guerra di {}: no. {}"
    };
    say(words, &[&name, &told(look)])
}
fn explored_hint(name: &str, look: Look) -> String {
    let words = if look.explored {
        "Esplorazione di {}: sì. {}"
    } else {
        "Esplorazione di {}: no. {}"
    };
    say(words, &[&name, &told(look)])
}

const WIDTH: i32 = 280;
const HEIGHT: i32 = 25;
const ROW: i32 = 22;
const EDGE: i32 = 5;
/// The list of a spectator, with the two gems of each player: its width,
/// its rows, the line of their names, and the middle of each column of gems
/// from the right.
const LIVE_WIDTH: i32 = 400;
const LIVE_ROW: i32 = 32;
const LIVE_HEAD: i32 = 20;
const FOG_AT: i32 = 150;
const EXPLORED_AT: i32 = 52;
/// The controls of the time, under the button: their height, the width of
/// each of the three buttons and that of the clock.
const TIME: i32 = 26;
const KEY: i32 = 30;
const CLOCK: i32 = 116;

/// The controls of a replay in the side panel, under the commands: a button
/// for each player with the footman of their civilization and their colour,
/// back, stop and forward, and two pairs of gems, green for yes and red for
/// no: the whole land explored, and the fog.
struct Side {
    /// The first player's slot, its side, and the way to the next ones.
    slot: Rect,
    step: [i32; 2],
    columns: i32,
    time: Rect,
    /// From the frame's corner to its buttons and from each to the next.
    keys: [i32; 3],
    explore: Rect,
    fog: Rect,
    gems: [i32; 3],
}
/// A button of the original's scroll bars.
const GLYPH: i32 = 27;
fn side(layout: Layout, live: bool) -> Option<Side> {
    // The column of the command grid.
    let x = layout.dialog().x;
    let at = |x, y, w, h| Rect { x, y, w, h };
    if live && layout.height >= 760 {
        // Without the time there is room for the names over the gems.
        let big = layout.height >= 1000;
        let (y, slot, step, columns) = match big {
            true => (846, at(x, 600, 54, 54), [62, 57], 2),
            false => (636, at(x, 562, 28, 28), [29, 29], 4),
        };
        Some(Side {
            slot,
            step,
            columns,
            time: at(x, y, 0, 0),
            keys: [0; 3],
            fog: at(x + 20, y, 74, 33),
            explore: at(x + 20, y + 49, 74, 33),
            gems: [8, 3, 31],
        })
    } else if live {
        None
    } else if layout.height >= 1000 {
        Some(Side {
            slot: at(x, 600, 54, 54),
            step: [62, 57],
            columns: 2,
            time: at(x - 2, 847, 117, 40),
            keys: [11, 7, 34],
            explore: at(x + 16, 890, 74, 40),
            fog: at(x + 16, 932, 74, 40),
            gems: [11, 6, 30],
        })
    } else if layout.height >= 720 {
        // Less room under the commands: the same, smaller and closer.
        Some(Side {
            slot: at(x, 562, 28, 28),
            step: [29, 29],
            columns: 4,
            time: at(x - 1, 622, 117, 33),
            keys: [11, 3, 34],
            explore: at(x - 1, 657, 58, 33),
            fog: at(x + 58, 657, 58, 33),
            gems: [2, 3, 27],
        })
    } else {
        None
    }
}
impl Side {
    fn player(&self, i: usize) -> Rect {
        let i = i as i32;
        Rect {
            x: self.slot.x + i % self.columns * self.step[0],
            y: self.slot.y + i / self.columns * self.step[1],
            ..self.slot
        }
    }
    fn key(&self, i: i32) -> Rect {
        glyph(self.time, self.keys, i)
    }
}
fn glyph(frame: Rect, [dx, dy, step]: [i32; 3], i: i32) -> Rect {
    Rect {
        x: frame.x + dx + i * step,
        y: frame.y + dy,
        w: GLYPH,
        h: GLYPH,
    }
}

/// The controls of the time: back, stop, forward, the line and the clock.
fn time(layout: Layout) -> Rect {
    let p = layout.play();
    let corner = layout.corner().w;
    let from = p.x + if layout.left { corner } else { 0 };
    let room = p.w - corner;
    let w = (room - 16).min(560);
    let b = button(layout);
    Rect {
        x: from + (room - w) / 2,
        y: (b.y + b.h + 2).max(p.y + 2),
        w,
        h: TIME,
    }
}
fn key(layout: Layout, i: i32) -> Rect {
    let t = time(layout);
    Rect {
        x: t.x + 4 + i * (KEY + 2),
        y: t.y + 3,
        w: KEY,
        h: t.h - 6,
    }
}
/// The line of the time, where a click goes to that moment.
pub fn track(layout: Layout) -> Rect {
    let t = time(layout);
    // Its buttons are in the side panel when they fit there.
    let x = match side(layout, false) {
        Some(_) => t.x + 8,
        None => key(layout, 2).x + KEY + 8,
    };
    Rect {
        x,
        y: t.y + 3,
        w: t.x + t.w - CLOCK - x,
        h: t.h - 6,
    }
}

/// The button: in the free part of the top bar when it fits, else under the
/// bar, over the map.
fn button(layout: Layout) -> Rect {
    let (from, to) = if layout.left {
        (800, layout.width)
    } else {
        (460, layout.chat_button().x)
    };
    let mut r = Rect {
        x: from + (to - from - WIDTH) / 2,
        y: 0,
        w: WIDTH,
        h: HEIGHT,
    };
    if to - from < WIDTH + 16 {
        // Clear of the ornament beside the minimap.
        let (p, corner) = (layout.play(), layout.corner().w);
        let from = p.x + if layout.left { corner } else { 0 };
        r.x = from + (p.w - corner - WIDTH) / 2;
        r.y = p.y + 2;
    }
    r
}
fn list(layout: Layout, w: &Watch) -> Rect {
    let b = button(layout);
    let rows = w.kingdoms.len();
    if w.live {
        let p = layout.play();
        let x = b.x + (b.w - LIVE_WIDTH) / 2;
        return Rect {
            x: x.min(p.x + p.w - LIVE_WIDTH).max(p.x),
            y: b.y + b.h + 2,
            w: LIVE_WIDTH,
            h: LIVE_HEAD + rows as i32 * LIVE_ROW + 2 * EDGE,
        };
    }
    Rect {
        y: time(layout).y + TIME + 2,
        h: rows as i32 * ROW + 2 * EDGE,
        ..b
    }
}
/// The row of a player in the list of a spectator, and its two gems.
fn live_row(l: Rect, i: usize) -> [Rect; 3] {
    let row = Rect {
        x: l.x + EDGE,
        y: l.y + EDGE + LIVE_HEAD + i as i32 * LIVE_ROW,
        w: l.w - 2 * EDGE,
        h: LIVE_ROW,
    };
    let gem = |from: i32| Rect {
        x: l.x + l.w - from - GLYPH / 2,
        y: row.y + (LIVE_ROW - GLYPH) / 2,
        w: GLYPH,
        h: GLYPH,
    };
    [row, gem(FOG_AT), gem(EXPLORED_AT)]
}
/// The bar, while nothing takes its place; the list hides under a window.
fn shown(state: &HudState) -> Option<(&Watch, bool)> {
    let w = state.watch.as_ref()?;
    let whole = matches!(state.panel, Some(Panel::Narration | Panel::Say));
    (state.frame().panels() && !whole).then_some((w, w.open && state.panel.is_none()))
}

pub(super) fn items(
    state: &HudState,
    mission: &MissionWorld,
    layout: Layout,
) -> Vec<(Rect, String, HudAction, bool)> {
    let Some((w, open)) = shown(state) else {
        return Vec::new();
    };
    let mut out = vec![(
        button(layout),
        t(if w.live {
            "Sei uno spettatore: scegli il giocatore da guardare, e se vederlo con la sua nebbia e la sua esplorazione"
        } else {
            "Guarda la partita con gli occhi di un altro giocatore"
        })
        .to_owned(),
        HudAction::Viewers,
        open,
    )];
    let keys = [
        (0, "Indietro di 30 secondi (J)", HudAction::ReplaySkip(-30)),
        (
            1,
            "Ferma e fai proseguire la replica (K)",
            HudAction::ReplayStop,
        ),
        (2, "Avanti di 30 secondi (L)", HudAction::ReplaySkip(30)),
    ];
    if !w.live {
        let side = side(layout, false);
        for (i, words, action) in keys {
            let r = match &side {
                Some(s) => s.key(i),
                None => key(layout, i),
            };
            out.push((r, t(words).to_owned(), action, false));
        }
        if let Some(s) = &side {
            out.extend(players(s, w, mission));
            for (frame, i, words, action, on) in [
                (
                    s.explore,
                    0,
                    "Esplorazione: mostra tutto il territorio",
                    HudAction::ReplayExplore(true),
                    w.explored,
                ),
                (
                    s.explore,
                    1,
                    "Esplorazione: solo quello che ha esplorato il giocatore",
                    HudAction::ReplayExplore(false),
                    !w.explored,
                ),
                (
                    s.fog,
                    0,
                    "Nebbia di guerra: sì",
                    HudAction::ReplayFog(true),
                    w.fog,
                ),
                (
                    s.fog,
                    1,
                    "Nebbia di guerra: no",
                    HudAction::ReplayFog(false),
                    !w.fog,
                ),
            ] {
                out.push((glyph(frame, s.gems, i), t(words).to_owned(), action, on));
            }
        }
        out.push((
            track(layout),
            t("Un clic porta la replica a quel momento").to_owned(),
            HudAction::ReplaySeek,
            false,
        ));
    }
    if w.live
        && let Some(s) = &side(layout, true)
    {
        out.extend(players(s, w, mission));
        // Of the player looked at.
        let k = mission.player();
        let (name, now) = (kingdom_label(mission, k), w.look(k));
        for (i, on) in [(0, true), (1, false)] {
            let look = Look { fog: on, ..now };
            out.push((
                glyph(s.fog, s.gems, i),
                fog_hint(&name, look),
                HudAction::WatchFog(k, on),
                now.fog == on,
            ));
            let look = Look {
                explored: on,
                ..now
            };
            out.push((
                glyph(s.explore, s.gems, i),
                explored_hint(&name, look),
                HudAction::WatchExplored(k, on),
                now.explored == on,
            ));
        }
    }
    if open && w.live {
        let l = list(layout, w);
        for (i, &k) in w.kingdoms.iter().enumerate() {
            let [row, fog, explored] = live_row(l, i);
            let (name, look) = (kingdom_label(mission, k), w.look(k));
            // The gems first: they lie on the row.
            out.push((
                fog,
                fog_hint(&name, look),
                HudAction::WatchFog(k, !look.fog),
                look.fog,
            ));
            out.push((
                explored,
                explored_hint(&name, look),
                HudAction::WatchExplored(k, !look.explored),
                look.explored,
            ));
            out.push((
                row,
                say("Guarda la partita con gli occhi di {}", &[&name]),
                HudAction::ViewAs(k),
                k == mission.player(),
            ));
        }
    } else if open {
        let l = list(layout, w);
        out.extend(w.kingdoms.iter().enumerate().map(|(i, &k)| {
            (
                Rect {
                    x: l.x + EDGE,
                    y: l.y + EDGE + i as i32 * ROW,
                    w: l.w - 2 * EDGE,
                    h: ROW,
                },
                say(
                    "Guarda la partita con gli occhi di {}",
                    &[&kingdom_label(mission, k)],
                ),
                HudAction::ViewAs(k),
                k == mission.player(),
            )
        }));
    }
    out
}
/// The players' buttons of the side panel.
fn players(s: &Side, w: &Watch, mission: &MissionWorld) -> Vec<(Rect, String, HudAction, bool)> {
    (w.kingdoms.iter().take(8).enumerate())
        .map(|(i, &k)| {
            (
                s.player(i),
                say(
                    "Guarda la partita con gli occhi di {}",
                    &[&kingdom_label(mission, k)],
                ),
                HudAction::ViewAs(k),
                k == mission.player(),
            )
        })
        .collect()
}
/// Whether the bar covers the map at `p`.
pub(super) fn covers(state: &HudState, p: [f32; 2], layout: Layout) -> bool {
    shown(state).is_some_and(|(w, open)| {
        button(layout).has(p[0], p[1])
            || !w.live && time(layout).has(p[0], p[1])
            || open && list(layout, w).has(p[0], p[1])
    })
}

pub(super) fn draw(
    skin: &MenuSkin,
    classic: &HudSkin,
    b: &mut Bitmap,
    v: &HudView,
    buttons: &[HudButton],
) {
    let Some((w, open)) = shown(v.state) else {
        return;
    };
    let layout = v.layout();
    let art = &classic.buttons["BTN MENU RIGHT"];
    if !w.live {
        let bar = time(layout);
        fill(b, bar, [24, 20, 14, 255]);
        frame(b, bar, [0x8a, 0x6a, 0x2a, 255]);
        let clock = Rect {
            x: bar.x + bar.w - CLOCK + 4,
            w: CLOCK - 8,
            ..bar
        };
        let words = format!("{} / {}", w.clock, w.length);
        text(
            &skin.small,
            b,
            &fit(&skin.small, &words, clock.w),
            clock,
            TEXT,
            true,
        );
    }
    if open {
        let l = list(layout, w);
        fill(b, l, [24, 20, 14, 255]);
        frame(b, l, [0x8a, 0x6a, 0x2a, 255]);
        if w.live {
            for (from, words) in [(FOG_AT, "NEBBIA"), (EXPLORED_AT, "ESPLORAZIONE")] {
                let at = Rect {
                    x: l.x + l.w - from - 49,
                    y: l.y + EDGE,
                    w: 98,
                    h: LIVE_HEAD,
                };
                text(&skin.small, b, t(words), at, color::DARK_GOLD, true);
            }
        }
    }
    let side = side(layout, w.live);
    if let Some(s) = &side {
        if w.live {
            for (gems, words) in [(s.fog, "NEBBIA"), (s.explore, "ESPLORAZIONE")] {
                let at = Rect {
                    x: gems.x - 20,
                    y: gems.y - 14,
                    w: gems.w + 40,
                    h: 13,
                };
                text(&skin.small, b, t(words), at, WHITE, true);
            }
        } else {
            slot(b, classic, s.time);
        }
        for r in [s.explore, s.fog] {
            slot(b, classic, r);
        }
    }
    // The rows of a spectator's list, under their gems.
    if w.live && open {
        for (i, item) in buttons.iter().enumerate() {
            if let HudAction::ViewAs(k) = item.action
                && item.rect.w != item.rect.h
            {
                live_player(skin, classic, b, v, item, k, v.state.hover == Some(i));
            }
        }
    }
    for (i, item) in buttons.iter().enumerate() {
        let lit = v.state.hover == Some(i);
        let r = item.rect;
        if let HudAction::WatchFog(_, yes) | HudAction::WatchExplored(_, yes) = item.action {
            // On the list one gem is both, green for yes; in the side panel
            // the lit one of the pair is the one in force.
            let l = list(layout, w);
            let (green, on) = match open && l.has(r.x as f32, r.y as f32) {
                true => (item.active, true),
                false => (yes, item.active),
            };
            gem(b, classic, green, on, r);
            if !on {
                shade(b, r, 140);
            }
            continue;
        }
        if side.is_some() && side_button(b, classic, v, item, w.stopped, r) {
            continue;
        }
        if w.live && matches!(item.action, HudAction::ViewAs(_)) {
            continue;
        }
        match item.action {
            HudAction::ReplaySkip(_) | HudAction::ReplayStop => {
                time_key(b, item, v.state.press == Some(item.action), w.stopped, lit);
                continue;
            }
            HudAction::ReplaySeek => {
                time_line(b, w, r, lit);
                continue;
            }
            _ => {}
        }
        let (owner, words, tone) = match item.action {
            HudAction::Viewers => {
                let down = item.active || v.state.press == Some(item.action);
                plate(b, art, down as i32, r);
                let owner = v.mission.player();
                let name = kingdom_label(v.mission, owner);
                let words = if w.live {
                    "SPETTATORE: {}"
                } else {
                    "SCEGLI GIOCATORE: {}"
                };
                (owner, say(words, &[&name]), TEXT)
            }
            HudAction::ViewAs(k) => {
                if lit {
                    fill(b, r, [70, 54, 24, 255]);
                }
                let tone = if item.active { WHITE } else { color::GOLD };
                (k, kingdom_label(v.mission, k), tone)
            }
            _ => continue,
        };
        let swatch = Rect {
            x: r.x + 12,
            y: r.y + (r.h - 12) / 2,
            w: 12,
            h: 12,
        };
        if let Some(slot) = v.mission.color_slot(owner) {
            let [red, green, blue] = classic.player_colors[slot];
            fill(b, swatch, [red, green, blue, 255]);
        }
        frame(b, swatch, [0, 0, 0, 255]);
        let room = Rect {
            x: swatch.x + 20,
            w: r.w - 32 - 28,
            ..r
        };
        let words = fit(&skin.small, &words, room.w);
        text(&skin.small, b, &words, room, tone, false);
        // An arrow on the button; a mark on the player watched.
        let x = r.x + r.w - 18;
        let y = r.y + r.h / 2;
        let [red, green, blue] = tone;
        if item.action == HudAction::Viewers {
            for k in 0..4 {
                let line = Rect {
                    x: x - 3 + k,
                    y: if open { y + 2 - k } else { y - 2 + k },
                    w: 7 - 2 * k,
                    h: 1,
                };
                fill(b, line, [red, green, blue, 255]);
            }
        } else if item.active {
            let dot = Rect {
                x: x - 2,
                y: y - 2,
                w: 5,
                h: 5,
            };
            fill(b, dot, [red, green, blue, 255]);
        }
    }
}
/// The stone hollow of the command grid at the size of `r`: its edges as
/// they are and its middle repeated back and forth.
fn slot(b: &mut Bitmap, classic: &HudSkin, r: Rect) {
    const SIDE: i32 = 54;
    const EDGE: i32 = 8;
    let from = |k: i32, len: i32| {
        if k < EDGE.min(len / 2) {
            k
        } else if k >= len - EDGE.min(len / 2) {
            SIDE - (len - k)
        } else {
            let middle = SIDE - 2 * EDGE;
            let k = (k - EDGE).rem_euclid(2 * middle);
            EDGE + if k < middle { k } else { 2 * middle - 1 - k }
        }
    };
    for y in 0..r.h {
        for x in 0..r.w {
            // The first hollow of the grid in `SCREEN 800 LEFT`.
            let (sx, sy) = (16 + from(x, r.w), 332 + from(y, r.h));
            let (dx, dy) = (r.x + x, r.y + y);
            if dx < 0 || dy < 0 || dx >= b.width as i32 || dy >= b.height as i32 {
                continue;
            }
            let src = ((sy * classic.left.width as i32 + sx) * 4) as usize;
            let dst = ((dy * b.width as i32 + dx) * 4) as usize;
            b.rgba[dst..dst + 4].copy_from_slice(&classic.left.rgba[src..src + 4]);
        }
    }
}
/// The order whose picture stands for each civilization: the footman its
/// barracks train (European, Arab, Asian, as `MissionWorld::civilization`).
const FOOTMEN: [&str; 3] = ["e_footman", "r_footman", "a_rhonin"];

/// A control of the side panel; false when `item` is not one.
fn side_button(
    b: &mut Bitmap,
    classic: &HudSkin,
    v: &HudView,
    item: &HudButton,
    stopped: bool,
    r: Rect,
) -> bool {
    let down = v.state.press == Some(item.action);
    let window = |key: &str| &classic.windows[key];
    match item.action {
        HudAction::ReplaySkip(n) => {
            let art = window(if n < 0 { "time_left" } else { "time_right" });
            blit(b, art, strip(art, 3, 1 + down as i32), r);
        }
        HudAction::ReplayStop => {
            // The bars' thumb without its middle line: two bars.
            let art = window("time_stop");
            let from = strip(art, 2, (down || stopped) as i32);
            blit(b, art, from, r);
            let plain = Rect {
                x: from.x + 10,
                w: 2,
                ..from
            };
            for x in [12, 14] {
                blit(
                    b,
                    art,
                    plain,
                    Rect {
                        x: r.x + x,
                        w: 2,
                        ..r
                    },
                );
            }
        }
        HudAction::ReplayExplore(yes) | HudAction::ReplayFog(yes) => {
            // Green and red, then the same two with the lit frame of the
            // one in force.
            gem(b, classic, yes, item.active, r);
        }
        HudAction::ViewAs(k) if r.w == r.h => {
            slot(b, classic, r);
            let room = Rect {
                x: r.x + 3 + down as i32,
                y: r.y + 3 + down as i32,
                w: r.w - 6,
                h: r.h - 6,
            };
            let order = FOOTMEN[v.mission.civilization(k).min(2)];
            if let Some(index) = (classic.orders.get(order, "img"))
                .and_then(|i| i.trim().parse::<i32>().ok())
            {
                let icons = &classic.commands;
                let icon = column(icons, icons.height as i32 / 48, index);
                if room.w == icon.w {
                    blit(b, icons, icon, room);
                } else {
                    let mut small = cut(icons, icon);
                    // The green of what is clear would tint the edges.
                    for px in small.rgba.chunks_exact_mut(4).filter(|px| px[3] == 0) {
                        px.fill(0);
                    }
                    let small = small.resample(room.w as u32, room.h as u32);
                    blit(b, &small, whole(&small), room);
                }
            }
            if item.active {
                let ring = &classic.frame1_pressed;
                if room.w == ring.width as i32 {
                    blit(b, ring, whole(ring), room);
                } else {
                    frame(b, room, [0xf0, 0, 0, 255]);
                }
            }
            let side = if r.w > 40 { 12 } else { 8 };
            let swatch = Rect {
                x: r.x + 3,
                y: r.y + 3,
                w: side,
                h: side,
            };
            if let Some(slot) = v.mission.color_slot(k) {
                let [red, green, blue] = classic.player_colors[slot];
                fill(b, swatch, [red, green, blue, 255]);
            }
            frame(b, swatch, [0, 0, 0, 255]);
        }
        _ => return false,
    }
    true
}
fn gem(b: &mut Bitmap, classic: &HudSkin, green: bool, lit: bool, r: Rect) {
    let art = &classic.windows["gems"];
    let from = column(art, 4, !green as i32 + 2 * lit as i32);
    let from = Rect {
        x: from.x + 2,
        y: from.y + 2,
        w: GLYPH,
        h: GLYPH,
    };
    blit(b, art, from, r);
}
/// A player on the list of a spectator: colour, civilization and name. Who
/// lost is struck through, as on the scoreboard.
fn live_player(
    skin: &MenuSkin,
    classic: &HudSkin,
    b: &mut Bitmap,
    v: &HudView,
    item: &HudButton,
    k: u8,
    lit: bool,
) {
    let r = item.rect;
    if lit || item.active {
        let shade = if lit {
            [70, 54, 24, 255]
        } else {
            [48, 38, 20, 255]
        };
        fill(b, r, shade);
    }
    let swatch = Rect {
        x: r.x + 8,
        y: r.y + (r.h - 14) / 2,
        w: 14,
        h: 14,
    };
    if let Some(slot) = v.mission.color_slot(k) {
        let [red, green, blue] = classic.player_colors[slot];
        fill(b, swatch, [red, green, blue, 255]);
    }
    frame(b, swatch, [0, 0, 0, 255]);
    let race = &classic.windows["race"];
    let icon = Rect {
        x: r.x + 30,
        y: r.y + (r.h - 20) / 2,
        w: 20,
        h: 20,
    };
    blit(b, race, column(race, 3, kingdom_race(v.mission, k)), icon);
    let room = Rect {
        x: r.x + 58,
        w: r.w - 58 - FOG_AT - GLYPH,
        ..r
    };
    let lost = (v.mission.simulation.as_ref())
        .and_then(|sim| sim.gameplay.script.kingdoms.get(k as usize))
        .is_some_and(|s| s.defeated);
    let tone = match (lost, item.active) {
        (true, _) => TEXT_DIM,
        (_, true) => WHITE,
        _ => color::GOLD,
    };
    let words = fit(&skin.small, &kingdom_label(v.mission, k), room.w);
    text(&skin.small, b, &words, room, tone, false);
    if lost {
        let [red, green, blue] = tone;
        let line = Rect {
            y: r.y + r.h / 2,
            w: skin.small.measure(&words) as i32,
            h: 1,
            ..room
        };
        fill(b, line, [red, green, blue, 255]);
    }
}
/// The part `r` of a sheet, by itself.
fn cut(b: &Bitmap, r: Rect) -> Bitmap {
    let row = |y: i32| ((y * b.width as i32 + r.x) * 4) as usize;
    Bitmap {
        width: r.w as u32,
        height: r.h as u32,
        rgba: (r.y..r.y + r.h)
            .flat_map(|y| &b.rgba[row(y)..row(y) + r.w as usize * 4])
            .copied()
            .collect(),
    }
}
/// A button of the time, with its arrows or bars.
pub(super) fn time_key(b: &mut Bitmap, item: &HudButton, down: bool, stopped: bool, lit: bool) {
    let r = item.rect;
    fill(
        b,
        r,
        if down {
            [40, 30, 14, 255]
        } else {
            [58, 45, 22, 255]
        },
    );
    frame(b, r, [0x8a, 0x6a, 0x2a, 255]);
    let [red, green, blue] = if lit { WHITE } else { color::GOLD };
    let tone = [red, green, blue, 255];
    let (x, y) = (r.x + r.w / 2, r.y + r.h / 2);
    // A triangle whose point is at `x`, to the right or to the left.
    let mut arrow = |x: i32, way: i32| {
        for k in 0..7 {
            let line = Rect {
                x: x - way * k,
                y: y - k * 5 / 6,
                w: 1,
                h: 2 * (k * 5 / 6) + 1,
            };
            fill(b, line, tone);
        }
    };
    match item.action {
        HudAction::ReplaySkip(n) if n < 0 => {
            arrow(x - 7, -1);
            arrow(x, -1);
        }
        HudAction::ReplaySkip(_) => {
            arrow(x, 1);
            arrow(x + 7, 1);
        }
        _ if stopped => arrow(x + 3, 1),
        _ => {
            for x in [x - 5, x + 2] {
                let bar = Rect {
                    x,
                    y: y - 5,
                    w: 3,
                    h: 11,
                };
                fill(b, bar, tone);
            }
        }
    }
}
/// The line of the time: what was seen, and where the replay is or goes.
pub(super) fn time_line(b: &mut Bitmap, w: &Watch, r: Rect, lit: bool) {
    let line = Rect {
        y: r.y + r.h / 2 - 3,
        h: 6,
        ..r
    };
    fill(b, line, [0, 0, 0, 255]);
    let along = |at: u16| (r.w - 2) * i32::from(at.min(1000)) / 1000;
    let seen = Rect {
        x: line.x + 1,
        y: line.y + 1,
        w: along(w.at),
        h: line.h - 2,
    };
    fill(b, seen, [0xb0, 0x86, 0x32, 255]);
    frame(b, line, [0x8a, 0x6a, 0x2a, 255]);
    let mut mark = |at: u16, tone: [u8; 4]| {
        let knob = Rect {
            x: r.x + along(at) - 2,
            y: r.y + 1,
            w: 5,
            h: r.h - 2,
        };
        fill(b, knob, tone);
        frame(b, knob, [0, 0, 0, 255]);
    };
    let [red, green, blue] = if lit { WHITE } else { color::GOLD };
    mark(w.at, [red, green, blue, 255]);
    if let Some(at) = w.seeking {
        mark(at, [90, 220, 90, 255]);
    }
}
/// The menu button's art, up or down, at the width of `r`: its ends as they
/// are and the stone between them back and forth.
fn plate(b: &mut Bitmap, art: &Bitmap, state: i32, r: Rect) {
    let src = strip(art, 2, state);
    const END: i32 = 16;
    let middle = src.w - 2 * END;
    for x in 0..r.w {
        let from = if x < END {
            x
        } else if x >= r.w - END {
            src.w - (r.w - x)
        } else {
            let k = (x - END).rem_euclid(2 * middle);
            END + if k < middle { k } else { 2 * middle - 1 - k }
        };
        blit(
            b,
            art,
            Rect {
                x: src.x + from,
                w: 1,
                ..src
            },
            Rect {
                x: r.x + x,
                w: 1,
                ..r
            },
        );
    }
}
