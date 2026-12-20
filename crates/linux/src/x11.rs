use std::sync::Arc;

use x11rb::connection::Connection;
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

    pub fn focus(&self, window: u32) {
        //asks the window manager to activate the window
        let event = xproto::ClientMessageEvent::new(32, window, self.atom("_NET_ACTIVE_WINDOW"), [1, 0, 0, 0, 0]);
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
