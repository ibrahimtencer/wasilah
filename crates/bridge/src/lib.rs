//highlight ranges are lists, and a list of one range is common
#![allow(clippy::single_range_in_vec_init)]

uniffi::setup_scaffolding!();

mod keys;

use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use wasilah_core::actions::platform_actions;
use wasilah_core::keymap::{self, Keymap, format_combo, parse_combo};
use wasilah_core::position::{Length, Rect, parse_length, place};
use wasilah_desktop::item::Icon;
use wasilah_desktop::loading::{self, KINDS, Kind, Part};
use wasilah_desktop::paths::Paths;
use wasilah_desktop::plugins::{PLUGINS, setting_label};
use wasilah_desktop::session::{self, Effect as SessionEffect, Session};
use wasilah_desktop::settings::{self, Setting, Settings};
use wasilah_desktop::sources::text::with_copied;
use wasilah_desktop::{actions, copy, files, indexing, system, watch};

pub use keys::{Hotkey, KeyEvent};

#[uniffi::export(with_foreign)]
pub trait Listener: Send + Sync {
    //something changed while no call was running, such as late results; read view again
    fn changed(&self);
    fn notify(&self, summary: String, body: String);
    //the global shortcuts changed; read hotkeys again
    fn hotkeys_changed(&self);
}

