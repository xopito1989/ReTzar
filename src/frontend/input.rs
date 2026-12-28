//! Per-frame input facts that `ButtonInput` alone loses: the position of a
//! press when a fast drag ends in the same frame, and modifiers held at the
//! moment a group key was pressed.
use bevy::{
    clipboard::Clipboard,
    input::{
        ButtonState,
        keyboard::{Key, KeyboardInput},
    },
    prelude::*,
    window::{PrimaryWindow, WindowEvent},
};

#[derive(Resource, Default)]
pub struct PointerFrame {
    pub cursor: Option<Vec2>,
    pub press: Option<Vec2>,
}

pub const GROUP_KEYS: [KeyCode; 9] = [
    KeyCode::Digit1,
    KeyCode::Digit2,
    KeyCode::Digit3,
    KeyCode::Digit4,
    KeyCode::Digit5,
    KeyCode::Digit6,
    KeyCode::Digit7,
    KeyCode::Digit8,
    KeyCode::Digit9,
];

#[derive(Resource, Default)]
pub struct KeyboardChordFrame {
    pub control: [bool; 2],
    /// Enter pressed with Alt held in this frame: the window's full screen,
    /// not the Enter of the game.
    pub alt_enter: bool,
    pub groups: [Option<bool>; 9],
    pub zero: Option<bool>,
}
impl KeyboardChordFrame {
    pub fn record(&mut self, event: &KeyboardInput) {
        match event.key_code {
            KeyCode::ControlLeft => self.control[0] = event.state == ButtonState::Pressed,
            KeyCode::ControlRight => self.control[1] = event.state == ButtonState::Pressed,
            key if event.state == ButtonState::Pressed && !event.repeat => {
                if key == KeyCode::Digit0 {
                    self.zero = Some(self.control.iter().any(|&down| down));
                }
                if let Some(i) = GROUP_KEYS.iter().position(|&k| k == key) {
                    // Remember modifiers at the key press, even if released in this frame.
                    self.groups[i] = Some(self.control.iter().any(|&down| down));
                }
            }
            _ => {}
        }
    }
}

pub fn pointer_events(
    mut events: MessageReader<WindowEvent>,
    windows: Query<(Entity, &Window), With<PrimaryWindow>>,
    mut pointer: ResMut<PointerFrame>,
) {
    pointer.press = None;
    let Ok((window, state)) = windows.single() else {
        return;
    };
    for event in events.read() {
        match event {
            WindowEvent::CursorMoved(e) if e.window == window => pointer.cursor = Some(e.position),
            WindowEvent::CursorLeft(e) if e.window == window => pointer.cursor = None,
            WindowEvent::MouseButtonInput(e)
                if e.window == window
                    && e.button == MouseButton::Left
                    && e.state == ButtonState::Pressed =>
            {
                // Preserve the press position when a fast drag ends in the same frame.
                pointer.press = pointer.cursor.or_else(|| state.cursor_position());
            }
            _ => {}
        }
    }
}

fn navigation_key(key: &Key) -> Option<KeyCode> {
    Some(match key {
        Key::ArrowLeft => KeyCode::ArrowLeft,
        Key::ArrowRight => KeyCode::ArrowRight,
        Key::ArrowUp => KeyCode::ArrowUp,
        Key::ArrowDown => KeyCode::ArrowDown,
        Key::Home => KeyCode::Home,
        Key::End => KeyCode::End,
        Key::PageUp => KeyCode::PageUp,
        Key::PageDown => KeyCode::PageDown,
        _ => return None,
    })
}

