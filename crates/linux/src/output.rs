use std::cell::Cell;
use std::ffi::OsStr;
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;

use gtk::prelude::*;
use gtk::{gdk, gio, glib};
use gtk4_layer_shell::{KeyboardMode, Layer, LayerShell};
use wasilah_desktop::{copy, system};

use crate::window::{monitor_at, xid};
use crate::x11::X;

const WIDTH: i32 = 720;
const HEIGHT: i32 = 420;
//output past this many bytes is read but not shown
const LIMIT: usize = 2 << 20;

fn complete(bytes: &[u8]) -> usize {
    //how many leading bytes end on a character boundary, holding back a character cut off at the end
    let length = |byte: u8| match byte {
        0xF0.. => 4,
        0xE0.. => 3,
        0xC0.. => 2,
        _ => 1,
    };
    bytes.iter().enumerate().rev().take(3).find(|(_, byte)| **byte & 0xC0 != 0x80).filter(|(at, byte)| at + length(**byte) > bytes.len()).map_or(bytes.len(), |(at, _)| at)
}

fn stop(process: &gio::Subprocess) {
    //the command runs in its own session, so this stops everything it started too
    if let Some(pid) = process.identifier().and_then(|pid| pid.parse::<i32>().ok()) {
        unsafe {
            libc::kill(-pid, libc::SIGTERM);
        }
    }
}

fn finished(process: &gio::Subprocess, shown: usize) -> String {
    match (process.has_signaled(), process.has_exited()) {
        (true, _) => copy::fill(copy::OUTPUT_KILLED, "signal", &process.term_sig().to_string()),
        (_, true) if process.exit_status() != 0 => copy::fill(copy::OUTPUT_FAILED, "status", &process.exit_status().to_string()),
        _ if shown == 0 => copy::OUTPUT_EMPTY.to_string(),
        _ => copy::OUTPUT_FINISHED.to_string(),
    }
}

fn read(process: gio::Subprocess, view: gtk::TextView, status: gtk::Label, done: Rc<Cell<bool>>) {
    //streams the merged stdout and stderr into the view, following the end unless the user scrolled up
    let Some(stream) = process.stdout_pipe() else { return };
    let buffer = view.buffer();
    let end = buffer.create_mark(None, &buffer.end_iter(), false);
    glib::spawn_future_local(async move {
        let mut pending: Vec<u8> = vec![];
        let mut shown = 0;
        while let Ok(bytes) = stream.read_bytes_future(1 << 16, glib::Priority::DEFAULT).await {
            if bytes.is_empty() {
                break;
            }
            pending.extend_from_slice(&bytes);
            let cut = complete(&pending);
            let text = String::from_utf8_lossy(&pending[..cut]).into_owned();
            pending.drain(..cut);
            let adjustment = view.vadjustment();
            let following = adjustment.as_ref().is_none_or(|adjustment| adjustment.value() + adjustment.page_size() >= adjustment.upper() - 1.0);
            match shown {
                _ if shown > LIMIT => {}
                _ if shown + text.len() > LIMIT => buffer.insert(&mut buffer.end_iter(), copy::OUTPUT_CUT),
                _ => buffer.insert(&mut buffer.end_iter(), &text),
            }
            shown += text.len();
            if following {
                view.scroll_mark_onscreen(&end);
            }
        }
        if !pending.is_empty() && shown <= LIMIT {
            buffer.insert(&mut buffer.end_iter(), &String::from_utf8_lossy(&pending));
        }
        let _ = process.wait_future().await;
        done.set(true);
        status.set_label(&finished(&process, shown + pending.len()));
    });
}

fn center(window: &gtk::Window, x: &X) {
    //floats the window as a dialog in the middle of the monitor under the pointer
    WidgetExt::realize(window);
    if let (Some(id), Some((monitor, scale))) = (xid(window), monitor_at(&WidgetExt::display(window), x.pointer())) {
        x.prepare(id);
        x.place(id, (monitor.x + (monitor.width - WIDTH) / 2) * scale, (monitor.y + (monitor.height - HEIGHT) / 2) * scale);
    }
}

pub fn open(line: &str, arguments: &[String], directory: &Path, x: Option<&Arc<X>>, layer: bool) {
    //runs the command and shows what it prints in a small window; closing the window stops the command
    let launcher = gio::SubprocessLauncher::new(gio::SubprocessFlags::STDOUT_PIPE | gio::SubprocessFlags::STDERR_MERGE);
    launcher.set_cwd(directory);
    launcher.unsetenv("DESKTOP_STARTUP_ID");
    launcher.unsetenv("XDG_ACTIVATION_TOKEN");
    launcher.set_child_setup(|| {
        unsafe {
            libc::setsid();
        }
        crate::signals::unblock();
    });
    let process = match launcher.spawn(&arguments.iter().map(OsStr::new).collect::<Vec<_>>()) {
        Ok(process) => process,
        Err(error) => return system::notify(copy::OUTPUT_NOT_STARTED, error.message()),
    };

    let window = gtk::Window::builder().title(line).default_width(WIDTH).default_height(HEIGHT).application(&relm4::main_application()).build();
    let view = gtk::TextView::builder().editable(false).cursor_visible(false).monospace(true).wrap_mode(gtk::WrapMode::WordChar).top_margin(8).bottom_margin(8).left_margin(10).right_margin(10).build();
    let status = gtk::Label::builder().label(copy::OUTPUT_RUNNING).xalign(0.0).ellipsize(gtk::pango::EllipsizeMode::End).margin_start(10).margin_end(10).margin_top(6).margin_bottom(8).build();
    status.add_css_class("dim-label");
    let content = gtk::Box::new(gtk::Orientation::Vertical, 0);
    if layer {
        //a layer surface has no title bar, so the command shows above its output
        let heading = gtk::Label::builder().label(line).xalign(0.0).ellipsize(gtk::pango::EllipsizeMode::End).margin_start(10).margin_end(10).margin_top(8).build();
        heading.add_css_class("heading");
        content.append(&heading);
        content.set_size_request(WIDTH, HEIGHT);
        window.init_layer_shell();
        window.set_layer(Layer::Overlay);
        window.set_keyboard_mode(KeyboardMode::OnDemand);
    }
    content.append(&gtk::ScrolledWindow::builder().child(&view).vexpand(true).build());
    content.append(&status);
    window.set_child(Some(&content));

    let done = Rc::new(Cell::new(false));
    let keys = gtk::EventControllerKey::new();
    let closing = window.clone();
    keys.connect_key_pressed(move |_, key, _, _| {
        if key == gdk::Key::Escape {
            closing.close();
            glib::Propagation::Stop
        } else {
            glib::Propagation::Proceed
        }
    });
    window.add_controller(keys);
    let (running, stopping) = (done.clone(), process.clone());
    window.connect_close_request(move |_| {
        if !running.get() {
            stop(&stopping);
        }
        glib::Propagation::Proceed
    });

    if let Some(x) = x {
        center(&window, x);
    }
    read(process, view, status, done);
    window.present();
    if let Some((x, id)) = x.zip(xid(&window)) {
        x.focus(id, 0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_character_cut_off_at_the_end_waits_for_its_other_bytes() {
        let text = "aé€😀".as_bytes();
        assert_eq!(complete(text), text.len());
        assert_eq!(complete(&text[..text.len() - 1]), text.len() - 4);
        assert_eq!(complete(&text[..2]), 1);
        assert_eq!(complete(&text[..4]), 3);
        assert_eq!(complete(&[0xFF, 0x41]), 2);
        assert_eq!(complete(&[]), 0);
    }
}
