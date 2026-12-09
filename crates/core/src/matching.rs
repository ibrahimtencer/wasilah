use std::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Fuzzy,
    Substring,
    Initials,
    WordStart,
    Prefix,
    Exact,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Match {
    pub kind: Kind,
    //0 to 50, separating matches of one kind
    pub quality: u32,
    //character positions in the matched text, for highlighting
    pub ranges: Vec<Range<usize>>,
}

impl Match {
    pub fn score(&self) -> u32 {
        self.quality
            + match self.kind {
                Kind::Exact => 1000,
                Kind::Prefix => 700,
                Kind::WordStart => 600,
                Kind::Initials => 500,
                Kind::Substring => 400,
                Kind::Fuzzy => 300,
            }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Options {
    pub fuzzy: bool,
    pub initials: bool,
}

fn fold(c: char) -> char {
    //lowercases, strips accents from Latin letters, and turns underscores into spaces
    match c.to_lowercase().next().unwrap_or(c) {
        '_' => ' ',
        'à'..='å' | 'ā' | 'ă' | 'ą' => 'a',
        'ç' | 'ć' | 'ĉ' | 'ċ' | 'č' => 'c',
        'ď' | 'đ' => 'd',
        'è'..='ë' | 'ē' | 'ĕ' | 'ė' | 'ę' | 'ě' => 'e',
        'ĝ' | 'ğ' | 'ġ' | 'ģ' => 'g',
        'ĥ' | 'ħ' => 'h',
        'ì'..='ï' | 'ĩ' | 'ī' | 'ĭ' | 'į' | 'ı' => 'i',
        'ĵ' => 'j',
        'ķ' => 'k',
        'ĺ' | 'ļ' | 'ľ' | 'ŀ' | 'ł' => 'l',
        'ñ' | 'ń' | 'ņ' | 'ň' => 'n',
        'ò'..='ö' | 'ø' | 'ō' | 'ŏ' | 'ő' => 'o',
        'ŕ' | 'ŗ' | 'ř' => 'r',
        'ś' | 'ŝ' | 'ş' | 'š' => 's',
        'ţ' | 'ť' | 'ŧ' => 't',
        'ù'..='ü' | 'ũ' | 'ū' | 'ŭ' | 'ů' | 'ű' | 'ų' => 'u',
        'ŵ' => 'w',
        'ý' | 'ÿ' | 'ŷ' => 'y',
        'ź' | 'ż' | 'ž' => 'z',
        other => other,
    }
}

fn combining(c: char) -> bool {
    ('\u{300}'..='\u{36f}').contains(&c)
}

struct Folded {
    chars: Vec<char>,
    //the position in the original text of each folded character
    origin: Vec<usize>,
    //positions in chars where a word begins, including a capital after a lowercase letter
    starts: Vec<usize>,
}

fn folded(text: &str) -> Folded {
    let original: Vec<char> = text.chars().collect();
    let origin: Vec<usize> = (0..original.len()).filter(|&index| !combining(original[index])).collect();
    let chars: Vec<char> = origin.iter().map(|&index| fold(original[index])).collect();
    let starts = (0..chars.len()).filter(|&index| chars[index].is_alphanumeric() && (index == 0 || !chars[index - 1].is_alphanumeric() || (original[origin[index]].is_uppercase() && original[origin[index - 1]].is_lowercase()))).collect();
    Folded { chars, origin, starts }
}

fn fold_query(query: &str) -> Vec<char> {
    let chars: Vec<char> = query.chars().filter(|c| !combining(*c)).map(fold).collect();
    chars.split(|c| c.is_whitespace()).filter(|word| !word.is_empty()).collect::<Vec<_>>().join(&' ')
}

pub fn normalized(query: &str) -> String {
    //the query as matching sees it: case and accents folded, words separated by single spaces
    fold_query(query).into_iter().collect()
}

fn ranges(name: &Folded, positions: impl IntoIterator<Item = usize>) -> Vec<Range<usize>> {
    //merges neighboring positions and maps them back to the original text
    positions.into_iter().map(|position| name.origin[position]).fold(Vec::new(), |mut merged: Vec<Range<usize>>, position| {
        match merged.last_mut() {
            Some(last) if last.end == position => last.end += 1,
            _ => merged.push(position..position + 1),
        }
        merged
    })
}

fn subsequence(chars: &[char], query: &[char]) -> bool {
    let mut rest = chars.iter();
    query.iter().all(|wanted| rest.any(|c| c == wanted))
}

fn fuzzy_positions(name: &Folded, query: &[char]) -> Option<Vec<usize>> {
    //for each query character, prefers continuing a run, then a word start, then the next occurrence
    query.iter().enumerate().try_fold(Vec::new(), |mut found: Vec<usize>, (index, wanted)| {
        let from = found.last().map_or(0, |last| last + 1);
        let fits = |at: usize| at < name.chars.len() && name.chars[at] == *wanted && subsequence(&name.chars[at + 1..], &query[index + 1..]);
        let pick = Some(from).filter(|&at| !found.is_empty() && fits(at)).or_else(|| name.starts.iter().copied().find(|&start| start >= from && fits(start))).or_else(|| (from..name.chars.len()).find(|&at| fits(at)))?;
        found.push(pick);
        Some(found)
    })
}

fn word_prefixes(name: &Folded, query: &[char]) -> Option<Vec<usize>> {
    //each query word begins a later word of the name
    query.split(|c| *c == ' ').try_fold(Vec::new(), |mut found: Vec<usize>, word| {
        let from = found.last().map_or(0, |last| last + 1);
        let start = name.starts.iter().copied().find(|&start| start >= from && name.chars[start..].starts_with(word))?;
        found.extend(start..start + word.len());
        Some(found)
    })
}

pub fn match_name(query: &str, name: &str, options: &Options) -> Option<Match> {
    let name = folded(name);
    let query = fold_query(query);
    let (length, typed) = (name.chars.len(), query.len());
    let share = |part: usize, whole: usize| (50 * part / whole.max(1)) as u32;
    let found = |kind, quality, positions: Vec<usize>| Some(Match { kind, quality, ranges: ranges(&name, positions) });
    let initials: Vec<char> = name.starts.iter().map(|&start| name.chars[start]).collect();
    let spaceless: Vec<char> = query.iter().copied().filter(|c| *c != ' ').collect();
    if query.is_empty() || length == 0 {
        None
    } else if name.chars == query {
        found(Kind::Exact, 50, (0..length).collect())
    } else if name.chars.starts_with(&query) {
        found(Kind::Prefix, share(typed, length), (0..typed).collect())
    } else if let Some(&start) = name.starts.iter().find(|&&start| name.chars[start..].starts_with(&query)) {
        found(Kind::WordStart, share(typed, length), (start..start + typed).collect())
    } else if let Some(positions) = word_prefixes(&name, &query) {
        found(Kind::WordStart, share(typed, length).saturating_sub(5), positions)
    } else if let Some(first) = (options.initials && typed >= 2 && typed == spaceless.len()).then(|| initials.windows(typed).position(|window| window == query)).flatten() {
        found(Kind::Initials, share(typed, initials.len()).saturating_sub(if first > 0 { 10 } else { 0 }), (first..first + typed).map(|index| name.starts[index]).collect())
    } else if let Some(positions) = options.fuzzy.then(|| fuzzy_positions(&name, &spaceless)).flatten() {
        let runs = 1 + positions.windows(2).filter(|pair| pair[1] != pair[0] + 1).count();
        let spread = positions[positions.len() - 1] + 1 - positions[0] - positions.len();
        let at_starts = positions.iter().filter(|position| name.starts.contains(position)).count();
        found(Kind::Fuzzy, (50 + 4 * at_starts).saturating_sub(6 * (runs - 1) + spread / 2).min(50) as u32, positions)
    } else {
        None
    }
}

pub fn match_text(query: &str, text: &str) -> Option<Match> {
    //finds the query as a substring, for sources that search free text
    let text = folded(text);
    let query = fold_query(query);
    let start = (!query.is_empty()).then(|| text.chars.windows(query.len()).position(|window| window == query)).flatten()?;
    let kind = match start {
        _ if text.chars.len() == query.len() => Kind::Exact,
        0 => Kind::Prefix,
        _ if text.starts.contains(&start) => Kind::WordStart,
        _ => Kind::Substring,
    };
    Some(Match { kind, quality: (50 * query.len() / text.chars.len().max(1)) as u32, ranges: ranges(&text, start..start + query.len()) })
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: Options = Options { fuzzy: true, initials: true };
    const PLAIN: Options = Options { fuzzy: false, initials: false };

    fn kind(query: &str, name: &str) -> Option<Kind> {
        match_name(query, name, &ALL).map(|found| found.kind)
    }

    #[test]
    fn ignores_case_and_accents() {
        assert_eq!(kind("cafe", "Café"), Some(Kind::Exact));
        assert_eq!(kind("CAFÉ", "cafe\u{301} noir"), Some(Kind::Prefix));
        assert_eq!(match_name("noir", "cafe\u{301} noir", &ALL).unwrap().ranges, vec![6..10]);
    }

    #[test]
    fn normalized_queries_fold_case_accents_and_spacing() {
        assert_eq!(normalized("  Café_au   LAIT "), "cafe au lait");
    }

    #[test]
    fn underscores_separate_words() {
        assert_eq!(kind("rep", "my_report"), Some(Kind::WordStart));
        assert_eq!(kind("mr", "my_report"), Some(Kind::Initials));
        assert_eq!(kind("my report", "my_report"), Some(Kind::Exact));
    }

    #[test]
    fn kinds_of_match() {
        assert_eq!(kind("firefox", "Firefox"), Some(Kind::Exact));
        assert_eq!(kind("fire", "Firefox"), Some(Kind::Prefix));
        assert_eq!(kind("image", "GNU Image Manipulation Program"), Some(Kind::WordStart));
        assert_eq!(kind("gi", "GNU Image Manipulation Program"), Some(Kind::Initials));
        assert_eq!(kind("lo", "LibreOffice"), Some(Kind::Initials));
        assert_eq!(kind("ffx", "Firefox"), Some(Kind::Fuzzy));
        assert_eq!(kind("lib wr", "LibreOffice Writer"), Some(Kind::WordStart));
        assert_eq!(kind("xyz", "Firefox"), None);
    }

    #[test]
    fn settings_turn_initials_and_fuzzy_off() {
        assert_eq!(match_name("ffx", "Firefox", &PLAIN), None);
        assert_eq!(match_name("gi", "GNU Image Manipulation Program", &PLAIN), None);
        assert_eq!(match_name("gi", "GNU Image Manipulation Program", &Options { fuzzy: true, initials: false }).map(|found| found.kind), Some(Kind::Fuzzy));
    }

    #[test]
    fn better_kinds_score_higher() {
        let score = |query: &str, name: &str| match_name(query, name, &ALL).unwrap().score();
        assert!(score("files", "Files") > score("files", "Files Manager"));
        assert!(score("fi", "Firefox") > score("fi", "Open Files"));
        assert!(score("of", "Open Files") > score("of", "Open Tiff"));
        assert!(score("im", "GNU Image Manipulation Program") > score("im", "Firmware"));
        assert!(score("fire", "Fire") > score("fire", "Firefox"));
    }

    #[test]
    fn highlight_ranges() {
        let ranges = |query: &str, name: &str| match_name(query, name, &ALL).unwrap().ranges;
        assert_eq!(ranges("fire", "Firefox"), vec![0..4]);
        assert_eq!(ranges("gi", "GNU Image Manipulation Program"), vec![0..1, 4..5]);
        assert_eq!(ranges("ffx", "Firefox"), vec![0..1, 4..5, 6..7]);
        assert_eq!(ranges("lib wr", "LibreOffice Writer"), vec![0..3, 12..14]);
    }

    #[test]
    fn free_text_uses_substrings() {
        assert_eq!(match_text("ell", "Hello world").map(|found| (found.kind, found.ranges)), Some((Kind::Substring, vec![1..4])));
        assert_eq!(match_text("wor", "Hello world").map(|found| found.kind), Some(Kind::WordStart));
        assert_eq!(match_text("hlo", "Hello world"), None);
        assert_eq!(match_text("", "Hello world"), None);
    }
}
