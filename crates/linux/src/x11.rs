use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};

use wasilah_core::keymap::{Combo, Key, Side};
use x11rb::connection::Connection;
use x11rb::protocol::Event;
use x11rb::protocol::shape::{self, ConnectionExt as _};
use x11rb::protocol::xproto::{self, ConnectionExt as _};
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

pub struct X {
    connection: RustConnection,
    root: u32,
}

//US QWERTY keys by their X keycode, for physical shortcuts
pub const US_KEYS: [(u8, &str); 48] = [
    (10, "1"), (11, "2"), (12, "3"), (13, "4"), (14, "5"), (15, "6"), (16, "7"), (17, "8"), (18, "9"), (19, "0"), (20, "-"), (21, "="),
    (24, "q"), (25, "w"), (26, "e"), (27, "r"), (28, "t"), (29, "y"), (30, "u"), (31, "i"), (32, "o"), (33, "p"), (34, "["), (35, "]"),
    (38, "a"), (39, "s"), (40, "d"), (41, "f"), (42, "g"), (43, "h"), (44, "j"), (45, "k"), (46, "l"), (47, ";"), (48, "'"), (49, "`"), (51, "\\"),
    (52, "z"), (53, "x"), (54, "c"), (55, "v"), (56, "b"), (57, "n"), (58, "m"), (59, ","), (60, "."), (61, "/"), (94, "intlbackslash"),
];

impl X {
    pub fn connect() -> Option<Arc<X>> {
        let (connection, screen) = x11rb::connect(None).ok()?;
        let root = connection.setup().roots.get(screen)?.root;
        Some(Arc::new(X { connection, root }))
    }

    fn atom(&self, name: &str) -> u32 {
        self.connection.intern_atom(false, name.as_bytes()).ok().and_then(|cookie| cookie.reply().ok()).map_or(0, |reply| reply.atom)
    }

    pub fn pointer(&self) -> Option<(i32, i32)> {
        let reply = self.connection.query_pointer(self.root).ok()?.reply().ok()?;
        Some((i32::from(reply.root_x), i32::from(reply.root_y)))
    }

    pub fn place(&self, window: u32, x: i32, y: i32) {
        //moves the window, in device pixels; before mapping this sets where it opens
        let _ = self.connection.configure_window(window, &xproto::ConfigureWindowAux::new().x(x).y(y));
        let _ = self.connection.flush();
    }

    pub fn prepare(&self, window: u32) {
        //marks the window as a dialog so tiling window managers float it
        let (kind, dialog) = (self.atom("_NET_WM_WINDOW_TYPE"), self.atom("_NET_WM_WINDOW_TYPE_DIALOG"));
        let _ = self.connection.change_property32(xproto::PropMode::REPLACE, window, kind, xproto::AtomEnum::ATOM, &[dialog]);
        let _ = self.connection.flush();
    }

    pub fn frame_extents(&self, window: u32, margin: u32) {
        //tells window managers and compositors how much of each side is only the window's own shadow
        let _ = self.connection.change_property32(xproto::PropMode::REPLACE, window, self.atom("_GTK_FRAME_EXTENTS"), xproto::AtomEnum::CARDINAL, &[margin; 4]);
        let _ = self.connection.flush();
    }

    pub fn other_client_focused(&self, own: u32) -> bool {
        //true when another application's window has the keyboard focus, rather than ours or none
        let Some(focus) = self.connection.get_input_focus().ok().and_then(|cookie| cookie.reply().ok()).map(|reply| reply.focus) else { return false };
        let managed = self.connection.get_property(false, focus, self.atom("WM_STATE"), x11rb::NONE, 0, 1).ok().and_then(|cookie| cookie.reply().ok()).is_some_and(|reply| reply.type_ != x11rb::NONE);
        focus != own && focus != self.root && managed
    }

    pub fn keep_above(&self, window: u32) {
        //asks the window manager to keep the mapped window above others and out of task lists
        let state = self.atom("_NET_WM_STATE");
        [("_NET_WM_STATE_ABOVE", "_NET_WM_STATE_SKIP_TASKBAR"), ("_NET_WM_STATE_SKIP_PAGER", "")].iter().for_each(|(first, second)| {
            let data = [1, self.atom(first), if second.is_empty() { 0 } else { self.atom(second) }, 1, 0];
            let event = xproto::ClientMessageEvent::new(32, window, state, data);
            let _ = self.connection.send_event(false, self.root, xproto::EventMask::SUBSTRUCTURE_REDIRECT | xproto::EventMask::SUBSTRUCTURE_NOTIFY, event);
        });
        let _ = self.connection.flush();
    }

    pub fn focus(&self, window: u32, time: u32) {
        //asks the window manager to activate the window
        let event = xproto::ClientMessageEvent::new(32, window, self.atom("_NET_ACTIVE_WINDOW"), [1, time, 0, 0, 0]);
        let _ = self.connection.send_event(false, self.root, xproto::EventMask::SUBSTRUCTURE_REDIRECT | xproto::EventMask::SUBSTRUCTURE_NOTIFY, event);
        let _ = self.connection.flush();
    }

    pub fn shape(&self, window: u32, rows: Option<&[(i32, i32, i32, i32)]>) {
        //cuts the window to the given rectangles, or removes the cut
        let _ = match rows {
            Some(rows) => {
                let rectangles: Vec<xproto::Rectangle> = rows.iter().map(|&(x, y, width, height)| xproto::Rectangle { x: x as i16, y: y as i16, width: width as u16, height: height as u16 }).collect();
                self.connection.shape_rectangles(shape::SO::SET, shape::SK::BOUNDING, xproto::ClipOrdering::UNSORTED, window, 0, 0, &rectangles).map(drop)
            }
            None => self.connection.shape_mask(shape::SO::SET, shape::SK::BOUNDING, window, 0, 0, x11rb::NONE).map(drop),
        };
        let _ = self.connection.flush();
    }
}

