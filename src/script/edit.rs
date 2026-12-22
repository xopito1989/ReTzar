//! What the map editor's rules window shows and changes of the scripts:
//! the kinds of events and actions with their names, a new one of each
//! kind, and the fields of each, in the order the window lists them.
use super::{Action, Area, Event, Holder, Selector, any};

/// The events, by record kind, with their names in the window.
pub const EVENT_KINDS: [(u16, &str); 8] = [
    (1000, "L'oggetto esiste"),
    (1001, "Oggetto distrutto"),
    (1002, "Oggetto entrato"),
    (1003, "Oggetto uscito"),
    (1004, "Oggetto nella zona"),
    (1005, "Il giocatore è stato sconfitto"),
    (1006, "Il giocatore ha vinto"),
    (1007, "Espressione dell'oggetto"),
];

/// The actions, by record kind (their index), with their names.
pub const ACTION_KINDS: [&str; 28] = [
    "Aggiungi missione",
    "Togli missione",
    "Cambia diplomazia",
    "Cambia padrone dell'oggetto",
    "Imposta proprietà dell'oggetto",
    "Espressione",
    "Avvia tempo",
    "Ferma tempo",
    "Il giocatore è sconfitto",
    "Il giocatore vince",
    "Mantieni la regola",
    "Carica mappa",
    "Blocca la visuale",
    "Invia messaggio",
    "Mostra la storia",
    "Mostra messaggio",
    "Genera oggetto",
    "Sblocca la visuale",
    "Ordine all'oggetto",
    "Sposta la visuale",
    "Avvia conversazione",
    "Distruggi oggetto",
    "Esplora zona",
    "Fai apparire l'oggetto",
    "Cambia stato del giocatore",
    "Blocca o sblocca unità",
    "Cancella oggetto",
    "Attesa",
];

/// The orders of «Ordine all'oggetto», by their code.
pub const ORDERS: [&str; 10] = [
    "Predefinito",
    "Muovi",
    "Attacca",
    "Cattura",
    "—",
    "Scarica",
    "Raccogli",
    "Pattuglia",
    "Avanza",
    "Fai la guardia",
];

/// The civilizations of «Genera oggetto», 1–3.
pub const CIVILIZATIONS: [&str; 3] = ["Europea", "Araba", "Asiatica"];

/// The groups a selector's class can name instead of one class.
pub const ANY_CLASSES: [(u16, &str); 5] = [
    (any::OBJECT, "Qualunque oggetto"),
    (any::UNIT, "Qualunque unità"),
    (any::MILITARY, "Qualunque unità militare"),
    (any::BUILDING, "Qualunque edificio"),
    (any::MAJOR, "Qualunque oggetto importante"),
];

/// A field of an event or action, borrowed to be shown or changed.
pub enum Field<'a> {
    /// Words; `long` for texts of several lines.
    Text {
        label: &'static str,
        value: &'a mut String,
        long: bool,
    },
    /// One kingdom, 1–8.
    Kingdom {
        label: &'static str,
        value: &'a mut u8,
    },
    /// Kingdoms by bit (`p - 1` for kingdom `p`).
    Kingdoms {
        label: &'static str,
        value: &'a mut u16,
    },
    /// One of named choices, its index the value.
    Choice {
        label: &'static str,
        value: &'a mut u8,
        names: &'static [&'static str],
        /// The first value (the civilizations start at 1).
        first: u8,
    },
    Flag {
        label: &'static str,
        value: &'a mut bool,
    },
    /// A class index or one of the [`any`] codes.
    Class {
        label: &'static str,
        value: &'a mut u16,
    },
    Objects {
        label: &'static str,
        value: &'a mut Selector,
    },
    Area {
        label: &'static str,
        value: &'a mut Area,
    },
    Holder {
        label: &'static str,
        value: &'a mut Holder,
    },
    /// The attitude and sharing bits of a diplomacy word.
    Relation {
        label: &'static str,
        value: &'a mut u32,
    },
}

/// A selector of units of every kingdom by class, at least one.
fn some_units() -> Selector {
    Selector {
        by_class: true,
        class: any::UNIT,
        kingdoms: 1,
        count: "1".into(),
        ..Default::default()
    }
}
fn some_area() -> Area {
    Area {
        rect: [0, 0, 9, 9],
        radius: "0".into(),
        ..Default::default()
    }
}

/// A new event of a kind, with sensible values.
pub fn new_event(kind: u16) -> Event {
    match kind {
        1001 => Event::Destroyed(some_units()),
        1002 => Event::Entered(some_units(), Holder::default()),
        1003 => Event::Left,
        1004 => Event::InArea(some_units(), some_area()),
        1005 => Event::Defeated(1),
        1006 => Event::Won(1),
        1007 => Event::Expression(some_units(), "$health < 10".into()),
        _ => Event::Exists(some_units()),
    }
}

