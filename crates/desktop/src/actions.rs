use std::path::{Path, PathBuf};

use crate::apps::{AppEntry, expand_exec, split_command};
use crate::item::{Item, Target};
use crate::sources::commands::refused;
use crate::system;
use crate::world::World;

#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    Run,
    RunInTerminal,
    //one of an application's own actions, by its id
    AppAction(String),
    Open,
    //open with the application with this id
    OpenWith(String),
    OpenFolder,
    Copy,
    Trash,
    Rename,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Choice {
    pub label: String,
    pub act: Act,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Outcome {
    //text for the clipboard
    pub copy: Option<String>,
    //the id whose use to record
    pub used: Option<String>,
    //a command line to remember
    pub command: Option<String>,
    //a file waiting for its new name
    pub rename: Option<PathBuf>,
    pub failed: Option<String>,
}

fn choice(label: &str, act: Act) -> Choice {
    Choice { label: label.to_string(), act }
}

pub fn choices(item: &Item, world: &World) -> Vec<Choice> {
    //the actions an item offers, the default first
    let copy = || choice("Copy to clipboard", Act::Copy);
    match &item.target {
        Target::App(id) => std::iter::once(choice("Run", Act::Run)).chain(world.apps.iter().find(|app| app.id == *id).into_iter().flat_map(|app| app.actions.iter().map(|action| Choice { label: action.name.clone(), act: Act::AppAction(action.id.clone()) }))).collect(),
        Target::Command(_) => vec![choice("Run", Act::Run), choice("Run in terminal", Act::RunInTerminal), copy()],
        Target::File(path) => {
            let runs = system::can_execute(path).then(|| [choice("Run", Act::Run), choice("Run in terminal", Act::RunInTerminal)]).into_iter().flatten();
            let others = system::handlers(path).into_iter().skip(1).map(|(id, name)| Choice { label: format!("Open with {name}"), act: Act::OpenWith(id) });
            runs.chain([choice("Open", Act::Open)]).chain(others).chain([choice("Open folder", Act::OpenFolder), copy(), choice("Move to trash", Act::Trash), choice("Rename to", Act::Rename)]).collect()
        }
        Target::Url(_) => vec![choice("Open", Act::Open), copy()],
        Target::Text(_) | Target::Character(_) | Target::Snippet(_) => vec![copy()],
        Target::Password(_) => vec![choice("Copy password", Act::Copy)],
        Target::System(_) => vec![choice("Run", Act::Run)],
    }
}

fn started(result: std::io::Result<()>, outcome: Outcome) -> Outcome {
    match result {
        Ok(()) => outcome,
        Err(error) => Outcome { failed: Some(crate::files::message(&error)), ..Outcome::default() },
    }
}

fn in_terminal(arguments: Vec<String>, world: &World) -> Vec<String> {
    system::in_terminal(&world.settings.terminal, arguments)
}

fn launch(app: &AppEntry, exec: &str, targets: &[String], world: &World) -> std::io::Result<()> {
    let arguments = expand_exec(app, exec, targets);
    system::spawn(&if app.terminal { in_terminal(arguments, world) } else { arguments }, app.directory.as_deref())
}

#[cfg(not(target_os = "linux"))]
pub fn open_file(path: &Path, _: Option<&str>, _: &World) -> std::io::Result<()> {
    system::spawn(&system::open_command(path), None)
}

#[cfg(target_os = "linux")]
pub fn open_file(path: &Path, with: Option<&str>, world: &World) -> std::io::Result<()> {
    //opens with the given application or the default one for the file's type, as a URI when the application takes URIs
    let id = with.map(String::from).or_else(|| system::handlers(path).into_iter().next().map(|(id, _)| id));
    match id.and_then(|id| world.apps.iter().find(|app| app.id == id)) {
        Some(app) => {
            let target = if app.exec.contains("%u") || app.exec.contains("%U") { system::uri(path) } else { path.to_string_lossy().into_owned() };
            let takes_files = ["%f", "%F", "%u", "%U"].iter().any(|code| app.exec.contains(code));
            launch(app, &if takes_files { app.exec.clone() } else { format!("{} %f", app.exec) }, &[target], world)
        }
        None => system::spawn(&["xdg-open".to_string(), path.to_string_lossy().into_owned()], None),
    }
}

fn shell(setting: &str, interactive: bool, login: Option<String>, line: &str) -> Vec<String> {
    //the configured shell, else the login shell, else the platform's default; -i applies only to the first two
    let configured = split_command(setting);
    let chosen = if configured.is_empty() { login.filter(|login| !login.is_empty()).map(|login| vec![login]).unwrap_or_default() } else { configured };
    if chosen.is_empty() {
        system::shell(line)
    } else {
        chosen.into_iter().chain(interactive.then(|| "-i".to_string())).chain(["-c".to_string(), line.to_string()]).collect()
    }
}

pub fn shell_command(line: &str, world: &World) -> Result<Vec<String>, String> {
    //the arguments that run a line through the shell, so arguments, quotes, and pipes work as typed
    if refused(line) {
        Err("Wasilah does not run rm.".to_string())
    } else {
        let login = std::env::var("SHELL").ok().filter(|_| cfg!(unix));
        Ok(shell(&world.settings.shell, world.settings.shell_interactive, login, line))
    }
}

pub fn run_command(line: &str, terminal: bool, world: &World) -> Outcome {
    match shell_command(line, world) {
        Ok(arguments) => started(system::spawn(&if terminal { in_terminal(arguments, world) } else { arguments }, Some(&world.paths.home)), Outcome { command: Some(line.to_string()), ..Outcome::default() }),
        Err(problem) => Outcome { failed: Some(problem), ..Outcome::default() },
    }
}

fn encoded(text: &str) -> String {
    text.bytes().map(|byte| if byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte) { (byte as char).to_string() } else { format!("%{byte:02X}") }).collect()
}

