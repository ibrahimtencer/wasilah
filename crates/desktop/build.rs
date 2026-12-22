use std::process::Command;

fn git(arguments: &[&str]) -> Option<String> {
    let output = Command::new("git").args(arguments).current_dir(env!("CARGO_MANIFEST_DIR")).output().ok().filter(|output| output.status.success())?;
    String::from_utf8(output.stdout).ok().map(|text| text.trim().to_string()).filter(|text| !text.is_empty())
}

fn main() {
    //the patch number counts the commits since the workspace version line last changed, so each commit gets its own version
    let workspace = concat!(env!("CARGO_MANIFEST_DIR"), "/../../Cargo.toml");
    let changed = git(&["log", "-1", "-G^version = ", "--format=%H", "--", workspace]);
    let count = changed.and_then(|commit| git(&["rev-list", "--count", &format!("{commit}..HEAD")]));
    let version = count.map_or_else(|| env!("CARGO_PKG_VERSION").to_string(), |count| format!("{}.{}.{count}", env!("CARGO_PKG_VERSION_MAJOR"), env!("CARGO_PKG_VERSION_MINOR")));
    println!("cargo:rustc-env=WASILAH_VERSION={version}");
    if let Some(folder) = git(&["rev-parse", "--absolute-git-dir"]) {
        println!("cargo:rerun-if-changed={folder}/logs/HEAD");
    }
    println!("cargo:rerun-if-changed={workspace}");
}