/// A new action of a kind (0–27), with sensible values.
pub fn new_action(kind: u16) -> Action {
    let text = String::new;
    match kind {
        0 => Action::AddQuest {
            text: text(),
            portrait: text(),
        },
        1 => Action::RemoveQuest(text()),
        2 => Action::Diplomacy {
            from: 1,
            to: 2,
            flags: crate::hud::diplomacy::ENEMY,
        },
        3 => Action::Owner(some_units(), 1),
        4 => Action::SetProperty(some_units(), "$health = $maxhealth".into()),
        5 => Action::Expression("$Variabile = 1".into()),
        6 => Action::SetTimer {
            init: "0".into(),
            countdown: false,
        },
        7 => Action::StopTimer(text()),
        8 => Action::Lose(1, text()),
        9 => Action::Win(1, text()),
        10 => Action::KeepRule,
        11 => Action::LoadMap(text()),
        12 => Action::LockView(text(), some_area()),
        13 => Action::Chat(text()),
        14 => Action::Story {
            text: text(),
            image: text(),
            sound: text(),
            music: text(),
            time: "30000".into(),
            close: true,
        },
        15 => Action::Message {
            text: text(),
            image: text(),
            title: text(),
        },
        16 => Action::Spawn {
            class: 3,
            count: "1".into(),
            owner: 1,
            area: some_area(),
            civilization: 1,
        },
        17 => Action::UnlockView,
        18 => Action::Order(some_units(), some_area(), super::order::MOVE),
        19 => Action::ScrollView(some_area(), some_area()),
        20 => Action::Conversation(text()),
        21 => Action::Destroy(some_units()),
        22 => Action::Explore(some_area(), "10000".into()),
        23 => Action::Appear(Selector::default()),
        24 => Action::Status {
            kingdom: 1,
            cannot_win: false,
            cannot_lose: false,
        },
        25 => Action::Lock(some_units(), false),
        26 => Action::Erase(some_units()),
        _ => Action::Delay("1000".into()),
    }
}

/// The fields of an event, in the window's order.
pub fn event_fields(e: &mut Event) -> Vec<Field<'_>> {
    let objects = |value| Field::Objects {
        label: "Oggetti",
        value,
    };
    match e {
        Event::Exists(s) | Event::Destroyed(s) => vec![objects(s)],
        Event::Entered(s, h) => vec![
            objects(s),
            Field::Holder {
                label: "Contenitore",
                value: h,
            },
        ],
        Event::Left => vec![],
        Event::InArea(s, a) => vec![
            objects(s),
            Field::Area {
                label: "Zona",
                value: a,
            },
        ],
        Event::Defeated(k) | Event::Won(k) => vec![Field::Kingdoms {
            label: "Regni",
            value: k,
        }],
        Event::Expression(s, x) => vec![
            objects(s),
            Field::Text {
                label: "Espressione",
                value: x,
                long: false,
            },
        ],
    }
}

