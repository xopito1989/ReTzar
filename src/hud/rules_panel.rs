//! The map editor's rules window, after the original editor's («Reglas»):
//! above, the events or the actions with the fields of the one chosen;
//! below, the rules with their condition and the actions they run.

use super::cheat_panel::{CheatControl, Item, Look, RELATION_BITS, kingdom_name};
use super::*;
use crate::lang::fill;
use crate::script::edit::{self, ACTION_KINDS, ANY_CLASSES, EVENT_KINDS, Field};
use crate::script::{Area, Holder, Selector};

/// What the keys write into.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Focus {
    ItemName,
    RuleName,
    Condition,
    /// The text of the chosen event's or action's field.
    Text(u8),
    /// A selector's count, an area's radius.
    Count(u8),
    Radius(u8),
    /// The name in the list of kinds, for a new event or action.
    NewName,
}

/// The list of every kind, open over the window: for a new event or
/// action, or to change the chosen one's kind.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Picking {
    pub new: bool,
    /// The kind chosen, as its place in the list.
    pub index: usize,
    pub scroll: usize,
    pub name: String,
}

/// The window's choices, kept while the editor is open.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RulesChoices {
    /// The actions are listed above, else the events.
    pub actions: bool,
    pub item: usize,
    pub rule: usize,
    /// The chosen line of the rule's actions.
    pub rule_action: usize,
    pub focus: Option<Focus>,
    pub item_scroll: usize,
    pub rule_scroll: usize,
    /// The field was just chosen: the first key writes over a name.
    pub fresh: bool,
    pub picking: Option<Picking>,
}

/// A control of the window; `f` is the index of a field of the chosen
/// event or action.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RulesControl {
    Tab(bool),
    Item(usize),
    NewItem,
    DeleteItem,
    /// The chosen event's or action's kind, back or on.
    Kind(i8),
    Rule(usize),
    NewRule,
    DeleteRule,
    /// The chosen action goes to the chosen rule.
    AddToRule,
    RemoveFromRule,
    MoveInRule(i8),
    RuleAction(usize),
    /// The chosen event's name goes at the end of the rule's condition.
    InsertEvent,
    Focus(Focus),
    ItemScroll(i8),
    RuleScroll(i8),
    KingdomStep(u8, i8),
    KingdomBit(u8, u8),
    Choice(u8, i8),
    Flag(u8),
    ClassStep(u8, i8),
    /// The class of the object chosen on the map.
    ClassFromSelection(u8),
    /// Selectors: by class or by a list; all or any; at most or at least.
    ByClass(u8, bool),
    All(u8),
    AtMost(u8, bool),
    /// The objects chosen on the map join the list.
    AddSelection(u8),
    ClearList(u8),
    /// Areas: around an object or a rectangle; the rectangle drawn on the
    /// map; the object chosen on the map.
    Around(u8, bool),
    PickArea(u8),
    /// Holders: by class or one object.
    HolderByClass(u8, bool),
    /// The object chosen on the map, for an area or a holder.
    ObjectFromSelection(u8),
    Attitude(u8, u8),
    RelationBit(u8, u8),
    /// The list of kinds: opened for the chosen one, a line chosen, scrolled,
    /// accepted or given up.
    KindList,
    PickKind(usize),
    PickScroll(i8),
    PickOk,
    PickCancel,
}

/// The kinds the list offers: the record kinds of the events or the
/// actions with their names.
/// In alphabetical order of their names in the language shown, as the
/// original's list.
pub fn kind_list(actions: bool) -> Vec<(u16, &'static str)> {
    let mut list: Vec<(u16, &'static str)> = if actions {
        (0..ACTION_KINDS.len() as u16)
            .map(|k| (k, ACTION_KINDS[k as usize]))
            .collect()
    } else {
        EVENT_KINDS.to_vec()
    };
    list.sort_by_key(|(_, name)| crate::lang::tr(name).to_lowercase());
    list
}
/// The list of kinds' box in the window, relative to it.
pub fn picker_rect(w: Rect) -> Rect {
    let (pw, ph) = (340, 420.min(w.h - 40));
    Rect {
        x: (w.w - pw) / 2,
        y: (w.h - ph) / 2,
        w: pw,
        h: ph,
    }
}
const PICK_ROWS: usize = 15;

