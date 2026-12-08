use std::collections::HashMap;
use std::path::Path;

use serde::{Deserialize, Serialize};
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

pub fn as_core(used: &Used) -> usage::Use {
    usage::Use { score: used.score, updated: used.updated }
}
