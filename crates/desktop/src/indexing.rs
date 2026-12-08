use std::collections::VecDeque;
use std::path::{Path, PathBuf};

use crate::paths::expand_home;
use crate::settings::FileIndex;
use crate::world::Indexed;

pub fn glob(pattern: &str, name: &str) -> bool {
    //matches a name against a pattern where * stands for any run of characters and ? for one
    fn fits(pattern: &[char], name: &[char]) -> bool {
        match (pattern.split_first(), name.split_first()) {
            (None, None) => true,
            (Some(('*', rest)), _) => fits(rest, name) || name.split_first().is_some_and(|(_, shorter)| fits(pattern, shorter)),
            (Some(('?', rest)), Some((_, shorter))) => fits(rest, shorter),
            (Some((wanted, rest)), Some((found, shorter))) => wanted == found && fits(rest, shorter),
            _ => false,
        }
    }
    fits(&pattern.chars().collect::<Vec<_>>(), &name.chars().collect::<Vec<_>>())
}

pub fn scan(settings: &FileIndex, home: &Path) -> (Vec<Indexed>, Vec<PathBuf>) {
    //walks the listed folders breadth first and returns the entries with the folders visited, which are the ones to watch
    let mut entries = Vec::new();
    let mut visited = Vec::new();
    let mut waiting: VecDeque<(PathBuf, usize)> = settings.directories.iter().map(|folder| (expand_home(folder, home), 0)).filter(|(folder, _)| folder.is_dir()).collect();
    while let Some((folder, depth)) = waiting.pop_front().filter(|_| entries.len() < settings.max_entries) {
        visited.push(folder.clone());
        for entry in std::fs::read_dir(&folder).into_iter().flatten().flatten() {
            let (Ok(name), Ok(kind)) = (entry.file_name().into_string(), entry.file_type()) else { continue };
            if kind.is_symlink() || (name.starts_with('.') && !settings.include_hidden) || entries.len() >= settings.max_entries {
                continue;
            }
            let excluded = kind.is_dir() && settings.exclude_folders.iter().any(|pattern| glob(pattern, &name));
            if kind.is_dir() && !excluded && depth < settings.max_depth {
                waiting.push_back((entry.path(), depth + 1));
            }
            if !excluded {
                entries.push(Indexed { name, path: entry.path(), folder: kind.is_dir() });
            }
        }
    }
    (entries, visited)
}

pub fn recent_folders(recent: &[PathBuf]) -> Vec<PathBuf> {
    //the folders holding recently used files, most recent first
    recent.iter().filter_map(|file| file.parent().map(Path::to_path_buf)).fold(Vec::new(), |mut folders, folder| {
        if !folders.contains(&folder) {
            folders.push(folder);
        }
        folders
    })
}

pub fn directories(special: &[PathBuf], recent: &[PathBuf], home: &Path, home_only: bool) -> Vec<PathBuf> {
    //the user folders and the recent files' folders with their parents up to home, without repeats
    let climbing = recent_folders(recent).into_iter().flat_map(|folder| folder.ancestors().take_while(|ancestor| if ancestor.starts_with(home) { *ancestor != home } else { ancestor.parent().is_some() }).map(Path::to_path_buf).collect::<Vec<_>>());
    special.iter().cloned().chain(climbing).filter(|folder| !home_only || folder.starts_with(home)).fold(Vec::new(), |mut folders, folder| {
        if !folders.contains(&folder) {
            folders.push(folder);
        }
        folders
    })
}

pub fn password_store(home: &Path) -> PathBuf {
    std::env::var_os("PASSWORD_STORE_DIR").map(PathBuf::from).unwrap_or_else(|| home.join(".password-store"))
}

pub fn passwords(store: &Path) -> Vec<String> {
    //the names of the store's entries, as pass writes them
    fn walk(folder: &Path, store: &Path, names: &mut Vec<String>) {
        for path in std::fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.path()) {
            let hidden = path.file_name().is_some_and(|name| name.to_string_lossy().starts_with('.'));
            if path.is_dir() && !hidden {
                walk(&path, store, names);
            } else if path.extension().is_some_and(|extension| extension == "gpg") {
                names.extend(path.with_extension("").strip_prefix(store).ok().map(|name| name.to_string_lossy().into_owned()));
            }
        }
    }
    let mut names = Vec::new();
    walk(store, store, &mut names);
    names.sort();
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn globs() {
        assert!(glob("node_modules", "node_modules"));
        assert!(glob("*.cache", "pip.cache"));
        assert!(glob("b?ild*", "build-out"));
        assert!(!glob("*.cache", "cache"));
        assert!(!glob("b?ild", "bild"));
    }

    #[test]
    fn directories_climb_to_home() {
        let home = Path::new("/home/sam");
        let recent = [PathBuf::from("/home/sam/a/b/x.txt"), PathBuf::from("/srv/data/y.txt")];
        let special = [PathBuf::from("/home/sam/Documents")];
        assert_eq!(directories(&special, &recent, home, true), vec![PathBuf::from("/home/sam/Documents"), PathBuf::from("/home/sam/a/b"), PathBuf::from("/home/sam/a")]);
        assert_eq!(directories(&special, &recent, home, false).len(), 5);
        assert_eq!(recent_folders(&recent), vec![PathBuf::from("/home/sam/a/b"), PathBuf::from("/srv/data")]);
    }
}

#[cfg(all(test, unix))]
mod scan_tests {
    use super::*;

    #[test]
    fn scanning_honors_depth_hidden_excluded_and_links() {
        let root = std::env::temp_dir().join(format!("wasilah-scan-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        ["a/b/c", "a/skipped", ".hidden"].iter().for_each(|folder| std::fs::create_dir_all(root.join(folder)).unwrap());
        ["top.txt", ".dot", "a/one.txt", "a/b/two.txt", "a/b/c/three.txt", "a/skipped/four.txt"].iter().for_each(|file| std::fs::write(root.join(file), "").unwrap());
        std::os::unix::fs::symlink(root.join("top.txt"), root.join("link.txt")).unwrap();
        let settings = |max_depth, include_hidden| FileIndex { directories: vec![root.to_string_lossy().into_owned()], max_depth, max_entries: 100, include_hidden, exclude_folders: vec!["skip*".into()], rescan_minutes: 30 };
        let names = |settings: &FileIndex| {
            let mut names: Vec<String> = scan(settings, Path::new("/")).0.into_iter().map(|entry| entry.name).collect();
            names.sort();
            names
        };
        assert_eq!(names(&settings(0, false)), vec!["a", "top.txt"]);
        assert_eq!(names(&settings(1, false)), vec!["a", "b", "one.txt", "top.txt"]);
        assert_eq!(names(&settings(9, true)), vec![".dot", ".hidden", "a", "b", "c", "one.txt", "three.txt", "top.txt", "two.txt"]);
        assert_eq!(scan(&FileIndex { max_entries: 2, ..settings(9, true) }, Path::new("/")).0.len(), 2);
        assert_eq!(scan(&settings(1, false), Path::new("/")).1.len(), 2);
        std::fs::remove_dir_all(&root).unwrap();
    }
}