/// The items of the list of kinds, relative to the window.
pub fn picker_items(state: &HudState, w: Rect) -> Vec<Item> {
    let c = &state.editor.rules;
    let mut out = Vec::new();
    let Some(p) = &c.picking else {
        return out;
    };
    let mut put = |rect, look, control: Option<RulesControl>, hint: &str| {
        out.push(Item {
            rect,
            look,
            control: control.map(CheatControl::Rules),
            enabled: true,
            hint: hint.into(),
        })
    };
    let b = picker_rect(w);
    put(
        r(b.x + 14, b.y + 12, b.w - 28, 20),
        Look::Label(
            if c.actions {
                if p.new {
                    "Nuova azione"
                } else {
                    "Tipo dell'azione"
                }
            } else if p.new {
                "Nuovo evento"
            } else {
                "Tipo dell'evento"
            }
            .into(),
        ),
        None,
        "",
    );
    let names: Vec<&str> = kind_list(c.actions).iter().map(|(_, n)| *n).collect();
    let rows = PICK_ROWS.min(names.len());
    list(
        &mut put,
        r(b.x + 14, b.y + 38, b.w - 28, rows as i32 * ROW),
        &names,
        p.index,
        p.scroll,
        RulesControl::PickKind,
        RulesControl::PickScroll,
    );
    let mut y = b.y + 38 + rows as i32 * ROW + 12;
    if p.new {
        put(r(b.x + 14, y, 70, 20), Look::Label("Nome".into()), None, "");
        put(
            r(b.x + 90, y, b.w - 104, 20),
            Look::Field(p.name.clone(), c.focus == Some(Focus::NewName), false),
            Some(RulesControl::Focus(Focus::NewName)),
            "Clicca e scrivi; Invio per finire",
        );
        y += 30;
    }
    let _ = y;
    put(
        r(b.x + 14, b.y + b.h - 36, 140, 26),
        Look::Button("OK".into()),
        Some(RulesControl::PickOk),
        "",
    );
    put(
        r(b.x + b.w - 154, b.y + b.h - 36, 140, 26),
        Look::Button("Annulla".into()),
        Some(RulesControl::PickCancel),
        "",
    );
    out
}

fn r(x: i32, y: i32, w: i32, h: i32) -> Rect {
    Rect { x, y, w, h }
}

/// The window's size on a screen.
pub fn size(width: i32, height: i32) -> (i32, i32) {
    ((width - 20).clamp(600, 900), (height - 20).clamp(480, 660))
}

const ROW: i32 = 18;
const LEFT_W: i32 = 230;

/// The name of a class for the window: its label, or the group's.
pub fn class_name(library: &ObjectLibrary, class: u16) -> String {
    if let Some((_, name)) = ANY_CLASSES.iter().find(|(c, _)| *c == class) {
        return crate::lang::tr(name).into_owned();
    }
    if (class as usize) < crate::world::CLASSES.len() {
        library.class_label(&crate::gameplay::ai::tree::probe(class as usize, 1))
    } else {
        format!("#{class}")
    }
}
/// The classes the arrows step through: the groups, then every class.
pub fn class_list(groups: bool) -> Vec<u16> {
    let groups = ANY_CLASSES.iter().map(|(c, _)| *c).filter(move |_| groups);
    groups
        .chain(1..crate::world::CLASSES.len() as u16)
        .collect()
}

fn kind_name(actions: bool, value: &crate::script::Script, i: usize) -> &'static str {
    if actions {
        value.actions.get(i).map_or("", |a| {
            ACTION_KINDS[crate::script::action_kind(&a.value) as usize]
        })
    } else {
        value.events.get(i).map_or("", |e| {
            let k = crate::script::event_kind(&e.value);
            EVENT_KINDS
                .iter()
                .find(|(c, _)| *c == k)
                .map_or("", |(_, n)| n)
        })
    }
}

