//! Remappable keys of the map. Defaults are the original's (HELP\HK.TXT and
//! the key handler 0x4f515a); the player can change them in the options.
//!
//! A key is stored by name: a physical key as the front end names it
//! (`ArrowLeft`, `F2`, `NumpadAdd`, `KeyA`, …) or a typed character as
//! `char:x`. Punctuation keys are characters because the original read
//! Windows virtual keys, which follow the keyboard layout: its health-bar
//! key VK_OEM_3 is «`» on a US keyboard and «ò» on an Italian one.

use crate::assets::{GameAssets, Ini};

/// Commands of the map that the player can bind, with their Italian label.
pub const ACTIONS: [(&str, &str); 29] = [
    ("scroll_left", "Scorri a sinistra"),
    ("scroll_right", "Scorri a destra"),
    ("scroll_up", "Scorri in alto"),
    ("scroll_down", "Scorri in basso"),
    ("center", "Centra la selezione"),
    ("next_in_group", "Unità successiva del gruppo"),
    ("event_last", "Ultimo evento"),
    ("event_previous", "Evento precedente"),
    ("event_next", "Evento successivo"),
    ("destination", "Destinazione o raduno"),
    ("health_bars", "Barre della salute"),
    ("transparent_trees", "Alberi trasparenti"),
    ("delete", "Elimina la selezione"),
    ("speed_up", "Aumenta la velocità"),
    ("speed_down", "Riduci la velocità"),
    ("quick_save", "Salvataggio rapido"),
    ("quick_load", "Caricamento rapido"),
    ("score", "Punteggio e tempo"),
    ("inventory_previous", "Pagina precedente dell'inventario"),
    ("inventory_next", "Pagina seguente dell'inventario"),
    ("help", "Aiuto"),
    ("diplomacy", "Diplomazia"),
    ("quests", "Obiettivi"),
    ("options", "Opzioni"),
    ("pause", "Menu della partita"),
    ("chat", "Conversazione"),
    ("tribute", "Tributi"),
    // The cheat panel of this version, while the game's options switch it on.
    ("cheats", "Pannello dei trucchi"),
    // The game stands still, an addition of this version.
    ("freeze", "Pausa"),
];

/// The original key of a command.
pub fn default_key(action: &str) -> String {
    match action {
        "scroll_left" => "ArrowLeft".into(),
        "scroll_right" => "ArrowRight".into(),
        "scroll_up" => "ArrowUp".into(),
        "scroll_down" => "ArrowDown".into(),
        "center" => "Space".into(),
        "next_in_group" => "Tab".into(),
        "event_last" => "Home".into(),
        "event_previous" => "PageUp".into(),
        "event_next" => "PageDown".into(),
        "destination" => "End".into(),
        // VK_OEM_3 (0x4f641e) and VK_OEM_5, as the current layout types them.
        "health_bars" => format!("char:{}", oem_char(0xc0).unwrap_or('`')),
        "transparent_trees" => format!("char:{}", oem_char(0xdc).unwrap_or('\\')),
        "delete" => "Delete".into(),
        // Only the numeric keypad changes the speed (0x4f58ce, 0x4f592c).
        "speed_up" => "NumpadAdd".into(),
        "speed_down" => "NumpadSubtract".into(),
        "quick_save" => "F2".into(),
        "quick_load" => "F3".into(),
        "score" => "F4".into(),
        "inventory_previous" => "char:,".into(),
        "inventory_next" => "char:.".into(),
        "help" => "F1".into(),
        "diplomacy" => "F5".into(),
        "tribute" => "F6".into(),
        // F7 alone is free in the original (with Ctrl or Shift a bookmark).
        "cheats" => "F7".into(),
        "quests" => "F8".into(),
        "options" => "F9".into(),
        "pause" => "F10".into(),
        "chat" => "Enter".into(),
        "freeze" => "Pause".into(),
        _ => String::new(),
    }
}

/// The character a virtual key types with the current keyboard layout.
fn oem_char(vk: u32) -> Option<char> {
    #[cfg(windows)]
    {
        #[link(name = "user32")]
        unsafe extern "system" {
            fn MapVirtualKeyW(code: u32, map: u32) -> u32;
        }
        // MAPVK_VK_TO_CHAR; dead keys set the high bit. Read-only query.
        let c = unsafe { MapVirtualKeyW(vk, 2) } & 0x7fff_ffff;
        char::from_u32(c)
            .filter(|c| !c.is_control())
            .map(|c| c.to_lowercase().next().unwrap_or(c))
    }
    #[cfg(not(windows))]
    {
        // What these two keys type on a Spanish keyboard, as on Windows.
        let spanish = ["LC_ALL", "LANG"]
            .iter()
            .find_map(|k| std::env::var(k).ok().filter(|v| !v.is_empty()))
            .is_some_and(|v| v.starts_with("es"));
        match vk {
            0xc0 if spanish => Some('ñ'),
            0xdc if spanish => Some('º'),
            _ => None,
        }
    }
}

