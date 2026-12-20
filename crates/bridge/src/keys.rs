use wasilah_core::keymap::{Combo, Held, Key, KeyPress, Mods, Side};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Platform {
    Windows,
    Mac,
}

pub const CURRENT: Platform = if cfg!(target_os = "macos") { Platform::Mac } else { Platform::Windows };

#[derive(Clone, Debug, Default, PartialEq, uniffi::Record)]
pub struct KeyEvent {
    //the virtual key on Windows, or the key code on macOS
    pub code: u32,
    //the scan code on Windows, with 0xE000 added for extended keys; 0 on macOS
    pub scan: u32,
    //the character the key types with Shift and Option as held but without Ctrl, Alt, or Cmd
    pub text: String,
    //the character the key types with no modifiers
    pub base: String,
    pub ctrl_left: bool,
    pub ctrl_right: bool,
    pub alt_left: bool,
    pub alt_right: bool,
    pub shift_left: bool,
    pub shift_right: bool,
    pub meta_left: bool,
    pub meta_right: bool,
}

const WINDOWS_NAMES: [(u32, &str); 33] = [
    (0x0D, "enter"), (0x1B, "escape"), (0x09, "tab"), (0x20, "space"), (0x08, "backspace"), (0x2E, "delete"), (0x2D, "insert"), (0x24, "home"), (0x23, "end"), (0x21, "pageup"), (0x22, "pagedown"),
    (0x26, "up"), (0x28, "down"), (0x25, "left"), (0x27, "right"), (0x5D, "menu"), (0x2C, "print"), (0x13, "pause"), (0x91, "scroll_lock"), (0x14, "caps_lock"), (0x90, "num_lock"),
    (0x6A, "kp_multiply"), (0x6B, "kp_add"), (0x6D, "kp_subtract"), (0x6E, "kp_decimal"), (0x6F, "kp_divide"),
    (0x60, "kp_0"), (0x61, "kp_1"), (0x62, "kp_2"), (0x63, "kp_3"), (0x64, "kp_4"), (0x65, "kp_5"), (0x66, "kp_6"),
];

const WINDOWS_MORE_NAMES: [(u32, &str); 3] = [(0x67, "kp_7"), (0x68, "kp_8"), (0x69, "kp_9")];

//US QWERTY positions by Windows scan code
const WINDOWS_POSITIONS: [(u32, &str); 48] = [
    (0x02, "1"), (0x03, "2"), (0x04, "3"), (0x05, "4"), (0x06, "5"), (0x07, "6"), (0x08, "7"), (0x09, "8"), (0x0A, "9"), (0x0B, "0"), (0x0C, "-"), (0x0D, "="),
    (0x10, "q"), (0x11, "w"), (0x12, "e"), (0x13, "r"), (0x14, "t"), (0x15, "y"), (0x16, "u"), (0x17, "i"), (0x18, "o"), (0x19, "p"), (0x1A, "["), (0x1B, "]"),
    (0x1E, "a"), (0x1F, "s"), (0x20, "d"), (0x21, "f"), (0x22, "g"), (0x23, "h"), (0x24, "j"), (0x25, "k"), (0x26, "l"), (0x27, ";"), (0x28, "'"), (0x29, "`"), (0x2B, "\\"),
    (0x2C, "z"), (0x2D, "x"), (0x2E, "c"), (0x2F, "v"), (0x30, "b"), (0x31, "n"), (0x32, "m"), (0x33, ","), (0x34, "."), (0x35, "/"), (0x56, "intlbackslash"),
];

const MAC_NAMES: [(u32, &str); 47] = [
    (0x24, "enter"), (0x4C, "kp_enter"), (0x30, "tab"), (0x31, "space"), (0x33, "backspace"), (0x35, "escape"), (0x75, "delete"), (0x72, "insert"), (0x73, "home"), (0x77, "end"), (0x74, "pageup"), (0x79, "pagedown"),
    (0x7B, "left"), (0x7C, "right"), (0x7D, "down"), (0x7E, "up"),
    (0x7A, "f1"), (0x78, "f2"), (0x63, "f3"), (0x76, "f4"), (0x60, "f5"), (0x61, "f6"), (0x62, "f7"), (0x64, "f8"), (0x65, "f9"), (0x6D, "f10"), (0x67, "f11"), (0x6F, "f12"), (0x69, "f13"), (0x6B, "f14"), (0x71, "f15"), (0x6A, "f16"), (0x40, "f17"), (0x4F, "f18"), (0x50, "f19"), (0x5A, "f20"),
    (0x52, "kp_0"), (0x53, "kp_1"), (0x54, "kp_2"), (0x55, "kp_3"), (0x56, "kp_4"), (0x57, "kp_5"), (0x58, "kp_6"), (0x59, "kp_7"), (0x5B, "kp_8"), (0x5C, "kp_9"), (0x41, "kp_decimal"),
];

