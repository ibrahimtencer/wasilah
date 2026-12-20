use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gtk::prelude::*;
use gtk::{gdk, glib};
use wasilah_core::actions::platform_actions;
use wasilah_core::keymap::{Combo, format_combo};
use wasilah_desktop::paths::Paths;
use wasilah_desktop::plugins::{PLUGINS, Plugin, setting_label};
use wasilah_desktop::settings::{self, Setting};
use wasilah_desktop::{autostart, copy, files, loading, system};

use crate::keys::{self, Sides};

pub struct Context {
    pub paths: Paths,
    pub unavailable: Vec<&'static str>,
    //tells the launcher that a file was written
    pub changed: Box<dyn Fn()>,
}

//the shortcut being recorded: its action and the key it replaces
type Editing = Rc<RefCell<Option<(String, Option<Combo>)>>>;

fn save(context: &Context, key: &str, setting: Setting) {
    match loading::save_setting(&context.paths, key, &setting) {
        Ok(()) => (context.changed)(),
        Err(problem) => system::notify(copy::SETTING_NOT_SAVED, &problem),
    }
}

fn current(context: &Context, key: &str) -> Option<Setting> {
    settings::get(&loading::settings_text(&context.paths), key)
}

fn check(text: &str, on: bool, toggled: impl Fn(bool) + 'static) -> gtk::CheckButton {
    let button = gtk::CheckButton::builder().label(text).active(on).build();
    button.connect_toggled(move |button| toggled(button.is_active()));
    button
}

fn setting_check(context: &Rc<Context>, text: &str, key: &'static str) -> gtk::CheckButton {
    let saving = context.clone();
    check(text, current(context, key) == Some(Setting::Flag(true)), move |on| save(&saving, key, Setting::Flag(on)))
}

fn heading(text: &str) -> gtk::Label {
    let label = gtk::Label::builder().label(text).xalign(0.0).margin_top(12).build();
    label.add_css_class("heading");
    label
}

fn fill_shortcuts(list: &gtk::Box, context: &Rc<Context>, editing: &Editing) {
    //one row per action with a button per key; clicking a button records its replacement
    while let Some(child) = list.first_child() {
        list.remove(&child);
    }
    let settings = settings::parse(&loading::settings_text(&context.paths)).unwrap_or_default();
    let options = loading::keymap_options(&settings, keys::platform_name);
    let (keymap, _) = loading::read_keymap(&context.paths, &options);
    platform_actions(false, false).for_each(|action| {
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        row.append(&gtk::Label::builder().label(action.label).xalign(0.0).hexpand(true).build());
        let combos: Vec<Option<Combo>> = keymap.combos(action.name).cloned().map(Some).collect();
        let slots = if combos.is_empty() { vec![None] } else { combos };
        slots.into_iter().for_each(|combo| {
            let recording = editing.borrow().as_ref().is_some_and(|(name, old)| name == action.name && *old == combo);
            let text = match (&combo, recording) {
                (_, true) => copy::RECORDING.to_string(),
                (Some(combo), false) => format_combo(combo, &options),
                (None, false) => copy::NO_SHORTCUT.to_string(),
            };
            let button = gtk::Button::builder().label(text).focus_on_click(false).build();
            let (list, context, editing) = (list.clone(), context.clone(), editing.clone());
            button.connect_clicked(move |_| {
                *editing.borrow_mut() = Some((action.name.to_string(), combo.clone()));
                fill_shortcuts(&list, &context, &editing);
            });
            row.append(&button);
        });
        list.append(&row);
    });
    if let Some(window) = list.root().and_downcast::<gtk::Window>() {
        crate::repaint::soon(&window, &[60]);
    }
}

fn export_button(label: &'static str, file: std::path::PathBuf, text: fn() -> String) -> gtk::Button {
    //asks where to save, suggesting the real file's name, and writes the default text there
    let button = gtk::Button::builder().label(label).build();
    button.connect_clicked(move |button| {
        let name = file.file_name().unwrap_or_default().to_string_lossy();
        let dialog = gtk::FileDialog::builder().title(label.trim_end_matches('…')).initial_name(name.as_ref()).modal(true).build();
        dialog.save(button.root().and_downcast::<gtk::Window>().as_ref(), gtk::gio::Cancellable::NONE, move |chosen| {
            if let Some(path) = chosen.ok().and_then(|chosen| chosen.path())
                && let Err(problem) = files::write(&path, &text())
            {
                system::notify(copy::EXPORT_NOT_SAVED, &files::message(&problem));
            }
        });
    });
    button
}