/// A key name as the options page shows it.
pub fn label(name: &str) -> String {
    if let Some(c) = name.strip_prefix("char:") {
        return match c {
            " " => "Spazio".into(),
            c => c.to_uppercase(),
        };
    }
    if let Some(letter) = name.strip_prefix("Key") {
        return letter.into();
    }
    if let Some(digit) = name.strip_prefix("Digit") {
        return digit.into();
    }
    match name {
        // The menus' fonts have no dash.
        "" => "-".into(),
        "ArrowLeft" => "Freccia sinistra".into(),
        "ArrowRight" => "Freccia destra".into(),
        "ArrowUp" => "Freccia su".into(),
        "ArrowDown" => "Freccia giù".into(),
        "Space" => "Spazio".into(),
        "Enter" => "Invio".into(),
        "Tab" => "Tab".into(),
        "Delete" => "Canc".into(),
        "Insert" => "Ins".into(),
        // «Indietro» is also the command grid's arrow, «Back» in English:
        // the other languages name the key on its own.
        "Backspace" if !crate::lang::italian() => crate::lang::t("Tasto Indietro").into(),
        "Backspace" => "Indietro".into(),
        "Home" => "Home".into(),
        "End" => "Fine".into(),
        "PageUp" => "Pag su".into(),
        "PageDown" => "Pag giù".into(),
        "NumpadAdd" => "+ (tastierino)".into(),
        "NumpadSubtract" => "- (tastierino)".into(),
        "NumpadMultiply" => "* (tastierino)".into(),
        "NumpadDivide" => "/ (tastierino)".into(),
        "NumpadEnter" => "Invio (tastierino)".into(),
        "Pause" => "Pausa".into(),
        other => other.strip_prefix("Numpad").map_or_else(
            || other.to_owned(),
            |n| crate::lang::fill("{} (tastierino)", &[&n]),
        ),
    }
}

/// The key of a command of the original's menus (`DATA/MENU.INI`): one
/// letter there, here with the name [`label`] and the front end know.
pub fn command_key(hotkey: &str) -> String {
    match hotkey.as_bytes() {
        [letter] if letter.is_ascii_alphabetic() => {
            format!("Key{}", letter.to_ascii_uppercase() as char)
        }
        _ => hotkey.to_owned(),
    }
}

/// What the commands of the menus do, a page of the keys each.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum CommandKind {
    Order,
    Build,
    Train,
    Research,
}

/// Commands of the same name and kind, one or more for each civilization:
/// they take the same key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommandKey {
    pub kind: CommandKind,
    pub label: String,
    pub orders: Vec<String>,
    /// The keys of the original, more than one where its menus differ.
    pub defaults: Vec<String>,
}

