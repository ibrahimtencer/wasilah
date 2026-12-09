use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use gtk::gio;
use gtk::glib::{self, Variant, prelude::*};
use wasilah_core::keymap::{Combo, Key, Side};
use xkbcommon::xkb;

use crate::x11::keysym;

const DESKTOP: &str = "org.freedesktop.portal.Desktop";
const PATH: &str = "/org/freedesktop/portal/desktop";
const SHORTCUTS: &str = "org.freedesktop.portal.GlobalShortcuts";

//keeps the portal session and its signal subscriptions alive
pub struct Binding {
    _subscriptions: Rc<RefCell<Vec<gio::SignalSubscription>>>,
}

pub fn trigger(combo: &Combo) -> Option<String> {
    //writes a combination in the shortcuts spec's syntax, such as CTRL+ALT+space
    let name = match &combo.key {
        Key::Physical(_) => None,
        key => keysym(key).map(|symbol| xkb::keysym_get_name(xkb::Keysym::new(symbol))),
    }?;
    let mods = [(combo.mods.ctrl, "CTRL"), (combo.mods.alt, "ALT"), (combo.mods.shift, "SHIFT"), (combo.mods.meta, "LOGO")];
    Some(mods.iter().filter(|(side, _)| *side != Side::Off).map(|(_, word)| word.to_string()).chain([name]).collect::<Vec<_>>().join("+"))
}

fn token() -> String {
    format!("wasilah{}", glib::random_int())
}

fn request(bus: &gio::DBusConnection, subscriptions: &Rc<RefCell<Vec<gio::SignalSubscription>>>, method: &str, body: Variant, token: &str, then: impl Fn(HashMap<String, Variant>) + 'static) {
    //calls a portal method and hands its results to then once the Request object answers
    let sender = bus.unique_name().map(|name| name.trim_start_matches(':').replace('.', "_")).unwrap_or_default();
    let path = format!("{PATH}/request/{sender}/{token}");
    let subscription = bus.subscribe_to_signal(Some(DESKTOP), Some("org.freedesktop.portal.Request"), Some("Response"), Some(&path), None, gio::DBusSignalFlags::NONE, move |signal| {
        if let Some((0u32, results)) = signal.parameters.get::<(u32, HashMap<String, Variant>)>() {
            then(results);
        }
    });
    subscriptions.borrow_mut().push(subscription);
    let named = method.to_string();
    bus.call(Some(DESKTOP), PATH, SHORTCUTS, method, Some(&body), None, gio::DBusCallFlags::NONE, -1, gio::Cancellable::NONE, move |result| {
        if let Err(error) = result {
            eprintln!("wasilah: the global shortcuts portal refused {named}: {error}");
        }
    });
}

pub fn available() -> bool {
    //true when a portal backend offers global shortcuts
    gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE)
        .and_then(|bus| bus.call_sync(Some(DESKTOP), PATH, "org.freedesktop.DBus.Properties", "Get", Some(&(SHORTCUTS, "version").to_variant()), None, gio::DBusCallFlags::NONE, 2000, gio::Cancellable::NONE))
        .is_ok()
}

pub fn bind(combos: &[Combo], description: &str, pressed: impl Fn() + 'static) -> Option<Binding> {
    //asks the portal for a session and binds the activate shortcut in it; the desktop may ask the user to confirm the keys
    let bus = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE).ok()?;
    let subscriptions = Rc::new(RefCell::new(Vec::new()));
    let preferred = combos.iter().find_map(trigger).unwrap_or_default();
    let shortcut: HashMap<String, Variant> = [("description".to_string(), description.to_variant())].into_iter().chain((!preferred.is_empty()).then(|| ("preferred_trigger".to_string(), preferred.to_variant()))).collect();
    let session_token = token();
    let create_token = token();
    let create: HashMap<String, Variant> = [("handle_token".to_string(), create_token.to_variant()), ("session_handle_token".to_string(), session_token.to_variant())].into_iter().collect();
    let (bound_bus, bound_subscriptions) = (bus.clone(), subscriptions.clone());
    let pressed = Rc::new(pressed);
    request(&bus, &subscriptions, "CreateSession", (create,).to_variant(), &create_token, move |results| {
        let Some(session) = results.get("session_handle").and_then(|handle| handle.get::<String>().or_else(|| handle.str().map(String::from))) else { return };
        let bind_token = token();
        let options: HashMap<String, Variant> = [("handle_token".to_string(), bind_token.to_variant())].into_iter().collect();
        let session_path = glib::variant::ObjectPath::try_from(session.clone()).ok();
        let Some(session_path) = session_path else { return };
        let body = (session_path, vec![("activate".to_string(), shortcut.clone())], String::new(), options).to_variant();
        request(&bound_bus, &bound_subscriptions, "BindShortcuts", body, &bind_token, |_| {});
        let pressed = pressed.clone();
        let activated = bound_bus.subscribe_to_signal(Some(DESKTOP), Some(SHORTCUTS), Some("Activated"), Some(PATH), Some(&session), gio::DBusSignalFlags::NONE, move |signal| {
            if signal.parameters.child_value(1).str() == Some("activate") {
                pressed();
            }
        });
        bound_subscriptions.borrow_mut().push(activated);
    });
    Some(Binding { _subscriptions: subscriptions })
}

#[cfg(test)]
mod tests {
    use super::*;
    use wasilah_core::keymap::{Options, parse_combo};

    #[test]
    fn triggers_use_the_shortcuts_spec_names() {
        let written = |text: &str| trigger(&parse_combo(text, &Options::default()).unwrap());
        assert_eq!(written("ctrl-space"), Some("CTRL+space".to_string()));
        assert_eq!(written("alt-shift-enter"), Some("ALT+SHIFT+Return".to_string()));
        assert_eq!(written("meta-a"), Some("LOGO+a".to_string()));
        assert_eq!(written("*ctrl-a"), None);
    }
}
