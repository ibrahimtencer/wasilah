use toml_edit::{Array, DocumentMut, Item, Value, value};

pub const DEFAULT_FILE: &str = include_str!("default_settings.toml");

#[derive(Clone, Debug, PartialEq)]
pub struct FileIndex {
    pub directories: Vec<String>,
    pub max_depth: usize,
    pub max_entries: usize,
    pub include_hidden: bool,
    pub exclude_folders: Vec<String>,
    pub rescan_minutes: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub terminal: String,
    pub shell: String,
    pub shell_interactive: bool,
    pub position_anchor: String,
    pub position_x: String,
    pub position_y: String,
    pub theme: String,
    pub settings_window: bool,
    pub show_on_startup: bool,
    pub animation: bool,
    pub cursor_blink: bool,
    pub extended_info: bool,
    pub auto_show_list: bool,
    pub wrap_around: bool,
    pub fuzzy_matching: bool,
    pub initial_matching: bool,
    pub results_per_page: usize,
    pub result_timeout: u64,
    pub history_size: usize,
    pub disabled_plugins: Vec<String>,
    pub keymap_defaults: bool,
    pub keymap_case_sensitive: bool,
    pub keymap_separator: char,
    pub directory_home_only: bool,
    pub file_index: FileIndex,
    //names and web addresses with {query}, the default first
    pub search_engines: Vec<(String, String)>,
}

fn lookup<'a>(document: &'a DocumentMut, key: &str) -> Option<&'a Item> {
    //a key is a name or table.name
    key.split('.').try_fold(document.as_item(), |item, part| item.get(part))
}

pub fn parse(text: &str) -> Result<Settings, String> {
    //reads settings, taking the default for a key that is missing or has the wrong type
    let user = text.parse::<DocumentMut>().map_err(|error| error.to_string())?;
    let defaults = DEFAULT_FILE.parse::<DocumentMut>().map_err(|error| error.to_string())?;
    let item = |key: &str, fits: fn(&Item) -> bool| lookup(&user, key).filter(|item| fits(item)).or_else(|| lookup(&defaults, key)).cloned().unwrap_or_default();
    let text = |key: &str| item(key, Item::is_str).as_str().unwrap_or_default().to_string();
    let flag = |key: &str| item(key, Item::is_bool).as_bool().unwrap_or_default();
    let number = |key: &str| item(key, |item| item.as_integer().is_some_and(|number| number >= 0)).as_integer().unwrap_or_default() as u64;
    let list = |key: &str| item(key, Item::is_array).as_array().map(|array| array.iter().filter_map(|entry| entry.as_str().map(String::from)).collect::<Vec<_>>()).unwrap_or_default();
    Ok(Settings {
        terminal: text("terminal"),
        shell: text("shell"),
        shell_interactive: flag("shell-interactive"),
        position_anchor: text("position-anchor"),
        position_x: text("position-x"),
        position_y: text("position-y"),
        theme: text("theme"),
        settings_window: flag("settings-window"),
        show_on_startup: flag("show-on-startup"),
        animation: flag("animation"),
        cursor_blink: flag("cursor-blink"),
        extended_info: flag("extended-info"),
        auto_show_list: flag("auto-show-list"),
        wrap_around: flag("wrap-around"),
        fuzzy_matching: flag("fuzzy-matching"),
        initial_matching: flag("initial-matching"),
        results_per_page: number("results-per-page").clamp(1, 50) as usize,
        result_timeout: number("result-timeout"),
        history_size: number("history-size") as usize,
        disabled_plugins: list("disabled-plugins"),
        keymap_defaults: flag("keymap-defaults"),
        keymap_case_sensitive: flag("keymap-case-sensitive"),
        keymap_separator: if text("keymap-separator") == "+" { '+' } else { '-' },
        directory_home_only: flag("directory.home-only"),
        file_index: FileIndex {
            directories: list("file-index.directories"),
            max_depth: number("file-index.max-depth") as usize,
            max_entries: number("file-index.max-entries") as usize,
            include_hidden: flag("file-index.include-hidden"),
            exclude_folders: list("file-index.exclude-folders"),
            rescan_minutes: number("file-index.rescan-minutes"),
        },
        search_engines: item("search-engines", Item::is_table_like).as_table_like().map(|table| table.iter().filter_map(|(name, url)| Some((name.to_string(), url.as_str()?.to_string()))).collect()).unwrap_or_default(),
    })
}

