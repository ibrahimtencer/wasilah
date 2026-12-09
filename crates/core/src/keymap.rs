use std::fmt;
use std::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Side {
    #[default]
    Off,
    Any,
    Left,
    Right,
    Both,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub struct Mods {
    pub ctrl: Side,
    pub alt: Side,
    pub shift: Side,
    pub meta: Side,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Key {
    //the key that types this character, lowercase for letters
    Char(char),
    //a canonical lowercase key name such as enter or kp_add
    Named(String),
    //a keyboard position, named by what it types on US QWERTY without Shift
    Physical(String),
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Combo {
    pub mods: Mods,
    pub key: Key,
}

#[derive(Clone, Copy)]
pub struct Options {
    pub defaults: bool,
    pub case_sensitive: bool,
    pub separator: char,
    pub mac: bool,
    //resolves platform key names (X11 names on Linux) that the built-in list lacks
    pub platform_name: fn(&str) -> Option<Key>,
}

impl Default for Options {
    fn default() -> Self {
        Options { defaults: true, case_sensitive: false, separator: '-', mac: cfg!(target_os = "macos"), platform_name: |_| None }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ComboError {
    Missing,
    ModifierWithoutKey,
    DuplicateModifier(String),
    TwoKeys,
    UnknownModifier(String),
    UnknownKey(String),
    WrongSeparator(String),
    NotPhysical(String),
}

impl fmt::Display for ComboError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            ComboError::Missing => write!(f, "a piece of the combination is missing"),
            ComboError::ModifierWithoutKey => write!(f, "the combination has modifiers but no key"),
            ComboError::DuplicateModifier(name) => write!(f, "the modifier {name} is given twice"),
            ComboError::TwoKeys => write!(f, "the combination has more than one key"),
            ComboError::UnknownModifier(name) => write!(f, "{name} is not a modifier"),
            ComboError::UnknownKey(name) => write!(f, "{name} is not a key"),
            ComboError::WrongSeparator(name) => write!(f, "{name} is not a key; check the keymap-separator setting"),
            ComboError::NotPhysical(name) => write!(f, "{name} cannot follow *, which takes a key of the US layout typed without Shift"),
        }
    }
}

const BLANK: [char; 2] = [' ', '\t'];

fn modifier(piece: &str) -> Option<(usize, Side)> {
    //returns the modifier's place in the order ctrl, alt, shift, meta
    Some(match piece {
        "ctrl" | "control" | "ctl" => (0, Side::Any),
        "lctrl" => (0, Side::Left),
        "rctrl" => (0, Side::Right),
        "alt" | "option" | "opt" => (1, Side::Any),
        "lalt" => (1, Side::Left),
        "ralt" => (1, Side::Right),
        "shift" => (2, Side::Any),
        "lshift" => (2, Side::Left),
        "rshift" => (2, Side::Right),
        "meta" | "super" | "win" | "cmd" => (3, Side::Any),
        "lmeta" | "lsuper" | "lcmd" => (3, Side::Left),
        "rmeta" | "rsuper" | "rcmd" => (3, Side::Right),
        _ => None?,
    })
}

const FIXED_NAMES: [&str; 22] = [
    "escape", "enter", "tab", "space", "backspace", "delete", "insert", "home", "end", "pageup", "pagedown", "up", "down", "left", "right", "menu", "kp_enter", "kp_add", "kp_subtract", "kp_multiply", "kp_divide", "kp_decimal",
];

const LOCK_NAMES: [&str; 5] = ["print", "pause", "scroll_lock", "caps_lock", "num_lock"];

fn named_key(name: &str, options: &Options) -> Option<(Key, bool)> {
    //the second value says whether the name implies Shift
    let canonical = match name {
        "esc" => "escape",
        "return" => "enter",
        "bs" => "backspace",
        "del" => "delete",
        "ins" => "insert",
        "pgup" | "page_up" | "prior" => "pageup",
        "pgdn" | "page_down" | "next" => "pagedown",
        other => other,
    };
    let numbered = |prefix: &str, range: Range<u32>| canonical.strip_prefix(prefix).and_then(|digits| digits.parse::<u32>().ok().filter(|number| range.contains(number) && number.to_string() == digits)).is_some();
    match canonical {
        "minus" => Some((Key::Char('-'), false)),
        "plus" => Some((Key::Char('+'), false)),
        "pound" | "hash" | "numbersign" => Some((Key::Char('#'), false)),
        "iso_left_tab" => Some((Key::Named("tab".into()), true)),
        _ if FIXED_NAMES.contains(&canonical) || LOCK_NAMES.contains(&canonical) || numbered("f", 1..36) || numbered("kp_", 0..10) => Some((Key::Named(canonical.into()), false)),
        _ => (options.platform_name)(canonical).map(|key| (key, false)),
    }
}

fn parse_key(piece: &str, physical: bool, options: &Options) -> Result<(Key, bool), ComboError> {
    let mut chars = piece.chars();
    let (first, single) = (chars.next().unwrap_or(' '), chars.next().is_none());
    let lower = piece.to_lowercase();
    let not_physical = || Err(ComboError::NotPhysical(piece.into()));
    if single && first.is_alphabetic() {
        let shift = options.case_sensitive && first.is_uppercase();
        match (physical, lower.chars().next().filter(|_| lower.chars().count() == 1)) {
            (true, Some(letter)) if letter.is_ascii_lowercase() => Ok((Key::Physical(lower), shift)),
            (false, Some(letter)) => Ok((Key::Char(letter), shift)),
            (false, None) => Ok((Key::Char(first), shift)),
            _ => not_physical(),
        }
    } else if single {
        match physical {
            true if "0123456789-=[]\\;'`,./".contains(first) => Ok((Key::Physical(piece.into()), false)),
            true => not_physical(),
            false => Ok((Key::Char(first), false)),
        }
    } else if physical && lower == "intlbackslash" {
        Ok((Key::Physical(lower), false))
    } else {
        match (named_key(&lower, options), physical) {
            (Some((Key::Char('-'), _)), true) => Ok((Key::Physical("-".into()), false)),
            (Some((Key::Char(_), _)), true) => not_physical(),
            (Some(found), _) => Ok(found),
            (None, _) if piece.contains(['-', '+']) => Err(ComboError::WrongSeparator(piece.into())),
            (None, _) => Err(ComboError::UnknownKey(piece.into())),
        }
    }
}

pub fn parse_combo(text: &str, options: &Options) -> Result<Combo, ComboError> {
    let trimmed = text.trim_matches(BLANK);
    let (physical, body) = match trimmed.strip_prefix('*') {
        Some(rest) if !rest.is_empty() => (true, rest),
        _ => (false, trimmed),
    };
    let pieces: Vec<&str> = body.split(options.separator).map(|piece| piece.trim_matches(BLANK)).collect();
    let (key_piece, mod_pieces) = pieces.split_last().ok_or(ComboError::Missing)?;
    if pieces.iter().any(|piece| piece.is_empty()) {
        Err(ComboError::Missing)
    } else if pieces.iter().any(|piece| piece.contains(BLANK)) {
        Err(ComboError::TwoKeys)
    } else if modifier(&key_piece.to_lowercase()).is_some() {
        Err(ComboError::ModifierWithoutKey)
    } else {
        let sides = mod_pieces.iter().try_fold([Side::Off; 4], |mut sides, piece| {
            let (place, side) = modifier(&piece.to_lowercase()).ok_or_else(|| match parse_key(piece, false, options) {
                Ok(_) => ComboError::TwoKeys,
                Err(_) => ComboError::UnknownModifier(piece.to_string()),
            })?;
            sides[place] = match (sides[place], side) {
                (Side::Off, new) => new,
                (Side::Left, Side::Right) | (Side::Right, Side::Left) => Side::Both,
                _ => Err(ComboError::DuplicateModifier(piece.to_string()))?,
            };
            Ok(sides)
        })?;
        let (key, shifted) = parse_key(key_piece, physical, options)?;
        let shift = if shifted && sides[2] == Side::Off { Side::Any } else { sides[2] };
        Ok(Combo { mods: Mods { ctrl: sides[0], alt: sides[1], shift, meta: sides[3] }, key })
    }
}

pub fn format_combo(combo: &Combo, options: &Options) -> String {
    //writes the normalized spelling
    let meta = if options.mac { "cmd" } else { "meta" };
    let mods = [("ctrl", combo.mods.ctrl), ("alt", combo.mods.alt), ("shift", combo.mods.shift), (meta, combo.mods.meta)];
    let bare = mods.iter().all(|(_, side)| *side == Side::Off);
    let by_name = |c: char| match c {
        '-' if options.separator == '-' => "minus".to_string(),
        '+' if options.separator == '+' => "plus".to_string(),
        other => other.to_string(),
    };
    let (star, key) = match &combo.key {
        Key::Char('#') if bare => ("", "pound".to_string()),
        Key::Char(c) => ("", by_name(*c)),
        Key::Named(name) => ("", name.clone()),
        Key::Physical(name) if name == "-" => ("*", by_name('-')),
        Key::Physical(name) => ("*", name.clone()),
    };
    let pieces = mods.iter().flat_map(|(name, side)| match side {
        Side::Off => vec![],
        Side::Any => vec![name.to_string()],
        Side::Left => vec![format!("l{name}")],
        Side::Right => vec![format!("r{name}")],
        Side::Both => vec![format!("l{name}"), format!("r{name}")],
    });
    format!("{star}{}", pieces.chain([key]).collect::<Vec<_>>().join(&options.separator.to_string()))
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Held {
    pub left: bool,
    pub right: bool,
    //held, but the platform could not tell which side
    pub unsided: bool,
}

#[derive(Clone, Debug, Default)]
pub struct KeyPress {
    //each key the press can stand for, with whether Shift was used up producing it (as in ? on a US layout)
    pub keys: Vec<(Key, bool)>,
    //the US name of the hardware position, when it has one
    pub physical: Option<String>,
    pub ctrl: Held,
    pub alt: Held,
    pub shift: Held,
    pub meta: Held,
}

fn side_fits(wanted: Side, held: Held) -> bool {
    match wanted {
        Side::Off => !(held.left || held.right || held.unsided),
        Side::Any => held.left || held.right || held.unsided,
        Side::Left => held.left && !held.right,
        Side::Right => held.right && !held.left,
        Side::Both => held.left && held.right,
    }
}

fn fits(combo: &Combo, press: &KeyPress) -> bool {
    let mods_fit = |shift: Held| side_fits(combo.mods.ctrl, press.ctrl) && side_fits(combo.mods.alt, press.alt) && side_fits(combo.mods.shift, shift) && side_fits(combo.mods.meta, press.meta);
    match &combo.key {
        Key::Physical(name) => press.physical.as_ref() == Some(name) && mods_fit(press.shift),
        key => press.keys.iter().any(|(candidate, shift_used)| candidate == key && mods_fit(if *shift_used { Held::default() } else { press.shift })),
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Keymap {
    pub bindings: Vec<(Combo, String)>,
}

impl Keymap {
    pub fn action(&self, press: &KeyPress) -> Option<&str> {
        //a physical key beats a character, then a sided modifier beats a plain one, then the key the press names first wins
        self.bindings
            .iter()
            .filter(|(combo, _)| fits(combo, press))
            .max_by_key(|(combo, _)| {
                let sided = [combo.mods.ctrl, combo.mods.alt, combo.mods.shift, combo.mods.meta].iter().filter(|side| !matches!(side, Side::Off | Side::Any)).count();
                (matches!(combo.key, Key::Physical(_)), sided, std::cmp::Reverse(press.keys.iter().position(|(key, _)| *key == combo.key)))
            })
            .map(|(_, action)| action.as_str())
    }

    pub fn combos<'a>(&'a self, action: &'a str) -> impl Iterator<Item = &'a Combo> + 'a {
        self.bindings.iter().filter(move |(_, bound)| bound == action).map(|(combo, _)| combo)
    }

    fn with(mut self, combo: Combo, action: Option<String>) -> Keymap {
        self.bindings.retain(|(existing, _)| *existing != combo);
        self.bindings.extend(action.map(|action| (combo, action)));
        self
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Problem {
    NoEquals,
    UnknownAction(String),
    Combo(ComboError),
    Repeated,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Warning {
    //counted from 1
    pub line: usize,
    pub text: String,
    pub problem: Problem,
}

impl fmt::Display for Warning {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "Line {} ({}): ", self.line, self.text.trim())?;
        match &self.problem {
            Problem::NoEquals => write!(f, "the line has no = followed by an action"),
            Problem::UnknownAction(name) => write!(f, "{name} is not an action"),
            Problem::Combo(error) => write!(f, "{error}"),
            Problem::Repeated => write!(f, "an earlier line binds the same key, and this line replaces it"),
        }
    }
}

fn split_line(line: &str) -> Option<(usize, Range<usize>)> {
    //finds the separating = and the action's span: the first = followed only by an action name and an optional comment
    line.match_indices('=').find_map(|(at, _)| {
        let rest = &line[at + 1..];
        let lead = rest.len() - rest.trim_start_matches(BLANK).len();
        let length = rest[lead..].find(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '_')).unwrap_or(rest.len() - lead);
        let tail = rest[lead + length..].trim_start_matches(BLANK);
        (tail.is_empty() || tail.starts_with('#')).then(|| (at, at + 1 + lead..at + 1 + lead + length))
    })
}

fn parse_line(line: &str, actions: &[&str], options: &Options) -> Option<Result<(Combo, Option<String>), Problem>> {
    //None for blank lines and comments
    let content = line.trim_matches(BLANK);
    (!content.is_empty() && !content.starts_with('#')).then(|| {
        let (at, span) = split_line(line).ok_or(Problem::NoEquals)?;
        //an underscore reads as a hyphen, so go_without_hide means go-without-hide
        let action = line[span].to_lowercase().replace('_', "-");
        let combo = parse_combo(&line[..at], options).map_err(Problem::Combo)?;
        if ["", "none", "nil", "null", "nothing"].contains(&action.as_str()) {
            Ok((combo, None))
        } else if actions.contains(&action.as_str()) {
            Ok((combo, Some(action)))
        } else {
            Err(Problem::UnknownAction(action))
        }
    })
}

fn default_keymap(defaults: &[(&str, &str)], options: &Options) -> Keymap {
    //defaults are written with the - separator whatever the user's setting
    let syntax = Options { separator: '-', case_sensitive: false, ..*options };
    defaults.iter().fold(Keymap::default(), |keymap, (combo, action)| match parse_combo(combo, &syntax) {
        Ok(combo) => keymap.with(combo, Some(action.to_string())),
        Err(_) => keymap,
    })
}

fn base_keymap(defaults: &[(&str, &str)], options: &Options) -> Keymap {
    if options.defaults { default_keymap(defaults, options) } else { Keymap::default() }
}

//a line's number, its text, and what it reads as
type Parsed<'a> = (usize, &'a str, Result<(Combo, Option<String>), Problem>);

pub fn load(text: &str, defaults: &[(&str, &str)], actions: &[&str], options: &Options) -> (Keymap, Vec<Warning>) {
    let parsed: Vec<Parsed> = text.lines().enumerate().filter_map(|(index, line)| parse_line(line, actions, options).map(|result| (index + 1, line, result))).collect();
    let warning = |line: usize, text: &str, problem: Problem| Warning { line, text: text.to_string(), problem };
    let warnings = parsed
        .iter()
        .enumerate()
        .filter_map(|(position, (line, text, result))| match result {
            Err(problem) => Some(warning(*line, text, problem.clone())),
            Ok((combo, _)) => parsed[..position].iter().any(|(_, _, earlier)| matches!(earlier, Ok((other, _)) if other == combo)).then(|| warning(*line, text, Problem::Repeated)),
        })
        .collect();
    let keymap = parsed.into_iter().filter_map(|(_, _, result)| result.ok()).fold(base_keymap(defaults, options), |keymap, (combo, action)| keymap.with(combo, action));
    (keymap, warnings)
}

fn rewrite(text: &str, combo: &Combo, action: &str, remove: bool, append: bool, actions: &[&str], options: &Options) -> String {
    //changes the last line for the combo to the action, or drops all its lines; with no line, appends one when asked
    let binds = |line: &str| matches!(parse_line(line.trim_end_matches(['\n', '\r']), actions, options), Some(Ok((found, _))) if found == *combo);
    let lines: Vec<&str> = text.split_inclusive('\n').collect();
    match lines.iter().rposition(|line| binds(line)) {
        Some(_) if remove => lines.into_iter().filter(|line| !binds(line)).collect(),
        Some(last) => lines
            .iter()
            .enumerate()
            .map(|(index, line)| match split_line(line.trim_end_matches(['\n', '\r'])) {
                Some((at, span)) if index == last && span.is_empty() => {
                    let rest = line[at + 1..].trim_start_matches(BLANK);
                    format!("{} {action}{}{rest}", &line[..=at], if rest.trim().is_empty() { "" } else { " " })
                }
                Some((_, span)) if index == last => format!("{}{action}{}", &line[..span.start], &line[span.end..]),
                _ => line.to_string(),
            })
            .collect(),
        None if append && !remove => {
            let ending = if text.contains("\r\n") { "\r\n" } else { "\n" };
            let gap = if text.is_empty() || text.ends_with('\n') { "" } else { ending };
            format!("{text}{gap}{} = {action}{ending}", format_combo(combo, options))
        }
        None => text.to_string(),
    }
}

pub fn assign(text: &str, combo: &Combo, action: &str, defaults: &[(&str, &str)], actions: &[&str], options: &Options) -> String {
    //gives the key to the action, adding no line when the key does that by default
    let by_default = base_keymap(defaults, options).bindings.iter().any(|(bound, to)| bound == combo && to == action);
    rewrite(text, combo, action, false, !by_default, actions, options)
}

pub fn unassign(text: &str, combo: &Combo, defaults: &[(&str, &str)], actions: &[&str], options: &Options) -> String {
    //takes the key away: none over a default, otherwise its lines go
    let has_default = base_keymap(defaults, options).bindings.iter().any(|(bound, _)| bound == combo);
    rewrite(text, combo, "none", !has_default, has_default, actions, options)
}

pub fn export(keymap: &Keymap, actions: &[&str], options: &Options) -> String {
    //lists every action in the given order, one line per key, and a commented line for an action with no key
    actions
        .iter()
        .flat_map(|action| {
            let lines: Vec<String> = keymap.combos(action).map(|combo| format!("{} = {action}\n", format_combo(combo, options))).collect();
            if lines.is_empty() { vec![format!("# = {action}\n")] } else { lines }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const ACTIONS: [&str; 5] = ["new-note", "quit", "search", "pin", "larger-text"];
    const DEFAULTS: [(&str, &str); 2] = [("ctrl-n", "new-note"), ("ctrl-q", "quit")];

    fn combo(text: &str) -> Combo {
        parse_combo(text, &Options::default()).unwrap()
    }

    fn error(text: &str) -> ComboError {
        parse_combo(text, &Options::default()).unwrap_err()
    }

    fn sensitive() -> Options {
        Options { case_sensitive: true, ..Options::default() }
    }

    fn plus() -> Options {
        Options { separator: '+', ..Options::default() }
    }

    fn press(key: Key, set: impl Fn(&mut KeyPress)) -> KeyPress {
        let mut press = KeyPress { keys: vec![(key, false)], ..KeyPress::default() };
        set(&mut press);
        press
    }

    const LEFT: Held = Held { left: true, right: false, unsided: false };
    const RIGHT: Held = Held { left: false, right: true, unsided: false };

    #[test]
    fn spellings_of_one_combination_are_equal() {
        assert_eq!(combo("Ctrl-T"), combo("ctrl - t"));
        assert_eq!(combo("shift-ctrl-n"), combo("ctrl-shift-n"));
        assert_eq!(combo("esc"), combo("escape"));
        assert_eq!(combo("control-return"), combo("ctl-enter"));
        assert_eq!(combo("win-pgup"), combo("super-page_up"));
        assert_eq!(combo("ctrl-N"), combo("ctrl-n"));
        assert_eq!(combo("pound"), Combo { mods: Mods::default(), key: Key::Char('#') });
        assert_eq!(combo("ctrl-#"), combo("ctrl-hash"));
        assert_eq!(combo("ctrl-minus").key, Key::Char('-'));
        assert_eq!(combo("ctrl-+"), combo("ctrl-plus"));
        assert_eq!(combo("*"), Combo { mods: Mods::default(), key: Key::Char('*') });
        assert_eq!(combo("ctrl-*").key, Key::Char('*'));
        assert_eq!(combo("iso_left_tab"), combo("shift-tab"));
        assert_eq!(combo("ctrl-é").key, Key::Char('é'));
        assert_eq!(combo("F12").key, Key::Named("f12".into()));
    }

    #[test]
    fn case_sensitive_capitals_add_shift() {
        assert_eq!(parse_combo("ctrl-N", &sensitive()), Ok(combo("ctrl-shift-n")));
        assert_eq!(parse_combo("G", &sensitive()), Ok(combo("shift-g")));
        assert_eq!(parse_combo("ctrl-shift-N", &sensitive()), Ok(combo("ctrl-shift-n")));
        assert_eq!(parse_combo("*ctrl-Q", &sensitive()), Ok(combo("*ctrl-shift-q")));
        assert_eq!(parse_combo("CTRL-Enter", &sensitive()), Ok(combo("ctrl-enter")));
    }

    #[test]
    fn plus_separator() {
        assert_eq!(parse_combo("ctrl+shift+n", &plus()), Ok(combo("ctrl-shift-n")));
        assert_eq!(parse_combo("ctrl+-", &plus()), Ok(combo("ctrl-minus")));
        assert_eq!(parse_combo("ctrl+plus", &plus()), Ok(combo("ctrl-+")));
        assert_eq!(parse_combo("*ctrl+-", &plus()), Ok(combo("*ctrl-minus")));
        assert_eq!(error("ctrl+n"), ComboError::WrongSeparator("ctrl+n".into()));
        assert_eq!(parse_combo("ctrl-n", &plus()), Err(ComboError::WrongSeparator("ctrl-n".into())));
    }

    #[test]
    fn sided_modifiers() {
        assert_eq!(combo("lctrl-rctrl-n").mods.ctrl, Side::Both);
        assert_eq!(combo("rcmd-n").mods.meta, Side::Right);
        assert_eq!(error("lcontrol-n"), ComboError::UnknownModifier("lcontrol".into()));
        assert_eq!(error("lwin-n"), ComboError::UnknownModifier("lwin".into()));
    }

    #[test]
    fn physical_keys() {
        assert_eq!(combo("*ctrl-j").key, Key::Physical("j".into()));
        assert_eq!(combo("*alt-[").key, Key::Physical("[".into()));
        assert_eq!(combo("*intlbackslash").key, Key::Physical("intlbackslash".into()));
        assert_eq!(combo("*f2"), combo("f2"));
        assert_eq!(combo("*kp_enter"), combo("kp_enter"));
        assert_ne!(combo("*ctrl-q"), combo("ctrl-q"));
        assert_eq!(error("*ctrl-?"), ComboError::NotPhysical("?".into()));
        assert_eq!(error("*ctrl-+"), ComboError::NotPhysical("+".into()));
        assert_eq!(error("*ctrl-é"), ComboError::NotPhysical("é".into()));
        assert_eq!(error("**"), ComboError::NotPhysical("*".into()));
    }

    #[test]
    fn combination_errors() {
        assert_eq!(error(""), ComboError::Missing);
        assert_eq!(error("ctrl-"), ComboError::Missing);
        assert_eq!(error("ctrl--"), ComboError::Missing);
        assert_eq!(error("-"), ComboError::Missing);
        assert_eq!(error("ctrl"), ComboError::ModifierWithoutKey);
        assert_eq!(error("shift-ctrl"), ComboError::ModifierWithoutKey);
        assert_eq!(error("ctrl-ctrl-n"), ComboError::DuplicateModifier("ctrl".into()));
        assert_eq!(error("ctrl-lctrl-n"), ComboError::DuplicateModifier("lctrl".into()));
        assert_eq!(error("ctrl-a-b"), ComboError::TwoKeys);
        assert_eq!(error("ctrl-k ctrl-s"), ComboError::TwoKeys);
        assert_eq!(error("hyper-n"), ComboError::UnknownModifier("hyper".into()));
        assert_eq!(error("ctrl-escap"), ComboError::UnknownKey("escap".into()));
        assert_eq!(error("f0"), ComboError::UnknownKey("f0".into()));
        assert_eq!(error("f01"), ComboError::UnknownKey("f01".into()));
    }

    #[test]
    fn normalized_spelling() {
        let written = |text: &str| format_combo(&combo(text), &Options { mac: false, ..Options::default() });
        assert_eq!(written("Shift - CTRL - N"), "ctrl-shift-n");
        assert_eq!(written("win-alt-return"), "alt-meta-enter");
        assert_eq!(written("rctrl-lctrl-n"), "lctrl-rctrl-n");
        assert_eq!(written("ctrl-minus"), "ctrl-minus");
        assert_eq!(written("ctrl-plus"), "ctrl-+");
        assert_eq!(written("hash"), "pound");
        assert_eq!(written("ctrl-hash"), "ctrl-#");
        assert_eq!(written("*shift-ctrl-/"), "*ctrl-shift-/");
        assert_eq!(written("*ctrl-minus"), "*ctrl-minus");
        assert_eq!(written("pgdn"), "pagedown");
        assert_eq!(format_combo(&combo("ctrl-minus"), &plus()), "ctrl+-");
        assert_eq!(format_combo(&combo("ctrl-+"), &plus()), "ctrl+plus");
        assert_eq!(format_combo(&combo("lmeta-n"), &Options { mac: true, ..Options::default() }), "lcmd-n");
    }

    #[test]
    fn the_separating_equals_is_the_last_plausible_one() {
        let (keymap, warnings) = load("ctrl-= = larger-text\n= = pin\nctrl-w = quit #closing = done\n", &[], &ACTIONS, &Options::default());
        assert_eq!(warnings, vec![]);
        assert_eq!(keymap.bindings, vec![(combo("ctrl-="), "larger-text".into()), (combo("="), "pin".into()), (combo("ctrl-w"), "quit".into())]);
    }

    #[test]
    fn underscores_in_an_action_read_as_hyphens() {
        let (keymap, warnings) = load("ctrl-t = New_Note\n", &[], &ACTIONS, &Options::default());
        assert_eq!(warnings, vec![]);
        assert_eq!(keymap.bindings, vec![(combo("ctrl-t"), "new-note".into())]);
    }

    #[test]
    fn file_lines_lie_over_the_defaults() {
        let text = "#comment\n\n  ctrl-t = New_Note\r\nctrl-n = none\nctrl-q =\nctrl-n = search\n";
        let (keymap, warnings) = load(text, &DEFAULTS, &ACTIONS, &Options::default());
        assert_eq!(keymap.bindings, vec![(combo("ctrl-t"), "new-note".into()), (combo("ctrl-n"), "search".into())]);
        assert_eq!(warnings.iter().map(|warning| (warning.line, warning.problem.clone())).collect::<Vec<_>>(), vec![(6, Problem::Repeated)]);
        let (alone, _) = load("ctrl-t = pin\n", &DEFAULTS, &ACTIONS, &Options { defaults: false, ..Options::default() });
        assert_eq!(alone.bindings, vec![(combo("ctrl-t"), "pin".into())]);
    }

    #[test]
    fn bad_lines_are_skipped_with_warnings() {
        let (keymap, warnings) = load("ctrl-t\nctrl-t = fly\nctrl-escap = quit\nctrl-p = pin\n", &[], &ACTIONS, &Options::default());
        assert_eq!(keymap.bindings, vec![(combo("ctrl-p"), "pin".into())]);
        assert_eq!(warnings.iter().map(|warning| warning.problem.clone()).collect::<Vec<_>>(), vec![Problem::NoEquals, Problem::UnknownAction("fly".into()), Problem::Combo(ComboError::UnknownKey("escap".into()))]);
    }

    #[test]
    fn matching_presses() {
        let (keymap, _) = load("ctrl-n = new-note\nrctrl-n = pin\n*ctrl-n = search\nctrl-? = quit\nctrl-shift-n = larger-text\n", &[], &ACTIONS, &Options::default());
        let ctrl_n = |ctrl: Held, physical: Option<&str>| press(Key::Char('n'), |press| (press.ctrl, press.physical) = (ctrl, physical.map(String::from)));
        assert_eq!(keymap.action(&ctrl_n(LEFT, None)), Some("new-note"));
        assert_eq!(keymap.action(&ctrl_n(RIGHT, None)), Some("pin"));
        assert_eq!(keymap.action(&ctrl_n(RIGHT, Some("n"))), Some("search"));
        assert_eq!(keymap.action(&ctrl_n(Held { unsided: true, ..Held::default() }, None)), Some("new-note"));
        assert_eq!(keymap.action(&ctrl_n(Held::default(), None)), None);
        let question = KeyPress { keys: vec![(Key::Char('?'), true), (Key::Char('/'), false)], ctrl: LEFT, shift: LEFT, ..KeyPress::default() };
        assert_eq!(keymap.action(&question), Some("quit"));
        assert_eq!(keymap.action(&press(Key::Char('n'), |press| (press.ctrl, press.shift) = (LEFT, RIGHT))), Some("larger-text"));
        assert_eq!(keymap.action(&press(Key::Char('n'), |press| (press.ctrl, press.alt) = (LEFT, LEFT))), None);
    }

    #[test]
    fn assigning_changes_the_last_line_and_keeps_comments() {
        let options = Options::default();
        let text = "#mine\nctrl-t = pin #first\nCtrl - T = search #second\r\n";
        assert_eq!(assign(text, &combo("ctrl-t"), "quit", &DEFAULTS, &ACTIONS, &options), "#mine\nctrl-t = pin #first\nCtrl - T = quit #second\r\n");
        assert_eq!(assign("ctrl-t =\n", &combo("ctrl-t"), "quit", &DEFAULTS, &ACTIONS, &options), "ctrl-t = quit\n");
        assert_eq!(assign("ctrl-t = #off\n", &combo("ctrl-t"), "quit", &DEFAULTS, &ACTIONS, &options), "ctrl-t = quit #off\n");
        assert_eq!(assign("#mine", &combo("shift-ctrl-p"), "pin", &DEFAULTS, &ACTIONS, &options), "#mine\nctrl-shift-p = pin\n");
        assert_eq!(assign("", &combo("ctrl-n"), "new-note", &DEFAULTS, &ACTIONS, &options), "");
        assert_eq!(assign("", &combo("ctrl-n"), "new-note", &DEFAULTS, &ACTIONS, &Options { defaults: false, ..options }), "ctrl-n = new-note\n");
    }

    #[test]
    fn unassigning_writes_none_over_a_default_and_removes_other_lines() {
        let options = Options::default();
        assert_eq!(unassign("", &combo("ctrl-n"), &DEFAULTS, &ACTIONS, &options), "ctrl-n = none\n");
        assert_eq!(unassign("ctrl-n = search #x\n", &combo("ctrl-n"), &DEFAULTS, &ACTIONS, &options), "ctrl-n = none #x\n");
        assert_eq!(unassign("a = pin\nctrl-t = pin\nCTRL-T = quit\nb = pin\n", &combo("ctrl-t"), &DEFAULTS, &ACTIONS, &options), "a = pin\nb = pin\n");
        assert_eq!(unassign("a = pin\n", &combo("ctrl-t"), &DEFAULTS, &ACTIONS, &options), "a = pin\n");
    }

    #[test]
    fn exporting_lists_every_action() {
        let (keymap, _) = load("ctrl-t = new-note\n", &DEFAULTS, &["new-note", "quit", "pin"], &Options::default());
        assert_eq!(export(&keymap, &["new-note", "quit", "pin"], &Options::default()), "ctrl-n = new-note\nctrl-t = new-note\nctrl-q = quit\n# = pin\n");
    }
}
