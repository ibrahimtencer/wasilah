use std::path::{Path, PathBuf};
use std::sync::OnceLock;

type Notifier = Box<dyn Fn(&str, &str) + Send + Sync>;

static NOTIFIER: OnceLock<Notifier> = OnceLock::new();

pub fn set_notifier(notifier: impl Fn(&str, &str) + Send + Sync + 'static) {
    //the app shows notifications itself, so it registers how
    let _ = NOTIFIER.set(Box::new(notifier));
}

pub fn notify(summary: &str, body: &str) {
    match NOTIFIER.get() {
        Some(notifier) => notifier(summary, body),
        None => eprintln!("wasilah: {summary}: {body}"),
    }
}

pub fn handlers(_: &Path) -> Vec<(String, String)> {
    //Open with is offered on Linux only
    vec![]
}

pub fn trash(path: &Path) -> Result<(), String> {
    trash::delete(path).map_err(|error| error.to_string())
}

pub fn recent_files() -> Vec<PathBuf> {
    //the recently used list is read on Linux only
    vec![]
}

pub fn uri(path: &Path) -> String {
    let text = path.to_string_lossy().replace('\\', "/");
    let encoded: String = text.bytes().map(|byte| if byte.is_ascii_alphanumeric() || b"-_.~/:".contains(&byte) { (byte as char).to_string() } else { format!("%{byte:02X}") }).collect();
    if encoded.starts_with('/') { format!("file://{encoded}") } else { format!("file:///{encoded}") }
}

pub fn home_folders(home: &Path, names: &[&str]) -> Vec<PathBuf> {
    names.iter().map(|name| home.join(name)).filter(|folder| folder.is_dir()).collect()
}

pub fn path_folders(extra: &[&str]) -> Vec<PathBuf> {
    //PATH, then folders that apps started from Finder or Explorer may not have on it
    let listed = std::env::var_os("PATH").map(|path| std::env::split_paths(&path).collect::<Vec<_>>()).unwrap_or_default();
    listed.into_iter().chain(extra.iter().map(PathBuf::from)).fold(Vec::new(), |mut all, folder| {
        if !all.contains(&folder) {
            all.push(folder);
        }
        all
    })
}
