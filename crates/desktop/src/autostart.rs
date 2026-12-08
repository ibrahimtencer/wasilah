use std::path::{Path, PathBuf};

use crate::files;
use crate::paths::Paths;

pub fn file(paths: &Paths) -> PathBuf {
    paths.config.parent().unwrap_or(&paths.home).join("autostart/wasilah.desktop")
}

pub fn enabled(paths: &Paths) -> bool {
    file(paths).exists()
}

pub fn set(paths: &Paths, on: bool, program: &Path) -> std::io::Result<()> {
    //startup on login is on when the autostart entry exists; the entry starts the launcher hidden
    if on {
        files::write(&file(paths), &format!("[Desktop Entry]\nType=Application\nName=Wasilah\nComment=Keyboard launcher\nExec=\"{}\" --no-show\nIcon=system-search\nX-GNOME-Autostart-enabled=true\n", program.display()))
    } else if enabled(paths) {
        std::fs::remove_file(file(paths))
    } else {
        Ok(())
    }
}
