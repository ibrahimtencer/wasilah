use std::path::PathBuf;
use std::sync::Arc;

use wasilah_core::actions::{default_keys, names};
use wasilah_core::keymap::{self, Key, Keymap, Options, Warning};

use crate::apps::AppEntry;
use crate::paths::Paths;
use crate::settings::{self, Settings};
use crate::sources::{bookmarks, web};
use crate::system::{self, SystemAction};
use crate::world::{Bookmark, Indexed, World};
use crate::{files, indexing, plugins, store};

pub fn read_settings(paths: &Paths) -> Result<Settings, String> {
    //reads the settings file, writing it with every default and its comments when it does not exist
    match files::read(&paths.settings()) {
        Some(text) => settings::parse(&text),
        None => {
            if let Err(error) = files::write(&paths.settings(), settings::DEFAULT_FILE) {
                eprintln!("wasilah: cannot write {}: {error}", paths.settings().display());
            }
            Ok(Settings::default())
        }
    }
}

pub fn keymap_options(settings: &Settings, platform_name: fn(&str) -> Option<Key>) -> Options {
    Options { defaults: settings.keymap_defaults, case_sensitive: settings.keymap_case_sensitive, separator: settings.keymap_separator, platform_name, ..Options::default() }
}

pub fn default_key_list() -> Vec<(&'static str, &'static str)> {
    default_keys(cfg!(target_os = "macos"), cfg!(windows))
}

fn platform_keymap_text(mac: bool, windows: bool) -> String {
    //every action with its default keys on a platform, written as a keymap file
    let options = Options { mac, ..Options::default() };
    let (keymap, _) = keymap::load("", &default_keys(mac, windows), &names(), &options);
    keymap::export(&keymap, &names(), &options)
}

pub fn default_keymap_text() -> String {
    platform_keymap_text(cfg!(target_os = "macos"), cfg!(windows))
}

pub fn read_keymap(paths: &Paths, options: &Options) -> (Keymap, Vec<Warning>) {
    keymap::load(&files::read(&paths.keymap()).unwrap_or_default(), &default_key_list(), &names(), options)
}

//a piece of the world that is loaded off the main thread
#[derive(Debug)]
pub enum Part {
    Apps(Vec<AppEntry>),
    Executables(Vec<String>),
    Recent(Vec<PathBuf>),
    //the entries and the folders to watch
    Index(Vec<Indexed>, Vec<PathBuf>),
    Passwords(Vec<String>),
    Bookmarks(Vec<Bookmark>),
    System(Vec<SystemAction>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Apps,
    Executables,
    Recent,
    Index,
    Passwords,
    Bookmarks,
    System,
}

pub const KINDS: [Kind; 7] = [Kind::Apps, Kind::Executables, Kind::Recent, Kind::Index, Kind::Passwords, Kind::Bookmarks, Kind::System];

pub fn load(kind: Kind, world: &World) -> Part {
    let home = &world.paths.home;
    match kind {
        Kind::Apps => Part::Apps(system::applications()),
        Kind::Executables => Part::Executables(system::executables()),
        Kind::Recent => Part::Recent(system::recent_files()),
        Kind::Index => {
            let (entries, folders) = indexing::scan(&world.settings.file_index, home);
            Part::Index(entries, folders)
        }
        Kind::Passwords => Part::Passwords(indexing::passwords(&indexing::password_store(home))),
        Kind::Bookmarks => Part::Bookmarks(bookmarks::load(home, world.paths.config.parent().unwrap_or(home))),
        Kind::System => Part::System(system::system_actions()),
    }
}

pub fn apply(world: World, part: Part) -> World {
    match part {
        Part::Apps(apps) => World { apps: Arc::new(apps), ..world },
        Part::Executables(names) => World { executables: Arc::new(names), ..world },
        Part::Recent(files) => World { folders: Arc::new(indexing::directories(&system::special_folders(), &files, &world.paths.home, world.settings.directory_home_only)), recent_folders: Arc::new(indexing::recent_folders(&files).into_iter().take(40).collect()), ..world },
        Part::Index(entries, _) => World { index: Arc::new(entries), ..world },
        Part::Passwords(names) => World { passwords: Arc::new(names), ..world },
        Part::Bookmarks(bookmarks) => World { bookmarks: Arc::new(bookmarks), ..world },
        Part::System(actions) => World { system: Arc::new(actions), ..world },
    }
}

pub fn with_settings(world: World, settings: Settings) -> World {
    World { engines: Arc::new(web::engines(&settings, &world.paths.home)), settings: Arc::new(settings), ..world }
}

pub fn initial(paths: Paths, settings: Settings) -> World {
    //the parts that load at once; the rest arrive as Parts
    let world = World { usage: Arc::new(store::load_usage(&paths.usage())), state: Arc::new(store::load_state(&paths.state_file())), unavailable: Arc::new(plugins::unavailable()), paths: Arc::new(paths), ..World::default() };
    with_settings(world, settings)
}

pub fn settings_text(paths: &Paths) -> String {
    files::read(&paths.settings()).unwrap_or_else(|| settings::DEFAULT_FILE.to_string())
}

pub fn save_setting(paths: &Paths, key: &str, setting: &settings::Setting) -> Result<(), String> {
    //edits one key of the settings file in place and writes it at once
    let text = settings_text(paths);
    let changed = settings::set(&text, key, setting)?;
    if changed == text { Ok(()) } else { files::write(&paths.settings(), &changed).map_err(|error| files::message(&error)) }
}

pub fn rebind(paths: &Paths, options: &Options, action: &str, old: Option<&keymap::Combo>, new: Option<&keymap::Combo>) -> Result<(), String> {
    //moves one of an action's keys in the keymap file: takes the old key away and gives the new one
    let text = files::read(&paths.keymap()).unwrap_or_default();
    let (defaults, actions) = (default_key_list(), names());
    let without = old.map_or(text.clone(), |old| keymap::unassign(&text, old, &defaults, &actions, options));
    let changed = new.map_or(without.clone(), |new| keymap::assign(&without, new, action, &defaults, &actions, options));
    if changed == text { Ok(()) } else { files::write(&paths.keymap(), &changed).map_err(|error| files::message(&error)) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_keymap_text_reads_back_as_the_defaults() {
        let options = Options::default();
        let (defaults, _) = keymap::load("", &default_key_list(), &names(), &options);
        let (read, warnings) = keymap::load(&default_keymap_text(), &[], &names(), &Options { defaults: false, ..options });
        assert!(warnings.is_empty());
        assert_eq!(read.bindings.len(), defaults.bindings.len());
        assert!(read.bindings.iter().all(|binding| defaults.bindings.contains(binding)));
    }

    #[test]
    fn the_keymap_files_in_the_source_match_the_default_keys() {
        assert_eq!(include_str!("default_keymap_linux.conf"), platform_keymap_text(false, false));
        assert_eq!(include_str!("default_keymap_windows.conf"), platform_keymap_text(false, true));
        assert_eq!(include_str!("default_keymap_macos.conf"), platform_keymap_text(true, false));
    }
}