impl Default for Settings {
    fn default() -> Self {
        parse("").expect("the default settings file parses")
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Setting {
    Flag(bool),
    Text(String),
    Number(i64),
    List(Vec<String>),
}

pub fn get(text: &str, key: &str) -> Option<Setting> {
    //the value in force for a key, from the text or else the defaults
    let read = |source: &str| {
        let document = source.parse::<DocumentMut>().ok()?;
        let item = lookup(&document, key)?;
        item.as_bool().map(Setting::Flag).or_else(|| item.as_str().map(|text| Setting::Text(text.into()))).or_else(|| item.as_integer().map(Setting::Number)).or_else(|| item.as_array().map(|array| Setting::List(array.iter().filter_map(|entry| entry.as_str().map(String::from)).collect())))
    };
    read(text).or_else(|| read(DEFAULT_FILE))
}

pub fn set(text: &str, key: &str, setting: &Setting) -> Result<String, String> {
    //changes one key in place and leaves comments, order, and other keys alone; a value at its default gets no new line
    let mut document = text.parse::<DocumentMut>().map_err(|error| error.to_string())?;
    let unchanged = get(text, key).as_ref() == Some(setting);
    let new = match setting {
        Setting::Flag(flag) => Value::from(*flag),
        Setting::Text(text) => Value::from(text.as_str()),
        Setting::Number(number) => Value::from(*number),
        Setting::List(entries) => Value::Array(entries.iter().map(String::as_str).collect::<Array>()),
    };
    if !unchanged {
        let (table, name) = match key.split_once('.') {
            Some((table, name)) => (document.entry(table).or_insert(toml_edit::table()).as_table_like_mut().ok_or_else(|| format!("{table} is not a table"))?, name),
            None => (document.as_table_mut() as &mut dyn toml_edit::TableLike, key),
        };
        match table.get_mut(name).and_then(Item::as_value_mut) {
            Some(existing) => {
                let decor = existing.decor().clone();
                *existing = new;
                *existing.decor_mut() = decor;
            }
            None => {
                table.insert(name, value(new));
            }
        }
    }
    Ok(if unchanged { text.to_string() } else { document.to_string() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_come_from_the_default_file() {
        let settings = Settings::default();
        assert_eq!(settings.results_per_page, 5);
        assert_eq!(settings.result_timeout, 120);
        assert_eq!(settings.position_x, "50%");
        assert!(settings.fuzzy_matching && settings.directory_home_only && !settings.auto_show_list && settings.wrap_around);
        assert_eq!(settings.file_index.max_entries, 20000);
        assert_eq!(settings.keymap_separator, '-');
        assert_eq!(settings.search_engines[0], ("DuckDuckGo".to_string(), "https://duckduckgo.com/?q={query}".to_string()));
    }

    #[test]
    fn the_users_search_engines_replace_the_defaults_in_order() {
        let settings = parse("[search-engines]\nWiki = \"https://w.example/?s={query}\"\n\"Arch Wiki\" = \"https://a.example/{query}\"\nBroken = 3\n").unwrap();
        assert_eq!(settings.search_engines, vec![("Wiki".to_string(), "https://w.example/?s={query}".to_string()), ("Arch Wiki".to_string(), "https://a.example/{query}".to_string())]);
    }

    #[test]
    fn missing_and_mistyped_keys_take_defaults() {
        let settings = parse("results-per-page = \"many\"\nanimation = true\n[file-index]\nmax-depth = 2\ndirectories = [\"~/a\"]\n").unwrap();
        assert_eq!(settings.results_per_page, 5);
        assert!(settings.animation);
        assert_eq!(settings.file_index.max_depth, 2);
        assert_eq!(settings.file_index.directories, vec!["~/a"]);
        assert_eq!(settings.file_index.rescan_minutes, 30);
        assert!(parse("theme = ").is_err());
    }

    #[test]
    fn setting_a_key_keeps_the_rest_of_the_file() {
        let text = "#mine\nanimation = false #keep\n\n[file-index]\n#folders\nmax-depth = 4\n";
        assert_eq!(set(text, "animation", &Setting::Flag(true)).unwrap(), "#mine\nanimation = true #keep\n\n[file-index]\n#folders\nmax-depth = 4\n");
        assert_eq!(set(text, "file-index.max-depth", &Setting::Number(2)).unwrap(), "#mine\nanimation = false #keep\n\n[file-index]\n#folders\nmax-depth = 2\n");
        assert_eq!(set(text, "theme", &Setting::Text("system".into())).unwrap(), text);
        assert!(set(text, "theme", &Setting::Text("dark".into())).unwrap().contains("theme = \"dark\""));
        assert!(set(text, "directory.home-only", &Setting::Flag(false)).unwrap().contains("[directory]\nhome-only = false"));
        assert_eq!(parse(&set(text, "disabled-plugins", &Setting::List(vec!["dice".into()])).unwrap()).unwrap().disabled_plugins, vec!["dice"]);
    }
}