/// Navigation keys follow the logical key, so layouts that remap them work.
pub fn logical_navigation(
    mut events: MessageReader<KeyboardInput>,
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut chords: ResMut<KeyboardChordFrame>,
    mut typed: ResMut<TypedKeys>,
) {
    chords.groups = [None; 9];
    chords.zero = None;
    chords.alt_enter = false;
    typed.pressed.clear();
    // Alt as the window has it, let go when the window lost the focus.
    let alt = keys.pressed(KeyCode::AltLeft) || keys.pressed(KeyCode::AltRight);
    for event in events.read() {
        chords.record(event);
        if alt
            && event.state == ButtonState::Pressed
            && !event.repeat
            && matches!(event.key_code, KeyCode::Enter | KeyCode::NumpadEnter)
        {
            chords.alt_enter = true;
        }
        typed.record(event);
        if let Some(key) = navigation_key(&event.logical_key) {
            if event.state == ButtonState::Pressed {
                keys.press(key);
            } else {
                keys.release(key);
            }
        }
    }
    // Alt+Enter is taken by the window: the game does not see that Enter.
    if chords.alt_enter {
        keys.clear_just_pressed(KeyCode::Enter);
        keys.clear_just_pressed(KeyCode::NumpadEnter);
    }
}

/// Characters held down, by the physical key that typed them: the keys bound
/// as `char:x` follow the keyboard layout, as the original's virtual keys.
#[derive(Resource, Default)]
pub struct TypedKeys {
    held: std::collections::HashMap<KeyCode, Vec<String>>,
    pressed: std::collections::HashSet<String>,
    /// What each physical key types by itself, as seen so far: with Ctrl,
    /// Alt or Shift down the system reports another character, or none.
    alone: std::collections::HashMap<KeyCode, String>,
    modifiers: std::collections::HashSet<KeyCode>,
}
/// The characters of the two keys where the layouts put the original's
/// VK_OEM_3 and VK_OEM_5, before the player has typed them.
fn usual(key: KeyCode) -> &'static [&'static str] {
    match key {
        KeyCode::Semicolon => &["ñ", "ö", "ò", "ø", "æ", "ç"],
        KeyCode::Backquote => &["`", "º", "\\", "^", "²"],
        _ => &[],
    }
}
impl TypedKeys {
    /// A character key held down, for the tests.
    #[cfg(test)]
    pub fn hold(&mut self, key: KeyCode, text: &str) {
        self.held.insert(key, vec![text.into()]);
    }
    /// The character key let go, for the tests.
    #[cfg(test)]
    pub fn release(&mut self, key: KeyCode) {
        self.held.remove(&key);
    }
    /// The window lost the keyboard: nobody tells which keys come up.
    pub fn clear(&mut self) {
        self.held.clear();
        self.modifiers.clear();
    }
    fn record(&mut self, event: &KeyboardInput) {
        use KeyCode::{AltLeft, AltRight, ControlLeft, ControlRight, ShiftLeft, ShiftRight};
        if matches!(
            event.key_code,
            ControlLeft | ControlRight | AltLeft | AltRight | ShiftLeft | ShiftRight
        ) {
            match event.state {
                ButtonState::Pressed => self.modifiers.insert(event.key_code),
                ButtonState::Released => self.modifiers.remove(&event.key_code),
            };
            return;
        }
        match event.state {
            ButtonState::Pressed => {
                let mut texts = Vec::new();
                if let Key::Character(c) = &event.logical_key {
                    texts.push(c.to_lowercase());
                }
                if self.modifiers.is_empty() {
                    if let Some(c) = texts.first() {
                        self.alone.insert(event.key_code, c.clone());
                    }
                } else if let Some(c) = self.alone.get(&event.key_code) {
                    texts.push(c.clone());
                } else {
                    texts.extend(usual(event.key_code).iter().map(|c| c.to_string()));
                }
                // A key held repeats: with another modifier it is still the
                // same key.
                if event.repeat
                    && let Some(before) = self.held.get(&event.key_code)
                {
                    texts.extend(before.iter().cloned());
                    texts.sort();
                    texts.dedup();
                }
                if !texts.is_empty() {
                    if !event.repeat {
                        self.pressed.extend(texts.iter().cloned());
                    }
                    self.held.insert(event.key_code, texts);
                }
            }
            ButtonState::Released => {
                self.held.remove(&event.key_code);
            }
        }
    }
}