pub fn keysym(key: &Key) -> Option<u32> {
    match key {
        Key::Char(c) if (*c as u32) < 0x100 => Some(*c as u32),
        Key::Char(c) => Some(0x0100_0000 | *c as u32),
        Key::Named(name) => {
            let x_name = match name.as_str() {
                "enter" => "Return",
                "pageup" => "Prior",
                "pagedown" => "Next",
                other => other,
            };
            Some(xkbcommon::xkb::keysym_from_name(x_name, xkbcommon::xkb::KEYSYM_CASE_INSENSITIVE).raw()).filter(|symbol| *symbol != 0)
        }
        Key::Physical(_) => None,
    }
}

fn keycodes(connection: &RustConnection, key: &Key) -> Vec<u8> {
    //every keycode that types the key on the current layout, or the fixed position of a physical key
    let setup = connection.setup();
    let (first, last) = (setup.min_keycode, setup.max_keycode);
    match (key, keysym(key)) {
        (Key::Physical(name), _) => US_KEYS.iter().filter(|(_, known)| known == name).map(|(code, _)| *code).collect(),
        (_, Some(wanted)) => {
            let Some(mapping) = connection.get_keyboard_mapping(first, last - first + 1).ok().and_then(|cookie| cookie.reply().ok()) else { return vec![] };
            let per = usize::from(mapping.keysyms_per_keycode).max(1);
            let upper = char::from_u32(wanted).filter(|c| c.is_ascii_lowercase()).map(|c| c.to_ascii_uppercase() as u32);
            mapping.keysyms.chunks(per).enumerate().filter(|(_, symbols)| symbols.iter().take(2).any(|symbol| *symbol == wanted || Some(*symbol) == upper)).map(|(index, _)| first + index as u8).collect()
        }
        _ => vec![],
    }
}

fn mask(combo: &Combo) -> u16 {
    //global shortcuts cannot tell the sides of a modifier apart
    let bit = |side: Side, bit: xproto::ModMask| if side == Side::Off { 0 } else { u16::from(bit) };
    bit(combo.mods.ctrl, xproto::ModMask::CONTROL) | bit(combo.mods.alt, xproto::ModMask::M1) | bit(combo.mods.shift, xproto::ModMask::SHIFT) | bit(combo.mods.meta, xproto::ModMask::M4)
}

pub struct Hotkeys {
    combos: Arc<Mutex<Vec<Combo>>>,
    wake: u32,
}

impl Hotkeys {
    pub fn set(&self, x: &X, combos: Vec<Combo>) {
        //replaces the grabbed shortcuts
        if let Ok(mut shared) = self.combos.lock() {
            *shared = combos;
        }
        let _ = x.connection.send_event(false, self.wake, xproto::EventMask::NO_EVENT, xproto::ClientMessageEvent::new(32, self.wake, xproto::AtomEnum::STRING, [0u32; 5]));
        let _ = x.connection.flush();
    }
}

fn grab(connection: &RustConnection, root: u32, combos: &[Combo]) -> Vec<Combo> {
    //grabs each shortcut with every lock state and returns the ones another program already holds
    let locks = [0, u16::from(xproto::ModMask::LOCK), u16::from(xproto::ModMask::M2), u16::from(xproto::ModMask::LOCK | xproto::ModMask::M2)];
    let _ = connection.ungrab_key(xproto::Grab::ANY, root, xproto::ModMask::ANY);
    combos
        .iter()
        .filter(|combo| {
            let codes = keycodes(connection, &combo.key);
            let cookies: Vec<_> = codes.iter().flat_map(|code| locks.iter().map(move |lock| (*code, *lock))).filter_map(|(code, lock)| connection.grab_key(false, root, xproto::ModMask::from(mask(combo) | lock), code, xproto::GrabMode::ASYNC, xproto::GrabMode::ASYNC).ok()).collect();
            codes.is_empty() || cookies.into_iter().any(|cookie| cookie.check().is_err())
        })
        .cloned()
        .collect()
}

pub fn hotkeys(pressed: impl Fn(u32) + Send + 'static, taken: impl Fn(Vec<Combo>) + Send + 'static) -> Option<Hotkeys> {
    //listens for the global shortcuts on a connection of its own; pressed gets the X time of the key press
    let (connection, screen) = x11rb::connect(None).ok()?;
    let root = connection.setup().roots.get(screen)?.root;
    let wake = connection.generate_id().ok()?;
    connection.create_window(0, wake, root, 0, 0, 1, 1, 0, xproto::WindowClass::INPUT_ONLY, x11rb::COPY_FROM_PARENT, &xproto::CreateWindowAux::new()).ok()?;
    connection.flush().ok()?;
    let combos = Arc::new(Mutex::new(Vec::new()));
    let shared = combos.clone();
    let (ready, started): (Sender<()>, Receiver<()>) = channel();
    std::thread::spawn(move || {
        let _ = ready.send(());
        while let Ok(event) = connection.wait_for_event() {
            match event {
                Event::KeyPress(press) => pressed(press.time),
                Event::ClientMessage(_) | Event::MappingNotify(_) => {
                    let wanted = shared.lock().map(|combos| combos.clone()).unwrap_or_default();
                    let refused = grab(&connection, root, &wanted);
                    let _ = connection.flush();
                    if !refused.is_empty() {
                        taken(refused);
                    }
                }
                _ => {}
            }
        }
    });
    started.recv().ok()?;
    Some(Hotkeys { combos, wake })
}
