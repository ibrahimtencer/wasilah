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
