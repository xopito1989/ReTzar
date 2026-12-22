//! The map editor's rules window at work: what its controls and keys change
//! in the map's events, actions and rules (`retzar::script`).
use super::{editor::Typed, mission::MissionUi, scene::Scene};
use bevy::prelude::*;
use retzar::{
    editor::props,
    hud::{
        props_panel::{self, PropsControl},
        rules_panel::{Focus, Picking, RulesChoices, RulesControl as R, class_list, kind_list},
    },
    script::{
        Script,
        edit::{self, ACTION_KINDS, EVENT_KINDS, Field},
    },
};

/// The longest name the files keep (32 bytes with its end).
const NAME_MAX: usize = 31;

/// The ids of the objects chosen on the map, in their order.
fn selected_ids(ui: &MissionUi, scene: &Scene) -> Vec<u16> {
    ui.hud
        .selected
        .iter()
        .filter_map(|&j| scene.mission.objects.get(j))
        .map(|o| o.id)
        .collect()
}

/// The fields of the chosen event or action, handed to `change`.
fn with_field(script: &mut Script, c: &RulesChoices, f: u8, change: impl FnOnce(Field)) {
    let fields = if c.actions {
        match script.actions.get_mut(c.item) {
            Some(a) => edit::action_fields(&mut a.value),
            None => return,
        }
    } else {
        match script.events.get_mut(c.item) {
            Some(e) => edit::event_fields(&mut e.value),
            None => return,
        }
    };
    if let Some(field) = fields.into_iter().nth(f as usize) {
        change(field);
    }
}

/// One step through `list` from `value`, around the ends.
fn step<T: PartialEq + Copy>(list: &[T], value: T, by: i8) -> T {
    if list.is_empty() {
        return value;
    }
    let n = list.len() as i32;
    let at = list
        .iter()
        .position(|&v| v == value)
        .map_or(-1, |p| p as i32);
    let next = if at < 0 {
        if by < 0 { n - 1 } else { 0 }
    } else {
        (at + by as i32).rem_euclid(n)
    };
    list[next as usize]
}

/// Whether `name` stands alone at `at` of `text` (not part of a longer
/// name).
fn whole_word(text: &str, at: usize, len: usize) -> bool {
    let word = |c: char| c.is_alphanumeric() || c == '_';
    !text[..at].chars().next_back().is_some_and(word)
        && !text[at + len..].chars().next().is_some_and(word)
}

/// `text` with every whole `from` turned into `to`.
fn rename_word(text: &str, from: &str, to: &str) -> String {
    if from.is_empty() {
        return text.into();
    }
    let mut out = String::new();
    let mut rest = 0;
    let mut search = 0;
    while let Some(p) = text[search..].find(from).map(|p| p + search) {
        if whole_word(text, p, from.len()) {
            out.push_str(&text[rest..p]);
            out.push_str(to);
            rest = p + from.len();
        }
        search = p + from.len();
    }
    out.push_str(&text[rest..]);
    out
}

/// A free name for a new event (no spaces: conditions name it) or action.
fn new_name(script: &Script, actions: bool) -> String {
    if actions {
        edit::fresh_name(
            retzar::lang::t("Azione"),
            script.actions.iter().map(|a| a.name.as_str()),
        )
    } else {
        let name = edit::fresh_name(
            retzar::lang::t("Evento"),
            script.events.iter().map(|e| e.name.as_str()),
        );
        name.chars().filter(|&c| edit::name_char(c, true)).collect()
    }
}

