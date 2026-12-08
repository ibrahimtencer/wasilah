use wasilah_core::matching::match_name;

use super::{Query, rank};
use crate::apps::command_name;
use crate::item::{Icon, Item, Target};
use crate::world::World;

pub fn find(query: &Query, world: &World) -> Vec<Item> {
    //matches the name first, then the generic name and keywords a little lower, then the command
    world
        .apps
        .iter()
        .filter(|app| app.visible)
        .filter_map(|app| {
            let command = command_name(&app.exec);
            let fields = [(app.name.as_str(), 0, true), (app.generic.as_str(), 30, false), (command.as_str(), 60, false)].into_iter().chain(app.keywords.iter().map(|keyword| (keyword.as_str(), 30, false)));
            let (found, penalty, titled) = fields.filter_map(|(field, penalty, titled)| match_name(query.text, field, &query.options).map(|found| (found, penalty, titled))).max_by_key(|(found, penalty, _)| found.score().saturating_sub(*penalty))?;
            let id = format!("app:{}", app.id);
            Some(Item { rank: rank(&found, penalty, &id, query, world), id, title: app.name.clone(), ranges: if titled { found.ranges } else { vec![] }, detail: app.comment.clone(), icon: Icon::Name(app.icon.clone()), plugin: "applications", target: Target::App(app.id.clone()) })
        })
        .collect()
}
