use std::path::{Path, PathBuf};

use wasilah_core::matching::{match_name, match_text};

use super::{Query, best, plain, rank};
use crate::item::{Item, Target};
use crate::world::World;

pub const CLIPBOARD_LIMIT: usize = 50;
pub const CLIPBOARD_LONGEST: usize = 10_000;

pub fn with_copied(history: &[String], text: &str) -> Vec<String> {
    //puts a copied text first, dropping an older copy of it; an empty or very long text is not kept
    if text.trim().is_empty() || text.chars().count() > CLIPBOARD_LONGEST {
        history.to_vec()
    } else {
        std::iter::once(text.to_string()).chain(history.iter().filter(|kept| kept.as_str() != text).cloned()).take(CLIPBOARD_LIMIT).collect()
    }
}

pub fn clipboard(query: &Query, world: &World) -> Vec<Item> {
    let found = world.clipboard.iter().enumerate().filter_map(|(place, text)| {
        let found = match_text(query.text, text)?;
        let title: String = text.lines().find(|line| !line.trim().is_empty()).unwrap_or_default().trim().chars().take(80).collect();
        let ranges = match_text(query.text, &title).map(|found| found.ranges).unwrap_or_default();
        Some(Item { ranges, ..plain("clipboard", format!("clipboard:{place}"), title, "Copies this text again", "edit-paste", found.score().saturating_sub(150 + place as u32), Target::Text(text.clone())) })
    });
    best(found.collect(), 20)
}

fn snippet_files(folder: &Path, depth: usize) -> Vec<PathBuf> {
    //lists .txt and extensionless files under a folder and its subfolders, skipping hidden ones; the depth limit guards against symlink loops
    let paths = std::fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.path()).filter(|path| !path.file_name().is_some_and(|name| name.to_string_lossy().starts_with('.')));
    paths.flat_map(|path| match path.is_dir() {
        true if depth > 0 => snippet_files(&path, depth - 1),
        _ if path.is_file() && path.extension().map_or(true, |extension| extension == "txt") => vec![path],
        _ => vec![],
    }).collect()
}

pub fn snippets(query: &Query, world: &World) -> Vec<Item> {
    //matches a snippet by its path within the snippets folder, or else by its contents
    let root = world.paths.snippets();
    let found = snippet_files(&root, 8).into_iter().filter_map(|path| {
        let name = path.strip_prefix(&root).ok()?.with_extension("").components().map(|part| part.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/");
        let id = format!("snippet:{name}");
        let named = match_name(query.text, &name, &query.options);
        let (found, penalty) = named.clone().map(|found| (found, 10)).or_else(|| match_text(query.text, &std::fs::read_to_string(&path).ok()?).map(|found| (found, 150)))?;
        Some(Item { ranges: named.map(|found| found.ranges).unwrap_or_default(), ..plain("snippets", id.clone(), name, "Copies this snippet", "text-x-generic", rank(&found, penalty, &id, query, world), Target::Snippet(path)) })
    });
    best(found.collect(), 20)
}

pub fn passwords(query: &Query, world: &World) -> Vec<Item> {
    let found = world.passwords.iter().filter_map(|name| {
        let found = match_name(query.text, name, &query.options)?;
        let id = format!("pass:{name}");
        Some(Item { ranges: found.ranges.clone(), ..plain("pass", id.clone(), name.clone(), "Copies this password", "dialog-password", rank(&found, 20, &id, query, world), Target::Password(name.clone())) })
    });
    best(found.collect(), 30)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clipboard_history_keeps_the_newest_fifty_without_repeats() {
        let history: Vec<String> = (0..CLIPBOARD_LIMIT).map(|number| number.to_string()).collect();
        let added = with_copied(&history, "new");
        assert_eq!((added.len(), added[0].as_str(), added[1].as_str()), (CLIPBOARD_LIMIT, "new", "0"));
        assert_eq!(with_copied(&added, "3")[..2], ["3".to_string(), "new".to_string()]);
        assert_eq!(with_copied(&added, &"x".repeat(CLIPBOARD_LONGEST + 1)), added);
        assert_eq!(with_copied(&added, "  "), added);
    }

    #[test]
    fn snippet_files_include_txt_and_extensionless_files_in_subfolders_but_not_hidden_ones() {
        let root = std::env::temp_dir().join(format!("wasilah-snippets-{}", std::process::id()));
        ["work", ".hidden"].iter().for_each(|folder| std::fs::create_dir_all(root.join(folder)).unwrap());
        ["a.txt", "b", "c.md", ".d", "work/e", ".hidden/f.txt"].iter().for_each(|file| std::fs::write(root.join(file), "x").unwrap());
        let mut found: Vec<PathBuf> = snippet_files(&root, 8).into_iter().map(|path| path.strip_prefix(&root).unwrap().to_path_buf()).collect();
        found.sort();
        std::fs::remove_dir_all(&root).unwrap();
        assert_eq!(found, ["a.txt", "b", "work/e"].map(PathBuf::from));
    }
}