/// Every physical key a command can be bound to, by its name.
fn key_codes() -> &'static std::collections::HashMap<String, KeyCode> {
    static TABLE: std::sync::OnceLock<std::collections::HashMap<String, KeyCode>> =
        std::sync::OnceLock::new();
    TABLE.get_or_init(|| {
        use KeyCode::*;
        [
            KeyA,
            KeyB,
            KeyC,
            KeyD,
            KeyE,
            KeyF,
            KeyG,
            KeyH,
            KeyI,
            KeyJ,
            KeyK,
            KeyL,
            KeyM,
            KeyN,
            KeyO,
            KeyP,
            KeyQ,
            KeyR,
            KeyS,
            KeyT,
            KeyU,
            KeyV,
            KeyW,
            KeyX,
            KeyY,
            KeyZ,
            Digit0,
            Digit1,
            Digit2,
            Digit3,
            Digit4,
            Digit5,
            Digit6,
            Digit7,
            Digit8,
            Digit9,
            F1,
            F2,
            F3,
            F4,
            F5,
            F6,
            F7,
            F8,
            F9,
            F10,
            F11,
            F12,
            ArrowLeft,
            ArrowRight,
            ArrowUp,
            ArrowDown,
            Home,
            End,
            PageUp,
            PageDown,
            Insert,
            Delete,
            Backspace,
            Tab,
            Enter,
            Space,
            Numpad0,
            Numpad1,
            Numpad2,
            Numpad3,
            Numpad4,
            Numpad5,
            Numpad6,
            Numpad7,
            Numpad8,
            Numpad9,
            NumpadAdd,
            NumpadSubtract,
            NumpadMultiply,
            NumpadDivide,
            NumpadDecimal,
            NumpadEnter,
            Pause,
            ScrollLock,
        ]
        .into_iter()
        .map(|k| (format!("{k:?}"), k))
        .collect()
    })
}

/// The characters of the PC at 1–31 and, of its western code page (850),
/// from 128 on.
const OEM_LOW: &str = "☺☻♥♦♣♠•◘○◙♂♀♪♫☼►◄↕‼¶§▬↨↑↓→←∟↔▲▼";
const OEM_HIGH: &str = "ÇüéâäàåçêëèïîìÄÅÉæÆôöòûùÿÖÜø£Ø×ƒáíóúñÑªº¿®¬½¼¡«»░▒▓│┤ÁÂÀ©╣║╗╝¢¥┐\
    └┴┬├─┼ãÃ╚╔╩╦╠═╬¤ðÐÊËÈıÍÎÏ┘┌█▄¦Ì▀ÓßÔÒõÕµþÞÚÛÙýÝ¯´-±‗¾¶§÷¸°¨·¹³²■ ";
/// The character that Alt and the digits `code` write, as Windows has it:
/// of the PC's code page 850, or of Windows-1252 when they begin with a zero.
fn alt_character(code: &str) -> Option<char> {
    let n = code.bytes().fold(0u32, |n, b| {
        n.wrapping_mul(10).wrapping_add(u32::from(b - b'0'))
    }) as u8;
    match n {
        0 => None,
        32..=126 => Some(char::from(n)),
        _ if code.starts_with('0') => retzar::assets::legacy_text(&[n])
            .chars()
            .next()
            .filter(|c| !c.is_control()),
        1..=31 => OEM_LOW.chars().nth(n as usize - 1),
        127 => Some('⌂'),
        _ => OEM_HIGH.chars().nth(n as usize - 128),
    }
}
/// The digit of a key, of the numbers' pad or of the row above the letters.
fn digit(key: KeyCode) -> Option<char> {
    const PAD: [KeyCode; 10] = [
        KeyCode::Numpad0,
        KeyCode::Numpad1,
        KeyCode::Numpad2,
        KeyCode::Numpad3,
        KeyCode::Numpad4,
        KeyCode::Numpad5,
        KeyCode::Numpad6,
        KeyCode::Numpad7,
        KeyCode::Numpad8,
        KeyCode::Numpad9,
    ];
    let n = match PAD.iter().position(|&k| k == key) {
        Some(n) => n,
        None if key == KeyCode::Digit0 => 0,
        None => GROUP_KEYS.iter().position(|&k| k == key)? + 1,
    };
    char::from_digit(n as u32, 10)
}