pub fn search_web(text: &str, world: &World) -> Outcome {
    //opens the default search engine's page for the text in the default browser
    match world.settings.search_engines.first() {
        Some((_, url)) => started(system::spawn(&system::url_command(&url.replace("{query}", &encoded(text))), None), Outcome::default()),
        None => Outcome { failed: Some("No search engine is set in the settings file.".to_string()), ..Outcome::default() },
    }
}

fn copy_password(name: String) {
    //pass can wait on a passphrase prompt, so this reports when it ends
    std::thread::spawn(move || match std::process::Command::new("pass").args(["-c", &name]).stdin(std::process::Stdio::null()).output() {
        Ok(output) if output.status.success() => system::notify("Password copied", &format!("The password for {name} is on the clipboard.")),
        Ok(output) => system::notify("Password not copied", String::from_utf8_lossy(&output.stderr).trim()),
        Err(error) => system::notify("Password not copied", &crate::files::message(&error)),
    });
}

pub fn perform(item: &Item, act: &Act, world: &World) -> Outcome {
    let used = Outcome { used: Some(item.id.clone()), ..Outcome::default() };
    let copied = |text: String| Outcome { copy: Some(text), ..Outcome::default() };
    let path_text = |path: &Path| path.to_string_lossy().into_owned();
    let app = |id: &str| world.apps.iter().find(|app| app.id == id).ok_or_else(|| std::io::Error::other("the application is gone"));
    match (&item.target, act) {
        (Target::App(id), Act::Run) => started(app(id).and_then(|app| launch(app, &app.exec, &[], world)), used),
        (Target::App(id), Act::AppAction(action)) => started(app(id).and_then(|app| launch(app, app.actions.iter().find(|known| known.id == *action).map_or("", |known| &known.exec), &[], world)), used),
        (Target::Command(line), Act::Run | Act::RunInTerminal) => Outcome { used: Some(item.id.clone()), ..run_command(line, *act == Act::RunInTerminal, world) },
        (Target::Command(line), Act::Copy) => copied(line.clone()),
        (Target::File(path), Act::Run) => started(system::spawn(&[path_text(path)], path.parent()), used),
        (Target::File(path), Act::RunInTerminal) => started(system::spawn(&in_terminal(vec![path_text(path)], world), path.parent()), used),
        (Target::File(path), Act::Open) => started(open_file(path, None, world), used),
        (Target::File(path), Act::OpenWith(id)) => started(open_file(path, Some(id), world), used),
        (Target::File(path), Act::OpenFolder) => started(open_file(path.parent().unwrap_or(path), None, world), used),
        (Target::File(path), Act::Copy) => copied(path_text(path)),
        (Target::File(path), Act::Trash) => Outcome { failed: system::trash(path).err(), ..Outcome::default() },
        (Target::File(path), Act::Rename) => Outcome { rename: Some(path.clone()), ..Outcome::default() },
        (Target::Url(url), Act::Open) => started(system::spawn(&system::url_command(url), None), used),
        (Target::Url(url), Act::Copy) => copied(url.clone()),
        (Target::Text(text), _) => copied(text.clone()),
        (Target::Character(text), _) => Outcome { copy: Some(text.clone()), ..used },
        (Target::Snippet(path), _) => match std::fs::read_to_string(path) {
            //drops the line ending that editors put at the end of a file
            Ok(text) => copied(text.strip_suffix('\n').map_or(text.as_str(), |line| line.strip_suffix('\r').unwrap_or(line)).to_string()),
            Err(error) => Outcome { failed: Some(crate::files::message(&error)), ..Outcome::default() },
        },
        (Target::Password(name), _) => {
            copy_password(name.clone());
            Outcome::default()
        }
        (Target::System(command), _) => started(system::spawn(command, None), Outcome::default()),
        _ => Outcome::default(),
    }
}