fn general(context: &Rc<Context>, shortcuts: &gtk::Box) -> gtk::ScrolledWindow {
    let page = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(6).margin_top(16).margin_bottom(16).margin_start(16).margin_end(16).build();
    let starting = context.clone();
    page.append(&check(copy::LOGIN, autostart::enabled(&context.paths), move |on| {
        let program = std::env::current_exe().unwrap_or_else(|_| "wasilah".into());
        if let Err(problem) = autostart::set(&starting.paths, on, &program) {
            system::notify(copy::LOGIN_NOT_CHANGED, &wasilah_desktop::files::message(&problem));
        }
    }));
    [(copy::SHOW_ON_STARTUP, "show-on-startup"), (copy::SETTINGS_WINDOW, "settings-window"), (copy::AUTO_SHOW_LIST, "auto-show-list"), (copy::WRAP_AROUND, "wrap-around"), (copy::FUZZY, "fuzzy-matching"), (copy::INITIALS, "initial-matching")].iter().for_each(|(text, key)| page.append(&setting_check(context, text, key)));
    page.append(&heading(copy::SHORTCUTS));
    page.append(&gtk::Label::builder().label(copy::SHORTCUTS_HELP).xalign(0.0).wrap(true).build());
    page.append(shortcuts);
    page.append(&heading(copy::DEFAULTS));
    page.append(&gtk::Label::builder().label(copy::DEFAULTS_HELP).xalign(0.0).wrap(true).build());
    let exports = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    exports.append(&export_button(copy::EXPORT_SETTINGS, context.paths.settings(), || settings::DEFAULT_FILE.to_string()));
    exports.append(&export_button(copy::EXPORT_KEYMAP, context.paths.keymap(), loading::default_keymap_text));
    page.append(&exports);
    gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).child(&page).build()
}

fn configure(parent: &gtk::Window, plugin: &'static Plugin, context: &Rc<Context>) {
    //a small window with one editor per setting, each saving as it changes
    let page = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(8).margin_top(16).margin_bottom(16).margin_start(16).margin_end(16).build();
    plugin.settings.iter().for_each(|key| {
        let saving = context.clone();
        match current(context, key) {
            Some(Setting::Flag(_)) => page.append(&setting_check(context, setting_label(key), key)),
            Some(Setting::Number(number)) => {
                let spin = gtk::SpinButton::with_range(0.0, 1_000_000.0, 1.0);
                spin.set_value(number as f64);
                spin.connect_value_changed(move |spin| save(&saving, key, Setting::Number(spin.value() as i64)));
                let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
                row.append(&gtk::Label::builder().label(setting_label(key)).xalign(0.0).hexpand(true).build());
                row.append(&spin);
                page.append(&row);
            }
            Some(Setting::List(entries)) => {
                let view = gtk::TextView::builder().monospace(true).height_request(90).build();
                view.buffer().set_text(&entries.join("\n"));
                view.buffer().connect_changed(move |buffer| {
                    let text = buffer.text(&buffer.start_iter(), &buffer.end_iter(), false);
                    save(&saving, key, Setting::List(text.lines().map(str::trim).filter(|line| !line.is_empty()).map(String::from).collect()));
                });
                page.append(&gtk::Label::builder().label(setting_label(key)).xalign(0.0).build());
                page.append(&gtk::Frame::builder().child(&view).build());
            }
            _ => {}
        }
    });
    let window = gtk::Window::builder().title(copy::fill(copy::CONFIG_TITLE, "plugin", plugin.name)).transient_for(parent).modal(true).default_width(460).child(&page).build();
    let escape = gtk::EventControllerKey::new();
    let closing = window.clone();
    escape.connect_key_pressed(move |_, key, _, _| {
        if key == gdk::Key::Escape {
            closing.close();
        }
        glib::Propagation::Proceed
    });
    window.add_controller(escape);
    window.present();
    crate::repaint::soon(&window, &[100, 300]);
}

