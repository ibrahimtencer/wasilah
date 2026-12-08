use std::path::Path;

use wasilah_core::describe::{file_line, folder_line};
use wasilah_core::matching::{Match, match_name};

use super::{Query, best, rank};
use crate::item::{Icon, Item, Target};
use crate::world::{Indexed, World};

pub fn file_item(plugin: &'static str, path: &Path, folder: bool, found: Match, penalty: u32, query: &Query, world: &World) -> Item {
    let home = world.paths.home.to_string_lossy();
    let shown = path.to_string_lossy();
    let id = format!("file:{shown}");
    Item {
        rank: rank(&found, penalty, &id, query, world),
        id,
        title: path.file_name().map_or_else(|| shown.to_string(), |name| name.to_string_lossy().into_owned()),
        ranges: found.ranges,
        detail: if folder { folder_line(&shown, &home) } else { file_line(&shown, &home, 70) },
        icon: if folder { Icon::Name("folder".to_string()) } else { Icon::ForFile(path.to_path_buf()) },
        plugin,
        target: Target::File(path.to_path_buf()),
    }
}

fn matching<'a>(plugin: &'static str, entries: impl Iterator<Item = &'a Indexed>, penalty: u32, query: &Query, world: &World) -> Vec<Item> {
    best(entries.filter_map(|entry| match_name(query.text, &entry.name, &query.options).map(|found| file_item(plugin, &entry.path, entry.folder, found, penalty, query, world))).collect(), 60)
}

pub fn directories(query: &Query, world: &World) -> Vec<Item> {
    best(world.folders.iter().filter_map(|folder| match_name(query.text, &folder.file_name()?.to_string_lossy(), &query.options).map(|found| file_item("directories", folder, true, found, 0, query, world))).collect(), 60)
}

pub fn index(query: &Query, world: &World) -> Vec<Item> {
    matching("file-index", world.index.iter(), 10, query, world)
}

fn listing(folder: &Path, world: &World) -> Vec<Indexed> {
    //a folder's direct children, read again only when the folder was modified
    let modified = std::fs::metadata(folder).and_then(|metadata| metadata.modified()).ok();
    let cached = world.listings.lock().ok().and_then(|listings| listings.get(folder).filter(|(at, _)| Some(*at) == modified).map(|(_, entries)| entries.clone()));
    cached.unwrap_or_else(|| {
        let entries: Vec<Indexed> = std::fs::read_dir(folder).into_iter().flatten().flatten().filter_map(|entry| Some(Indexed { name: entry.file_name().into_string().ok().filter(|name| !name.starts_with('.'))?, folder: entry.file_type().ok()?.is_dir(), path: entry.path() })).collect();
        if let (Some(modified), Ok(mut listings)) = (modified, world.listings.lock()) {
            listings.insert(folder.to_path_buf(), (modified, entries.clone()));
        }
        entries
    })
}

pub fn recent(query: &Query, world: &World) -> Vec<Item> {
    let entries: Vec<Indexed> = world.recent_folders.iter().flat_map(|folder| listing(folder, world)).collect();
    matching("recent-folders", entries.iter(), 15, query, world)
}