const MAC_MORE_NAMES: [(u32, &str); 4] = [(0x43, "kp_multiply"), (0x45, "kp_add"), (0x4E, "kp_subtract"), (0x4B, "kp_divide")];

//US QWERTY positions by macOS key code
const MAC_POSITIONS: [(u32, &str); 48] = [
    (0x12, "1"), (0x13, "2"), (0x14, "3"), (0x15, "4"), (0x17, "5"), (0x16, "6"), (0x1A, "7"), (0x1C, "8"), (0x19, "9"), (0x1D, "0"), (0x1B, "-"), (0x18, "="),
    (0x0C, "q"), (0x0D, "w"), (0x0E, "e"), (0x0F, "r"), (0x11, "t"), (0x10, "y"), (0x20, "u"), (0x22, "i"), (0x1F, "o"), (0x23, "p"), (0x21, "["), (0x1E, "]"),
    (0x00, "a"), (0x01, "s"), (0x02, "d"), (0x03, "f"), (0x05, "g"), (0x04, "h"), (0x26, "j"), (0x28, "k"), (0x25, "l"), (0x29, ";"), (0x27, "'"), (0x32, "`"), (0x2A, "\\"),
    (0x06, "z"), (0x07, "x"), (0x08, "c"), (0x09, "v"), (0x0B, "b"), (0x2D, "n"), (0x2E, "m"), (0x2B, ","), (0x2F, "."), (0x2C, "/"), (0x0A, "intlbackslash"),
];

fn named(platform: Platform, event: &KeyEvent) -> Option<String> {
    match platform {
        Platform::Windows => match event.code {
            0x0D if event.scan & 0xE000 == 0xE000 => Some("kp_enter".to_string()),
            0x70..=0x87 => Some(format!("f{}", event.code - 0x6F)),
            code => WINDOWS_NAMES.iter().chain(&WINDOWS_MORE_NAMES).find(|(known, _)| *known == code).map(|(_, name)| name.to_string()),
        },
        Platform::Mac => MAC_NAMES.iter().chain(&MAC_MORE_NAMES).find(|(known, _)| *known == event.code).map(|(_, name)| name.to_string()),
    }
}

fn position(platform: Platform, event: &KeyEvent) -> Option<String> {
    let (table, code) = match platform {
        Platform::Windows => (&WINDOWS_POSITIONS, event.scan & 0xFF),
        Platform::Mac => (&MAC_POSITIONS, event.code),
    };
    table.iter().find(|(known, _)| *known == code).map(|(_, name)| name.to_string())
}

fn held(left: bool, right: bool) -> Held {
    Held { left, right, unsided: false }
}

fn single(text: &str) -> Option<char> {
    let mut chars = text.chars();
    chars.next().filter(|c| chars.next().is_none() && !c.is_control())
}

pub fn press(platform: Platform, event: &KeyEvent) -> KeyPress {
    //describes a key event the way the keymap matches it
    let lower = |c: char| c.to_lowercase().next().unwrap_or(c);
    let keys = match (named(platform, event), single(&event.text), single(&event.base)) {
        //the delete key above Return answers to backspace and delete on macOS
        (Some(name), _, _) if platform == Platform::Mac && name == "backspace" => vec![(Key::Named(name), false), (Key::Named("delete".to_string()), false)],
        (Some(name), _, _) => vec![(Key::Named(name), false)],
        (None, Some(c), Some(base)) if !c.is_alphabetic() && c != base => vec![(Key::Char(c), true), (Key::Char(lower(base)), false)],
        (None, Some(c), _) => vec![(Key::Char(lower(c)), false)],
        (None, None, Some(base)) => vec![(Key::Char(lower(base)), false)],
        (None, None, None) => vec![],
    };
    KeyPress { keys, physical: position(platform, event), ctrl: held(event.ctrl_left, event.ctrl_right), alt: held(event.alt_left, event.alt_right), shift: held(event.shift_left, event.shift_right), meta: held(event.meta_left, event.meta_right) }
}