pub fn rename(path: &Path, name: &str) -> Result<(), String> {
    //renames within the same folder and refuses to replace an existing file
    let target = path.with_file_name(name.trim());
    if name.trim().is_empty() || name.contains(std::path::MAIN_SEPARATOR) {
        Err("A name cannot be empty or contain a slash.".to_string())
    } else if target.exists() {
        Err(format!("{} already exists.", name.trim()))
    } else {
        std::fs::rename(path, target).map_err(|error| crate::files::message(&error))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(arguments: &[&str]) -> Vec<String> {
        arguments.iter().map(|argument| argument.to_string()).collect()
    }

    #[test]
    fn the_setting_beats_the_login_shell_which_beats_the_default() {
        let login = || Some("/bin/zsh".to_string());
        assert_eq!(shell("fish --private", false, login(), "ls | wc"), words(&["fish", "--private", "-c", "ls | wc"]));
        assert_eq!(shell("", true, login(), "ll"), words(&["/bin/zsh", "-i", "-c", "ll"]));
        assert_eq!(shell("", true, Some(String::new()), "ls"), system::shell("ls"));
        assert_eq!(shell("", false, None, "ls"), system::shell("ls"));
    }

    #[test]
    fn search_text_is_percent_encoded() {
        assert_eq!(encoded("a b&c/é"), "a%20b%26c%2F%C3%A9");
    }

    #[test]
    fn a_snippet_is_copied_without_the_final_line_ending() {
        let root = std::env::temp_dir().join(format!("wasilah-snippet-copy-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let copy = |contents: &str| {
            let path = root.join("snippet");
            std::fs::write(&path, contents).unwrap();
            perform(&crate::sources::plain("snippets", "snippet:snippet".into(), "snippet".into(), "", "", 0, Target::Snippet(path)), &Act::Copy, &World::default()).copy
        };
        assert_eq!(copy("one\ntwo\n"), Some("one\ntwo".to_string()));
        assert_eq!(copy("one\r\n"), Some("one".to_string()));
        assert_eq!(copy("one\n\n"), Some("one\n".to_string()));
        assert_eq!(copy("one"), Some("one".to_string()));
        std::fs::remove_dir_all(&root).unwrap();
    }
}
