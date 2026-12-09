use std::time::Duration;

use gtk::glib;
use gtk::prelude::*;

pub fn whole(window: &impl IsA<gtk::Window>) {
    //GTK repaints only what changed, which loses to compositors such as picom that drop a window's first paint; a brief opacity change makes every pixel change
    if let Some(child) = window.as_ref().child() {
        child.set_opacity(0.99);
        glib::timeout_add_local_once(Duration::from_millis(30), move || child.set_opacity(1.0));
    }
}

pub fn soon(window: &impl IsA<gtk::Window>, delays: &[u64]) {
    delays.iter().for_each(|delay| {
        let window = window.as_ref().clone();
        glib::timeout_add_local_once(Duration::from_millis(*delay), move || whole(&window));
    });
}
