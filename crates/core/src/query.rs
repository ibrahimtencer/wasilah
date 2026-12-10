#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Location {
    Path(String),
    Url(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Moment {
    Date,
    Time,
    DateTime,
    Utc,
    Unix,
}

const OPERATORS: [char; 6] = ['+', '-', '*', '/', '^', '%'];

pub fn forced(query: &str) -> Option<&str> {
    //the expression after a leading equals sign, which asks for the calculator alone
    query.trim_start().strip_prefix('=')
}

pub fn arithmetic(query: &str) -> Option<String> {
    //returns the expression to evaluate when the query looks like arithmetic or starts with an equals sign, without a dangling operator and with parentheses closed
    let text = forced(query).unwrap_or(query);
    let allowed = |c: char| c.is_ascii_digit() || c.is_whitespace() || OPERATORS.contains(&c) || "().,".contains(c);
    let complete = text.trim_end_matches(|c: char| c.is_whitespace() || OPERATORS.contains(&c) || c == '(');
    let open = complete.matches('(').count().checked_sub(complete.matches(')').count())?;
    let computes = text.trim_start().trim_start_matches(['-', '+', '(']).contains(|c: char| OPERATORS.contains(&c) || c == '(');
    let looks = text.chars().all(allowed) && computes && complete.contains(|c: char| c.is_ascii_digit());
    (looks || forced(query).is_some() && !complete.trim().is_empty()).then(|| format!("{complete}{}", ")".repeat(open)))
}

fn digits(text: &str) -> &str {
    text.trim_start_matches(|c: char| c.is_ascii_digit())
}

fn numbered<'a>(rest: &'a str, marks: &[char]) -> &'a str {
    //skips one of the marks followed by a number, when both are there
    rest.strip_prefix(marks).map(digits).filter(|after| after.len() + 1 < rest.len()).unwrap_or(rest)
}

fn one_roll(text: &str) -> bool {
    //reads rolldice notation: [Nx][M]dS[*K][+B|-B][sD], where S may be %
    let counted = digits(text);
    let text = match counted.strip_prefix('x') {
        Some(rest) if counted.len() < text.len() => rest,
        _ => text,
    };
    digits(text).strip_prefix('d').is_some_and(|sides| {
        let after_sides = sides.strip_prefix('%').unwrap_or(digits(sides));
        after_sides.len() < sides.len() && numbered(numbered(numbered(after_sides, &['*']), &['+', '-']), &['s']).is_empty()
    })
}

pub fn dice(query: &str) -> bool {
    let rolls: Vec<&str> = query.split_whitespace().collect();
    !rolls.is_empty() && rolls.iter().all(|roll| one_roll(&roll.to_lowercase()))
}

pub fn temperature(query: &str) -> Option<String> {
    //rewrites a conversion between C, F, and K, such as 100 C to f or 100F in C, into degrees, which qalc would otherwise read as coulombs and farads
    let degrees = |unit: &str| match unit.trim_start_matches('\u{b0}').to_lowercase().as_str() {
        "c" => Some("\u{b0}C"),
        "f" => Some("\u{b0}F"),
        "k" => Some("K"),
        _ => None,
    };
    let text = query.trim();
    let rest = text.trim_start_matches(|c: char| c.is_ascii_digit() || "+-.,".contains(c));
    let amount = &text[..text.len() - rest.len()];
    match rest.split_whitespace().collect::<Vec<_>>().as_slice() {
        [from, word @ ("to" | "in" | "->"), to] if amount.contains(|c: char| c.is_ascii_digit()) => Some(format!("{amount} {} {word} {}", degrees(from)?, degrees(to)?)),
        _ => None,
    }
}

pub fn timestamp(query: &str) -> Option<i64> {
    //a 9 to 11 digit number reads as Unix seconds
    let text = query.trim();
    ((9..=11).contains(&text.len()) && text.bytes().all(|byte| byte.is_ascii_digit())).then(|| text.parse().ok()).flatten()
}

pub fn moments(query: &str) -> Vec<Moment> {
    //the date and time items a query asks for, by the start of a keyword
    let typed = query.trim().to_lowercase();
    let words: [(&str, &[Moment]); 9] = [
        ("date", &[Moment::Date, Moment::DateTime]),
        ("today", &[Moment::Date]),
        ("now", &[Moment::DateTime, Moment::Unix]),
        ("time", &[Moment::Time, Moment::DateTime, Moment::Utc]),
        ("clock", &[Moment::Time]),
        ("utc", &[Moment::Utc]),
        ("unix", &[Moment::Unix]),
        ("epoch", &[Moment::Unix]),
        ("timestamp", &[Moment::Unix]),
    ];
    words.iter().filter(|(word, _)| typed.len() >= 2 && word.starts_with(&typed)).flat_map(|(_, found)| found.iter().copied()).fold(Vec::new(), |mut all, moment| {
        if !all.contains(&moment) {
            all.push(moment);
        }
        all
    })
}

