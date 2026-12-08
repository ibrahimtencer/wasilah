use std::fs;
use std::io;
use std::path::Path;

pub fn write(path: &Path, contents: &str) -> io::Result<()> {
    //replaces the file in one step, writing through a symlink to the file it points at
    let target = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let folder = target.parent().unwrap_or(Path::new("."));
    fs::create_dir_all(folder)?;
    let partial = folder.join(format!(".{}.partial", target.file_name().unwrap_or_default().to_string_lossy()));
    fs::write(&partial, contents)?;
    fs::rename(&partial, &target)
}

pub fn read(path: &Path) -> Option<String> {
    fs::read_to_string(path).ok()
}
