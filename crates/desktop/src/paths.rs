use std::env;
use std::path::PathBuf;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Paths {
    pub home: PathBuf,
    pub config: PathBuf,
    pub data: PathBuf,
    pub state: PathBuf,
}

impl Paths {
    pub fn settings(&self) -> PathBuf {
        self.config.join("wasilah.toml")
    }

    pub fn keymap(&self) -> PathBuf {
        self.config.join("wasilah_keymap.conf")
    }

    pub fn snippets(&self) -> PathBuf {
        self.config.join("snippets")
    }

    pub fn usage(&self) -> PathBuf {
        self.data.join("usage.json")
    }

    pub fn learned(&self) -> PathBuf {
        self.data.join("abbreviations.json")
    }

    pub fn state_file(&self) -> PathBuf {
        self.state.join("state.json")
    }
}

fn absolute(variable: &str) -> Option<PathBuf> {
    env::var_os(variable).map(PathBuf::from).filter(|path| path.is_absolute())
}

pub fn home() -> PathBuf {
    absolute(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).unwrap_or_else(|| PathBuf::from("/"))
}

#[cfg(all(unix, not(target_os = "macos")))]
pub fn paths() -> Paths {
    let home = home();
    let base = |variable: &str, fallback: &str| absolute(variable).unwrap_or_else(|| home.join(fallback)).join("wasilah");
    Paths { config: base("XDG_CONFIG_HOME", ".config"), data: base("XDG_DATA_HOME", ".local/share"), state: base("XDG_STATE_HOME", ".local/state"), home }
}

#[cfg(target_os = "macos")]
pub fn paths() -> Paths {
    let home = home();
    let folder = home.join("Library/Application Support/wasilah");
    Paths { config: folder.clone(), data: folder.clone(), state: folder, home }
}

#[cfg(windows)]
pub fn paths() -> Paths {
    let home = home();
    let local = absolute("LOCALAPPDATA").unwrap_or_else(|| home.join("AppData\\Local")).join("wasilah");
    Paths { config: absolute("APPDATA").unwrap_or_else(|| home.join("AppData\\Roaming")).join("wasilah"), data: local.clone(), state: local, home }
}

pub fn expand_home(text: &str, home: &std::path::Path) -> PathBuf {
    //a leading ~ means the home folder; ~user is left alone
    match text.strip_prefix('~') {
        Some("") => home.to_path_buf(),
        Some(rest) if rest.starts_with(['/', std::path::MAIN_SEPARATOR]) => home.join(&rest[1..]),
        _ => PathBuf::from(text),
    }
}