const DOMAINS: [&str; 62] = [
    "com", "org", "net", "edu", "gov", "mil", "int", "io", "dev", "app", "ai", "co", "me", "tv", "info", "biz", "xyz", "online", "site", "tech", "cloud", "blog", "wiki", "uk", "de", "fr", "es", "it", "nl", "be", "ch", "at", "se", "no", "fi", "dk", "pl", "cz", "pt", "gr", "ie", "ru", "ua", "tr", "il", "sa", "ae", "eg", "in", "pk", "cn", "jp", "kr", "sg", "au", "nz", "ca", "us", "mx", "br", "ar", "za",
];

fn percent_decoded(text: &str) -> String {
    let bytes = text.as_bytes();
    let hex = |at: usize| bytes.get(at).and_then(|byte| (*byte as char).to_digit(16));
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        match (bytes[at], hex(at + 1), hex(at + 2)) {
            (b'%', Some(high), Some(low)) => {
                decoded.push((high * 16 + low) as u8);
                at += 3;
            }
            (byte, _, _) => {
                decoded.push(byte);
                at += 1;
            }
        }
    }
    String::from_utf8_lossy(&decoded).into_owned()
}

fn unescaped(text: &str) -> String {
    //removes shell backslash escapes
    let mut chars = text.chars();
    std::iter::from_fn(|| chars.next().map(|c| if c == '\\' { chars.next().unwrap_or('\\') } else { c })).collect()
}

fn expanded(path: &str, home: &str) -> Option<String> {
    //accepts an absolute path or one under ~, but not ~user
    match path.strip_prefix('~') {
        Some(rest) if rest.is_empty() || rest.starts_with('/') => Some(format!("{home}{rest}")),
        Some(_) => None,
        None => path.starts_with('/').then(|| path.to_string()),
    }
}

