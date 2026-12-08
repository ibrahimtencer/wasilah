use gtk::gdk;
use gtk::prelude::*;
use wasilah_core::keymap::{Combo, Held, Key, KeyPress, Mods, Side};
use xkbcommon::xkb;

use crate::x11::US_KEYS;

pub fn platform_name(name: &str) -> Option<Key> {
    //resolves an X11 key name, with or without the XF86 prefix of media keys
    let symbol = [name.to_string(), format!("XF86{name}")].iter().map(|name| xkb::keysym_from_name(name, xkb::KEYSYM_CASE_INSENSITIVE)).find(|symbol| symbol.raw() != 0)?;
    Some(match char::from_u32(xkb::keysym_to_utf32(symbol)).filter(|c| !c.is_control() && *c != ' ') {
        Some(c) => Key::Char(c.to_lowercase().next().unwrap_or(c)),
        None => Key::Named(xkb::keysym_get_name(symbol).to_lowercase()),
    })
}

fn key_of(key: gdk::Key) -> Option<Key> {
    //keypad keys keep their names even when they type a character
    let name = key.name()?.to_lowercase();
    let typed = key.to_unicode().filter(|c| !c.is_control() && *c != ' ' && !name.starts_with("kp_"));
    Some(match (typed, name.as_str()) {
        (Some(c), _) => Key::Char(c.to_lowercase().next().unwrap_or(c)),
        (None, "return") => Key::Named("enter".into()),
        (None, "prior" | "page_up") => Key::Named("pageup".into()),
        (None, "next" | "page_down") => Key::Named("pagedown".into()),
        (None, "iso_left_tab") => Key::Named("tab".into()),
        (None, _) => Key::Named(name),
    })
}

//which side of each modifier is down, in the order ctrl, alt, shift, meta
#[derive(Clone, Copy, Debug, Default)]
pub struct Sides(pub [(bool, bool); 4]);

fn modifier_place(key: gdk::Key) -> Option<(usize, bool)> {
    Some(match key {
        gdk::Key::Control_L => (0, true),
        gdk::Key::Control_R => (0, false),
        gdk::Key::Alt_L | gdk::Key::Meta_L => (1, true),
        gdk::Key::Alt_R | gdk::Key::Meta_R => (1, false),
        gdk::Key::Shift_L => (2, true),
        gdk::Key::Shift_R => (2, false),
        gdk::Key::Super_L => (3, true),
        gdk::Key::Super_R => (3, false),
        _ => None?,
    })
}

pub fn track(sides: Sides, key: gdk::Key, down: bool) -> Option<Sides> {
    //updates the sides for a modifier key, or returns None for any other key
    let (place, left) = modifier_place(key)?;
    let mut all = sides.0;
    if left { all[place].0 = down } else { all[place].1 = down };
    Some(Sides(all))
}

pub fn press(key: gdk::Key, keycode: u32, group: u32, state: gdk::ModifierType, sides: Sides, display: &gdk::Display) -> KeyPress {
    //describes a key press the way the keymap matches it
    let held = |place: usize, mask: gdk::ModifierType| {
        let (left, right) = sides.0[place];
        if state.contains(mask) { Held { left, right, unsided: !(left || right) } } else { Held::default() }
    };
    let own = key_of(key);
    let base = display.map_keycode(keycode).into_iter().flatten().find(|(position, _)| position.group() as u32 == group && position.level() == 0).and_then(|(_, key)| key_of(key));
    let keys = match (own, base) {
        (Some(Key::Char(c)), Some(base)) if !c.is_alphabetic() && base != Key::Char(c) => vec![(Key::Char(c), true), (base, false)],
        (Some(key), _) => vec![(key, false)],
        (None, _) => vec![],
    };
    KeyPress { keys, physical: US_KEYS.iter().find(|(code, _)| u32::from(*code) == keycode).map(|(_, name)| name.to_string()), ctrl: held(0, gdk::ModifierType::CONTROL_MASK), alt: held(1, gdk::ModifierType::ALT_MASK), shift: held(2, gdk::ModifierType::SHIFT_MASK), meta: held(3, gdk::ModifierType::SUPER_MASK) }
}

pub fn typed(key: gdk::Key, state: gdk::ModifierType) -> Option<char> {
    //the character a key press adds to the query when no shortcut takes it
    key.to_unicode().filter(|c| !c.is_control() && !state.intersects(gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::ALT_MASK | gdk::ModifierType::SUPER_MASK))
}

pub fn combo(press: &KeyPress) -> Option<Combo> {
    //the combination to write to the keymap file for a recorded key press, without sides
    let (key, shift_used) = press.keys.first()?.clone();
    let side = |held: Held| if held.left || held.right || held.unsided { Side::Any } else { Side::Off };
    Some(Combo { mods: Mods { ctrl: side(press.ctrl), alt: side(press.alt), shift: if shift_used { Side::Off } else { side(press.shift) }, meta: side(press.meta) }, key })
}
