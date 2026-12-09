use std::os::unix::fs::MetadataExt;
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::time::Duration;

//inode, size, and modification time in seconds and nanoseconds
pub type Stamp = (u64, u64, i64, i64);

#[derive(Clone, Debug)]
pub struct Executable {
    pub path: PathBuf,
    pub started_as: Stamp,
}

pub fn stamp(path: &std::path::Path) -> Option<Stamp> {
    std::fs::metadata(path).ok().filter(|metadata| metadata.is_file() && metadata.mode() & 0o111 != 0 && metadata.size() > 0).map(|metadata| (metadata.ino(), metadata.size(), metadata.mtime(), metadata.mtime_nsec()))
}

pub fn executable() -> Option<Executable> {
    //the file this program was started from: the AppImage when it runs from one, since its own binary sits in a read-only mount
    let path = std::env::var_os("APPIMAGE").map(PathBuf::from).or_else(|| std::env::current_exe().ok())?;
    stamp(&path).map(|started_as| Executable { path, started_as })
}

pub fn runs(path: &std::path::Path) -> bool {
    //whether the new file starts and answers --version
    path.to_str().and_then(|program| wasilah_desktop::process::output(program, &["--version"], "", &[], Duration::from_secs(5))).is_some_and(|version| version.starts_with("wasilah"))
}

pub fn restart(path: &std::path::Path, show: bool) -> std::io::Error {
    //replaces this process with the new file, started shown or hidden; returns only when that fails
    crate::instance::close();
    std::process::Command::new(path).arg(if show { "--show" } else { "--no-show" }).exec()
}