fn web_address(text: &str) -> Option<String> {
    let lower = text.to_lowercase();
    let host = lower.split(['/', '?', '#']).next().unwrap_or("");
    let (name, port) = host.split_once(':').unwrap_or((host, ""));
    let labels: Vec<&str> = name.split('.').collect();
    let plain = labels.iter().all(|label| !label.is_empty() && label.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')) && port.chars().all(|c| c.is_ascii_digit());
    let scheme = lower.split_once("://").filter(|(scheme, rest)| !rest.is_empty() && scheme.starts_with(|c: char| c.is_ascii_lowercase()) && scheme.chars().all(|c| c.is_ascii_alphanumeric() || "+.-".contains(c)));
    if text.contains(char::is_whitespace) {
        None
    } else if scheme.is_some() {
        Some(text.to_string())
    } else if plain && name == "localhost" {
        Some(format!("http://{text}"))
    } else if plain && labels.len() >= 2 && (labels[0] == "www" || DOMAINS.contains(&labels[labels.len() - 1])) {
        Some(format!("https://{text}"))
    } else {
        None
    }
}

pub fn location(query: &str, home: &str) -> Option<Location> {
    //reads a file location or a web address out of the query
    let text = query.trim();
    let quoted = ['"', '\''].iter().find_map(|quote| text.strip_prefix(*quote).and_then(|rest| rest.strip_suffix(*quote)));
    match (quoted, text.strip_prefix("file://")) {
        (Some(inner), _) => expanded(inner, home).map(Location::Path),
        (None, Some(rest)) => expanded(&percent_decoded(rest.strip_prefix("localhost").unwrap_or(rest)), home).map(Location::Path),
        _ => expanded(&unescaped(text), home).map(Location::Path).or_else(|| web_address(text).map(Location::Url)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arithmetic_needs_something_to_compute() {
        assert_eq!(arithmetic("2+2"), Some("2+2".into()));
        assert_eq!(arithmetic("2 * (3 + 4"), Some("2 * (3 + 4)".into()));
        assert_eq!(arithmetic("12 /"), Some("12".into()));
        assert_eq!(arithmetic("(1+2)*"), Some("(1+2)".into()));
        assert_eq!(arithmetic("2^10 % 7"), Some("2^10 % 7".into()));
        assert_eq!(arithmetic("-5"), None);
        assert_eq!(arithmetic("42"), None);
        assert_eq!(arithmetic("1700000000"), None);
        assert_eq!(arithmetic("2+x"), None);
        assert_eq!(arithmetic("+"), None);
        assert_eq!(arithmetic("1)+2"), None);
    }

    #[test]
    fn a_leading_equals_sign_forces_arithmetic() {
        assert_eq!(arithmetic("=42"), Some("42".into()));
        assert_eq!(arithmetic(" = -5"), Some(" -5".into()));
        assert_eq!(arithmetic("=sqrt(2"), Some("sqrt(2)".into()));
        assert_eq!(arithmetic("=2+"), Some("2".into()));
        assert_eq!(arithmetic("="), None);
        assert_eq!(arithmetic("= +"), None);
        assert_eq!(arithmetic("2=2"), None);
    }

    #[test]
    fn dice_notation() {
        assert!(dice("3d6+2"));
        assert!(dice("6x5d7*2+4s3"));
        assert!(dice("d20"));
        assert!(dice("2D% 1d6"));
        assert!(!dice("3d"));
        assert!(!dice("d"));
        assert!(!dice("3d6+"));
        assert!(!dice("x3d6"));
        assert!(!dice("date"));
        assert!(!dice(""));
    }

    #[test]
    fn temperature_letters_become_degrees() {
        assert_eq!(temperature("100 C to F"), Some("100 \u{b0}C to \u{b0}F".into()));
        assert_eq!(temperature("-40f in c"), Some("-40 \u{b0}F in \u{b0}C".into()));
        assert_eq!(temperature("300 K to \u{b0}C"), Some("300 K to \u{b0}C".into()));
        assert_eq!(temperature("5 C to mC"), None);
        assert_eq!(temperature("C to F"), None);
        assert_eq!(temperature("100 C"), None);
    }

    #[test]
    fn timestamps_have_nine_to_eleven_digits() {
        assert_eq!(timestamp("1700000000"), Some(1700000000));
        assert_eq!(timestamp("12345678"), None);
        assert_eq!(timestamp("123456789012"), None);
        assert_eq!(timestamp("17000x0000"), None);
    }

    #[test]
    fn date_words() {
        assert_eq!(moments("today"), vec![Moment::Date]);
        assert_eq!(moments("Ti"), vec![Moment::Time, Moment::DateTime, Moment::Utc, Moment::Unix]);
        assert_eq!(moments("epoch"), vec![Moment::Unix]);
        assert_eq!(moments("t"), vec![]);
        assert_eq!(moments("dates"), vec![]);
    }

    #[test]
    fn file_locations() {
        let path = |query: &str| location(query, "/home/sam");
        assert_eq!(path("~/notes.txt"), Some(Location::Path("/home/sam/notes.txt".into())));
        assert_eq!(path("~"), Some(Location::Path("/home/sam".into())));
        assert_eq!(path("/etc/hosts"), Some(Location::Path("/etc/hosts".into())));
        assert_eq!(path("\"/tmp/a b.pdf\""), Some(Location::Path("/tmp/a b.pdf".into())));
        assert_eq!(path("'~/a b'"), Some(Location::Path("/home/sam/a b".into())));
        assert_eq!(path("/tmp/a\\ b.pdf"), Some(Location::Path("/tmp/a b.pdf".into())));
        assert_eq!(path("file:///tmp/a%20b.pdf"), Some(Location::Path("/tmp/a b.pdf".into())));
        assert_eq!(path("~sam/notes.txt"), None);
        assert_eq!(path("notes.txt"), None);
    }

    #[test]
    fn web_addresses() {
        let url = |query: &str| location(query, "/home/sam");
        assert_eq!(url("https://example.org/a?b"), Some(Location::Url("https://example.org/a?b".into())));
        assert_eq!(url("www.example.zz"), Some(Location::Url("https://www.example.zz".into())));
        assert_eq!(url("localhost:3000/x"), Some(Location::Url("http://localhost:3000/x".into())));
        assert_eq!(url("localhost"), Some(Location::Url("http://localhost".into())));
        assert_eq!(url("github.com"), Some(Location::Url("https://github.com".into())));
        assert_eq!(url("GitHub.com/rust-lang"), Some(Location::Url("https://GitHub.com/rust-lang".into())));
        assert_eq!(url("report.txt"), None);
        assert_eq!(url("3.5"), None);
        assert_eq!(url("two words.com"), None);
        assert_eq!(url("com"), None);
    }
}
