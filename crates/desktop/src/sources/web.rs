use std::path::Path;

use wasilah_core::matching::{Kind, Match};
use wasilah_core::query::{Location, location};

use super::files::file_item;
use super::{Query, plain};
use crate::item::{Item, Target};
use crate::world::World;

pub fn open_path(query: &Query, world: &World) -> Vec<Item> {
    //offers a typed file location that exists, or a typed web address, as the top result
    match location(query.text, &world.paths.home.to_string_lossy()) {
        Some(Location::Path(path)) => {
            let path = Path::new(&path);
            let whole = Match { kind: Kind::Exact, quality: 50, ranges: vec![] };
            path.exists().then(|| Item { rank: 3000, ..file_item("open-path", path, path.is_dir(), whole, 0, query, world) }).into_iter().collect()
        }
        Some(Location::Url(url)) => vec![plain("open-path", format!("url:{url}"), query.text.trim().to_string(), &url, "web-browser", 2900, Target::Url(url.clone()))],
        None => vec![],
    }
}
