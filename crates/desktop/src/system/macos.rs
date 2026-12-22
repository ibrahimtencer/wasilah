use std::io;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use super::{SystemAction, home_folders, path_folders};
use crate::apps::AppEntry;
use crate::paths::home;

const EXTRA_PATH: [&str; 2] = ["/opt/homebrew/bin", "/usr/local/bin"];

fn bundles(folder: &Path, depth: usize) -> Vec<PathBuf> {
    //the .app bundles in a folder and, a level down, in its subfolders such as Utilities
    std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .flat_map(|path| match path.extension().is_some_and(|extension| extension == "app") {
            true => vec![path],
            false if depth > 0 && path.is_dir() => bundles(&path, depth - 1),
            false => vec![],
        })
        .collect()
}

fn info(bundle: &Path) -> Option<plist::Dictionary> {
    plist::Value::from_file(bundle.join("Contents/Info.plist")).ok()?.into_dictionary()
}

fn quoted(path: &Path) -> String {
    format!("\"{}\"", path.to_string_lossy().replace('\\', "\\\\").replace('"', "\\\""))
}

pub fn applications() -> Vec<AppEntry> {
    let folders = [PathBuf::from("/Applications"), PathBuf::from("/System/Applications"), home().join("Applications")];
    folders
        .iter()
        .flat_map(|folder| bundles(folder, 1))
        .map(|bundle| {
            let info = info(&bundle).unwrap_or_default();
            let text = |key: &str| info.get(key).and_then(|value| value.as_string()).unwrap_or_default().to_string();
            let stem = bundle.file_stem().unwrap_or_default().to_string_lossy().into_owned();
            let name = [text("CFBundleDisplayName"), text("CFBundleName")].into_iter().find(|name| !name.is_empty()).unwrap_or(stem);
            AppEntry { id: bundle.to_string_lossy().into_owned(), name, exec: format!("open -a {}", quoted(&bundle)), icon: bundle.to_string_lossy().into_owned(), visible: true, file: bundle.clone(), ..AppEntry::default() }
        })
        .collect()
}

fn is_executable(path: &Path) -> bool {
    std::fs::metadata(path).is_ok_and(|metadata| metadata.is_file() && metadata.permissions().mode() & 0o111 != 0)
}

pub fn executable_folders() -> Vec<PathBuf> {
    path_folders(&EXTRA_PATH)
}

pub fn executables() -> Vec<String> {
    let mut names: Vec<String> = executable_folders().iter().filter_map(|folder| std::fs::read_dir(folder).ok()).flat_map(|entries| entries.flatten()).filter(|entry| is_executable(&entry.path())).filter_map(|entry| entry.file_name().into_string().ok()).collect();
    names.sort();
    names.dedup();
    names
}

pub fn executable_exists(name: &str) -> bool {
    executable_folders().iter().any(|folder| is_executable(&folder.join(name)))
}

pub fn can_execute(path: &Path) -> bool {
    is_executable(path) && path.extension().is_none_or(|extension| extension != "app")
}

pub fn special_folders() -> Vec<PathBuf> {
    home_folders(&home(), &["Desktop", "Documents", "Downloads", "Movies", "Music", "Pictures", "Public"])
}

pub fn system_actions() -> Vec<SystemAction> {
    let script = |id: &'static str, line: &str| SystemAction { id, command: vec!["osascript".to_string(), "-e".to_string(), line.to_string()] };
    vec![
        SystemAction { id: "lock", command: vec!["pmset".to_string(), "displaysleepnow".to_string()] },
        script("logout", "tell application \"System Events\" to log out"),
        SystemAction { id: "suspend", command: vec!["pmset".to_string(), "sleepnow".to_string()] },
        script("restart", "tell application \"System Events\" to restart"),
        script("shutdown", "tell application \"System Events\" to shut down"),
    ]
}

pub fn spawn(arguments: &[String], directory: Option<&Path>) -> io::Result<()> {
    //starts a program detached from the launcher in its own session, with no output
    let (program, rest) = arguments.split_first().ok_or_else(|| io::Error::other("the command is empty"))?;
    let found = executable_folders().into_iter().map(|folder| folder.join(program)).find(|path| !program.contains('/') && is_executable(path));
    let mut command = Command::new(found.unwrap_or_else(|| PathBuf::from(program)));
    command.args(rest).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    if let Some(directory) = directory.filter(|directory| directory.is_dir()) {
        command.current_dir(directory);
    }
    unsafe {
        command.pre_exec(|| {
            libc::setsid();
            Ok(())
        });
    }
    let mut child = command.spawn()?;
    std::thread::spawn(move || child.wait());
    Ok(())
}

fn shell_quoted(argument: &str) -> String {
    format!("'{}'", argument.replace('\'', "'\\''"))
}

pub fn in_terminal(setting: &str, arguments: Vec<String>) -> Vec<String> {
    //the configured terminal command, or Terminal running the command through osascript
    let configured = crate::apps::split_command(setting);
    if configured.is_empty() {
        let line = arguments.iter().map(|argument| shell_quoted(argument)).collect::<Vec<_>>().join(" ");
        let script = format!("tell application \"Terminal\"\ndo script \"{}\"\nactivate\nend tell", line.replace('\\', "\\\\").replace('"', "\\\""));
        vec!["osascript".to_string(), "-e".to_string(), script]
    } else {
        configured.into_iter().chain(arguments).collect()
    }
}

pub fn shell(line: &str) -> Vec<String> {
    vec!["/bin/sh".to_string(), "-c".to_string(), line.to_string()]
}

pub fn url_command(url: &str) -> Vec<String> {
    vec!["open".to_string(), url.to_string()]
}

pub fn open_command(path: &Path) -> Vec<String> {
    vec!["open".to_string(), path.to_string_lossy().into_owned()]
}