/// The digits typed while the left Alt is held: letting it go writes the
/// character with that code, on every system (the window itself loses it,
/// and Linux has no such codes).
#[derive(Resource, Default)]
pub struct AltCode {
    digits: Option<String>,
}
impl AltCode {
    /// The character written by `event`, if it ends a code.
    fn record(&mut self, event: &KeyboardInput) -> Option<char> {
        let down = event.state == ButtonState::Pressed;
        match event.key_code {
            KeyCode::AltLeft if down => {
                if !event.repeat {
                    self.digits = Some(String::new());
                }
            }
            KeyCode::AltLeft => return alt_character(&self.digits.take()?),
            key if down && !event.repeat => match digit(key) {
                Some(c) => {
                    if let Some(digits) = self.digits.as_mut().filter(|d| d.len() < 6) {
                        digits.push(c);
                    }
                }
                // Another chord of Alt.
                None => self.digits = None,
            },
            _ => {}
        }
        None
    }
}
/// The characters written with Alt and their code come as those of a key.
pub fn alt_codes(
    mut code: ResMut<AltCode>,
    mut events: ResMut<Messages<KeyboardInput>>,
    mut cursor: Local<bevy::ecs::message::MessageCursor<KeyboardInput>>,
) {
    let written: Vec<KeyboardInput> = cursor
        .read(&events)
        .filter_map(|e| {
            let text = code.record(e)?.to_string();
            Some(KeyboardInput {
                key_code: KeyCode::Unidentified(bevy::input::keyboard::NativeKeyCode::Unidentified),
                logical_key: Key::Character(text.as_str().into()),
                state: ButtonState::Pressed,
                text: Some(text.as_str().into()),
                repeat: false,
                window: e.window,
            })
        })
        .collect();
    for e in written {
        let up = KeyboardInput {
            state: ButtonState::Released,
            text: None,
            ..e.clone()
        };
        events.write(e);
        events.write(up);
    }
}

/// What a key press writes in a text field: its characters, or the text of
/// the clipboard with Ctrl+V or Shift+Ins. The other chords of Ctrl write
/// nothing, but AltGr, which Windows gives as Ctrl+Alt, does.
pub fn typed_text(
    event: &KeyboardInput,
    keys: &ButtonInput<KeyCode>,
    clipboard: Option<&mut Clipboard>,
) -> Option<String> {
    let ctrl = keys.any_pressed([KeyCode::ControlLeft, KeyCode::ControlRight]);
    let alt = keys.any_pressed([KeyCode::AltLeft, KeyCode::AltRight]);
    let shift = keys.any_pressed([KeyCode::ShiftLeft, KeyCode::ShiftRight]);
    // The letter of the layout; the key's place where it types no Latin one.
    let v = match &event.logical_key {
        Key::Character(c) if c.is_ascii() => c.eq_ignore_ascii_case("v"),
        _ => event.key_code == KeyCode::KeyV,
    };
    if ctrl && !alt && v || shift && event.key_code == KeyCode::Insert {
        // One line: the fields have no others.
        let text = clipboard?.fetch_text().poll_result()?.ok()?;
        return text
            .lines()
            .find(|l| !l.trim().is_empty())
            .map(|l| l.trim().to_owned());
    }
    if ctrl && !alt {
        return None;
    }
    // The digits of a code ([`AltCode`]).
    if !ctrl
        && keys.pressed(KeyCode::AltLeft)
        && !keys.pressed(KeyCode::AltRight)
        && digit(event.key_code).is_some()
    {
        return None;
    }
    event.text.as_ref().map(|t| t.to_string())
}

/// The name under which a key press is bound, or `None` for keys that
/// cannot carry a command (modifiers, Escape).
pub fn key_name(event: &KeyboardInput) -> Option<String> {
    if let Key::Character(c) = &event.logical_key {
        let c = c.to_lowercase();
        if c.chars().count() == 1 && !c.chars().all(|c| c.is_ascii_alphanumeric()) {
            return Some(format!("char:{c}"));
        }
    }
    let name = format!("{:?}", event.key_code);
    key_codes().contains_key(&name).then_some(name)
}