/// The window's items, relative to its top-left corner.
pub fn items(
    locale: &Ini,
    state: &HudState,
    mission: &MissionWorld,
    library: &ObjectLibrary,
    w: Rect,
) -> Vec<Item> {
    let c = &state.editor.rules;
    let script = &mission.script;
    let mut out = Vec::new();
    // Under the list of kinds nothing answers.
    let modal = c.picking.is_some();
    let mut put = |rect, look, control: Option<RulesControl>, hint: &str| {
        out.push(Item {
            rect,
            look,
            control: control.filter(|_| !modal).map(CheatControl::Rules),
            enabled: true,
            hint: if modal { String::new() } else { hint.into() },
        })
    };
    let focus = |f: Focus| c.focus == Some(f);
    let right_x = 16 + LEFT_W + 16;
    let right_w = w.w - right_x - 16;
    let mid = 40 + (w.h - 40 - 48) / 2;

    // Above: the events or the actions.
    for (k, (words, hint)) in [
        ("Eventi", "Gli eventi: ciò che accade nella partita"),
        ("Azioni", "Le azioni che le regole eseguono"),
    ]
    .into_iter()
    .enumerate()
    {
        put(
            r(16 + k as i32 * 116, 40, 110, 22),
            Look::Tab(words, c.actions == (k == 1)),
            Some(RulesControl::Tab(k == 1)),
            hint,
        );
    }
    let names: Vec<&str> = if c.actions {
        script.actions.iter().map(|a| a.name.as_str()).collect()
    } else {
        script.events.iter().map(|e| e.name.as_str()).collect()
    };
    let list_top = 68;
    let rows = ((mid - 40 - list_top) / ROW).max(1) as usize;
    list(
        &mut put,
        r(16, list_top, LEFT_W, rows as i32 * ROW),
        &names,
        c.item,
        c.item_scroll,
        RulesControl::Item,
        RulesControl::ItemScroll,
    );
    put(
        r(16, mid - 34, 110, 24),
        Look::Button("Nuovo".into()),
        Some(RulesControl::NewItem),
        if c.actions {
            "Una nuova azione"
        } else {
            "Un nuovo evento"
        },
    );
    put(
        r(16 + 120, mid - 34, 110, 24),
        Look::Button("Cancella".into()),
        Some(RulesControl::DeleteItem),
        "Cancella quello scelto, anche dalle regole che lo usano",
    );
    let chosen = if c.actions {
        script.actions.get(c.item).map(|a| a.name.clone())
    } else {
        script.events.get(c.item).map(|e| e.name.clone())
    };
    if let Some(name) = chosen {
        put(
            r(right_x, 40, 110, 20),
            Look::Label("Nome".into()),
            None,
            "",
        );
        put(
            r(right_x + 116, 40, right_w - 116, 20),
            Look::Field(name, focus(Focus::ItemName), false),
            Some(RulesControl::Focus(Focus::ItemName)),
            if c.actions {
                "Il nome dell'azione: lettere, numeri, spazi, _ e '"
            } else {
                "Il nome dell'evento, che le condizioni usano: lettere, numeri e _"
            },
        );
        put(
            r(right_x, 64, 110, 20),
            Look::Label("Tipo".into()),
            None,
            "",
        );
        put(
            r(right_x + 116, 64, 20, 20),
            Look::Arrow(false),
            Some(RulesControl::Kind(-1)),
            "Il tipo precedente",
        );
        put(
            r(right_x + 138, 64, right_w - 160, 20),
            Look::Button(kind_name(c.actions, script, c.item).into()),
            Some(RulesControl::KindList),
            "Il tipo: cliccalo per sceglierlo dalla lista; cambiandolo, i campi tornano ai valori di partenza",
        );
        put(
            r(right_x + right_w - 20, 64, 20, 20),
            Look::Arrow(true),
            Some(RulesControl::Kind(1)),
            "Il tipo seguente",
        );
        let mut y = 92;
        if c.actions {
            if let Some(a) = script.actions.get(c.item) {
                let mut value = a.value.clone();
                for (f, field) in edit::action_fields(&mut value).into_iter().enumerate() {
                    y = field_items(
                        &mut put, locale, mission, library, c, field, f as u8, right_x, right_w, y,
                    );
                }
            }
        } else if let Some(e) = script.events.get(c.item) {
            let mut value = e.value.clone();
            for (f, field) in edit::event_fields(&mut value).into_iter().enumerate() {
                y = field_items(
                    &mut put, locale, mission, library, c, field, f as u8, right_x, right_w, y,
                );
            }
        }
    }

    // Below: the rules.
    let top = mid + 10;
    put(
        r(16, top, LEFT_W, 20),
        Look::Label("Regole".into()),
        None,
        "",
    );
    let rule_names: Vec<&str> = script.rules.iter().map(|r| r.name.as_str()).collect();
    let bottom = w.h - 48;
    let rows = ((bottom - 34 - (top + 24)) / ROW).max(1) as usize;
    list(
        &mut put,
        r(16, top + 24, LEFT_W, rows as i32 * ROW),
        &rule_names,
        c.rule,
        c.rule_scroll,
        RulesControl::Rule,
        RulesControl::RuleScroll,
    );
    put(
        r(16, bottom - 28, 110, 24),
        Look::Button("Nuova".into()),
        Some(RulesControl::NewRule),
        "Una nuova regola",
    );
    put(
        r(16 + 120, bottom - 28, 110, 24),
        Look::Button("Cancella".into()),
        Some(RulesControl::DeleteRule),
        "Cancella la regola scelta",
    );
    if let Some(rule) = script.rules.get(c.rule) {
        put(
            r(right_x, top, 110, 20),
            Look::Label("Nome".into()),
            None,
            "",
        );
        put(
            r(right_x + 116, top, right_w - 116, 20),
            Look::Field(rule.name.clone(), focus(Focus::RuleName), false),
            Some(RulesControl::Focus(Focus::RuleName)),
            "Il nome della regola",
        );
        put(
            r(right_x, top + 24, 110, 20),
            Look::Label("Condizione".into()),
            None,
            "",
        );
        put(
            r(right_x + 116, top + 24, right_w - 116 - 124, 40),
            Look::Field(rule.condition.clone(), focus(Focus::Condition), true),
            Some(RulesControl::Focus(Focus::Condition)),
            "Quando è vera (diversa da 0) la regola esegue le sue azioni. Esempio: Evento1 && $oro > 100",
        );
        put(
            r(right_x + right_w - 118, top + 24, 118, 40),
            Look::Button("+ Evento".into()),
            Some(RulesControl::InsertEvent),
            "Aggiunge alla condizione il nome dell'evento scelto sopra",
        );
        put(
            r(right_x, top + 70, 200, 20),
            Look::Label("Azioni della regola".into()),
            None,
            "",
        );
        let lines: Vec<&str> = rule.actions.iter().map(String::as_str).collect();
        let rows = ((bottom - (top + 94)) / ROW).max(1) as usize;
        list(
            &mut put,
            r(right_x, top + 94, right_w - 130, rows as i32 * ROW),
            &lines,
            c.rule_action,
            0,
            RulesControl::RuleAction,
            |_| RulesControl::RuleScroll(0),
        );
        let bx = right_x + right_w - 118;
        for (k, (words, control, hint)) in [
            (
                "Aggiungi",
                RulesControl::AddToRule,
                "Aggiunge alla regola l'azione scelta sopra",
            ),
            (
                "Togli",
                RulesControl::RemoveFromRule,
                "Toglie dalla regola l'azione scelta (l'azione resta)",
            ),
            (
                "Su",
                RulesControl::MoveInRule(-1),
                "Esegue prima l'azione scelta",
            ),
            (
                "Giù",
                RulesControl::MoveInRule(1),
                "Esegue dopo l'azione scelta",
            ),
        ]
        .into_iter()
        .enumerate()
        {
            put(
                r(bx, top + 70 + k as i32 * 28, 118, 24),
                Look::Button(words.into()),
                Some(control),
                hint,
            );
        }
    }
    out
}