#[derive(Clone, Debug, PartialEq, uniffi::Enum)]
pub enum Effect {
    Hide,
    Quit,
    Copy { text: String },
    //read the clipboard and pass its text to type_text
    Paste,
    Preferences,
    //run these arguments in this folder and show their output in a window with this title
    Output { title: String, arguments: Vec<String>, directory: String },
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct Span {
    //in UTF-16 units, as C# and Cocoa count
    pub start: u32,
    pub end: u32,
}

#[derive(Clone, Debug, PartialEq, uniffi::Enum)]
pub enum RowIcon {
    None,
    //a freedesktop icon name, which the app maps to one of its own
    Named { name: String },
    //a file, folder, application, or shortcut whose own icon the app shows
    File { path: String },
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct Row {
    pub title: String,
    pub spans: Vec<Span>,
    pub detail: String,
    pub icon: RowIcon,
    pub selected: bool,
    pub action: String,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct View {
    pub typed: String,
    //the cursor and the selected text, in UTF-16 units; the selection is empty when nothing is selected
    pub cursor: u32,
    pub selection: Span,
    pub placeholder: String,
    pub field: Option<Row>,
    pub rows: Option<Vec<Row>>,
    pub status: String,
    pub footer: String,
    pub extended_info: bool,
    pub auto_show_list: bool,
    pub animation: bool,
    pub theme: String,
    pub cursor_blink: bool,
}

//the wording of the app's windows and notifications; braces mark text to fill in
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct Wording {
    pub menu: String,
    pub preferences: String,
    pub preferences_title: String,
    pub general: String,
    pub plugins: String,
    pub login: String,
    pub show_on_startup: String,
    pub settings_window: String,
    pub auto_show_list: String,
    pub wrap_around: String,
    pub fuzzy: String,
    pub initials: String,
    pub shortcuts: String,
    pub shortcuts_help: String,
    pub recording: String,
    pub no_shortcut: String,
    pub configure: String,
    pub unavailable: String,
    pub switch_tooltip: String,
    pub config_title: String,
    pub setting_not_saved: String,
    pub shortcut_not_saved: String,
    pub login_not_changed: String,
    pub settings_not_opened: String,
    pub shortcut_taken: String,
    pub shortcut_taken_body: String,
    pub defaults: String,
    pub defaults_help: String,
    pub export_settings: String,
    pub export_keymap: String,
    pub export_not_saved: String,
    pub tray_show: String,
    pub tray_quit: String,
    pub output_running: String,
    pub output_finished: String,
    pub output_empty: String,
    pub output_failed: String,
    pub output_killed: String,
    pub output_cut: String,
    pub output_not_started: String,
}

#[uniffi::export]
pub fn wording() -> Wording {
    let text = |value: &str| value.to_string();
    Wording {
        menu: text(copy::MENU),
        preferences: text(copy::PREFERENCES),
        preferences_title: text(copy::PREFERENCES_TITLE),
        general: text(copy::GENERAL),
        plugins: text(copy::PLUGINS),
        login: text(copy::LOGIN),
        show_on_startup: text(copy::SHOW_ON_STARTUP),
        settings_window: text(copy::SETTINGS_WINDOW),
        auto_show_list: text(copy::AUTO_SHOW_LIST),
        wrap_around: text(copy::WRAP_AROUND),
        fuzzy: text(copy::FUZZY),
        initials: text(copy::INITIALS),
        shortcuts: text(copy::SHORTCUTS),
        shortcuts_help: text(copy::SHORTCUTS_HELP),
        recording: text(copy::RECORDING),
        no_shortcut: text(copy::NO_SHORTCUT),
        configure: text(copy::CONFIGURE),
        unavailable: text(copy::UNAVAILABLE),
        switch_tooltip: text(copy::SWITCH_TOOLTIP),
        config_title: text(copy::CONFIG_TITLE),
        setting_not_saved: text(copy::SETTING_NOT_SAVED),
        shortcut_not_saved: text(copy::SHORTCUT_NOT_SAVED),
        login_not_changed: text(copy::LOGIN_NOT_CHANGED),
        settings_not_opened: text(copy::SETTINGS_NOT_OPENED),
        shortcut_taken: text(copy::SHORTCUT_TAKEN),
        shortcut_taken_body: text(copy::SHORTCUT_TAKEN_BODY),
        defaults: text(copy::DEFAULTS),
        defaults_help: text(copy::DEFAULTS_HELP),
        export_settings: text(copy::EXPORT_SETTINGS),
        export_keymap: text(copy::EXPORT_KEYMAP),
        export_not_saved: text(copy::EXPORT_NOT_SAVED),
        tray_show: text(copy::TRAY_SHOW),
        tray_quit: text(copy::TRAY_QUIT),
        output_running: text(copy::OUTPUT_RUNNING),
        output_finished: text(copy::OUTPUT_FINISHED),
        output_empty: text(copy::OUTPUT_EMPTY),
        output_failed: text(copy::OUTPUT_FAILED),
        output_killed: text(copy::OUTPUT_KILLED),
        output_cut: text(copy::OUTPUT_CUT),
        output_not_started: text(copy::OUTPUT_NOT_STARTED),
    }
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct KeymapCheck {
    pub problems: bool,
    pub message: String,
}

//answers to the command-line options, which the apps print
#[uniffi::export]
pub fn help() -> String {
    copy::HELP.to_string()
}

#[uniffi::export]
pub fn version() -> String {
    wasilah_desktop::VERSION.to_string()
}

#[uniffi::export]
pub fn default_settings() -> String {
    settings::DEFAULT_FILE.to_string()
}

#[uniffi::export]
pub fn default_keymap() -> String {
    loading::default_keymap_text()
}

#[uniffi::export]
pub fn check_keymap() -> KeymapCheck {
    match loading::check_keymap(&wasilah_desktop::paths::paths(), platform_name) {
        Ok(message) => KeymapCheck { problems: false, message },
        Err(message) => KeymapCheck { problems: true, message },
    }
}

#[uniffi::export]
pub fn save_default_settings(path: String) -> Option<String> {
    //writes the default settings file somewhere, returning a description of the problem when it fails
    files::write(std::path::Path::new(&path), settings::DEFAULT_FILE).err().map(|error| files::message(&error))
}

#[uniffi::export]
pub fn save_default_keymap(path: String) -> Option<String> {
    files::write(std::path::Path::new(&path), &loading::default_keymap_text()).err().map(|error| files::message(&error))
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

#[derive(Clone, Debug, PartialEq, uniffi::Enum)]
pub enum SettingValue {
    Flag { value: bool },
    Text { value: String },
    Number { value: i64 },
    List { values: Vec<String> },
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShortcutRow {
    pub action: String,
    pub label: String,
    pub combos: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct PluginSetting {
    pub key: String,
    pub label: String,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct PluginInfo {
    pub id: String,
    pub name: String,
    pub description: String,
    pub icon: String,
    pub enabled: bool,
    //the missing program, when the plugin cannot work
    pub missing: Option<String>,
    pub unavailable: bool,
    pub settings: Vec<PluginSetting>,
}

fn utf16_offsets(text: &str) -> Vec<u32> {
    //the UTF-16 position of each character boundary
    std::iter::once(0)
        .chain(text.chars().scan(0u32, |total, c| {
            *total += c.len_utf16() as u32;
            Some(*total)
        }))
        .collect()
}

fn utf16_spans(title: &str, ranges: &[std::ops::Range<usize>]) -> Vec<Span> {
    let offsets = utf16_offsets(title);
    let at = |index: usize| offsets[index.min(offsets.len() - 1)];
    ranges.iter().map(|range| Span { start: at(range.start), end: at(range.end) }).collect()
}

fn char_index(text: &str, position: u32) -> usize {
    //the character boundary at or before a UTF-16 position
    utf16_offsets(text).iter().take_while(|offset| **offset <= position).count() - 1
}

fn row(row: session::Row) -> Row {
    let icon = match row.icon {
        Icon::None => RowIcon::None,
        Icon::Name(name) if std::path::Path::new(&name).is_absolute() => RowIcon::File { path: name },
        Icon::Name(name) => RowIcon::Named { name },
        Icon::ForFile(path) => RowIcon::File { path: path.to_string_lossy().into_owned() },
    };
    Row { spans: utf16_spans(&row.title, &row.ranges), title: row.title, detail: row.detail, icon, selected: row.selected, action: row.action }
}

fn setting_value(setting: Setting) -> SettingValue {
    match setting {
        Setting::Flag(value) => SettingValue::Flag { value },
        Setting::Text(value) => SettingValue::Text { value },
        Setting::Number(value) => SettingValue::Number { value },
        Setting::List(values) => SettingValue::List { values },
    }
}

fn setting(value: SettingValue) -> Setting {
    match value {
        SettingValue::Flag { value } => Setting::Flag(value),
        SettingValue::Text { value } => Setting::Text(value),
        SettingValue::Number { value } => Setting::Number(value),
        SettingValue::List { values } => Setting::List(values),
    }
}

fn platform_name(_: &str) -> Option<keymap::Key> {
    //the fixed list of key names is all there is on Windows and macOS
    None
}

struct Config {
    keymap: Keymap,
    settings_text: String,
    keymap_text: String,
}

#[derive(uniffi::Object)]
pub struct Launcher {
    session: Arc<Mutex<Session>>,
    config: Mutex<Config>,
    listener: Arc<dyn Listener>,
    paths: Paths,
    watchers: Mutex<Vec<notify::RecommendedWatcher>>,
}

impl Launcher {
    fn session(&self) -> MutexGuard<'_, Session> {
        self.session.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn config(&self) -> MutexGuard<'_, Config> {
        self.config.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn settings(&self) -> Settings {
        (*self.session().world.settings).clone()
    }

    fn options(&self) -> keymap::Options {
        loading::keymap_options(&self.settings(), platform_name)
    }

    fn effects(self: &Arc<Self>, effects: Vec<SessionEffect>) -> Vec<Effect> {
        //carries out timers and notifications here and hands the rest to the app
        effects
            .into_iter()
            .filter_map(|effect| match effect {
                SessionEffect::Hide => Some(Effect::Hide),
                SessionEffect::Quit => Some(Effect::Quit),
                SessionEffect::Copy(text) => Some(Effect::Copy { text }),
                SessionEffect::Paste => Some(Effect::Paste),
                SessionEffect::Preferences => Some(Effect::Preferences),
                SessionEffect::Output(title, arguments) => Some(Effect::Output { title, arguments, directory: self.paths.home.to_string_lossy().into_owned() }),
                SessionEffect::Notify(summary, body) => {
                    self.listener.notify(summary, body);
                    None
                }
                SessionEffect::Timer(generation, delay) => {
                    let launcher = self.clone();
                    std::thread::spawn(move || {
                        std::thread::sleep(Duration::from_millis(delay));
                        launcher.session().timeout(generation);
                        launcher.listener.changed();
                    });
                    None
                }
            })
            .collect()
    }

    fn load(self: &Arc<Self>, kind: Kind) {
        //loads a part of the world on its own thread and searches again with it
        let launcher = self.clone();
        std::thread::spawn(move || {
            let world = launcher.session().world.clone();
            let part = loading::load(kind, &world);
            if let Part::Index(_, folders) = &part {
                let watching = Arc::downgrade(&launcher);
                let watcher = watch::folders(folders, false, move || {
                    if let Some(launcher) = watching.upgrade() {
                        launcher.load(Kind::Index);
                    }
                });
                launcher.watchers.lock().map(|mut watchers| watchers.extend(watcher)).ok();
            }
            let effects = {
                let mut session = launcher.session();
                let world = loading::apply(session.world.clone(), part);
                session.set_world(world)
            };
            launcher.effects(effects);
            launcher.listener.changed();
        });
    }

    fn read_keymap(&self) {
        let (keymap, warnings) = loading::read_keymap(&self.paths, &self.options());
        if !warnings.is_empty() {
            self.listener.notify(copy::KEYMAP_UNREADABLE.to_string(), warnings.iter().map(|warning| warning.to_string()).collect::<Vec<_>>().join("\n"));
        }
        self.config().keymap = keymap;
        self.listener.hotkeys_changed();
    }
}

#[uniffi::export]
impl Launcher {
    #[uniffi::constructor]
    pub fn new(listener: Arc<dyn Listener>) -> Arc<Self> {
        let paths = wasilah_desktop::paths::paths();
        let settings = loading::read_settings(&paths).unwrap_or_else(|problem| {
            listener.notify(copy::SETTINGS_MISTAKE.to_string(), copy::fill(copy::SETTINGS_DEFAULT, "problem", &problem));
            Settings::default()
        });
        let world = loading::initial(paths.clone(), settings);
        let launcher = Arc::new_cyclic(|weak: &std::sync::Weak<Launcher>| {
            let delivering = weak.clone();
            let deliver: session::Deliver = Arc::new(move |generation, items| {
                if let Some(launcher) = delivering.upgrade() {
                    launcher.session().deliver(generation, items);
                    launcher.listener.changed();
                }
            });
            Launcher {
                session: Arc::new(Mutex::new(Session::new(world, deliver))),
                config: Mutex::new(Config { keymap: Keymap::default(), settings_text: files::read(&paths.settings()).unwrap_or_default(), keymap_text: files::read(&paths.keymap()).unwrap_or_default() }),
                listener: listener.clone(),
                paths: paths.clone(),
                watchers: Mutex::new(vec![]),
            }
        });
        let notifying = listener.clone();
        wasilah_desktop::system::set_notifier(move |summary, body| notifying.notify(summary.to_string(), body.to_string()));
        launcher.read_keymap();
        let changed = Arc::downgrade(&launcher);
        let folders: Vec<_> = watch::file_folders(&paths.settings()).into_iter().chain(watch::file_folders(&paths.keymap())).collect();
        let config = watch::folders(&folders, false, move || {
            if let Some(launcher) = changed.upgrade() {
                launcher.reload_config();
            }
        });
        let reloading = |kind: Kind| {
            let changed = Arc::downgrade(&launcher);
            move || {
                if let Some(launcher) = changed.upgrade() {
                    launcher.load(kind);
                }
            }
        };
        let path = watch::folders(&system::executable_folders(), false, reloading(Kind::Executables));
        let store = watch::folders(&[indexing::password_store(&paths.home)], true, reloading(Kind::Passwords));
        launcher.watchers.lock().map(|mut watchers| watchers.extend([config, path, store].into_iter().flatten())).ok();
        KINDS.iter().for_each(|kind| launcher.load(*kind));
        let refreshing = Arc::downgrade(&launcher);
        std::thread::spawn(move || {
            //applications have no change signal here, so they are read again every five minutes, and the file index on its own schedule
            let mut minutes = 0u64;
            while let Some(launcher) = refreshing.upgrade() {
                drop(launcher);
                std::thread::sleep(Duration::from_secs(60));
                minutes += 1;
                let Some(launcher) = refreshing.upgrade() else { break };
                if minutes.is_multiple_of(5) {
                    [Kind::Apps, Kind::Bookmarks].iter().for_each(|kind| launcher.load(*kind));
                }
                if minutes.is_multiple_of(launcher.settings().file_index.rescan_minutes.max(1)) {
                    launcher.load(Kind::Index);
                }
            }
        });
        launcher
    }

    pub fn view(&self) -> View {
        let session = self.session();
        let view = session.view();
        let settings = &session.world.settings;
        let offsets = utf16_offsets(&view.typed);
        let at = |index: usize| offsets[index.min(offsets.len() - 1)];
        View {
            cursor: at(view.cursor),
            selection: Span { start: at(view.selection.start), end: at(view.selection.end) },
            typed: view.typed,
            placeholder: view.placeholder,
            field: view.field.map(row),
            rows: view.rows.map(|rows| rows.into_iter().map(row).collect()),
            status: view.status,
            footer: view.footer,
            extended_info: settings.extended_info,
            auto_show_list: settings.auto_show_list,
            animation: settings.animation,
            theme: settings.theme.clone(),
            cursor_blink: settings.cursor_blink,
        }
    }

    pub fn key(self: Arc<Self>, event: KeyEvent) -> Vec<Effect> {
        //runs the shortcut the key press is bound to, or types its character
        let press = keys::press(keys::CURRENT, &event);
        let action = self.config().keymap.action(&press).map(String::from);
        let effects = match (action, keys::typed(keys::CURRENT, &event)) {
            (Some(action), _) => self.session().run(&action),
            (None, Some(c)) => self.session().type_text(&c.to_string()),
            (None, None) => vec![],
        };
        self.effects(effects)
    }

    pub fn handles(&self, event: KeyEvent) -> bool {
        //whether a key press is one of the launcher's shortcuts or types a character
        let press = keys::press(keys::CURRENT, &event);
        self.config().keymap.action(&press).is_some() || keys::typed(keys::CURRENT, &event).is_some()
    }

    pub fn type_text(self: Arc<Self>, text: String) -> Vec<Effect> {
        let effects = self.session().type_text(&text);
        self.effects(effects)
    }

    pub fn edited(self: Arc<Self>, text: String, anchor: u32, cursor: u32) -> Vec<Effect> {
        //takes the text field's text, selection, and cursor after the mouse or its menu changed them, with positions in UTF-16 units
        let (anchor, cursor) = (char_index(&text, anchor), char_index(&text, cursor));
        let effects = self.session().edited(text, anchor, cursor);
        self.effects(effects)
    }

    pub fn click(self: Arc<Self>, row: u32) -> Vec<Effect> {
        let effects = self.session().click(row as usize);
        self.effects(effects)
    }

    pub fn reset(&self) {
        self.session().reset();
    }

    pub fn copied(&self, text: String) {
        //adds text copied anywhere to the clipboard history
        let mut session = self.session();
        session.world.clipboard = Arc::new(with_copied(&session.world.clipboard, &text));
    }

    pub fn hotkeys(&self) -> Vec<Hotkey> {
        self.config().keymap.combos("activate").map(|combo| keys::hotkey(keys::CURRENT, combo)).collect()
    }

    pub fn hotkey_names(&self) -> Vec<String> {
        let options = self.options();
        self.config().keymap.combos("activate").map(|combo| format_combo(combo, &options)).collect()
    }

    pub fn position(&self, x: i32, y: i32, width: i32, height: i32, window_width: i32, window_height: i32) -> Point {
        //where the window's top left corner goes on a monitor, all in the same units
        let settings = self.settings();
        let length = |text: &str| parse_length(text).unwrap_or(Length::Percent(50.0));
        let (x, y) = place(&settings.position_anchor, length(&settings.position_x), length(&settings.position_y), Rect { x, y, width, height }, (window_width, window_height));
        Point { x, y }
    }

    pub fn reload_config(self: Arc<Self>) {
        //applies a saved change to the settings or keymap file; a file that fails to parse changes nothing
        let settings_text = files::read(&self.paths.settings()).unwrap_or_default();
        let keymap_text = files::read(&self.paths.keymap()).unwrap_or_default();
        let before = self.settings();
        let (settings_changed, keymap_changed) = {
            let mut config = self.config();
            let changed = (settings_text != config.settings_text, keymap_text != config.keymap_text);
            config.settings_text = settings_text.clone();
            config.keymap_text = keymap_text;
            changed
        };
        if settings_changed {
            match settings::parse(&settings_text) {
                Ok(settings) => {
                    let effects = {
                        let mut session = self.session();
                        let world = loading::with_settings(session.world.clone(), settings);
                        session.set_world(world)
                    };
                    self.effects(effects);
                }
                Err(problem) => self.listener.notify(copy::SETTINGS_MISTAKE.to_string(), copy::fill(copy::SETTINGS_KEPT, "problem", &problem)),
            }
        }
        let after = self.settings();
        if after.file_index != before.file_index {
            self.load(Kind::Index);
        }
        if after.directory_home_only != before.directory_home_only {
            self.load(Kind::Recent);
        }
        if keymap_changed || (after.keymap_defaults, after.keymap_case_sensitive, after.keymap_separator) != (before.keymap_defaults, before.keymap_case_sensitive, before.keymap_separator) {
            self.read_keymap();
        }
        self.listener.changed();
    }

    pub fn setting(&self, key: String) -> Option<SettingValue> {
        settings::get(&loading::settings_text(&self.paths), &key).map(setting_value)
    }

    pub fn set_setting(self: Arc<Self>, key: String, value: SettingValue) -> Option<String> {
        //writes one setting at once, returning a description of the problem when it fails
        let problem = loading::save_setting(&self.paths, &key, &setting(value)).err();
        self.reload_config();
        problem
    }

    pub fn settings_path(&self) -> String {
        self.paths.settings().to_string_lossy().into_owned()
    }

    pub fn keymap_path(&self) -> String {
        self.paths.keymap().to_string_lossy().into_owned()
    }

    pub fn open_settings_file(&self) -> Option<String> {
        let world = self.session().world.clone();
        actions::open_file(&self.paths.settings(), None, &world).err().map(|error| files::message(&error))
    }

    pub fn shortcuts(&self) -> Vec<ShortcutRow> {
        let options = self.options();
        let config = self.config();
        platform_actions(cfg!(target_os = "macos"), cfg!(windows)).map(|action| ShortcutRow { action: action.name.to_string(), label: action.label.to_string(), combos: config.keymap.combos(action.name).map(|combo| format_combo(combo, &options)).collect() }).collect()
    }

    pub fn shortcut_for(&self, event: KeyEvent) -> Option<String> {
        //how a recorded key press would be written, or None for a press with no key
        keys::combo(&keys::press(keys::CURRENT, &event)).map(|combo| format_combo(&combo, &self.options()))
    }

    pub fn rebind(self: Arc<Self>, action: String, old: Option<String>, new: Option<KeyEvent>) -> Option<String> {
        //moves one of an action's keys, or removes it when new is None
        let options = self.options();
        let old = old.and_then(|text| parse_combo(&text, &options).ok());
        let new = new.and_then(|event| keys::combo(&keys::press(keys::CURRENT, &event)));
        let problem = loading::rebind(&self.paths, &options, &action, old.as_ref(), new.as_ref()).err();
        self.reload_config();
        problem
    }

    pub fn plugins(&self) -> Vec<PluginInfo> {
        let (settings, unavailable) = {
            let session = self.session();
            (session.world.settings.clone(), session.world.unavailable.clone())
        };
        PLUGINS
            .iter()
            .map(|plugin| {
                let missing = plugin.program.filter(|_| unavailable.contains(&plugin.id));
                PluginInfo {
                    id: plugin.id.to_string(),
                    name: plugin.name.to_string(),
                    description: plugin.description.to_string(),
                    icon: plugin.icon.to_string(),
                    enabled: !settings.disabled_plugins.iter().any(|id| id == plugin.id),
                    missing: missing.map(String::from),
                    unavailable: unavailable.contains(&plugin.id),
                    settings: plugin.settings.iter().map(|key| PluginSetting { key: key.to_string(), label: setting_label(key).to_string() }).collect(),
                }
            })
            .collect()
    }

    pub fn set_plugin_enabled(self: Arc<Self>, id: String, enabled: bool) -> Option<String> {
        let others: Vec<String> = self.settings().disabled_plugins.into_iter().filter(|known| *known != id).collect();
        let disabled = if enabled { others } else { others.into_iter().chain([id]).collect() };
        self.set_setting("disabled-plugins".to_string(), SettingValue::List { values: disabled })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn positions_convert_between_utf16_units_and_characters() {
        assert_eq!(char_index("a😀b", 3), 2);
        assert_eq!(char_index("a😀b", 2), 1);
        assert_eq!(char_index("a😀b", 9), 3);
        assert_eq!(char_index("", 0), 0);
    }

    #[test]
    fn spans_count_utf16_units() {
        assert_eq!(utf16_spans("a😀bc", &[1..2, 2..4]), vec![Span { start: 1, end: 3 }, Span { start: 3, end: 5 }]);
        assert_eq!(utf16_spans("", &[0..0]), vec![Span { start: 0, end: 0 }]);
    }
}