pub fn typed(platform: Platform, event: &KeyEvent) -> Option<char> {
    //the character a key adds to the query when no shortcut takes it; Option types characters on macOS, and Ctrl with right Alt is AltGr on Windows
    let ctrl = event.ctrl_left || event.ctrl_right;
    let alt = event.alt_left || event.alt_right;
    let meta = event.meta_left || event.meta_right;
    let allowed = match platform {
        Platform::Mac => !ctrl && !meta,
        Platform::Windows => !meta && (ctrl == alt) && (!ctrl || event.alt_right),
    };
    single(&event.text).filter(|_| allowed && named(platform, event).is_none_or(|name| name == "space"))
}

pub fn combo(press: &KeyPress) -> Option<Combo> {
    //the combination to write for a recorded key press, without sides
    let (key, shift_used) = press.keys.first()?.clone();
    let side = |held: Held| if held.left || held.right || held.unsided { Side::Any } else { Side::Off };
    Some(Combo { mods: Mods { ctrl: side(press.ctrl), alt: side(press.alt), shift: if shift_used { Side::Off } else { side(press.shift) }, meta: side(press.meta) }, key })
}

#[derive(Clone, Debug, Default, PartialEq, uniffi::Record)]
pub struct Hotkey {
    //the virtual key on Windows or the key code on macOS, or 0 when the app must find the key for character
    pub code: u32,
    //on Windows, the scan code of a physical key, which the app turns into a virtual key
    pub scan: u32,
    pub character: String,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub meta: bool,
}

