pub fn push(mut entries: Vec<String>, query: &str, limit: usize) -> Vec<String> {
    //adds a query unless it repeats the newest one, keeping the newest `limit`
    if !query.is_empty() && entries.last().map(String::as_str) != Some(query) {
        entries.push(query.to_string());
    }
    entries.split_off(entries.len().saturating_sub(limit))
}

pub fn remember(mut entries: Vec<String>, entry: &str, limit: usize) -> Vec<String> {
    //moves the entry to the newest place, keeping the newest `limit`
    entries.retain(|existing| existing != entry);
    push(entries, entry, limit)
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Browse {
    //the entry shown, or None while the user's own text shows
    pub at: Option<usize>,
    pub draft: String,
}

pub fn previous(entries: &[String], browse: &Browse, typed: &str) -> Option<(Browse, String)> {
    //steps to the next older entry, saving what the user had typed on the first step
    let at = match browse.at {
        None => entries.len().checked_sub(1)?,
        Some(at) => at.checked_sub(1)?,
    };
    let draft = if browse.at.is_some() { browse.draft.clone() } else { typed.to_string() };
    Some((Browse { at: Some(at), draft }, entries.get(at)?.clone()))
}

pub fn next(entries: &[String], browse: &Browse) -> Option<(Browse, String)> {
    //steps toward the newest entry and then back to what the user had typed
    let at = browse.at? + 1;
    Some(match entries.get(at) {
        Some(entry) => (Browse { at: Some(at), draft: browse.draft.clone() }, entry.clone()),
        None => (Browse::default(), browse.draft.clone()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(entries: &[&str]) -> Vec<String> {
        entries.iter().map(|entry| entry.to_string()).collect()
    }

    #[test]
    fn pushing_skips_consecutive_duplicates_and_trims() {
        assert_eq!(push(list(&["a", "b"]), "b", 10), list(&["a", "b"]));
        assert_eq!(push(list(&["a", "b"]), "a", 10), list(&["a", "b", "a"]));
        assert_eq!(push(list(&["a", "b"]), "c", 2), list(&["b", "c"]));
        assert_eq!(push(list(&["a"]), "", 10), list(&["a"]));
    }

    #[test]
    fn remembering_moves_an_entry_to_the_end() {
        assert_eq!(remember(list(&["a", "b", "c"]), "a", 10), list(&["b", "c", "a"]));
        assert_eq!(remember(list(&["a", "b", "c"]), "d", 3), list(&["b", "c", "d"]));
    }

    #[test]
    fn browsing_goes_back_and_returns_to_the_draft() {
        let entries = list(&["one", "two"]);
        let (first, shown) = previous(&entries, &Browse::default(), "dra").unwrap();
        assert_eq!(shown, "two");
        let (second, shown) = previous(&entries, &first, "two").unwrap();
        assert_eq!(shown, "one");
        assert_eq!(previous(&entries, &second, "one"), None);
        let (third, shown) = next(&entries, &second).unwrap();
        assert_eq!(shown, "two");
        assert_eq!(next(&entries, &third), Some((Browse::default(), "dra".to_string())));
        assert_eq!(next(&entries, &Browse::default()), None);
        assert_eq!(previous(&[], &Browse::default(), "x"), None);
    }
}
