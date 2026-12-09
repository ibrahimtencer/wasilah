pub struct Plugin {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub icon: &'static str,
    //a program the plugin cannot work without
    pub program: Option<&'static str>,
    //settings keys the configure button edits
    pub settings: &'static [&'static str],
}

pub const PLUGINS: [Plugin; 16] = [
    Plugin { id: "applications", name: "Applications", description: "Starts your installed applications.", icon: "system-run", program: None, settings: &[] },
    Plugin { id: "commands", name: "Commands", description: "Runs any program on your PATH, with arguments.", icon: "utilities-terminal", program: None, settings: &[] },
    Plugin { id: "directories", name: "Directories", description: "Opens your user folders and the folders of recently used files.", icon: "folder", program: None, settings: &["directory.home-only"] },
    Plugin { id: "file-index", name: "File Index", description: "Finds files and folders by name inside the folders you list.", icon: "system-file-manager", program: None, settings: &["file-index.directories", "file-index.max-depth", "file-index.max-entries", "file-index.include-hidden", "file-index.exclude-folders", "file-index.rescan-minutes"] },
    Plugin { id: "recent-folders", name: "Recent Folders Search", description: "Finds files by name in the folders of recently used documents.", icon: "document-open-recent", program: None, settings: &[] },
    Plugin { id: "open-path", name: "Open Path", description: "Opens a file location or web address you type.", icon: "document-open", program: None, settings: &[] },
    Plugin { id: "calculator", name: "Calculator", description: "Shows the answer to arithmetic as you type.", icon: "accessories-calculator", program: None, settings: &[] },
    Plugin { id: "units", name: "Unit Converter", description: "Converts units and evaluates functions with qalc.", icon: "accessories-calculator", program: Some("qalc"), settings: &[] },
    Plugin { id: "date-time", name: "Date and Time", description: "Offers the current date and time, and decodes Unix timestamps.", icon: "x-office-calendar", program: None, settings: &[] },
    Plugin { id: "dice", name: "Dice", description: "Rolls dice written in notation such as 3d6+2.", icon: "applications-games", program: Some("rolldice"), settings: &[] },
    Plugin { id: "clipboard", name: "Clipboard History", description: "Remembers the last 50 texts copied during this session.", icon: "edit-paste", program: None, settings: &[] },
    Plugin { id: "snippets", name: "Snippets", description: "Copies the text files in your snippets folder.", icon: "text-x-generic", program: None, settings: &[] },
    Plugin { id: "pass", name: "Password Store", description: "Copies passwords from your pass store.", icon: "dialog-password", program: Some("pass"), settings: &[] },
    Plugin { id: "web-search", name: "Web Search", description: "Searches the web for what you typed.", icon: "system-search", program: None, settings: &["opensearch.use-internal", "opensearch.search-engines"] },
    Plugin { id: "system", name: "System", description: "Locks the screen, logs out, suspends, restarts, and shuts down.", icon: "system-shutdown", program: None, settings: &[] },
    Plugin { id: "bookmarks", name: "Bookmarks", description: "Opens your Firefox and Chrome bookmarks.", icon: "user-bookmarks", program: None, settings: &[] },
];

pub fn unavailable() -> Vec<&'static str> {
    //plugins whose program is missing, and those that read Linux-only files
    let linux_only = if cfg!(target_os = "linux") { vec![] } else { vec!["recent-folders"] };
    PLUGINS.iter().filter(|plugin| plugin.program.is_some_and(|program| !crate::system::executable_exists(program))).map(|plugin| plugin.id).chain(linux_only).collect()
}

pub fn setting_label(key: &str) -> &'static str {
    //the wording beside each setting a plugin's configure button edits
    match key {
        "directory.home-only" => "Only folders inside your home folder",
        "file-index.directories" => "Folders to index, one per line",
        "file-index.max-depth" => "Levels of subfolders to index",
        "file-index.max-entries" => "Most names the index holds",
        "file-index.include-hidden" => "Index hidden files and folders",
        "file-index.exclude-folders" => "Folder names to skip, one per line (* and ? are wildcards)",
        "file-index.rescan-minutes" => "Minutes between full scans",
        "opensearch.use-internal" => "Offer the built-in search engines",
        "opensearch.search-engines" => "OpenSearch description files, one per line",
        _ => "",
    }
}