/// A list of names with arrows to scroll it: the rows shown from `first`.
fn list(
    put: &mut dyn FnMut(Rect, Look, Option<RulesControl>, &str),
    at: Rect,
    names: &[&str],
    chosen: usize,
    first: usize,
    pick: fn(usize) -> RulesControl,
    scroll: impl Fn(i8) -> RulesControl,
) {
    let rows = (at.h / ROW).max(1) as usize;
    let first = first.min(names.len().saturating_sub(rows));
    put(at, Look::Note(String::new()), None, "");
    for (n, name) in names.iter().enumerate().skip(first).take(rows) {
        put(
            r(at.x, at.y + (n - first) as i32 * ROW, at.w - 22, ROW),
            Look::Row((*name).into(), n == chosen),
            Some(pick(n)),
            "",
        );
    }
    if names.len() > rows {
        put(
            r(at.x + at.w - 20, at.y, 20, 20),
            Look::Arrow(false),
            Some(scroll(-1)),
            "",
        );
        put(
            r(at.x + at.w - 20, at.y + at.h - 20, 20, 20),
            Look::Arrow(true),
            Some(scroll(1)),
            "",
        );
    }
}

/// The rows of one field from `y`; the next row's top.
#[allow(clippy::too_many_arguments)]
fn field_items(
    put: &mut dyn FnMut(Rect, Look, Option<RulesControl>, &str),
    locale: &Ini,
    mission: &MissionWorld,
    library: &ObjectLibrary,
    c: &RulesChoices,
    field: Field,
    f: u8,
    x: i32,
    w: i32,
    mut y: i32,
) -> i32 {
    let lw = 116;
    let label = |put: &mut dyn FnMut(Rect, Look, Option<RulesControl>, &str), y, words: &str| {
        put(r(x, y, lw - 6, 20), Look::Label(words.into()), None, "")
    };
    let chooser = |put: &mut dyn FnMut(Rect, Look, Option<RulesControl>, &str),
                   at: Rect,
                   value: String,
                   back: RulesControl,
                   on: RulesControl| {
        put(r(at.x, at.y, 20, at.h), Look::Arrow(false), Some(back), "");
        put(
            r(at.x + 22, at.y, at.w - 44, at.h),
            Look::Value(value),
            None,
            "",
        );
        put(
            r(at.x + at.w - 20, at.y, 20, at.h),
            Look::Arrow(true),
            Some(on),
            "",
        );
    };
    let kingdoms = |put: &mut dyn FnMut(Rect, Look, Option<RulesControl>, &str),
                    y: i32,
                    mask: u16,
                    control: fn(u8, u8) -> RulesControl| {
        let n = mission.kingdoms.len().clamp(1, 8);
        let step = ((w - lw) / n as i32).min(60);
        for k in 1..=n as u8 {
            put(
                r(x + lw + (k as i32 - 1) * step, y, step - 2, 20),
                Look::Check(mask & 1 << (k - 1) != 0, k.to_string()),
                Some(control(f, k)),
                &kingdom_name(mission, locale, k),
            );
        }
    };
    match field {
        Field::Text {
            label: l,
            value,
            long,
        } => {
            label(put, y, l);
            let h = if long { 44 } else { 20 };
            put(
                r(x + lw, y, w - lw, h),
                Look::Field(value.clone(), c.focus == Some(Focus::Text(f)), long),
                Some(RulesControl::Focus(Focus::Text(f))),
                "Clicca e scrivi; Invio per finire",
            );
            y += h + 4;
        }
        Field::Kingdom { label: l, value } => {
            label(put, y, l);
            chooser(
                put,
                r(x + lw, y, (w - lw).min(240), 20),
                kingdom_name(mission, locale, *value),
                RulesControl::KingdomStep(f, -1),
                RulesControl::KingdomStep(f, 1),
            );
            y += 24;
        }
        Field::Kingdoms { label: l, value } => {
            label(put, y, l);
            kingdoms(put, y, *value, RulesControl::KingdomBit);
            y += 24;
        }
        Field::Choice {
            label: l,
            value,
            names,
            first,
        } => {
            label(put, y, l);
            let shown = names
                .get(value.saturating_sub(first) as usize)
                .copied()
                .unwrap_or("—");
            chooser(
                put,
                r(x + lw, y, (w - lw).min(240), 20),
                shown.into(),
                RulesControl::Choice(f, -1),
                RulesControl::Choice(f, 1),
            );
            y += 24;
        }
        Field::Flag { label: l, value } => {
            put(
                r(x, y, w, 20),
                Look::Check(*value, l.into()),
                Some(RulesControl::Flag(f)),
                "",
            );
            y += 24;
        }
        Field::Class { label: l, value } => {
            label(put, y, l);
            class_row(put, library, x + lw, y, w - lw, *value, f);
            y += 24;
        }
        Field::Objects { label: l, value } => {
            y = selector_items(
                put, mission, locale, library, c, value, f, l, x, w, y, &kingdoms,
            );
        }
        Field::Area { label: l, value } => {
            y = area_items(put, c, value, f, l, x, w, y);
        }
        Field::Holder { label: l, value } => {
            y = holder_items(put, library, value, f, l, x, w, y, &kingdoms);
        }
        Field::Relation { label: l, value } => {
            label(put, y, l);
            let attitudes = [6u8, 5, 4];
            for (k, bit) in attitudes.into_iter().enumerate() {
                let words = RELATION_BITS
                    .iter()
                    .find(|b| b.0 == bit)
                    .map_or("", |b| b.1);
                put(
                    r(x + lw + k as i32 * 96, y, 92, 20),
                    Look::Tab(words, *value & 1 << bit != 0),
                    Some(RulesControl::Attitude(f, bit)),
                    "",
                );
            }
            y += 24;
            for (k, bit) in [0u8, 1, 2, 3].into_iter().enumerate() {
                let words = RELATION_BITS
                    .iter()
                    .find(|b| b.0 == bit)
                    .map_or("", |b| b.1);
                put(
                    r(
                        x + lw + (k % 2) as i32 * 190,
                        y + (k / 2) as i32 * 22,
                        186,
                        20,
                    ),
                    Look::Check(*value & 1 << bit != 0, words.into()),
                    Some(RulesControl::RelationBit(f, bit)),
                    "",
                );
            }
            y += 48;
        }
    }
    y
}

