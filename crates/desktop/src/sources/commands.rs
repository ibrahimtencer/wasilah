use wasilah_core::matching::{Kind, Match, match_name};

use super::{Query, best, rank};
use crate::apps::command_name;
use crate::item::{Icon, Item, Target};
use crate::world::World;

pub fn refused(line: &str) -> bool {
    //the launcher never runs rm
    line.split_whitespace().next().is_some_and(|program| program.rsplit('/').next() == Some("rm"))
}

fn item(line: &str, found: Match, penalty: u32, query: &Query, world: &World) -> Option<Item> {
    //a command with no arguments borrows a hidden desktop entry's name, and is left out when its entry is visible
    let program = line.split_whitespace().next()?;
    let alone = program.len() == line.trim().len();
    let app = world.apps.iter().find(|app| command_name(&app.exec) == program);
    let id = format!("cmd:{line}");
    (!refused(line) && !(alone && app.is_some_and(|app| app.visible))).then(|| Item {
        rank: rank(&found, penalty, &id, query, world),
        id,
        title: app.filter(|_| alone).map_or(line, |app| &app.name).to_string(),
        ranges: if app.is_some() && alone { vec![] } else { found.ranges },
        detail: app.map(|app| app.comment.clone()).filter(|comment| !comment.is_empty()).unwrap_or_else(|| "Runs this command".to_string()),
        icon: Icon::Name(app.map(|app| app.icon.clone()).filter(|icon| !icon.is_empty()).unwrap_or_else(|| "application-x-executable".to_string())),
        plugin: "commands",
        target: Target::Command(line.to_string()),
    })
}

pub fn find(query: &Query, world: &World) -> Vec<Item> {
    //offers the typed line when its program is on PATH, commands run before, and programs the text begins
    let text = query.text.trim();
    let program = text.split_whitespace().next().unwrap_or_default();
    let bare = program.len() == text.len();
    let exact = Match { kind: Kind::Exact, quality: if bare { 50 } else { 40 }, ranges: vec![0..text.chars().count()] };
    let typed = world.executables.binary_search_by(|name| name.as_str().cmp(program)).ok().and_then(|_| item(text, exact, 0, query, world));
    let remembered = world.state.commands.iter().rev().filter(|line| line.as_str() != text).filter_map(|line| match_name(text, line, &query.options).and_then(|found| item(line, found, 20, query, world)));
    let started = world.executables.iter().filter(|name| bare && text.len() >= 2 && name.starts_with(text) && name.as_str() != text).take(40).filter_map(|name| match_name(text, name, &query.options).and_then(|found| item(name, found, 60, query, world)));
    best(typed.into_iter().chain(remembered).chain(started).collect(), 12)
}
