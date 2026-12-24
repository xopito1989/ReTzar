//! The plate over the map while the game stands still at a player's wish, an
//! addition of this version.
use super::*;
use crate::lang::{fill as say, t};

const SIZE: [i32; 2] = [300, 64];

pub(super) fn draw(skin: &MenuSkin, b: &mut Bitmap, v: &HudView) {
    let Some(key) = &v.state.paused else {
        return;
    };
    // A window of the game tells more than the plate.
    if v.state.panel.is_some() {
        return;
    }
    let map = v.layout().map_window(v.state.frame());
    let [w, h] = SIZE;
    let r = Rect {
        x: map.x + (map.w - w) / 2,
        y: map.y + map.h / 5,
        w,
        h,
    };
    fill(b, r, [24, 20, 14, 230]);
    frame(b, r, [0x8a, 0x6a, 0x2a, 255]);
    let line = |y: i32, h: i32| Rect {
        x: r.x + 8,
        y: r.y + y,
        w: r.w - 16,
        h,
    };
    text(&skin.font, b, t("PAUSA"), line(8, 22), color::GOLD, true);
    let how = if key.is_empty() {
        t("Il gioco è fermo").to_owned()
    } else {
        say("Premi {} per riprendere", &[key])
    };
    let how = fit(&skin.small, &how, r.w - 16);
    text(&skin.small, b, &how, line(36, 18), TEXT, true);
}