/// A control of the window, applied to the map's scripts.
pub fn apply(world: &mut World, scene: &mut Scene, rc: R) {
    let kingdoms = scene.mission.kingdoms.len().clamp(1, 8) as u8;
    let ids = selected_ids(world.resource::<MissionUi>(), scene);
    let first_class = world
        .resource::<MissionUi>()
        .hud
        .selected
        .first()
        .and_then(|&j| scene.mission.objects.get(j))
        .map(|o| o.class as u16);
    let mut ui = world.resource_mut::<MissionUi>();
    let script = &mut scene.mission.script;
    let c = &mut ui.hud.editor.rules;
    // Any click ends the writing, unless it is on a field.
    if !matches!(rc, R::Focus(_)) {
        c.focus = None;
    }
    let items = if c.actions {
        script.actions.len()
    } else {
        script.events.len()
    };
    match rc {
        R::Tab(actions) => {
            if c.actions != actions {
                c.actions = actions;
                c.item = 0;
                c.item_scroll = 0;
            }
        }
        R::Item(i) => c.item = i,
        R::NewItem => {
            let name = new_name(script, c.actions);
            c.picking = Some(Picking {
                new: true,
                index: 0,
                scroll: 0,
                name,
            });
            c.focus = None;
        }
        R::KindList => {
            if c.item < items {
                let kind = if c.actions {
                    retzar::script::action_kind(&script.actions[c.item].value)
                } else {
                    retzar::script::event_kind(&script.events[c.item].value)
                };
                let index = kind_list(c.actions)
                    .iter()
                    .position(|(k, _)| *k == kind)
                    .unwrap_or(0);
                c.picking = Some(Picking {
                    new: false,
                    index,
                    scroll: index.saturating_sub(5),
                    name: String::new(),
                });
            }
        }
        R::PickKind(i) => {
            if let Some(p) = &mut c.picking {
                p.index = i;
            }
        }
        R::PickScroll(by) => {
            if let Some(p) = &mut c.picking {
                let n = kind_list(c.actions).len();
                p.scroll = (p.scroll as i64 + by as i64).clamp(0, n as i64) as usize;
            }
        }
        R::PickCancel => c.picking = None,
        R::PickOk => {
            if let Some(p) = c.picking.take() {
                let kind = kind_list(c.actions).get(p.index).map_or(0, |(k, _)| *k);
                if p.new {
                    let taken = if c.actions {
                        script.actions.iter().any(|a| a.name == p.name)
                    } else {
                        script
                            .events
                            .iter()
                            .any(|e| e.name.eq_ignore_ascii_case(&p.name))
                    };
                    let name = if p.name.is_empty() || taken {
                        new_name(script, c.actions)
                    } else {
                        p.name
                    };
                    if c.actions {
                        script.actions.push(retzar::script::Named {
                            name,
                            value: edit::new_action(kind),
                        });
                        c.item = script.actions.len() - 1;
                    } else {
                        script.events.push(retzar::script::Named {
                            name,
                            value: edit::new_event(kind),
                        });
                        c.item = script.events.len() - 1;
                    }
                    c.item_scroll = c.item;
                } else if c.actions {
                    if let Some(a) = script.actions.get_mut(c.item)
                        && retzar::script::action_kind(&a.value) != kind
                    {
                        a.value = edit::new_action(kind);
                    }
                } else if let Some(e) = script.events.get_mut(c.item)
                    && retzar::script::event_kind(&e.value) != kind
                {
                    e.value = edit::new_event(kind);
                }
            }
        }
        R::DeleteItem => {
            if c.item < items {
                if c.actions {
                    let gone = script.actions.remove(c.item);
                    for rule in &mut script.rules {
                        rule.actions.retain(|a| *a != gone.name);
                    }
                } else {
                    script.events.remove(c.item);
                }
                c.item = c.item.min(items.saturating_sub(2));
            }
        }
        R::Kind(by) => {
            if c.actions {
                if let Some(a) = script.actions.get_mut(c.item) {
                    let kinds: Vec<u16> = (0..ACTION_KINDS.len() as u16).collect();
                    let k = step(&kinds, retzar::script::action_kind(&a.value), by);
                    a.value = edit::new_action(k);
                }
            } else if let Some(e) = script.events.get_mut(c.item) {
                let kinds: Vec<u16> = EVENT_KINDS.iter().map(|(k, _)| *k).collect();
                let k = step(&kinds, retzar::script::event_kind(&e.value), by);
                e.value = edit::new_event(k);
            }
        }
        R::Rule(i) => {
            if c.rule != i {
                c.rule = i;
                c.rule_action = 0;
            }
        }
        R::NewRule => {
            let name = edit::fresh_name(
                retzar::lang::t("Regola"),
                script.rules.iter().map(|r| r.name.as_str()),
            );
            // A new rule waits for the chosen event, if there is one.
            let condition = if c.actions {
                String::new()
            } else {
                script
                    .events
                    .get(c.item)
                    .map(|e| e.name.clone())
                    .unwrap_or_default()
            };
            let condition = if condition.is_empty() {
                "1".into()
            } else {
                condition
            };
            script.rules.push(retzar::script::Rule {
                name,
                condition,
                actions: Vec::new(),
            });
            c.rule = script.rules.len() - 1;
            c.rule_scroll = c.rule;
            c.rule_action = 0;
            c.focus = Some(Focus::RuleName);
            c.fresh = true;
        }
        R::DeleteRule => {
            if c.rule < script.rules.len() {
                script.rules.remove(c.rule);
                c.rule = c.rule.min(script.rules.len().saturating_sub(1));
                c.rule_action = 0;
            }
        }
        R::AddToRule => {
            if c.actions
                && let Some(a) = script.actions.get(c.item)
                && let Some(rule) = script.rules.get_mut(c.rule)
            {
                rule.actions.push(a.name.clone());
                c.rule_action = rule.actions.len() - 1;
            }
        }
        R::RemoveFromRule => {
            if let Some(rule) = script.rules.get_mut(c.rule)
                && c.rule_action < rule.actions.len()
            {
                rule.actions.remove(c.rule_action);
                c.rule_action = c.rule_action.min(rule.actions.len().saturating_sub(1));
            }
        }
        R::MoveInRule(by) => {
            if let Some(rule) = script.rules.get_mut(c.rule) {
                let to = c.rule_action as i32 + by as i32;
                if c.rule_action < rule.actions.len()
                    && to >= 0
                    && (to as usize) < rule.actions.len()
                {
                    rule.actions.swap(c.rule_action, to as usize);
                    c.rule_action = to as usize;
                }
            }
        }
        R::RuleAction(i) => {
            c.rule_action = i;
            // The action of the line is shown above.
            if let Some(name) = script.rules.get(c.rule).and_then(|r| r.actions.get(i))
                && let Some(p) = script.actions.iter().position(|a| a.name == *name)
            {
                c.actions = true;
                c.item = p;
            }
        }
        R::InsertEvent => {
            if !c.actions
                && let Some(e) = script.events.get(c.item)
                && let Some(rule) = script.rules.get_mut(c.rule)
            {
                let cond = rule.condition.trim();
                rule.condition = if cond.is_empty() || cond == "1" {
                    e.name.clone()
                } else {
                    format!("{cond} && {}", e.name)
                };
            }
        }
        R::Focus(f) => {
            c.focus = Some(f);
            c.fresh = true;
        }
        R::ItemScroll(by) => {
            c.item_scroll = (c.item_scroll as i64 + by as i64).clamp(0, items as i64) as usize;
        }
        R::RuleScroll(by) => {
            c.rule_scroll =
                (c.rule_scroll as i64 + by as i64).clamp(0, script.rules.len() as i64) as usize;
        }
        R::KingdomStep(f, by) => with_field(script, c, f, |field| {
            if let Field::Kingdom { value, .. } = field {
                let all: Vec<u8> = (1..=kingdoms).collect();
                *value = step(&all, *value, by);
            }
        }),
        R::KingdomBit(f, k) => with_field(script, c, f, |field| {
            let bit = 1u16 << (k - 1);
            match field {
                Field::Kingdoms { value, .. } => *value ^= bit,
                Field::Objects { value, .. } => value.kingdoms ^= bit,
                Field::Holder { value, .. } => value.kingdoms ^= bit,
                _ => {}
            }
        }),
        R::Choice(f, by) => with_field(script, c, f, |field| {
            if let Field::Choice {
                value,
                names,
                first,
                ..
            } = field
            {
                let all: Vec<u8> = (0..names.len() as u8)
                    .filter(|&i| names[i as usize] != "—")
                    .map(|i| i + first)
                    .collect();
                *value = step(&all, *value, by);
            }
        }),
        R::Flag(f) => with_field(script, c, f, |field| {
            if let Field::Flag { value, .. } = field {
                *value = !*value;
            }
        }),
        R::ClassStep(f, by) => with_field(script, c, f, |field| match field {
            Field::Class { value, .. } => *value = step(&class_list(false), *value, by),
            Field::Objects { value, .. } => value.class = step(&class_list(true), value.class, by),
            Field::Holder { value, .. } => value.class = step(&class_list(true), value.class, by),
            _ => {}
        }),
        R::ClassFromSelection(f) => {
            if let Some(class) = first_class {
                with_field(script, c, f, |field| match field {
                    Field::Class { value, .. } => *value = class,
                    Field::Objects { value, .. } => value.class = class,
                    Field::Holder { value, .. } => value.class = class,
                    _ => {}
                })
            }
        }
        R::ByClass(f, on) => with_field(script, c, f, |field| {
            if let Field::Objects { value, .. } = field {
                value.by_class = on;
                if on && value.kingdoms == 0 {
                    value.kingdoms = 1;
                }
                if on && value.count.trim().is_empty() {
                    value.count = "1".into();
                }
            }
        }),
        R::All(f) => with_field(script, c, f, |field| {
            if let Field::Objects { value, .. } = field {
                value.all = !value.all;
            }
        }),
        R::AtMost(f, on) => with_field(script, c, f, |field| {
            if let Field::Objects { value, .. } = field {
                value.at_most = on;
            }
        }),
        R::AddSelection(f) => with_field(script, c, f, |field| {
            if let Field::Objects { value, .. } = field {
                for id in ids {
                    if !value.ids.contains(&id) {
                        value.ids.push(id);
                    }
                }
            }
        }),
        R::ClearList(f) => with_field(script, c, f, |field| {
            if let Field::Objects { value, .. } = field {
                value.ids.clear();
            }
        }),
        R::Around(f, on) => with_field(script, c, f, |field| {
            if let Field::Area { value, .. } = field {
                value.around = on;
                if value.radius.trim().is_empty() {
                    value.radius = "3".into();
                }
            }
        }),
        R::PickArea(f) => {
            ui.hud.set_panel(None);
            ui.editor_area = Some((f, None));
            ui.hud.editor.tool = None;
            ui.spawning = None;
        }
        R::HolderByClass(f, on) => with_field(script, c, f, |field| {
            if let Field::Holder { value, .. } = field {
                value.by_class = on;
                if on && value.kingdoms == 0 {
                    value.kingdoms = 1;
                }
            }
        }),
        R::ObjectFromSelection(f) => {
            if let Some(&id) = ids.first() {
                with_field(script, c, f, |field| match field {
                    Field::Area { value, .. } => value.object = id,
                    Field::Holder { value, .. } => value.object = id,
                    _ => {}
                })
            }
        }
        R::Attitude(f, bit) => with_field(script, c, f, |field| {
            if let Field::Relation { value, .. } = field {
                *value = (*value & !(0b111 << 4)) | 1 << bit;
            }
        }),
        R::RelationBit(f, bit) => with_field(script, c, f, |field| {
            if let Field::Relation { value, .. } = field {
                *value ^= 1 << bit;
            }
        }),
    }
}

