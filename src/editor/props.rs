//! An object's properties in the map editor (the original's «Propiedades
//! del objeto»): its name, health, attack, defence, level, mana and
//! resources, kept in the map file's object record.
use crate::world::{FLAG_INACTIVE, MapObject, ObjectLibrary, class};

/// A property shown in the editor's window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Prop {
    Name,
    Subtitle,
    Health,
    MaxHealth,
    Attack,
    Defence,
    Level,
    Mana,
    MaxMana,
    /// Gold or stone in a mine, fish in a bank.
    Amount,
}
impl Prop {
    /// The words before its field.
    pub fn label(self) -> &'static str {
        match self {
            Prop::Name => "Nome",
            Prop::Subtitle => "Sottotitolo",
            Prop::Health => "Salute",
            Prop::MaxHealth => "Salute massima",
            Prop::Attack => "Attacco",
            Prop::Defence => "Difesa",
            Prop::Level => "Livello",
            Prop::Mana => "Mana",
            Prop::MaxMana => "Mana massimo",
            Prop::Amount => "Quantità",
        }
    }
    /// Words rather than a number.
    pub fn text(self) -> bool {
        matches!(self, Prop::Name | Prop::Subtitle)
    }
    /// Record offset and the flag that means «the class's own value».
    fn word(self) -> Option<(usize, u32)> {
        match self {
            Prop::Attack => Some((0x16, 0x100)),
            Prop::Defence => Some((0x18, 0x200)),
            Prop::Mana => Some((0x24, 0x800)),
            Prop::MaxMana => Some((0x26, 0x800)),
            _ => None,
        }
    }
}

/// Where a deposit keeps its amount.
fn amount_at(o: &MapObject) -> Option<usize> {
    match o.class {
        class::RES_GOLD | class::RES_STONE => Some(58),
        class::FISHPATCH => Some(56),
        _ => None,
    }
}
fn max_mana(o: &MapObject, lib: &ObjectLibrary) -> u16 {
    lib.property(o, "max_manna")
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(0)
}

/// The properties an object has, in the window's order.
pub fn props(o: &MapObject, lib: &ObjectLibrary) -> Vec<Prop> {
    let mut out = Vec::new();
    let unit = class::is_unit(o.class);
    if unit || o.building() {
        if unit {
            out.extend([Prop::Name, Prop::Subtitle]);
        }
        out.extend([Prop::Health, Prop::MaxHealth, Prop::Attack, Prop::Defence]);
        if unit {
            out.push(Prop::Level);
            if max_mana(o, lib) > 0 || o.word(0x26) > 0 {
                out.extend([Prop::Mana, Prop::MaxMana]);
            }
        }
    }
    if amount_at(o).is_some() {
        out.push(Prop::Amount);
    }
    out
}

/// A property's value as the field shows it.
pub fn value(o: &MapObject, lib: &ObjectLibrary, p: Prop) -> String {
    let base = lib.attributes.get(o);
    let own = |at: usize, flag: u32, fallback: u16| {
        let v = o.word(at);
        if v == 0 || flags(o) & flag != 0 {
            fallback
        } else {
            v
        }
    };
    match p {
        Prop::Name => o.name.clone(),
        Prop::Subtitle => o.subtitle.clone(),
        Prop::Health => o.health.to_string(),
        Prop::MaxHealth => o.max_health.to_string(),
        Prop::Attack => own(0x16, 0x100, base.attack).to_string(),
        Prop::Defence => own(0x18, 0x200, base.defence).to_string(),
        Prop::Level => o.word(0x1c).to_string(),
        Prop::Mana => own(0x24, 0x800, max_mana(o, lib)).to_string(),
        Prop::MaxMana => own(0x26, 0x800, max_mana(o, lib)).to_string(),
        Prop::Amount => amount_at(o)
            .map(|at| dword(o, at))
            .unwrap_or_default()
            .to_string(),
    }
}

fn dword(o: &MapObject, at: usize) -> u32 {
    o.data
        .get(at..at + 4)
        .map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}
/// The record's own flags (the object's in the map file).
pub fn flags(o: &MapObject) -> u32 {
    dword(o, 4)
}
fn put(o: &mut MapObject, at: usize, bytes: &[u8]) {
    if o.data.len() < at + bytes.len() {
        o.data.resize(at + bytes.len(), 0);
    }
    o.data[at..at + bytes.len()].copy_from_slice(bytes);
}

/// The property written as the window's field holds it: names as they
/// are, numbers clamped to what the record keeps.
pub fn set(o: &mut MapObject, lib: &ObjectLibrary, p: Prop, text: &str) {
    if p.text() {
        let mut t: String = text.chars().filter(|c| !c.is_control()).collect();
        while t.len() > 31 {
            t.pop();
        }
        match p {
            Prop::Name => o.name = t,
            _ => o.subtitle = t,
        }
        return;
    }
    let n: u64 = text.trim().parse().unwrap_or(0);
    let w = n.min(u16::MAX as u64) as u16;
    match p {
        Prop::Health => {
            // More than the maximum raises it.
            o.health = w;
            o.max_health = o.max_health.max(w).max(1);
            put(o, 18, &o.health.to_le_bytes());
            put(o, 20, &o.max_health.to_le_bytes());
        }
        Prop::MaxHealth => {
            // The health is left as it is: the keys pass through smaller
            // numbers on the way to the one meant.
            o.max_health = w.max(1);
            put(o, 20, &o.max_health.to_le_bytes());
        }
        Prop::Level => put(o, 0x1c, &w.to_le_bytes()),
        Prop::Amount => {
            if let Some(at) = amount_at(o) {
                put(o, at, &(n.min(u32::MAX as u64) as u32).to_le_bytes());
            }
        }
        _ => {
            if let Some((at, flag)) = p.word() {
                // The two mana words share their flag: the other keeps the
                // value it showed.
                if flag == 0x800 && flags(o) & flag != 0 {
                    let other = if p == Prop::Mana {
                        Prop::MaxMana
                    } else {
                        Prop::Mana
                    };
                    let kept: u16 = value(o, lib, other).parse().unwrap_or(0);
                    put(o, other.word().unwrap().0, &kept.to_le_bytes());
                }
                put(o, at, &w.to_le_bytes());
                let f = flags(o) & !flag;
                put(o, 4, &f.to_le_bytes());
            }
        }
    }
}

/// The object waits hidden until a rule makes it appear («Fai apparire
/// l'oggetto»).
pub fn hidden(o: &MapObject) -> bool {
    flags(o) & FLAG_INACTIVE != 0
}
pub fn set_hidden(o: &mut MapObject, on: bool) {
    let f = if on {
        flags(o) | FLAG_INACTIVE
    } else {
        flags(o) & !FLAG_INACTIVE
    };
    put(o, 4, &f.to_le_bytes());
}