pub fn hotkey(platform: Platform, combo: &Combo) -> Hotkey {
    //what the app registers as a global shortcut; sides cannot be told apart there
    let on = |side: Side| side != Side::Off;
    let base = Hotkey { ctrl: on(combo.mods.ctrl), alt: on(combo.mods.alt), shift: on(combo.mods.shift), meta: on(combo.mods.meta), ..Hotkey::default() };
    let names: Vec<(u32, &str)> = match platform {
        Platform::Windows => WINDOWS_NAMES.iter().chain(&WINDOWS_MORE_NAMES).copied().chain((1..=24).map(|number| (0x6F + number, ""))).collect(),
        Platform::Mac => MAC_NAMES.iter().chain(&MAC_MORE_NAMES).copied().collect(),
    };
    let positions = match platform {
        Platform::Windows => &WINDOWS_POSITIONS,
        Platform::Mac => &MAC_POSITIONS,
    };
    let by_position = |name: &str| positions.iter().find(|(_, known)| *known == name).map(|(code, _)| *code);
    match (&combo.key, platform) {
        (Key::Named(name), Platform::Windows) if name.starts_with('f') && name[1..].parse::<u32>().is_ok() => Hotkey { code: 0x6F + name[1..].parse::<u32>().unwrap_or(1), ..base },
        (Key::Named(name), _) => Hotkey { code: names.iter().find(|(_, known)| known == name).map_or(0, |(code, _)| *code), ..base },
        (Key::Physical(name), Platform::Windows) => Hotkey { scan: by_position(name).unwrap_or(0), ..base },
        (Key::Physical(name), Platform::Mac) => Hotkey { code: by_position(name).unwrap_or(0), ..base },
        //Carbon hot keys take key codes, so a character uses its US position
        (Key::Char(c), Platform::Mac) => Hotkey { code: by_position(&c.to_string()).unwrap_or(0), character: c.to_string(), ..base },
        (Key::Char(c), Platform::Windows) => Hotkey { character: c.to_string(), ..base },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wasilah_core::keymap::{Options, format_combo, load, parse_combo};

    fn event(code: u32, scan: u32, text: &str, base: &str) -> KeyEvent {
        KeyEvent { code, scan, text: text.into(), base: base.into(), ..KeyEvent::default() }
    }

    fn written(press: &KeyPress) -> String {
        format_combo(&combo(press).unwrap(), &Options { mac: false, ..Options::default() })
    }

    #[test]
    fn windows_presses() {
        let ctrl_v = KeyEvent { ctrl_left: true, ..event(0x56, 0x2F, "v", "v") };
        assert_eq!(written(&press(Platform::Windows, &ctrl_v)), "ctrl-v");
        assert_eq!(press(Platform::Windows, &ctrl_v).physical.as_deref(), Some("v"));
        let question = KeyEvent { ctrl_left: true, shift_left: true, ..event(0xBF, 0x35, "?", "/") };
        assert_eq!(written(&press(Platform::Windows, &question)), "ctrl-?");
        assert_eq!(press(Platform::Windows, &event(0x0D, 0xE01C, "\r", "\r")).keys[0].0, Key::Named("kp_enter".into()));
        assert_eq!(written(&press(Platform::Windows, &KeyEvent { shift_left: true, ..event(0x26, 0xE048, "", "") })), "shift-up");
        assert_eq!(written(&press(Platform::Windows, &event(0x74, 0x3F, "", ""))), "f5");
        assert_eq!(typed(Platform::Windows, &KeyEvent { shift_left: true, ..event(0x41, 0x1E, "A", "a") }), Some('A'));
        assert_eq!(typed(Platform::Windows, &KeyEvent { ctrl_left: true, ..event(0x41, 0x1E, "a", "a") }), None);
        assert_eq!(typed(Platform::Windows, &KeyEvent { ctrl_left: true, alt_right: true, ..event(0x45, 0x12, "€", "e") }), Some('€'));
        assert_eq!(typed(Platform::Windows, &event(0x0D, 0x1C, "\r", "\r")), None);
        assert_eq!(typed(Platform::Windows, &event(0x20, 0x39, " ", " ")), Some(' '));
    }

    #[test]
    fn mac_presses() {
        let cmd_v = KeyEvent { meta_left: true, ..event(0x09, 0, "v", "v") };
        assert_eq!(written(&press(Platform::Mac, &cmd_v)), "meta-v");
        let backspace = press(Platform::Mac, &event(0x33, 0, "", ""));
        assert_eq!(backspace.keys.iter().map(|(key, _)| key.clone()).collect::<Vec<_>>(), vec![Key::Named("backspace".into()), Key::Named("delete".into())]);
        assert_eq!(typed(Platform::Mac, &KeyEvent { alt_left: true, ..event(0x0E, 0, "´", "e") }), Some('´'));
        assert_eq!(typed(Platform::Mac, &KeyEvent { meta_left: true, ..event(0x0E, 0, "e", "e") }), None);
        assert_eq!(press(Platform::Mac, &event(0x0C, 0, "a", "a")).physical.as_deref(), Some("q"));
    }

    #[test]
    fn default_keys_match_their_presses() {
        let (keymap, _) = load("", &wasilah_core::actions::default_keys(true, false), &wasilah_core::actions::names(true, false), &Options::default());
        assert_eq!(keymap.action(&press(Platform::Mac, &KeyEvent { meta_left: true, ..event(0x09, 0, "v", "v") })), Some("paste"));
        assert_eq!(keymap.action(&press(Platform::Mac, &event(0x33, 0, "", ""))), Some("delete-char"));
        let (keymap, _) = load("", &wasilah_core::actions::default_keys(false, true), &wasilah_core::actions::names(false, true), &Options::default());
        assert_eq!(keymap.action(&press(Platform::Windows, &KeyEvent { alt_left: true, ..event(0x20, 0x39, " ", " ") })), Some("activate"));
        assert_eq!(keymap.action(&press(Platform::Windows, &event(0x0D, 0xE01C, "\r", "\r"))), Some("go"));
    }

    #[test]
    fn hotkeys() {
        let parsed = |text: &str| parse_combo(text, &Options::default()).unwrap();
        assert_eq!(hotkey(Platform::Windows, &parsed("alt-space")), Hotkey { code: 0x20, alt: true, ..Hotkey::default() });
        assert_eq!(hotkey(Platform::Windows, &parsed("ctrl-shift-f12")).code, 0x7B);
        assert_eq!(hotkey(Platform::Windows, &parsed("*ctrl-q")).scan, 0x10);
        assert_eq!(hotkey(Platform::Windows, &parsed("meta-k")).character, "k");
        assert_eq!(hotkey(Platform::Mac, &parsed("cmd-space")), Hotkey { code: 0x31, meta: true, ..Hotkey::default() });
        assert_eq!(hotkey(Platform::Mac, &parsed("alt-k")).code, 0x28);
    }
}
