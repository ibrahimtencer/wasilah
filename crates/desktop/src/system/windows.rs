use std::io;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use super::{SystemAction, home_folders, path_folders};
use crate::apps::AppEntry;
use crate::paths::home;

const DETACHED_PROCESS: u32 = 0x0000_0008;
const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;

fn extensions() -> Vec<String> {
    std::env::var("PATHEXT").unwrap_or_else(|_| ".COM;.EXE;.BAT;.CMD".to_string()).split(';').filter(|extension| !extension.is_empty()).map(|extension| extension.to_lowercase()).collect()
}

fn runnable(path: &Path) -> bool {
    path.is_file() && path.extension().is_some_and(|extension| extensions().contains(&format!(".{}", extension.to_string_lossy().to_lowercase())))
}

fn shortcuts(folder: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .flat_map(|path| match (path.is_dir(), path.extension().map(|extension| extension.to_string_lossy().to_lowercase())) {
            (true, _) => shortcuts(&path),
            (false, Some(extension)) if extension == "lnk" || extension == "url" => vec![path],
            _ => vec![],
        })
        .collect()
}

fn escaped(path: &Path) -> String {
    //desktop entry Exec lines treat backslashes as escapes
    format!("\"{}\"", path.to_string_lossy().replace('\\', "\\\\").replace('"', "\\\""))
}

pub fn applications() -> Vec<AppEntry> {
    //every shortcut in the Start menu, for the user and for all users
    let folder = |variable: &str| std::env::var_os(variable).map(|base| PathBuf::from(base).join("Microsoft\\Windows\\Start Menu\\Programs"));
    let mut found: Vec<AppEntry> = [folder("APPDATA"), folder("ProgramData")]
        .into_iter()
        .flatten()
        .flat_map(|start| shortcuts(&start))
        .filter(|shortcut| !shortcut.file_stem().is_some_and(|name| name.to_string_lossy().to_lowercase().starts_with("uninstall")))
        .map(|shortcut| AppEntry { id: shortcut.to_string_lossy().into_owned(), name: shortcut.file_stem().unwrap_or_default().to_string_lossy().into_owned(), exec: format!("cmd /c start \"\" {}", escaped(&shortcut)), icon: shortcut.to_string_lossy().into_owned(), visible: true, file: shortcut.clone(), ..AppEntry::default() })
        .collect();
    found.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    found.dedup_by(|a, b| a.name.eq_ignore_ascii_case(&b.name));
    found
}

pub fn executable_folders() -> Vec<PathBuf> {
    path_folders(&[])
}

pub fn executables() -> Vec<String> {
    //programs on PATH by the name typed to run them, without the extension
    let mut names: Vec<String> = executable_folders().iter().filter_map(|folder| std::fs::read_dir(folder).ok()).flat_map(|entries| entries.flatten()).map(|entry| entry.path()).filter(|path| runnable(path)).filter_map(|path| path.file_stem().map(|stem| stem.to_string_lossy().to_lowercase())).collect();
    names.sort();
    names.dedup();
    names
}

pub fn executable_exists(name: &str) -> bool {
    executable_folders().iter().any(|folder| runnable(&folder.join(name)) || extensions().iter().any(|extension| folder.join(format!("{name}{extension}")).is_file()))
}

pub fn can_execute(path: &Path) -> bool {
    runnable(path)
}

pub fn special_folders() -> Vec<PathBuf> {
    home_folders(&home(), &["Desktop", "Documents", "Downloads", "Music", "Pictures", "Videos"])
}

pub fn system_actions() -> Vec<SystemAction> {
    let command = |id: &'static str, words: &[&str]| SystemAction { id, command: words.iter().map(|word| word.to_string()).collect() };
    vec![
        command("lock", &["rundll32.exe", "user32.dll,LockWorkStation"]),
        command("logout", &["shutdown.exe", "/l"]),
        command("suspend", &["rundll32.exe", "powrprof.dll,SetSuspendState", "0,1,0"]),
        command("hibernate", &["shutdown.exe", "/h"]),
        command("restart", &["shutdown.exe", "/r", "/t", "0"]),
        command("shutdown", &["shutdown.exe", "/s", "/t", "0"]),
    ]
}

pub fn spawn(arguments: &[String], directory: Option<&Path>) -> io::Result<()> {
    //starts a program detached from the launcher, with no output
    let (program, rest) = arguments.split_first().ok_or_else(|| io::Error::other("the command is empty"))?;
    let mut command = Command::new(program);
    command.args(rest).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP);
    if let Some(directory) = directory.filter(|directory| directory.is_dir()) {
        command.current_dir(directory);
    }
    let mut child = command.spawn()?;
    std::thread::spawn(move || child.wait());
    Ok(())
}

pub fn in_terminal(setting: &str, arguments: Vec<String>) -> Vec<String> {
    //the configured terminal command, or a new console window that stays open
    let configured = crate::apps::split_command(setting);
    let prefix = if configured.is_empty() { ["cmd", "/c", "start", "", "cmd", "/k"].iter().map(|word| word.to_string()).collect() } else { configured };
    prefix.into_iter().chain(arguments).collect()
}

pub fn shell(line: &str) -> Vec<String> {
    vec!["cmd".to_string(), "/c".to_string(), line.to_string()]
}

pub fn url_command(url: &str) -> Vec<String> {
    vec!["rundll32.exe".to_string(), "url.dll,FileProtocolHandler".to_string(), url.to_string()]
}

pub fn open_command(path: &Path) -> Vec<String> {
    vec!["explorer.exe".to_string(), path.to_string_lossy().into_owned()]
}
