use wasilah_core::matching::{Match, Options};
use wasilah_core::usage;

use crate::item::{Icon, Item, Target};
use crate::store::as_core;
use crate::world::World;

pub mod applications;
pub mod bookmarks;
pub mod commands;
pub mod files;
pub mod symbols;
pub mod text;
pub mod tools;
pub mod web;

pub struct Query<'a> {
    pub text: &'a str,
    pub options: Options,
    //Unix seconds
    pub now: i64,
}

pub struct Source {
    pub plugin: &'static str,
    pub find: fn(&Query, &World) -> Vec<Item>,
    //slow sources run on worker threads, and only for queries this accepts
    pub slow: Option<fn(&Query, &World) -> bool>,
}

pub const SOURCES: [Source; 16] = [
    Source { plugin: "applications", find: applications::find, slow: None },
    Source { plugin: "commands", find: commands::find, slow: None },
    Source { plugin: "directories", find: files::directories, slow: None },
    Source { plugin: "file-index", find: files::index, slow: None },
    Source { plugin: "recent-folders", find: files::recent, slow: Some(|_, world| !world.recent_folders.is_empty()) },
    Source { plugin: "open-path", find: web::open_path, slow: None },
    Source { plugin: "calculator", find: tools::calculator, slow: Some(tools::is_arithmetic) },
    Source { plugin: "units", find: tools::units, slow: Some(tools::is_conversion) },
    Source { plugin: "date-time", find: tools::date_time, slow: None },
    Source { plugin: "dice", find: tools::dice, slow: Some(|query, _| wasilah_core::query::dice(query.text)) },
    Source { plugin: "clipboard", find: text::clipboard, slow: None },
    Source { plugin: "snippets", find: text::snippets, slow: None },
    Source { plugin: "symbols", find: symbols::find, slow: None },
    Source { plugin: "pass", find: text::passwords, slow: None },
    Source { plugin: "system", find: tools::system, slow: None },
    Source { plugin: "bookmarks", find: bookmarks::find, slow: None },
];

pub fn rank(found: &Match, penalty: u32, id: &str, query: &Query, world: &World) -> u32 {
    usage::rank(found, penalty, world.usage.get(id).map(as_core).as_ref(), query.now)
}

pub fn plain(plugin: &'static str, id: String, title: String, detail: &str, icon: &str, rank: u32, target: Target) -> Item {
    Item { id, title, ranges: vec![], detail: detail.to_string(), icon: Icon::Name(icon.to_string()), rank, plugin, target }
}

pub fn best(mut items: Vec<Item>, limit: usize) -> Vec<Item> {
    //keeps the highest ranked items
    items.sort_by(|a, b| b.rank.cmp(&a.rank).then_with(|| a.title.cmp(&b.title)));
    items.truncate(limit);
    items
}