fn class_row(
    put: &mut dyn FnMut(Rect, Look, Option<RulesControl>, &str),
    library: &ObjectLibrary,
    x: i32,
    y: i32,
    w: i32,
    class: u16,
    f: u8,
) {
    let cw = (w - 124).max(120);
    put(
        r(x, y, 20, 20),
        Look::Arrow(false),
        Some(RulesControl::ClassStep(f, -1)),
        "La classe precedente",
    );
    put(
        r(x + 22, y, cw - 44, 20),
        Look::Value(class_name(library, class)),
        None,
        "",
    );
    put(
        r(x + cw - 20, y, 20, 20),
        Look::Arrow(true),
        Some(RulesControl::ClassStep(f, 1)),
        "La classe seguente",
    );
    put(
        r(x + cw + 4, y, w - cw - 4, 20),
        Look::Button("Dalla mappa".into()),
        Some(RulesControl::ClassFromSelection(f)),
        "La classe dell'oggetto selezionato sulla mappa (chiudi questa finestra e selezionalo prima)",
    );
}

type KingdomRow<'a> = dyn Fn(&mut dyn FnMut(Rect, Look, Option<RulesControl>, &str), i32, u16, fn(u8, u8) -> RulesControl)
    + 'a;

#[allow(clippy::too_many_arguments)]
fn selector_items(
    put: &mut dyn FnMut(Rect, Look, Option<RulesControl>, &str),
    _mission: &MissionWorld,
    _locale: &Ini,
    library: &ObjectLibrary,
    c: &RulesChoices,
    s: &Selector,
    f: u8,
    label: &str,
    x: i32,
    w: i32,
    mut y: i32,
    kingdoms: &KingdomRow,
) -> i32 {
    let lw = 116;
    put(r(x, y, lw - 6, 20), Look::Label(label.into()), None, "");
    put(
        r(x + lw, y, 110, 20),
        Look::Tab("Questi oggetti", !s.by_class),
        Some(RulesControl::ByClass(f, false)),
        "Oggetti scelti sulla mappa",
    );
    put(
        r(x + lw + 114, y, 110, 20),
        Look::Tab("Per tipo", s.by_class),
        Some(RulesControl::ByClass(f, true)),
        "Gli oggetti di una classe e di certi regni",
    );
    y += 24;
    if s.by_class {
        class_row(put, library, x + lw, y, w - lw, s.class, f);
        y += 24;
        kingdoms(put, y, s.kingdoms, RulesControl::KingdomBit);
        y += 24;
        put(
            r(x + lw, y, 50, 20),
            Look::Tab(">=", !s.at_most),
            Some(RulesControl::AtMost(f, false)),
            "Almeno quanti",
        );
        put(
            r(x + lw + 54, y, 50, 20),
            Look::Tab("<=", s.at_most),
            Some(RulesControl::AtMost(f, true)),
            "Al massimo quanti",
        );
        put(
            r(x + lw + 108, y, (w - lw - 108).min(160), 20),
            Look::Field(s.count.clone(), c.focus == Some(Focus::Count(f)), false),
            Some(RulesControl::Focus(Focus::Count(f))),
            "Quanti: un numero o un'espressione",
        );
        y += 24;
    } else {
        put(
            r(x + lw, y, 110, 20),
            Look::Value(fill("{} oggetti", &[&s.ids.len()])),
            None,
            "",
        );
        put(
            r(x + lw + 114, y, 150, 20),
            Look::Button("Aggiungi selezionati".into()),
            Some(RulesControl::AddSelection(f)),
            "Aggiunge gli oggetti selezionati sulla mappa (chiudi questa finestra e selezionali prima)",
        );
        put(
            r(x + lw + 268, y, (w - lw - 268).max(60), 20),
            Look::Button("Svuota".into()),
            Some(RulesControl::ClearList(f)),
            "Toglie tutti gli oggetti dalla lista",
        );
        y += 24;
        put(
            r(x + lw, y, w - lw, 20),
            Look::Check(s.all, "Tutti (non basta uno)".into()),
            Some(RulesControl::All(f)),
            "Vale quando tutti gli oggetti lo fanno, non uno qualunque",
        );
        y += 24;
    }
    y
}

