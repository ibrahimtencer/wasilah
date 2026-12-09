use std::collections::HashMap;
use std::sync::Arc;

use wasilah_core::matching::Options;
use wasilah_core::usage::learned_boost;

use crate::item::Item;
use crate::sources::{Query, SOURCES, Source, symbols};
use crate::store::learned_for;
use crate::world::World;

const SHOWN: usize = 200;

fn query<'a>(text: &'a str, world: &World, now: i64) -> Query<'a> {
    Query { text, options: Options { fuzzy: world.settings.fuzzy_matching, initials: world.settings.initial_matching }, now }
}

fn runs(source: &Source, query: &Query, world: &World) -> bool {
    //a leading colon asks for emoji and symbols alone, and a leading equals sign for the calculator and qalc alone
    let only: Option<&[&str]> = symbols::wanted(query.text).map(|_| &["symbols"][..]).or_else(|| wasilah_core::query::forced(query.text).map(|_| &["calculator", "units"][..]));
    !query.text.trim().is_empty() && world.enabled(source.plugin) && only.map_or(source.plugin != "symbols", |plugins| plugins.contains(&source.plugin))
}

pub fn merge(shown: Vec<Item>, added: Vec<Item>) -> Vec<Item> {
    //joins two result lists, keeping the higher ranked of two items with one id, best first
    let mut all: Vec<Item> = shown.into_iter().chain(added).collect();
    all.sort_by(|a, b| b.rank.cmp(&a.rank).then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase())).then_with(|| a.id.cmp(&b.id)));
    let mut seen = std::collections::HashSet::new();
    all.retain(|item| seen.insert(item.id.clone()));
    all.truncate(SHOWN);
    all
}

fn boosted(items: Vec<Item>, learned: &HashMap<String, f64>) -> Vec<Item> {
    //raises items the user picked before for this query or a longer one
    items.into_iter().map(|item| Item { rank: item.rank + learned.get(&item.id).map_or(0, |total| learned_boost(*total)), ..item }).collect()
}

pub fn fast(text: &str, world: &World, now: i64) -> Vec<Item> {
    //the results of every source that answers at once
    let query = query(text, world, now);
    let learned = learned_for(&world.learned, text, now);
    SOURCES.iter().filter(|source| source.slow.is_none() && runs(source, &query, world)).map(|source| boosted((source.find)(&query, world), &learned)).fold(Vec::new(), merge)
}