fn plugins(window: &gtk::Window, context: &Rc<Context>) -> gtk::ScrolledWindow {
    let page = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(10).margin_top(16).margin_bottom(16).margin_start(16).margin_end(16).build();
    let disabled = || match current(context, "disabled-plugins") {
        Some(Setting::List(ids)) => ids,
        _ => vec![],
    };
    PLUGINS.iter().for_each(|plugin| {
        let tile = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        tile.append(&gtk::Image::builder().icon_name(plugin.icon).pixel_size(32).valign(gtk::Align::Start).build());
        let texts = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(2).hexpand(true).build();
        let name = gtk::Label::builder().xalign(0.0).build();
        name.set_markup(&format!("<b>{}</b>  <small>{}</small>", glib::markup_escape_text(plugin.name), plugin.id));
        texts.append(&name);
        texts.append(&gtk::Label::builder().label(plugin.description).xalign(0.0).wrap(true).build());
        let missing = context.unavailable.contains(&plugin.id);
        if let (true, Some(program)) = (missing, plugin.program) {
            let note = gtk::Label::builder().label(copy::fill(copy::UNAVAILABLE, "program", program)).xalign(0.0).wrap(true).build();
            note.add_css_class("dim-label");
            texts.append(&note);
        }
        tile.append(&texts);
        if !plugin.settings.is_empty() {
            let button = gtk::Button::builder().label(copy::CONFIGURE).valign(gtk::Align::Center).build();
            let (parent, context) = (window.clone(), context.clone());
            button.connect_clicked(move |_| configure(&parent, plugin, &context));
            tile.append(&button);
        }
        let switch = gtk::Switch::builder().active(!missing && !disabled().iter().any(|id| id == plugin.id)).sensitive(!missing).valign(gtk::Align::Center).tooltip_text(copy::fill(copy::SWITCH_TOOLTIP, "plugin", plugin.name)).build();
        let saving = context.clone();
        switch.connect_active_notify(move |switch| {
            let others = match current(&saving, "disabled-plugins") {
                Some(Setting::List(ids)) => ids.into_iter().filter(|id| id != plugin.id).collect::<Vec<_>>(),
                _ => vec![],
            };
            save(&saving, "disabled-plugins", Setting::List(if switch.is_active() { others } else { others.into_iter().chain([plugin.id.to_string()]).collect() }));
        });
        tile.append(&switch);
        page.append(&tile);
    });
    gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).child(&page).build()
}

pub fn open(existing: &mut Option<gtk::Window>, context: Context) {
    //shows the preferences window, building it again so it reflects the files as they are now
    if let Some(open) = existing.take() {
        open.destroy();
    }
    let context = Rc::new(context);
    let window = gtk::Window::builder().title(copy::PREFERENCES_TITLE).default_width(640).default_height(680).application(&relm4::main_application()).build();
    let editing: Editing = Rc::new(RefCell::new(None));
    let shortcuts = gtk::Box::new(gtk::Orientation::Vertical, 4);
    fill_shortcuts(&shortcuts, &context, &editing);
    let notebook = gtk::Notebook::new();
    notebook.append_page(&general(&context, &shortcuts), Some(&gtk::Label::new(Some(copy::GENERAL))));
    notebook.append_page(&plugins(&window, &context), Some(&gtk::Label::new(Some(copy::PLUGINS))));
    let repainted = window.clone();
    notebook.connect_switch_page(move |_, _, _| crate::repaint::soon(&repainted, &[60]));
    window.set_child(Some(&notebook));

    let sides = Rc::new(Cell::new(Sides::default()));
    let controller = gtk::EventControllerKey::new();
    controller.set_propagation_phase(gtk::PropagationPhase::Capture);
    let (held, closing, list, recording, saving) = (sides.clone(), window.clone(), shortcuts.clone(), editing.clone(), context.clone());
    controller.connect_key_pressed(move |controller, key, keycode, state| {
        //Escape cancels a recording, or closes the window when nothing is being recorded
        let plain = !state.intersects(gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::ALT_MASK | gdk::ModifierType::SUPER_MASK | gdk::ModifierType::SHIFT_MASK);
        let edited = recording.borrow().clone();
        match (edited, keys::track(held.get(), key, true)) {
            (None, _) if key == gdk::Key::Escape => {
                closing.close();
                glib::Propagation::Stop
            }
            (None, _) => glib::Propagation::Proceed,
            (Some(_), Some(updated)) => {
                held.set(updated);
                glib::Propagation::Stop
            }
            (Some((action, old)), None) => {
                let pressed = keys::press(key, keycode, controller.group(), state, held.get(), &WidgetExt::display(&closing));
                let new = match key {
                    gdk::Key::Escape if plain => None,
                    gdk::Key::BackSpace | gdk::Key::Delete if plain => Some(None),
                    _ => keys::combo(&pressed).map(Some),
                };
                if let Some(new) = new {
                    let settings = settings::parse(&loading::settings_text(&saving.paths)).unwrap_or_default();
                    match loading::rebind(&saving.paths, &loading::keymap_options(&settings, keys::platform_name), &action, old.as_ref(), new.as_ref()) {
                        Ok(()) => (saving.changed)(),
                        Err(problem) => system::notify(copy::SHORTCUT_NOT_SAVED, &problem),
                    }
                }
                *recording.borrow_mut() = None;
                fill_shortcuts(&list, &saving, &recording);
                glib::Propagation::Stop
            }
        }
    });
    let held = sides.clone();
    controller.connect_key_released(move |_, key, _, _| {
        if let Some(updated) = keys::track(held.get(), key, false) {
            held.set(updated);
        }
    });
    window.add_controller(controller);
    window.present();
    crate::repaint::soon(&window, &[100, 300]);
    *existing = Some(window);
}