#[allow(clippy::too_many_arguments)]
fn area_items(
    put: &mut dyn FnMut(Rect, Look, Option<RulesControl>, &str),
    c: &RulesChoices,
    a: &Area,
    f: u8,
    label: &str,
    x: i32,
    w: i32,
    mut y: i32,
) -> i32 {
    let lw = 116;
    put(r(x, y, lw - 6, 20), Look::Label(label.into()), None, "");
    put(
        r(x + lw, y, 110, 20),
        Look::Tab("Rettangolo", !a.around),
        Some(RulesControl::Around(f, false)),
        "Un rettangolo di caselle",
    );
    put(
        r(x + lw + 114, y, 170, 20),
        Look::Tab("Intorno a un oggetto", a.around),
        Some(RulesControl::Around(f, true)),
        "Le caselle intorno a un oggetto, dove sarà in quel momento",
    );
    y += 24;
    if a.around {
        put(
            r(x + lw, y, 110, 20),
            Look::Value(if a.object == 0 {
                "—".into()
            } else {
                fill("Oggetto {}", &[&a.object])
            }),
            None,
            "",
        );
        put(
            r(x + lw + 114, y, 150, 20),
            Look::Button("Dalla mappa".into()),
            Some(RulesControl::ObjectFromSelection(f)),
            "L'oggetto selezionato sulla mappa (chiudi questa finestra e selezionalo prima)",
        );
        put(
            r(x + lw + 268, y, (w - lw - 268).max(60), 20),
            Look::Field(a.radius.clone(), c.focus == Some(Focus::Radius(f)), false),
            Some(RulesControl::Focus(Focus::Radius(f))),
            "Il raggio in caselle intorno all'oggetto",
        );
    } else {
        let [x1, y1, x2, y2] = a.rect;
        put(
            r(x + lw, y, 150, 20),
            Look::Value(format!("{x1},{y1} – {x2},{y2}")),
            None,
            "",
        );
        put(
            r(x + lw + 154, y, (w - lw - 154).min(200), 20),
            Look::Button("Segna sulla mappa".into()),
            Some(RulesControl::PickArea(f)),
            "La finestra si chiude: trascina sulla mappa il rettangolo col tasto sinistro",
        );
    }
    y + 24
}