/// The commands of the menus, and which of them show together.
#[derive(Clone, Debug, Default)]
pub struct CommandKeys {
    pub commands: Vec<CommandKey>,
    menus: Vec<Vec<String>>,
}
impl CommandKeys {
    pub fn load(assets: &GameAssets) -> crate::Result<Self> {
        let menus = Ini::parse(&assets.get("DATA/MENU.INI")?);
        let orders = Ini::parse(&assets.get("DATA/ORDERS.INI")?);
        let mut out = Self::read(&menus, &orders, &Ini::locale(assets)?);
        out.add_spell_book();
        Ok(out)
    }
    /// The spell book of the units that are not mages, an order of this
    /// version: it shares a menu with every order of theirs.
    fn add_spell_book(&mut self) {
        let order = crate::hud::SPELL_BOOK;
        for menu in &mut self.menus {
            if menu.iter().any(|o| o == "pick_item") && !menu.iter().any(|o| o.starts_with("spell_"))
            {
                menu.push(order.into());
            }
        }
        self.commands.push(CommandKey {
            kind: CommandKind::Order,
            label: crate::lang::t("Libro degli incantesimi").into(),
            orders: vec![order.into()],
            defaults: vec![command_key("L")],
        });
        (self.commands).sort_by_key(|c| (c.kind, c.label.to_lowercase()));
    }
    fn read(menus: &Ini, orders: &Ini, locale: &Ini) -> Self {
        let mut out = Self::default();
        let names: Vec<String> = menus.section_names().map(str::to_owned).collect();
        for menu in &names {
            let mut together = Vec::new();
            for (key, hotkey) in menus.entries(menu) {
                let order = key.to_ascii_lowercase();
                // `capturekeys`, `default` and what has no button.
                if orders
                    .get(&order, "img")
                    .is_none_or(|v| v.trim().is_empty())
                    || order == "default"
                {
                    continue;
                }
                together.push(order.clone());
                let action = orders
                    .get(&order, "action")
                    .unwrap_or("")
                    .trim()
                    .to_ascii_lowercase();
                let kind = match action.split_whitespace().next() {
                    Some("build") => CommandKind::Build,
                    Some("create") => CommandKind::Train,
                    Some("technology" | "research" | "upgrade") => CommandKind::Research,
                    _ => CommandKind::Order,
                };
                let label = locale.label("orders_names", key);
                let hotkey = command_key(hotkey.trim());
                let i = out
                    .commands
                    .iter()
                    .position(|c| c.orders.contains(&order))
                    .or_else(|| {
                        out.commands
                            .iter()
                            .position(|c| c.kind == kind && c.label == label)
                    })
                    .unwrap_or_else(|| {
                        out.commands.push(CommandKey {
                            kind,
                            label,
                            orders: Vec::new(),
                            defaults: Vec::new(),
                        });
                        out.commands.len() - 1
                    });
                let c = &mut out.commands[i];
                if !c.orders.contains(&order) {
                    c.orders.push(order);
                }
                if !hotkey.is_empty() && !c.defaults.contains(&hotkey) {
                    c.defaults.push(hotkey);
                }
            }
            // The keys of a menu that captures them reach its submenus too.
            if menus.get(menu, "capturekeys").is_some() {
                for order in together.clone() {
                    if let Some(submenu) = orders.get(&order, "submenu") {
                        together.extend(
                            menus
                                .entries(submenu.trim())
                                .iter()
                                .map(|(k, _)| k.to_ascii_lowercase()),
                        );
                    }
                }
            }
            out.menus.push(together);
        }
        out.commands
            .sort_by_key(|c| (c.kind, c.label.to_lowercase()));
        out
    }
    /// Whether some menu shows an order of `a` and one of `b`.
    pub fn together(&self, a: usize, b: usize) -> bool {
        self.menus.iter().any(|menu| {
            [a, b]
                .iter()
                .all(|&c| self.commands[c].orders.iter().any(|o| menu.contains(o)))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_action_has_a_distinct_default() {
        let keys: Vec<_> = ACTIONS.iter().map(|(a, _)| default_key(a)).collect();
        assert!(keys.iter().all(|k| !k.is_empty()));
        for (i, k) in keys.iter().enumerate() {
            assert!(!keys[i + 1..].contains(k), "{k} bound twice");
        }
        assert_eq!(label("ArrowLeft"), "Freccia sinistra");
        assert_eq!(label("char:ò"), "Ò");
        assert_eq!(label("KeyW"), "W");
    }
    #[test]
    fn commands_of_the_menus_by_name() {
        let menus = Ini::parse(
            b"[x_build]\ncapturekeys\nx_common =\nstore = S\n[x_common]\nx_farm = F\n\
              [y_common]\ny_farm = A\n[x_farm]\ncow = F\n[stop]\nstop = S\n",
        );
        let orders = Ini::parse(
            b"[x_common]\nimg=1\nsubmenu=x_common\n[store]\nimg=2\naction=build store\n\
              [x_farm]\nimg=3\naction=build farm\n[y_farm]\nimg=3\naction=build farm\n\
              [cow]\nimg=4\naction=create cow\n[stop]\nimg=5\naction=stop\n",
        );
        let locale =
            Ini::parse(b"[orders_names]\nx_farm=Farm|F\ny_farm=Farm\ncow=Cow\nstore=Store\n");
        let keys = CommandKeys::read(&menus, &orders, &locale);
        let at = |label: &str| keys.commands.iter().position(|c| c.label == label).unwrap();
        let farm = &keys.commands[at("Farm")];
        assert_eq!(farm.orders, ["x_farm", "y_farm"]);
        assert_eq!(farm.defaults, ["KeyF", "KeyA"]);
        assert_eq!(farm.kind, CommandKind::Build);
        assert_eq!(keys.commands[at("Cow")].kind, CommandKind::Train);
        // A submenu's keys work from the menu above.
        assert!(keys.together(at("Farm"), at("Store")));
        assert!(!keys.together(at("Farm"), at("Cow")));
        assert_eq!(command_key("s"), "KeyS");
        assert_eq!(command_key("F2"), "F2");
    }
}
