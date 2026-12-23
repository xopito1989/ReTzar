//! The bar of a replay (an addition of this version): a button at the top of
//! the screen with the player the game is watched as, and the list of the
//! players it opens.
use super::*;
use crate::lang::{fill as say, t};

/// The bar while a replay is watched.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Watch {
    /// The kingdoms that can be watched, in the order of the list.
    pub kingdoms: Vec<u8>,
    pub open: bool,
}

const WIDTH: i32 = 280;
const HEIGHT: i32 = 25;
const ROW: i32 = 22;
const EDGE: i32 = 5;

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
fn list(layout: Layout, rows: usize) -> Rect {
    let b = button(layout);
    Rect {
        y: b.y + b.h + if b.y == 0 { 7 } else { 2 },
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
        t("Guarda la partita con gli occhi di un altro giocatore").to_owned(),
        HudAction::Viewers,
        open,
    )];
    if open {
        let l = list(layout, w.kingdoms.len());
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
        button(layout).has(p[0], p[1]) || open && list(layout, w.kingdoms.len()).has(p[0], p[1])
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
    if open {
        let l = list(layout, w.kingdoms.len());
        fill(b, l, [24, 20, 14, 255]);
        frame(b, l, [0x8a, 0x6a, 0x2a, 255]);
    }
    for (i, item) in buttons.iter().enumerate() {
        let lit = v.state.hover == Some(i);
        let r = item.rect;
        let (owner, words, tone) = match item.action {
            HudAction::Viewers => {
                let down = item.active || v.state.press == Some(item.action);
                plate(b, art, down as i32, r);
                let owner = v.mission.player();
                let name = kingdom_label(v.mission, owner);
                (owner, say("SCEGLI GIOCATORE: {}", &[&name]), TEXT)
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
