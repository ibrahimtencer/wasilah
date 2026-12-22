use std::collections::HashMap;
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use gio::prelude::*;
use gio_unix::DesktopAppInfo;

use super::SystemAction;
use crate::apps::{AppAction, AppEntry, command_name, expand_exec, split_command};

fn entry(app: &DesktopAppInfo) -> AppEntry {
    let file = app.filename().unwrap_or_default();
    let keys = gio::glib::KeyFile::new();
    let _ = keys.load_from_file(&file, gio::glib::KeyFileFlags::NONE);
    let text = |value: Option<gio::glib::GString>| value.map(String::from).unwrap_or_default();
    AppEntry {
        id: text(app.id()),
        name: app.display_name().into(),
        generic: text(app.generic_name()),
        keywords: app.keywords().into_iter().map(String::from).collect(),
        comment: text(app.description()),
        exec: text(app.string("Exec")),
        icon: text(app.string("Icon")),
        terminal: app.boolean("Terminal"),
        visible: app.should_show(),
        directory: app.string("Path").filter(|path| !path.is_empty()).map(|path| PathBuf::from(path.as_str())),
        actions: app.list_actions().into_iter().map(|id| AppAction { name: app.action_name(&id).into(), exec: keys.string(&format!("Desktop Action {id}"), "Exec").map(String::from).unwrap_or_default(), id: id.into() }).collect(),
        file,
    }
}

pub fn applications() -> Vec<AppEntry> {
    gio::AppInfo::all().into_iter().filter_map(|info| info.downcast::<DesktopAppInfo>().ok()).map(|app| entry(&app)).filter(|entry| !entry.id.is_empty() && !entry.exec.is_empty()).collect()
}

pub fn executable_folders() -> Vec<PathBuf> {
    std::env::var_os("PATH").map(|path| std::env::split_paths(&path).collect()).unwrap_or_default()
}

pub fn executables() -> Vec<String> {
    //the names of every executable on PATH, sorted and without repeats
    let mut names: Vec<String> = executable_folders()
        .iter()
        .filter_map(|folder| std::fs::read_dir(folder).ok())
        .flat_map(|entries| entries.flatten())
        .filter(|entry| std::fs::metadata(entry.path()).is_ok_and(|metadata| metadata.is_file() && metadata.permissions().mode() & 0o111 != 0))
        .filter_map(|entry| entry.file_name().into_string().ok())
        .collect();
    names.sort();
    names.dedup();
    names
}

fn content_type(path: &Path) -> Option<String> {
    gio::File::for_path(path).query_info("standard::content-type", gio::FileQueryInfoFlags::NONE, gio::Cancellable::NONE).ok()?.content_type().map(String::from)
}

pub fn handlers(path: &Path) -> Vec<(String, String)> {
    //the ids and names of the applications registered for the file's type, the default first
    let Some(kind) = content_type(path) else { return vec![] };
    let named = |info: gio::AppInfo| info.id().map(|id| (String::from(id), String::from(info.display_name())));
    gio::AppInfo::default_for_type(&kind, false).into_iter().chain(gio::AppInfo::all_for_type(&kind)).filter_map(named).fold(Vec::new(), |mut all, handler| {
        if !all.contains(&handler) {
            all.push(handler);
        }
        all
    })
}

pub fn can_execute(path: &Path) -> bool {
    //true for a file with the executable bit whose content type can be a program
    std::fs::metadata(path).is_ok_and(|metadata| metadata.is_file() && metadata.permissions().mode() & 0o111 != 0) && content_type(path).is_some_and(|kind| gio::content_type_can_be_executable(&kind))
}

pub fn trash(path: &Path) -> Result<(), String> {
    gio::File::for_path(path).trash(gio::Cancellable::NONE).map_err(|error| error.message().to_string())
}

pub fn special_folders() -> Vec<PathBuf> {
    use gio::glib::UserDirectory::*;
    [Desktop, Documents, Downloads, Music, Pictures, PublicShare, Templates, Videos].into_iter().filter_map(gio::glib::user_special_dir).collect()
}

fn attribute<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let start = tag.find(&format!("{name}=\""))? + name.len() + 2;
    tag[start..].split('"').next()
}

pub fn recent_files() -> Vec<PathBuf> {
    //the files in the desktop's recently used list that still exist, newest first
    let list = gio::glib::user_data_dir().join("recently-used.xbel");
    let text = std::fs::read_to_string(list).unwrap_or_default();
    let mut found: Vec<(String, PathBuf)> = text
        .split("<bookmark ")
        .skip(1)
        .filter_map(|tag| {
            let uri = attribute(tag, "href")?.replace("&amp;", "&").replace("&apos;", "'").replace("&quot;", "\"").replace("&lt;", "<").replace("&gt;", ">");
            let path = gio::File::for_uri(&uri).path().filter(|path| path.exists())?;
            Some((attribute(tag, "modified").unwrap_or_default().to_string(), path))
        })
        .collect();
    found.sort_by(|a, b| b.0.cmp(&a.0));
    found.into_iter().map(|(_, path)| path).take(300).collect()
}

