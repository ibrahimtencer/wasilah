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

pub fn snippets(query: &Query, world: &World) -> Vec<Item> {
    //matches a snippet by its name, or else by its contents
    let files = std::fs::read_dir(world.paths.snippets()).into_iter().flatten().flatten().map(|entry| entry.path()).filter(|path| path.extension().map_or(true, |extension| extension == "txt") && path.is_file() && !path.file_name().is_some_and(|name| name.to_string_lossy().starts_with('.')));
    let found = files.filter_map(|path| {
        let name = path.file_stem()?.to_string_lossy().into_owned();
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
}
