//! The bar under a demo of the original while its own program shows it: the
//! same controls of the time as a replay of this version ([`super::watch_bar`]),
//! the pace, whose view it is, and the way out.
use super::{
    watch_bar::{time_key, time_line},
    *,
};
use crate::lang::t;

/// The height of the bar, and of the line of words over it.
pub const HEIGHT: i32 = 32;
pub const NOTE: i32 = 20;

/// What a click asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Control {
    /// Seconds back or forward.
    Skip(i32),
    Stop,
    /// To this part of the demo, in thousandths.
    To(u16),
    Slower,
    Faster,
    /// The view of who recorded it, or a free one.
    Follow,
    Leave,
}

/// What the bar shows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Bar {
    /// Pixels of the window's width, in the bar's own.
    pub width: i32,
    pub watch: Watch,
    pub pace: String,
    pub follow: bool,
    /// What it is, on the right: the version of the original.
    pub version: String,
    /// The line over the bar, if there is something to say.
    pub note: String,
    pub hover: Option<Control>,
    pub down: bool,
}

const KEY: i32 = 32;
const GAP: i32 = 4;
const TOP: i32 = 4;
const CLOCK: i32 = 118;
const FOLLOW: i32 = 150;
const LEAVE: i32 = 84;
const VERSION: i32 = 84;
const PACE: i32 = 40;

impl Bar {
    pub fn height(&self) -> i32 {
        HEIGHT + if self.note.is_empty() { 0 } else { NOTE }
    }
    /// The buttons, from the bar's own corner, and the line of the time.
    fn buttons(&self) -> Vec<(Control, Rect)> {
        let at = |x, w| Rect {
            x,
            y: self.height() - HEIGHT + TOP,
            w,
            h: HEIGHT - 2 * TOP,
        };
        let mut out = Vec::new();
        let mut x = GAP;
        for c in [Control::Skip(-30), Control::Stop, Control::Skip(30)] {
            out.push((c, at(x, KEY)));
            x += KEY + GAP;
        }
        let right = self.width - GAP - LEAVE;
        out.push((Control::Leave, at(right, LEAVE)));
        let follow = right - VERSION - GAP - FOLLOW;
        out.push((Control::Follow, at(follow, FOLLOW)));
        let faster = follow - GAP - KEY;
        out.push((Control::Faster, at(faster, KEY)));
        out.push((Control::Slower, at(faster - PACE - KEY, KEY)));
        out
    }
    fn line(&self) -> Rect {
        let x = GAP + 3 * (KEY + GAP) + CLOCK;
        let end = self.width - 5 * GAP - LEAVE - VERSION - FOLLOW - 2 * KEY - PACE;
        Rect {
            x,
            y: self.height() - HEIGHT + 8,
            w: (end - x).max(1),
            h: HEIGHT - 16,
        }
    }
    /// What is at this point of the bar.
    pub fn at(&self, [x, y]: [f32; 2]) -> Option<Control> {
        if let Some((c, _)) = self.buttons().iter().find(|(_, r)| r.has(x, y)) {
            return Some(*c);
        }
        let line = self.line();
        let wide = Rect {
            x: line.x - 3,
            y: line.y - 5,
            w: line.w + 6,
            h: line.h + 10,
        };
        wide.has(x, y).then(|| {
            let share = (x - line.x as f32) / line.w as f32;
            Control::To((share.clamp(0., 1.) * 1000.) as u16)
        })
    }
}

pub fn draw(classic: &HudSkin, bar: &Bar) -> Bitmap {
    let height = bar.height();
    let mut out = Bitmap {
        width: bar.width as u32,
        height: height as u32,
        rgba: [26, 21, 13, 255].repeat((bar.width * height) as usize),
    };
    let b = &mut out;
    let edge = Rect {
        x: 0,
        y: height - HEIGHT,
        w: bar.width,
        h: 1,
    };
    fill(b, edge, [0x8a, 0x6a, 0x2a, 255]);
    let font = &classic.font12b;
    let words = |b: &mut Bitmap, text: &str, r: Rect, tone: [u8; 3]| {
        let canvas = [b.width as usize, b.height as usize];
        font.draw_fit(&mut b.rgba, canvas, text, [r.x, r.y, r.w, r.h], tone, true);
    };
    if !bar.note.is_empty() {
        let room = Rect {
            x: GAP,
            y: 0,
            w: bar.width - 2 * GAP,
            h: NOTE,
        };
        words(b, &bar.note, room, WHITE);
    }
    for (control, rect) in bar.buttons() {
        let lit = bar.hover == Some(control);
        let down = lit && bar.down;
        let action = match control {
            Control::Skip(n) => HudAction::ReplaySkip(n),
            Control::Stop => HudAction::ReplayStop,
            _ => {
                let back = if down {
                    [40, 30, 14, 255]
                } else {
                    [58, 45, 22, 255]
                };
                fill(b, rect, back);
                frame(b, rect, [0x8a, 0x6a, 0x2a, 255]);
                let text = match control {
                    Control::Slower => "-",
                    Control::Faster => "+",
                    Control::Follow if bar.follow => t("Vista di chi registrò"),
                    Control::Follow => t("Vista libera"),
                    _ => t("Esci"),
                };
                let inner = Rect {
                    x: rect.x + 4,
                    w: rect.w - 8,
                    ..rect
                };
                words(b, text, inner, if lit { WHITE } else { color::GOLD });
                continue;
            }
        };
        let item = HudButton {
            rect,
            label: String::new(),
            action,
            active: false,
        };
        time_key(b, &item, down, bar.watch.stopped, lit);
    }
    let row = |x, w| Rect {
        x,
        y: height - HEIGHT + TOP,
        w,
        h: HEIGHT - 2 * TOP,
    };
    let clock = format!("{} / {}", bar.watch.clock, bar.watch.length);
    let left = GAP + 3 * (KEY + GAP);
    words(b, &clock, row(left + 2, CLOCK - 10), color::GOLD);
    let follow = bar.width - 2 * GAP - LEAVE - VERSION - FOLLOW;
    let pace = row(follow - GAP - KEY - PACE + 2, PACE - 4);
    words(b, &bar.pace, pace, color::GOLD);
    let version = row(bar.width - LEAVE - VERSION - GAP + 4, VERSION - 8);
    words(b, &bar.version, version, color::GOLD);
    let on_line = matches!(bar.hover, Some(Control::To(_)));
    time_line(b, &bar.watch, bar.line(), on_line);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_control_has_a_place_of_its_own() {
        for (width, note) in [(800, ""), (1024, "x"), (1920, "")] {
            let bar = Bar {
                width,
                note: note.into(),
                ..Default::default()
            };
            let mut all = bar.buttons();
            all.push((Control::To(500), bar.line()));
            for (i, (c, r)) in all.iter().enumerate() {
                assert!(r.x >= 0 && r.x + r.w <= width && r.w > 20, "{c:?} {r:?}");
                assert!(r.y >= 0 && r.y + r.h <= bar.height());
                let middle = [r.x as f32 + r.w as f32 / 2., (r.y + r.h / 2) as f32];
                assert_eq!(bar.at(middle), Some(*c));
                for (_, o) in &all[i + 1..] {
                    assert!(r.x + r.w <= o.x || o.x + o.w <= r.x, "{r:?} {o:?}");
                }
            }
            assert_eq!(
                bar.at([bar.line().x as f32, bar.height() as f32 - 16.]),
                Some(Control::To(0))
            );
        }
    }
}