#[allow(clippy::too_many_arguments)]
fn holder_items(
    put: &mut dyn FnMut(Rect, Look, Option<RulesControl>, &str),
    library: &ObjectLibrary,
    h: &Holder,
    f: u8,
    label: &str,
    x: i32,
    w: i32,
    mut y: i32,
    kingdoms: &KingdomRow,
) -> i32 {
    let lw = 116;
    put(r(x, y, lw - 6, 20), Look::Label(label.into()), None, "");
    put(
        r(x + lw, y, 110, 20),
        Look::Tab("Un oggetto", !h.by_class),
        Some(RulesControl::HolderByClass(f, false)),
        "",
    );
    put(
        r(x + lw + 114, y, 110, 20),
        Look::Tab("Per tipo", h.by_class),
        Some(RulesControl::HolderByClass(f, true)),
        "",
    );
    y += 24;
    if h.by_class {
        class_row(put, library, x + lw, y, w - lw, h.class, f);
        y += 24;
        kingdoms(put, y, h.kingdoms, RulesControl::KingdomBit);
    } else {
        put(
            r(x + lw, y, 110, 20),
            Look::Value(if h.object == 0 {
                "—".into()
            } else {
                fill("Oggetto {}", &[&h.object])
            }),
            None,
            "",
        );
        put(
            r(x + lw + 114, y, 150, 20),
            Look::Button("Dalla mappa".into()),
            Some(RulesControl::ObjectFromSelection(f)),
            "L'oggetto selezionato sulla mappa (chiudi questa finestra e selezionalo prima)",
        );
    }
    y + 24
}

/// The window: a dark ground in a gold frame, its title, its items and
/// Close.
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
    frame(
        b,
        Rect {
            x: w.x + 3,
            y: w.y + 3,
            w: w.w - 6,
            h: w.h - 6,
        },
        [0x6a, 0x4a, 0x1a, 255],
    );
    text(
        &skin.font,
        b,
        "REGOLE",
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
    if v.state.editor.rules.picking.is_some() {
        let p = picker_rect(w);
        let p = Rect {
            x: w.x + p.x,
            y: w.y + p.y,
            ..p
        };
        super::fill(b, p, [28, 22, 12, 255]);
        frame(b, p, [0xe2, 0xa3, 0x19, 255]);
        let list = picker_items(v.state, w);
        super::cheat_panel::draw_items(skin, classic, b, v, w, &list, buttons);
    }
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

/// Close, at the bottom middle of the window (absolute).
pub fn close_rect(w: Rect) -> Rect {
    Rect {
        x: w.x + w.w - 189 - 16,
        y: w.y + w.h - 38,
        w: 189,
        h: 27,
    }
}
