//! The map editor's window of an object's properties, opened with a double
//! click on it: its name, health, attack, defence, level, mana or the
//! gold a mine holds, and whether it waits hidden for a rule.

use super::cheat_panel::{CheatControl, Item, Look, kingdom_name};
use super::*;
use crate::editor::props::{self, Prop};

/// A control of the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PropsControl {
    /// The keys go to the field of this property (index in the list).
    Focus(u8),
    /// «Hidden until a rule makes it appear».
    Hidden,
}

pub fn size() -> (i32, i32) {
    (420, 380)
}

fn r(x: i32, y: i32, w: i32, h: i32) -> Rect {
    Rect { x, y, w, h }
}

/// The window's items, relative to its top-left corner.
pub fn items(
    locale: &Ini,
    state: &HudState,
    mission: &MissionWorld,
    library: &ObjectLibrary,
    w: Rect,
) -> Vec<Item> {
    let mut out = Vec::new();
    let Some(o) = state.editor.props.and_then(|j| mission.objects.get(j)) else {
        return out;
    };
    let mut put = |rect, look, control: Option<PropsControl>, hint: &str| {
        out.push(Item {
            rect,
            look,
            control: control.map(CheatControl::Props),
            enabled: true,
            hint: hint.into(),
        })
    };
    let probe = crate::gameplay::ai::tree::probe(o.class, o.civilization.max(1));
    let owner = if o.owner == 0 {
        crate::lang::t("Natura").to_owned()
    } else {
        kingdom_name(mission, locale, o.owner)
    };
    put(
        r(20, 40, w.w - 40, 20),
        Look::Value(format!("{} · {owner}", library.class_label(&probe))),
        None,
        "",
    );
    let mut y = 70;
    for (n, p) in props::props(o, library).into_iter().enumerate() {
        put(r(20, y, 150, 20), Look::Label(p.label().into()), None, "");
        let focused = state.editor.props_focus == Some(n as u8);
        put(
            r(176, y, if p.text() { w.w - 196 } else { 120 }, 20),
            Look::Field(props::value(o, library, p), focused, false),
            Some(PropsControl::Focus(n as u8)),
            if p.text() {
                "Clicca e scrivi; Invio per finire"
            } else {
                "Clicca e scrivi un numero; Invio per finire"
            },
        );
        y += 26;
    }
    if crate::selection::unit(o) || o.building() || o.selectable() {
        y += 6;
        put(
            r(20, y, w.w - 40, 20),
            Look::Check(
                props::hidden(o),
                "Nascosto finché una regola non lo fa apparire".into(),
            ),
            Some(PropsControl::Hidden),
            "Nella partita l'oggetto non c'è finché l'azione «Fai apparire l'oggetto» non lo mostra",
        );
    }
    out
}

/// The property of the field `n` of the object.
pub fn prop_at(o: &MapObject, library: &ObjectLibrary, n: u8) -> Option<Prop> {
    props::props(o, library).get(n as usize).copied()
}

pub(super) fn draw(
    skin: &MenuSkin,
    classic: &HudSkin,
    b: &mut Bitmap,
    v: &HudView,
    w: Rect,
    buttons: &[HudButton],
) {
    super::fill(b, w, [20, 16, 10, 245]);
    frame(b, w, [0xe2, 0xa3, 0x19, 255]);
    text(
        &skin.font,
        b,
        "PROPRIETÀ DELL'OGGETTO",
        Rect {
            x: w.x,
            y: w.y + 12,
            w: w.w,
            h: 18,
        },
        color::GOLD,
        true,
    );
    let list = items(&skin.locale, v.state, v.mission, v.library, w);
    super::cheat_panel::draw_items(skin, classic, b, v, w, &list, buttons);
    let close = close_rect(w);
    let art = &classic.windows["diplomacy_button"];
    blit(b, art, whole(art), close);
    let hovered = v
        .state
        .hover
        .and_then(|i| buttons.get(i))
        .is_some_and(|x| x.action == HudAction::Close);
    text(
        &skin.font,
        b,
        "CHIUDI",
        close,
        if hovered {
            color::GOLD
        } else {
            color::DARK_GOLD
        },
        true,
    );
}

/// Close, at the bottom middle (absolute).
pub fn close_rect(w: Rect) -> Rect {
    Rect {
        x: w.x + (w.w - 189) / 2,
        y: w.y + w.h - 38,
        w: 189,
        h: 27,
    }
}
