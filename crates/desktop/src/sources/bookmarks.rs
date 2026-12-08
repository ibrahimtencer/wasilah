use std::path::{Path, PathBuf};

use wasilah_core::matching::{match_name, match_text};

use super::{Query, best, plain, rank};
use crate::item::{Item, Target};
use crate::world::{Bookmark, World};

pub fn find(query: &Query, world: &World) -> Vec<Item> {
    //matches a bookmark by its title, or else by its address
    let found = world.bookmarks.iter().filter_map(|bookmark| {
        let titled = match_name(query.text, &bookmark.title, &query.options);
        let (found, penalty) = titled.clone().map(|found| (found, 40)).or_else(|| match_text(query.text, &bookmark.url).map(|found| (found, 200)))?;
        let id = format!("url:{}", bookmark.url);
        Some(Item { ranges: titled.map(|found| found.ranges).unwrap_or_default(), ..plain("bookmarks", id.clone(), bookmark.title.clone(), &bookmark.url, "user-bookmarks", rank(&found, penalty, &id, query, world), Target::Url(bookmark.url.clone())) })
    });
    best(found.collect(), 40)
}

fn subfolders(folder: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.path()).filter(|path| path.is_dir()).collect()
}

fn firefox(database: &Path) -> Vec<Bookmark> {
    //reads without locking, since a running Firefox holds the database
    let address = format!("file:{}?immutable=1", database.to_string_lossy().replace('?', "%3f").replace('#', "%23"));
    let read = || -> rusqlite::Result<Vec<Bookmark>> {
        let connection = rusqlite::Connection::open_with_flags(address, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_URI)?;
        let mut statement = connection.prepare("SELECT COALESCE(b.title, ''), p.url FROM moz_bookmarks b JOIN moz_places p ON b.fk = p.id WHERE b.type = 1 AND p.url NOT LIKE 'place:%'")?;
        statement.query_map([], |row| Ok(Bookmark { title: row.get(0)?, url: row.get(1)? }))?.collect()
    };
    read().unwrap_or_default()
}

fn chrome(node: &serde_json::Value) -> Vec<Bookmark> {
    let text = |key: &str| node.get(key).and_then(|value| value.as_str()).unwrap_or_default().to_string();
    let own = (text("type") == "url").then(|| Bookmark { title: text("name"), url: text("url") });
    own.into_iter().chain(node.get("children").and_then(|children| children.as_array()).into_iter().flatten().flat_map(chrome)).collect()
}

pub fn load(home: &Path, config: &Path) -> Vec<Bookmark> {
    //every bookmark in the Firefox and Chrome-family profiles, with a missing title replaced by the address
    let from_firefox = subfolders(&home.join(".mozilla/firefox")).into_iter().map(|profile| profile.join("places.sqlite")).filter(|database| database.exists()).flat_map(|database| firefox(&database));
    let browsers = ["google-chrome", "chromium", "BraveSoftware/Brave-Browser", "vivaldi", "microsoft-edge"];
    let from_chrome = browsers.iter().flat_map(|browser| subfolders(&config.join(browser))).map(|profile| profile.join("Bookmarks")).filter_map(|file| serde_json::from_str::<serde_json::Value>(&std::fs::read_to_string(file).ok()?).ok()).flat_map(|document| document.get("roots").and_then(|roots| roots.as_object()).into_iter().flat_map(|roots| roots.values()).flat_map(chrome).collect::<Vec<_>>());
    let mut all: Vec<Bookmark> = from_firefox.chain(from_chrome).map(|bookmark| if bookmark.title.is_empty() { Bookmark { title: bookmark.url.clone(), ..bookmark } } else { bookmark }).collect();
    all.sort_by(|a, b| a.url.cmp(&b.url));
    all.dedup_by(|a, b| a.url == b.url);
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chrome_bookmarks_nest() {
        let document: serde_json::Value = serde_json::from_str(r#"{"type":"folder","children":[{"type":"url","name":"A","url":"https://a.example"},{"type":"folder","children":[{"type":"url","name":"B","url":"https://b.example"}]}]}"#).unwrap();
        assert_eq!(chrome(&document).iter().map(|bookmark| bookmark.title.as_str()).collect::<Vec<_>>(), vec!["A", "B"]);
    }
}
