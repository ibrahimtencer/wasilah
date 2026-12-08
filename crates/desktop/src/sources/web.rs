use std::path::Path;

use wasilah_core::matching::{Kind, Match};
use wasilah_core::query::{Location, location};

use super::files::file_item;
use super::{Query, plain};
use crate::item::{Item, Target};
use crate::paths::expand_home;
use crate::settings::Settings;
use crate::world::{SearchEngine, World};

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

fn encoded(text: &str) -> String {
    text.bytes().map(|byte| if byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte) { (byte as char).to_string() } else { format!("%{byte:02X}") }).collect()
}

pub fn search(query: &Query, world: &World) -> Vec<Item> {
    let text = query.text.trim();
    world.engines.iter().enumerate().map(|(place, engine)| plain("web-search", format!("search:{}", engine.name), format!("Search {}", engine.name), &format!("Searches for {text}"), "system-search", 60u32.saturating_sub(place as u32), Target::Url(engine.template.replace("{searchTerms}", &encoded(text))))).collect()
}

fn described(text: &str) -> Option<SearchEngine> {
    //reads the name and the HTML search URL out of an OpenSearch description
    let name = text.split_once("<ShortName>")?.1.split_once("</ShortName>")?.0.trim();
    let attribute = |tag: &str, name: &str| tag.split_once(&format!("{name}=\"")).and_then(|(_, rest)| rest.split_once('"')).map(|(value, _)| value.replace("&amp;", "&"));
    let template = text.split("<Url ").skip(1).filter_map(|rest| rest.split_once('>').map(|(tag, _)| tag)).find(|tag| attribute(tag, "type").is_none_or(|kind| kind == "text/html")).and_then(|tag| attribute(tag, "template"))?;
    Some(SearchEngine { name: name.to_string(), template })
}

pub fn engines(settings: &Settings, home: &Path) -> Vec<SearchEngine> {
    let built_in = [("DuckDuckGo", "https://duckduckgo.com/?q={searchTerms}"), ("Google", "https://www.google.com/search?q={searchTerms}"), ("Google Maps", "https://www.google.com/maps/search/{searchTerms}")];
    let internal = built_in.iter().filter(|_| settings.opensearch_use_internal).map(|(name, template)| SearchEngine { name: name.to_string(), template: template.to_string() });
    internal.chain(settings.opensearch_search_engines.iter().filter_map(|file| described(&std::fs::read_to_string(expand_home(file, home)).ok()?))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opensearch_descriptions() {
        let text = "<OpenSearchDescription><ShortName> Wiki </ShortName><Url type=\"application/x-suggestions+json\" template=\"https://w.example/s?q={searchTerms}\"/><Url type=\"text/html\" template=\"https://w.example/?a=1&amp;q={searchTerms}\"/></OpenSearchDescription>";
        assert_eq!(described(text), Some(SearchEngine { name: "Wiki".into(), template: "https://w.example/?a=1&q={searchTerms}".into() }));
        assert_eq!(described("<x/>"), None);
        assert_eq!(encoded("a b&c/é"), "a%20b%26c%2F%C3%A9");
    }
}