pub fn notify(summary: &str, body: &str) {
    //prints the message to stderr and shows it as a desktop notification
    eprintln!("wasilah: {summary}: {body}");
    let hints: HashMap<String, gio::glib::Variant> = HashMap::new();
    let message = ("Wasilah", 0u32, "", summary, body, Vec::<String>::new(), hints, -1i32).to_variant();
    let _ = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE).and_then(|bus| bus.call_sync(Some("org.freedesktop.Notifications"), "/org/freedesktop/Notifications", "org.freedesktop.Notifications", "Notify", Some(&message), None, gio::DBusCallFlags::NONE, 2000, gio::Cancellable::NONE));
}

pub fn system_actions() -> Vec<SystemAction> {
    //the session and power actions the system allows without asking for a password
    let allowed = |method: &str| {
        gio::bus_get_sync(gio::BusType::System, gio::Cancellable::NONE)
            .and_then(|bus| bus.call_sync(Some("org.freedesktop.login1"), "/org/freedesktop/login1", "org.freedesktop.login1.Manager", method, None, None, gio::DBusCallFlags::NONE, 2000, gio::Cancellable::NONE))
            .ok()
            .and_then(|reply| reply.get::<(String,)>())
            .is_some_and(|(answer,)| answer == "yes")
    };
    let command = |words: &[&str]| words.iter().map(|word| word.to_string()).collect::<Vec<_>>();
    let session = std::env::var("XDG_SESSION_ID").ok().filter(|_| executable_exists("loginctl"));
    let session_actions = session.iter().flat_map(|id| [SystemAction { id: "lock", command: command(&["loginctl", "lock-session", id]) }, SystemAction { id: "logout", command: command(&["loginctl", "terminate-session", id]) }]);
    let power = [("suspend", "CanSuspend", "suspend"), ("hibernate", "CanHibernate", "hibernate"), ("restart", "CanReboot", "reboot"), ("shutdown", "CanPowerOff", "poweroff")];
    session_actions.chain(power.into_iter().filter(|(_, method, _)| allowed(method)).map(|(id, _, verb)| SystemAction { id, command: command(&["systemctl", verb]) })).collect()
}

pub fn executable_exists(name: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|path| std::env::split_paths(&path).any(|folder| std::fs::metadata(folder.join(name)).is_ok_and(|metadata| metadata.is_file() && metadata.permissions().mode() & 0o111 != 0)))
}

fn scoped(arguments: &[String]) -> Vec<String> {
    //wraps the command in its own systemd user scope when a user manager is running
    let runtime = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).unwrap_or_default();
    if runtime.join("systemd/private").exists() && executable_exists("systemd-run") {
        ["systemd-run", "--user", "--scope", "--quiet", "--collect", "--"].iter().map(|word| word.to_string()).chain(arguments.iter().cloned()).collect()
    } else {
        arguments.to_vec()
    }
}

pub fn spawn(arguments: &[String], directory: Option<&Path>) -> io::Result<()> {
    //starts a program detached from the launcher: own session, own scope, no output
    let arguments = scoped(arguments);
    let (program, rest) = arguments.split_first().ok_or_else(|| io::Error::other("the command is empty"))?;
    let mut command = Command::new(program);
    command.args(rest).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).env_remove("DESKTOP_STARTUP_ID").env_remove("XDG_ACTIVATION_TOKEN");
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

pub fn in_terminal(setting: &str, arguments: Vec<String>) -> Vec<String> {
    //the arguments after the configured terminal command, or after the first known terminal found on PATH
    let known = ["xdg-terminal-exec", "kgx --", "gnome-terminal --", "mate-terminal -x", "xfce4-terminal -x", "tilix -e", "konsole -e", "foot", "alacritty -e", "kitty", "wezterm start --", "urxvt -e", "xterm -e"];
    let configured = split_command(setting);
    let prefix = if configured.is_empty() { known.iter().map(|command| split_command(command)).find(|command| executable_exists(&command[0])).unwrap_or_else(|| split_command("xterm -e")) } else { configured };
    prefix.into_iter().chain(arguments).collect()
}

pub fn shell(line: &str) -> Vec<String> {
    vec!["sh".to_string(), "-c".to_string(), line.to_string()]
}

pub fn url_command(url: &str) -> Vec<String> {
    //the command that opens a URL in its default application, in a new tab for Firefox and its relatives
    let scheme = url.split(':').next().unwrap_or("https");
    let handler = gio::AppInfo::default_for_uri_scheme(scheme).and_then(|info| info.downcast::<DesktopAppInfo>().ok()).map(|app| entry(&app));
    let relatives = ["firefox", "librewolf", "waterfox", "floorp", "icecat", "zen", "palemoon", "torbrowser", "mullvad"];
    match handler {
        Some(app) if relatives.iter().any(|name| app.id.to_lowercase().contains(name) || command_name(&app.exec).to_lowercase().contains(name)) => {
            let arguments = expand_exec(&app, &app.exec, &[]);
            arguments.into_iter().take(1).chain(["--new-tab".to_string(), url.to_string()]).collect()
        }
        Some(app) if !app.exec.is_empty() => {
            let arguments = expand_exec(&app, &app.exec, &[url.to_string()]);
            if arguments.iter().any(|argument| argument == url) { arguments } else { arguments.into_iter().chain([url.to_string()]).collect() }
        }
        _ => vec!["xdg-open".to_string(), url.to_string()],
    }
}

pub fn uri(path: &Path) -> String {
    gio::File::for_path(path).uri().into()
}

pub fn set_notifier(_: impl Fn(&str, &str) + Send + Sync + 'static) {
    //Linux notifications go over D-Bus, so there is nothing to register
}
