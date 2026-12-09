use std::sync::OnceLock;

use wasilah_core::matching::match_name;

use super::{Query, best, plain, rank};
use crate::item::{Item, Target};
use crate::world::World;

struct Symbol {
    glyph: String,
    name: String,
    //GitHub shortcodes for emoji, the code point for other symbols
    detail: String,
    //other names that match, such as shortcodes
    aliases: Vec<String>,
    emoji: bool,
}

//arrows, math, currency, punctuation, Greek letters, box drawing, shapes, and the like; emoji among them are left to the emoji list
const SYMBOL_RANGES: [std::ops::RangeInclusive<u32>; 14] = [0xA1..=0xBF, 0xD7..=0xD7, 0xF7..=0xF7, 0x391..=0x3C9, 0x2010..=0x2027, 0x2030..=0x205E, 0x2070..=0x218B, 0x2190..=0x23FF, 0x2460..=0x24FF, 0x2500..=0x27FF, 0x2900..=0x2BFF, 0x2E00..=0x2E5D, 0x1D400..=0x1D7FF, 0x1F800..=0x1F8FF];

fn symbols() -> &'static [Symbol] {
    static SYMBOLS: OnceLock<Vec<Symbol>> = OnceLock::new();
    SYMBOLS.get_or_init(|| {
        let emoji = emojis::iter().map(|found| {
            let shortcodes: Vec<String> = found.shortcodes().map(String::from).collect();
            Symbol { glyph: found.as_str().to_string(), name: found.name().to_string(), detail: shortcodes.iter().map(|code| format!(":{code}:")).collect::<Vec<_>>().join(" "), aliases: shortcodes, emoji: true }
        });
        let others = SYMBOL_RANGES.iter().cloned().flatten().filter_map(char::from_u32).filter(|c| emojis::get(&c.to_string()).is_none()).filter_map(|c| {
            let name = unicode_names2::name(c)?.to_string().to_lowercase();
            Some(Symbol { glyph: c.to_string(), name, detail: format!("U+{:04X}", c as u32), aliases: vec![], emoji: false })
        });
        emoji.chain(others).collect()
    })
}

pub fn wanted(text: &str) -> Option<&str> {
    //the search after a leading colon, which asks for emoji and symbols only
    text.trim_start().strip_prefix(':')
}

pub fn find(query: &Query, world: &World) -> Vec<Item> {
    let text = wanted(query.text).unwrap_or_default();
    let found = symbols().iter().filter_map(|symbol| {
        let titled = match_name(text, &symbol.name, &query.options);
        let found = std::iter::once(titled.clone()).chain(symbol.aliases.iter().map(|alias| match_name(text, alias, &query.options))).flatten().max_by_key(|found| found.score())?;
        let id = format!("symbol:{}", symbol.glyph);
        //the title starts with the glyph and a space, so the name's highlights move over by that much
        let shift = symbol.glyph.chars().count() + 1;
        let ranges = titled.map(|titled| titled.ranges.iter().map(|range| range.start + shift..range.end + shift).collect()).unwrap_or_default();
        let icon = if symbol.emoji { "face-smile" } else { "accessories-character-map" };
        Some(Item { ranges, ..plain("symbols", id.clone(), format!("{} {}", symbol.glyph, symbol.name), &symbol.detail, icon, rank(&found, if symbol.emoji { 0 } else { 5 }, &id, query, world), Target::Character(symbol.glyph.clone())) })
    });
    best(found.collect(), 50)
}

#[cfg(test)]
mod tests {
    use wasilah_core::matching::Options;

    use super::*;

    fn titles(text: &str) -> Vec<String> {
        let query = Query { text, options: Options { fuzzy: true, initials: true }, now: 0 };
        find(&query, &World::default()).into_iter().map(|item| item.title).collect()
    }

    #[test]
    fn emoji_match_by_name_and_shortcode_and_symbols_by_unicode_name() {
        assert_eq!(titles(":fire")[0], "🔥 fire");
        assert!(titles(":thumbsup").contains(&"👍 thumbs up".to_string()));
        assert_eq!(titles(":rightwards arrow")[0], "→ rightwards arrow");
        assert_eq!(titles(": euro sign")[0], "€ euro sign");
        assert!(titles(":black sun").iter().all(|title| !title.starts_with("☀ ")));
    }

    #[test]
    fn only_a_leading_colon_asks_for_symbols() {
        assert_eq!(wanted("  :fire"), Some("fire"));
        assert_eq!(wanted("fire:"), None);
        assert_eq!(titles(":"), Vec::<String>::new());
    }

    #[test]
    fn highlights_skip_the_glyph() {
        let query = Query { text: ":fire", options: Options { fuzzy: true, initials: true }, now: 0 };
        assert_eq!(find(&query, &World::default())[0].ranges, vec![2..6]);
    }
}