pub fn slow(text: &str, world: &World, now: i64, deliver: impl Fn(Vec<Item>) + Send + Clone + 'static) -> usize {
    //starts each slow source that takes this query on its own thread and returns how many started; each delivers once
    let query = query(text, world, now);
    let started: Vec<&Source> = SOURCES.iter().filter(|source| runs(source, &query, world) && source.slow.is_some_and(|accepts| accepts(&query, world))).collect();
    let learned = Arc::new(learned_for(&world.learned, text, now));
    started.iter().for_each(|source| {
        let (find, text, world, options, deliver, learned) = (source.find, text.to_string(), world.clone(), query.options, deliver.clone(), learned.clone());
        std::thread::spawn(move || deliver(boosted(find(&Query { text: &text, options, now }, &world), &learned)));
    });
    started.len()
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::apps::AppEntry;
    use crate::item::Target;
    use crate::settings::Settings;
    use crate::store::{State, Used};

    fn app(id: &str, name: &str, exec: &str, keywords: &[&str], visible: bool) -> AppEntry {
        AppEntry { id: id.into(), name: name.into(), exec: exec.into(), keywords: keywords.iter().map(|keyword| keyword.to_string()).collect(), comment: format!("About {name}"), visible, ..AppEntry::default() }
    }

    fn world() -> World {
        World {
            apps: Arc::new(vec![app("firefox.desktop", "Firefox", "firefox %u", &["browser"], true), app("files.desktop", "Files", "nautilus", &[], true), app("fm.desktop", "Files Manager", "fm", &[], true), app("gimp.desktop", "GNU Image Manipulation Program", "gimp", &[], true), app("htop.desktop", "Process Viewer", "htop", &[], false)]),
            executables: Arc::new(["firefox", "htop", "ls", "rm"].iter().map(|name| name.to_string()).collect()),
            state: Arc::new(State { queries: vec![], commands: vec!["ls -la /tmp".into()] }),
            ..World::default()
        }
    }

    fn titles(text: &str, world: &World) -> Vec<String> {
        fast(text, world, 0).into_iter().map(|item| item.title).collect()
    }

    #[test]
    fn applications_match_names_keywords_and_initials() {
        assert_eq!(titles("browser", &world()), vec!["Firefox"]);
        assert_eq!(titles("gi", &world())[0], "GNU Image Manipulation Program");
        assert_eq!(titles("  ", &world()), Vec::<String>::new());
        assert_eq!(fast("", &world(), 0), vec![]);
    }

    #[test]
    fn usage_cannot_beat_an_exact_title() {
        let popular = World { usage: Arc::new([("app:fm.desktop".to_string(), Used { score: 1000.0, updated: 0 })].into()), ..world() };
        assert_eq!(titles("files", &popular)[..2], ["Files", "Files Manager"]);
        assert_eq!(titles("fil", &popular)[..2], ["Files Manager", "Files"]);
    }

    #[test]
    fn a_pick_under_a_query_beats_an_exact_title_for_that_query_and_shorter_ones() {
        let picked = World { learned: Arc::new(crate::store::learned_with(Default::default(), "files", "app:fm.desktop", 0)), ..world() };
        assert_eq!(titles("files", &picked)[..2], ["Files Manager", "Files"]);
        assert_eq!(titles("fi", &picked)[0], "Files Manager");
        assert_eq!(titles("files", &world())[0], "Files");
    }

    #[test]
    fn commands_borrow_hidden_entries_and_leave_visible_ones() {
        let found = fast("htop", &world(), 0);
        assert_eq!((found[0].title.as_str(), found[0].detail.as_str(), &found[0].target), ("Process Viewer", "About Process Viewer", &Target::Command("htop".into())));
        assert!(fast("firefox", &world(), 0).iter().all(|item| item.plugin != "commands"));
        assert_eq!(titles("ls -la", &world()), vec!["ls -la", "ls -la /tmp"]);
        assert!(fast("rm -rf x", &world(), 0).iter().all(|item| item.plugin != "commands"));
        assert!(fast("rm", &world(), 0).iter().all(|item| item.plugin != "commands"));
    }

    #[test]
    fn a_leading_colon_searches_emoji_and_symbols_alone() {
        assert!(fast(":fi", &world(), 0).iter().all(|item| item.plugin == "symbols"));
        assert!(fast("fi", &world(), 0).iter().all(|item| item.plugin != "symbols"));
    }

    #[test]
    fn a_leading_equals_sign_runs_the_calculator_alone() {
        assert_eq!(fast("=files", &world(), 0), vec![]);
        assert_eq!(slow("=42", &world(), 0, |_| ()), 1);
        assert_eq!(slow("42", &world(), 0, |_| ()), 0);
        assert_eq!(slow("=pi+3", &World { unavailable: Arc::new(vec!["units"]), ..world() }, 0, |_| ()), 1);
    }

    #[test]
    fn disabled_and_unavailable_plugins_contribute_nothing() {
        let off = World { settings: Arc::new(Settings { disabled_plugins: vec!["applications".into()], ..Settings::default() }), unavailable: Arc::new(vec!["commands"]), ..world() };
        assert_eq!(titles("firefox", &off), Vec::<String>::new());
    }

    #[test]
    fn merging_keeps_the_better_of_two_items_with_one_id() {
        let found = fast("files", &world(), 0);
        let lower: Vec<Item> = found.iter().map(|item| Item { rank: 1, ..item.clone() }).collect();
        assert_eq!(merge(lower, found.clone()), found);
    }
}
