pub struct Action {
    pub name: &'static str,
    //shown beside the shortcut in the preferences window
    pub label: &'static str,
}

pub const ACTIONS: [Action; 39] = [
    Action { name: "activate", label: "Show or hide the launcher" },
    Action { name: "go", label: "Run the selected result" },
    Action { name: "go-without-hide", label: "Run the selected result and stay open" },
    Action { name: "execute", label: "Run the typed text as a command" },
    Action { name: "execute-with-output", label: "Run the typed text as a command and show its output" },
    Action { name: "search", label: "Search the web for the typed text" },
    Action { name: "next-action", label: "Choose the next action" },
    Action { name: "prev-action", label: "Choose the previous action" },
    Action { name: "next-match", label: "Select the next result" },
    Action { name: "prev-match", label: "Select the previous result" },
    Action { name: "first-match", label: "Select the first result" },
    Action { name: "last-match", label: "Select the last result" },
    Action { name: "next-match-page", label: "Go down a page of results" },
    Action { name: "prev-match-page", label: "Go up a page of results" },
    Action { name: "cursor-left", label: "Move the cursor left" },
    Action { name: "cursor-right", label: "Move the cursor right" },
    Action { name: "cursor-word-left", label: "Move the cursor to the previous word" },
    Action { name: "cursor-word-right", label: "Move the cursor to the next word" },
    Action { name: "cursor-start", label: "Move the cursor to the start" },
    Action { name: "cursor-end", label: "Move the cursor to the end" },
    Action { name: "select-left", label: "Select the character to the left" },
    Action { name: "select-right", label: "Select the character to the right" },
    Action { name: "select-word-left", label: "Select to the previous word" },
    Action { name: "select-word-right", label: "Select to the next word" },
    Action { name: "select-start", label: "Select to the start" },
    Action { name: "select-end", label: "Select to the end" },
    Action { name: "select-all", label: "Select all the text" },
    Action { name: "delete-char", label: "Delete the character before the cursor" },
    Action { name: "delete-next-char", label: "Delete the character after the cursor" },
    Action { name: "delete-word", label: "Delete the word before the cursor" },
    Action { name: "delete-next-word", label: "Delete the word after the cursor" },
    Action { name: "clear", label: "Clear the text, or hide when it is empty" },
    Action { name: "copy", label: "Copy the selected text" },
    Action { name: "cut", label: "Cut the selected text" },
    Action { name: "paste", label: "Paste" },
    Action { name: "history-prev", label: "Show the previous query" },
    Action { name: "history-next", label: "Show the next query" },
    Action { name: "preferences", label: "Open the preferences" },
    Action { name: "exit", label: "Quit" },
];

pub fn platform_actions(mac: bool, windows: bool) -> impl Iterator<Item = &'static Action> {
    //Linux has no activate action: a key bound to the wasilah command shows and hides the window there
    ACTIONS.iter().filter(move |action| mac || windows || action.name != "activate")
}

pub fn names(mac: bool, windows: bool) -> Vec<&'static str> {
    platform_actions(mac, windows).map(|action| action.name).collect()
}

pub fn default_keys(mac: bool, windows: bool) -> Vec<(&'static str, &'static str)> {
    //combinations in the keymap file's syntax with the - separator
    let command = |mac_key: &'static str, other: &'static str| if mac { mac_key } else { other };
    let linux = !(mac || windows);
    vec![
        ("enter", "go"),
        ("kp_enter", "go"),
        ("shift-enter", "go-without-hide"),
        ("ctrl-x", "execute"),
        (command("cmd-s", "ctrl-s"), "search"),
        ("tab", "next-action"),
        ("shift-tab", "prev-action"),
        ("down", "next-match"),
        ("up", "prev-match"),
        (command("cmd-up", "ctrl-home"), "first-match"),
        (command("cmd-down", "ctrl-end"), "last-match"),
        ("pagedown", "next-match-page"),
        ("pageup", "prev-match-page"),
        ("left", "cursor-left"),
        ("right", "cursor-right"),
        (command("alt-left", "ctrl-left"), "cursor-word-left"),
        (command("alt-right", "ctrl-right"), "cursor-word-right"),
        (command("cmd-left", "home"), "cursor-start"),
        (command("cmd-right", "end"), "cursor-end"),
        ("shift-left", "select-left"),
        ("shift-right", "select-right"),
        (command("alt-shift-left", "ctrl-shift-left"), "select-word-left"),
        (command("alt-shift-right", "ctrl-shift-right"), "select-word-right"),
        (command("shift-cmd-left", "shift-home"), "select-start"),
        (command("shift-cmd-right", "shift-end"), "select-end"),
        (command("cmd-a", "ctrl-a"), "select-all"),
        ("backspace", "delete-char"),
        ("delete", "delete-next-char"),
        (command("alt-backspace", "ctrl-backspace"), "delete-word"),
        (command("alt-delete", "ctrl-delete"), "delete-next-word"),
        ("escape", "clear"),
        (command("cmd-c", "ctrl-c"), "copy"),
        ("ctrl-insert", "copy"),
        (command("cmd-x", "shift-delete"), "cut"),
        (command("cmd-v", "ctrl-v"), "paste"),
        ("ctrl-shift-v", "paste"),
        ("shift-insert", "paste"),
        ("shift-up", "history-prev"),
        ("shift-down", "history-next"),
        (command("cmd-q", "ctrl-q"), "exit"),
    ]
    .into_iter()
    .chain((!linux).then_some(("alt-space", "activate")))
    .chain(linux.then_some(("ctrl-shift-x", "execute-with-output")))
    .chain(linux.then_some(("ctrl-,", "preferences")))
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keymap::{Options, load};

    #[test]
    fn every_default_key_reads_and_names_an_action() {
        [(false, false), (true, false), (false, true)].iter().for_each(|&(mac, windows)| {
            let defaults = default_keys(mac, windows);
            let (keymap, warnings) = load("", &defaults, &names(mac, windows), &Options::default());
            assert_eq!(warnings, vec![]);
            assert_eq!(keymap.bindings.len(), defaults.len());
            assert!(defaults.iter().all(|(_, action)| names(mac, windows).contains(action)));
        });
    }

    #[test]
    fn only_windows_and_mac_have_the_activate_action() {
        assert!(!names(false, false).contains(&"activate"));
        assert!(names(true, false).contains(&"activate") && names(false, true).contains(&"activate"));
    }
}
