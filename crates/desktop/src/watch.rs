use std::path::PathBuf;

use notify::{RecursiveMode, Watcher};

pub fn folders(folders: &[PathBuf], recursive: bool, changed: impl Fn() + Send + 'static) -> Option<notify::RecommendedWatcher> {
    //calls back on any change inside the folders; watching lasts as long as the returned value
    let mut watcher = notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
        if event.is_ok_and(|event| !event.kind.is_access()) {
            changed();
        }
    })
    .ok()?;
    let mode = if recursive { RecursiveMode::Recursive } else { RecursiveMode::NonRecursive };
    folders.iter().for_each(|folder| {
        let _ = watcher.watch(folder, mode);
    });
    Some(watcher)
}

pub fn file_folders(file: &std::path::Path) -> Vec<PathBuf> {
    //the folders to watch for a file that may be a symlink: the link's folder and its target's folder
    let own = file.parent().map(PathBuf::from);
    let target = std::fs::canonicalize(file).ok().and_then(|target| target.parent().map(PathBuf::from));
    own.into_iter().chain(target).fold(Vec::new(), |mut all, folder| {
        if !all.contains(&folder) {
            all.push(folder);
        }
        all
    })
}