/// Whether the key bound to `name` is held.
pub fn held(keys: &ButtonInput<KeyCode>, typed: &TypedKeys, name: &str) -> bool {
    match name.strip_prefix("char:") {
        Some(c) => typed.held.values().flatten().any(|v| v == c),
        None => key_codes().get(name).is_some_and(|&k| keys.pressed(k)),
    }
}
/// Whether the key bound to `name` went down in this frame.
pub fn hit(keys: &ButtonInput<KeyCode>, typed: &TypedKeys, name: &str) -> bool {
    match name.strip_prefix("char:") {
        Some(c) => typed.pressed.contains(c),
        None => key_codes().get(name).is_some_and(|&k| keys.just_pressed(k)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    pub fn keyboard_event(key: KeyCode, state: ButtonState) -> KeyboardInput {
        KeyboardInput {
            key_code: key,
            logical_key: Key::Unidentified(bevy::input::keyboard::NativeKey::Unidentified),
            state,
            text: None,
            repeat: false,
            window: Entity::PLACEHOLDER,
        }
    }
    #[test]
    fn group_shortcuts_keep_modifier_order_within_a_frame() {
        let mut frame = KeyboardChordFrame::default();
        for (key, state) in [
            (KeyCode::ControlLeft, ButtonState::Pressed),
            (KeyCode::Digit1, ButtonState::Pressed),
            (KeyCode::Digit1, ButtonState::Released),
            (KeyCode::ControlLeft, ButtonState::Released),
            (KeyCode::Digit2, ButtonState::Pressed),
        ] {
            frame.record(&keyboard_event(key, state));
        }
        assert_eq!(frame.groups[0], Some(true));
        assert_eq!(frame.groups[1], Some(false));
        assert_eq!(frame.control, [false, false]);
        frame.record(&keyboard_event(KeyCode::ControlRight, ButtonState::Pressed));
        frame.groups = [None; 9];
        frame.record(&keyboard_event(KeyCode::Digit9, ButtonState::Pressed));
        assert_eq!(frame.groups[8], Some(true));
    }

    #[test]
    fn alt_and_a_code_write_any_character() {
        let mut code = AltCode::default();
        let mut write = |digits: &str| {
            code.record(&keyboard_event(KeyCode::AltLeft, ButtonState::Pressed));
            for d in digits.bytes() {
                let key = match d {
                    b'0' => KeyCode::Numpad0,
                    b'1' => KeyCode::Numpad1,
                    b'3' => KeyCode::Digit3,
                    b'5' => KeyCode::Numpad5,
                    b'7' => KeyCode::Numpad7,
                    b'8' => KeyCode::Digit8,
                    _ => unreachable!(),
                };
                code.record(&keyboard_event(key, ButtonState::Pressed));
                code.record(&keyboard_event(key, ButtonState::Released));
            }
            code.record(&keyboard_event(KeyCode::AltLeft, ButtonState::Released))
        };
        assert_eq!(write("3"), Some('♥'));
        assert_eq!(write("155"), Some('ø'));
        assert_eq!(write("171"), Some('½'));
        assert_eq!(write("0171"), Some('«'));
        assert_eq!(write("35"), Some('#'));
        assert_eq!(write("33150"), Some('~'));
        assert_eq!(write(""), None);
        assert_eq!(OEM_LOW.chars().count(), 31);
        assert_eq!(OEM_HIGH.chars().count(), 128);
    }
    #[test]
    fn chords_of_ctrl_write_nothing_but_altgr_does() {
        let press = |key_code, text: &str| KeyboardInput {
            key_code,
            logical_key: Key::Character(text.into()),
            state: ButtonState::Pressed,
            text: Some(text.into()),
            repeat: false,
            window: Entity::PLACEHOLDER,
        };
        let mut keys = ButtonInput::<KeyCode>::default();
        let v = press(KeyCode::KeyV, "v");
        let at = press(KeyCode::Digit2, "@");
        assert_eq!(typed_text(&v, &keys, None).as_deref(), Some("v"));
        keys.press(KeyCode::ControlLeft);
        assert_eq!(typed_text(&v, &keys, None), None);
        assert_eq!(typed_text(&at, &keys, None), None);
        keys.press(KeyCode::AltRight);
        assert_eq!(typed_text(&at, &keys, None).as_deref(), Some("@"));
    }
}
