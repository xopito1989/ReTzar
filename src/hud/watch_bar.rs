//! The bar of a replay (an addition of this version): a button at the top of
//! the screen with the player the game is watched as, and the list of the
//! players it opens. A spectator of a network game has it too, without the
//! controls of the time.
use super::*;
use crate::lang::{fill as say, t};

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
}

const WIDTH: i32 = 280;
const HEIGHT: i32 = 25;
const ROW: i32 = 22;
const EDGE: i32 = 5;
/// The controls of the time, under the button: their height, the width of
/// each of the three buttons and that of the clock.
const TIME: i32 = 26;
const KEY: i32 = 30;
const CLOCK: i32 = 116;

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
    let x = key(layout, 2).x + KEY + 8;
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
    Rect {
        y: if w.live {
            b.y + b.h + 2
        } else {
            time(layout).y + TIME + 2
        },
        h: rows as i32 * ROW + 2 * EDGE,
        ..b
    }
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
            "Sei uno spettatore: scegli il giocatore di cui vedere risorse e diplomazia"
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
        for (i, words, action) in keys {
            out.push((key(layout, i), t(words).to_owned(), action, false));
        }
        out.push((
            track(layout),
            t("Un clic porta la replica a quel momento").to_owned(),
            HudAction::ReplaySeek,
            false,
        ));
    }
    if open {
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
    }
    for (i, item) in buttons.iter().enumerate() {
        let lit = v.state.hover == Some(i);
        let r = item.rect;
        match item.action {
            HudAction::ReplaySkip(_) | HudAction::ReplayStop => {
                time_key(b, v, item, w.stopped, lit);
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
/// A button of the time, with its arrows or bars.
fn time_key(b: &mut Bitmap, v: &HudView, item: &HudButton, stopped: bool, lit: bool) {
    let r = item.rect;
    let down = v.state.press == Some(item.action);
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
fn time_line(b: &mut Bitmap, w: &Watch, r: Rect, lit: bool) {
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