/// The rectangle drawn on the map, for an area field.
pub fn area(world: &mut World, scene: &mut Scene, f: u8, rect: [i16; 4]) {
    let c = world.resource::<MissionUi>().hud.editor.rules.clone();
    with_field(&mut scene.mission.script, &c, f, |field| {
        if let Field::Area { value, .. } = field {
            value.around = false;
            value.rect = rect;
        }
    });
}

/// A key for the field being written.
pub fn typed(world: &mut World, scene: &mut Scene, key: Typed) {
    let mut ui = world.resource_mut::<MissionUi>();
    let c = &mut ui.hud.editor.rules;
    let Some(focus) = c.focus else {
        return;
    };
    let script = &mut scene.mission.script;
    // A name just chosen is written over by the first key.
    let fresh = std::mem::take(&mut c.fresh)
        && matches!(key, Typed::Text(_))
        && matches!(
            focus,
            Focus::ItemName | Focus::RuleName | Focus::NewName | Focus::Count(_) | Focus::Radius(_)
        );
    match key {
        Typed::Done => {
            c.focus = None;
            return;
        }
        Typed::Enter => {
            // Long texts take a new line; the rest are done.
            let mut long = false;
            if let Focus::Text(f) = focus {
                with_field(script, c, f, |field| {
                    if let Field::Text {
                        value, long: true, ..
                    } = field
                    {
                        value.push('\n');
                        long = true;
                    }
                });
            }
            if !long {
                c.focus = None;
            }
            return;
        }
        _ => {}
    }
    let edit_text = |value: &mut String, key: &Typed, keep: &dyn Fn(char) -> bool, max: usize| {
        if fresh {
            value.clear();
        }
        match key {
            Typed::Back => {
                value.pop();
            }
            Typed::Text(t) => {
                for ch in t.chars().filter(|&ch| keep(ch)) {
                    if value.len() + ch.len_utf8() <= max {
                        value.push(ch);
                    }
                }
            }
            _ => {}
        }
    };
    match focus {
        Focus::ItemName => {
            let event = !c.actions;
            let keep = move |ch| edit::name_char(ch, event);
            if c.actions {
                let Some(old) = script.actions.get(c.item).map(|a| a.name.clone()) else {
                    return;
                };
                let mut name = old.clone();
                edit_text(&mut name, &key, &keep, NAME_MAX);
                let taken = script
                    .actions
                    .iter()
                    .enumerate()
                    .any(|(i, a)| i != c.item && (a.name == name || a.name == old));
                script.actions[c.item].name = name.clone();
                // The rules follow the new name, unless another action had
                // the same one.
                if !taken {
                    for rule in &mut script.rules {
                        for a in &mut rule.actions {
                            if *a == old {
                                *a = name.clone();
                            }
                        }
                    }
                }
            } else {
                let Some(old) = script.events.get(c.item).map(|e| e.name.clone()) else {
                    return;
                };
                let mut name = old.clone();
                edit_text(&mut name, &key, &keep, NAME_MAX);
                let taken = script.events.iter().enumerate().any(|(i, e)| {
                    i != c.item
                        && (e.name.eq_ignore_ascii_case(&name) || e.name.eq_ignore_ascii_case(&old))
                });
                script.events[c.item].name = name.clone();
                if !taken && !name.is_empty() {
                    for rule in &mut script.rules {
                        rule.condition = rename_word(&rule.condition, &old, &name);
                    }
                }
            }
        }
        Focus::NewName => {
            let event = !c.actions;
            if let Some(p) = &mut c.picking {
                edit_text(
                    &mut p.name,
                    &key,
                    &|ch| edit::name_char(ch, event),
                    NAME_MAX,
                );
            }
        }
        Focus::RuleName => {
            if let Some(rule) = script.rules.get_mut(c.rule) {
                edit_text(
                    &mut rule.name,
                    &key,
                    &|ch| edit::name_char(ch, false),
                    NAME_MAX,
                );
            }
        }
        Focus::Condition => {
            if let Some(rule) = script.rules.get_mut(c.rule) {
                edit_text(&mut rule.condition, &key, &|_| true, 4000);
            }
        }
        Focus::Text(f) => with_field(script, c, f, |field| {
            if let Field::Text { value, .. } = field {
                edit_text(value, &key, &|_| true, 4000);
            }
        }),
        Focus::Count(f) => with_field(script, c, f, |field| {
            if let Field::Objects { value, .. } = field {
                edit_text(&mut value.count, &key, &|_| true, 200);
            }
        }),
        Focus::Radius(f) => with_field(script, c, f, |field| {
            if let Field::Area { value, .. } = field {
                edit_text(&mut value.radius, &key, &|_| true, 200);
            }
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renames_whole_words_only() {
        assert_eq!(
            rename_word("Evento1 && Evento10 || !Evento1", "Evento1", "Arrivo"),
            "Arrivo && Evento10 || !Arrivo"
        );
        assert_eq!(step(&[1u8, 2, 3], 3, 1), 1);
        assert_eq!(step(&[1u8, 2, 3], 1, -1), 3);
    }
}

/// A control of the object's properties window.
pub fn props_control(world: &mut World, scene: &mut Scene, pc: PropsControl) {
    let mut ui = world.resource_mut::<MissionUi>();
    match pc {
        PropsControl::Focus(n) => {
            ui.hud.editor.props_focus = Some(n);
            ui.hud.editor.props_fresh = true;
        }
        PropsControl::Hidden => {
            ui.hud.editor.props_focus = None;
            if let Some(o) = ui
                .hud
                .editor
                .props
                .and_then(|j| scene.mission.objects.get_mut(j))
            {
                let on = !props::hidden(o);
                props::set_hidden(o, on);
            }
        }
    }
}

/// A key for the field of the properties window being written: the
/// object, and its state in the paused game, change at once.
pub fn props_typed(world: &mut World, scene: &mut Scene, key: Typed) {
    let mut ui = world.resource_mut::<MissionUi>();
    let (Some(j), Some(n)) = (ui.hud.editor.props, ui.hud.editor.props_focus) else {
        return;
    };
    let Some(o) = scene.mission.objects.get_mut(j) else {
        return;
    };
    let Some(p) = props_panel::prop_at(o, &scene.library, n) else {
        return;
    };
    let fresh = std::mem::take(&mut ui.hud.editor.props_fresh);
    let mut value = props::value(o, &scene.library, p);
    if fresh && matches!(key, Typed::Text(_)) {
        value.clear();
    }
    match key {
        Typed::Done | Typed::Enter => {
            ui.hud.editor.props_focus = None;
            return;
        }
        Typed::Back => {
            value.pop();
        }
        Typed::Text(t) => {
            for c in t.chars() {
                if p.text() || c.is_ascii_digit() {
                    value.push(c);
                }
            }
            if !p.text() && value.len() > 1 && value.starts_with('0') {
                value.remove(0);
            }
            if !p.text() && value.len() > 6 {
                return;
            }
        }
    }
    props::set(o, &scene.library, p, &value);
    // The paused game shows the new values.
    let o = o.clone();
    if let Some(sim) = scene.mission.simulation.as_mut()
        && let Some(st) = sim.objects.get_mut(j)
    {
        let fresh = retzar::simulation::ObjectState::read(&o, &scene.library);
        st.attack = fresh.attack;
        st.defence = fresh.defence;
        st.level = fresh.level;
        st.mana = fresh.mana;
        st.max_mana = fresh.max_mana;
    }
}
