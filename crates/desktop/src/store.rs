use std::collections::HashMap;
use std::path::Path;

use serde::{Deserialize, Serialize};
use wasilah_core::matching::normalized;
use wasilah_core::{history, usage};

use crate::files;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    pub queries: Vec<String>,
    pub commands: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Used {
    pub score: f64,
    pub updated: i64,
}

pub type Usage = HashMap<String, Used>;

//picks of items by id, under each normalized query they were picked for
pub type Learned = HashMap<String, HashMap<String, Used>>;

pub const LEARNED_LIMIT: usize = 2000;

pub const COMMAND_LIMIT: usize = 100;

fn load<T: Default + for<'a> Deserialize<'a>>(path: &Path) -> T {
    files::read(path).and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default()
}

fn save<T: Serialize>(path: &Path, data: &T) {
    if let Err(error) = serde_json::to_string_pretty(data).map_err(std::io::Error::other).and_then(|text| files::write(path, &text)) {
        eprintln!("wasilah: cannot write {}: {error}", path.display());
    }
}

pub fn load_state(path: &Path) -> State {
    load(path)
}

pub fn load_usage(path: &Path) -> Usage {
    load(path)
}

pub fn with_query(state: State, query: &str, limit: usize, path: &Path) -> State {
    //adds a query to the history and saves when it changed
    let queries = history::push(state.queries.clone(), query, limit);
    let changed = State { queries, ..state.clone() };
    if changed != state {
        save(path, &changed);
    }
    changed
}

pub fn with_command(state: State, command: &str, path: &Path) -> State {
    let changed = State { commands: history::remember(state.commands.clone(), command, COMMAND_LIMIT), ..state };
    save(path, &changed);
    changed
}

pub fn with_use(mut usage: Usage, id: &str, now: i64, path: &Path) -> Usage {
    let used = usage::record(usage.get(id).map(as_core).as_ref(), now);
    usage.insert(id.to_string(), Used { score: used.score, updated: used.updated });
    save(path, &usage);
    usage
}

pub fn load_learned(path: &Path) -> Learned {
    load(path)
}

pub fn learned_with(mut learned: Learned, query: &str, id: &str, now: i64) -> Learned {
    //records a pick under a query, then forgets picks that have decayed away and the least picked queries past the limit
    let key = normalized(query);
    if !key.is_empty() {
        let picks = learned.entry(key).or_default();
        let used = usage::learn(picks.get(id).map(as_core).as_ref(), now);
        picks.insert(id.to_string(), Used { score: used.score, updated: used.updated });
    }
    let strength = |picks: &HashMap<String, Used>| picks.values().map(|used| usage::learned_current(&as_core(used), now)).fold(0.0, f64::max);
    learned.values_mut().for_each(|picks| picks.retain(|_, used| usage::learned_current(&as_core(used), now) >= 0.05));
    learned.retain(|_, picks| !picks.is_empty());
    if learned.len() > LEARNED_LIMIT {
        let mut ranked: Vec<(String, f64)> = learned.iter().map(|(key, picks)| (key.clone(), strength(picks))).collect();
        ranked.sort_by(|a, b| b.1.total_cmp(&a.1));
        ranked.into_iter().skip(LEARNED_LIMIT).for_each(|(key, _)| {
            learned.remove(&key);
        });
    }
    learned
}

pub fn with_learned(learned: Learned, query: &str, id: &str, now: i64, path: &Path) -> Learned {
    let changed = learned_with(learned, query, id, now);
    save(path, &changed);
    changed
}

pub fn learned_for(learned: &Learned, query: &str, now: i64) -> HashMap<String, f64> {
    //each item's decayed picks under queries that begin with this one, so a shorter query finds what a longer one learned
    let key = normalized(query);
    learned.iter().filter(|(learned_key, _)| !key.is_empty() && learned_key.starts_with(&key)).flat_map(|(_, picks)| picks.iter()).fold(HashMap::new(), |mut totals, (id, used)| {
        *totals.entry(id.clone()).or_insert(0.0) += usage::learned_current(&as_core(used), now);
        totals
    })
}

pub fn as_core(used: &Used) -> usage::Use {
    usage::Use { score: used.score, updated: used.updated }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAY: i64 = 86400;

    #[test]
    fn picks_count_under_the_query_and_the_queries_it_begins() {
        let learned = learned_with(learned_with(Learned::new(), " Fil ", "app:files", 0), "fi", "app:firefox", 0);
        let totals = learned_for(&learned, "FI", 0);
        assert_eq!((totals.get("app:files"), totals.get("app:firefox")), (Some(&1.0), Some(&1.0)));
        assert_eq!(learned_for(&learned, "fil", 0).get("app:firefox"), None);
        assert!(learned_for(&learned, " ", 0).is_empty());
        assert!(learned_with(Learned::new(), "", "app:files", 0).is_empty());
    }

    #[test]
    fn decayed_picks_and_the_weakest_queries_past_the_limit_are_forgotten() {
        let old = learned_with(Learned::new(), "old", "app:a", 0);
        assert!(!learned_with(old, "new", "app:b", 200 * DAY).contains_key("old"));
        let full = (0..LEARNED_LIMIT).fold(Learned::new(), |learned, number| learned_with(learned, &format!("q{number}"), "app:a", number as i64));
        let past = learned_with(full, "latest", "app:a", LEARNED_LIMIT as i64);
        assert_eq!(past.len(), LEARNED_LIMIT);
        assert!(past.contains_key("latest") && !past.contains_key("q0"));
    }
}