/// The fields of an action, in the window's order.
pub fn action_fields(a: &mut Action) -> Vec<Field<'_>> {
    let text = |label, value| Field::Text {
        label,
        value,
        long: false,
    };
    let long = |label, value| Field::Text {
        label,
        value,
        long: true,
    };
    let objects = |value| Field::Objects {
        label: "Oggetti",
        value,
    };
    let area = |label, value| Field::Area { label, value };
    match a {
        Action::AddQuest { text: t, portrait } => {
            vec![long("Testo", t), text("Immagine", portrait)]
        }
        Action::RemoveQuest(n) => vec![text("Azione della missione", n)],
        Action::Diplomacy { from, to, flags } => vec![
            Field::Kingdom {
                label: "Regno",
                value: from,
            },
            Field::Kingdom {
                label: "Verso il regno",
                value: to,
            },
            Field::Relation {
                label: "Rapporto",
                value: flags,
            },
        ],
        Action::Owner(s, k) => vec![
            objects(s),
            Field::Kingdom {
                label: "Nuovo padrone",
                value: k,
            },
        ],
        Action::SetProperty(s, x) => vec![objects(s), text("Espressione", x)],
        Action::Expression(x) => vec![long("Espressione", x)],
        Action::SetTimer { init, countdown } => vec![
            text("Valore iniziale", init),
            Field::Flag {
                label: "Conto alla rovescia",
                value: countdown,
            },
        ],
        Action::StopTimer(n) => vec![text("Azione del tempo", n)],
        Action::Lose(k, t) | Action::Win(k, t) => vec![
            Field::Kingdoms {
                label: "Regni",
                value: k,
            },
            long("Testo", t),
        ],
        Action::KeepRule | Action::UnlockView => vec![],
        Action::LoadMap(m) => vec![text("Mappa", m)],
        Action::LockView(t, z) => vec![text("Durata (ms)", t), area("Zona", z)],
        Action::Chat(t) => vec![long("Testo", t)],
        Action::Story {
            text: t,
            image,
            sound,
            music,
            time,
            close,
        } => vec![
            long("Testo", t),
            text("Immagine", image),
            text("Suono", sound),
            text("Musica", music),
            text("Durata (ms)", time),
            Field::Flag {
                label: "Chiudi alla fine",
                value: close,
            },
        ],
        Action::Message {
            text: t,
            image,
            title,
        } => vec![
            text("Titolo", title),
            long("Testo", t),
            text("Immagine", image),
        ],
        Action::Spawn {
            class,
            count,
            owner,
            area: z,
            civilization,
        } => vec![
            Field::Class {
                label: "Classe",
                value: class,
            },
            text("Quantità", count),
            Field::Kingdom {
                label: "Regno",
                value: owner,
            },
            Field::Choice {
                label: "Civiltà",
                value: civilization,
                names: &CIVILIZATIONS,
                first: 1,
            },
            area("Zona", z),
        ],
        Action::Order(s, z, o) => vec![
            objects(s),
            Field::Choice {
                label: "Ordine",
                value: o,
                names: &ORDERS,
                first: 0,
            },
            area("Zona", z),
        ],
        Action::ScrollView(a, b) => vec![area("Da", a), area("A", b)],
        Action::Conversation(n) => vec![text("Conversazione", n)],
        Action::Destroy(s) | Action::Appear(s) | Action::Erase(s) => vec![objects(s)],
        Action::Explore(z, t) => vec![area("Zona", z), text("Durata (ms)", t)],
        Action::Status {
            kingdom,
            cannot_win,
            cannot_lose,
        } => vec![
            Field::Kingdom {
                label: "Regno",
                value: kingdom,
            },
            Field::Flag {
                label: "Non può vincere",
                value: cannot_win,
            },
            Field::Flag {
                label: "Non può perdere",
                value: cannot_lose,
            },
        ],
        Action::Lock(s, unlock) => vec![
            objects(s),
            Field::Flag {
                label: "Sblocca",
                value: unlock,
            },
        ],
        Action::Delay(t) => vec![text("Millisecondi", t)],
    }
}

/// Whether a character may stand in a name: an event's takes letters,
/// digits and `_`; an action's and a rule's also spaces and apostrophes.
pub fn name_char(c: char, event: bool) -> bool {
    c.is_alphanumeric() || c == '_' || (!event && (c == ' ' || c == '\''))
}

/// The first of `stem1`, `stem2`… that no name in `taken` has (case
/// ignored).
pub fn fresh_name<'a>(stem: &str, taken: impl Iterator<Item = &'a str> + Clone) -> String {
    (1..)
        .map(|n| format!("{stem}{n}"))
        .find(|c| !taken.clone().any(|t| t.eq_ignore_ascii_case(c)))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::script::{Named, Rule, Script};

    #[test]
    fn every_kind_is_new_and_written_back() {
        let mut script = Script::default();
        for (n, &(kind, _)) in EVENT_KINDS.iter().enumerate() {
            let value = new_event(kind);
            assert_eq!(crate::script::event_kind(&value), kind);
            script.events.push(Named {
                name: format!("e{n}"),
                value,
            });
        }
        for kind in 0..ACTION_KINDS.len() as u16 {
            let mut value = new_action(kind);
            assert_eq!(crate::script::action_kind(&value), kind);
            // Each field can change.
            for f in action_fields(&mut value) {
                if let Field::Text { value, .. } = f {
                    value.push('7')
                }
            }
            script.actions.push(Named {
                name: format!("Azione {kind}"),
                value,
            });
        }
        script.rules.push(Rule {
            name: "Inizio".into(),
            condition: "e0 && $x > 3".into(),
            actions: vec!["Azione 3".into(), "Azione 10".into()],
        });
        let w = script.write();
        let back = Script::parse(w.counts, &w.events, &w.actions, &w.rules).unwrap();
        assert_eq!(back.events, script.events);
        assert_eq!(back.rules, script.rules);
        // The reader trims texts: «Attesa» keeps `10007`.
        assert_eq!(back.actions, script.actions);
    }

    #[test]
    fn names_are_fresh_and_clean() {
        let taken = ["Azione1", "azione2"];
        assert_eq!(fresh_name("Azione", taken.iter().copied()), "Azione3");
        assert!(name_char('_', true) && !name_char(' ', true) && name_char(' ', false));
    }
}
