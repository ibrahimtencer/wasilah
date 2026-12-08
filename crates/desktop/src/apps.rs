use std::path::PathBuf;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct AppAction {
    pub id: String,
    pub name: String,
    pub exec: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct AppEntry {
    pub id: String,
    pub name: String,
    pub generic: String,
    pub keywords: Vec<String>,
    pub comment: String,
    pub exec: String,
    pub icon: String,
    pub terminal: bool,
    //false for entries the user should not see in a list, which can still lend their name to a command
    pub visible: bool,
    pub file: PathBuf,
    pub directory: Option<PathBuf>,
    pub actions: Vec<AppAction>,
}

pub fn split_command(text: &str) -> Vec<String> {
    //splits a command line into arguments, honoring quotes and backslashes
    let mut arguments = Vec::new();
    let mut current: Option<String> = None;
    let mut quote = None;
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        match (c, quote) {
            ('\\', Some('\'')) => current.get_or_insert_default().push(c),
            ('\\', _) => current.get_or_insert_default().extend(chars.next()),
            (_, Some(open)) if c == open => quote = None,
            ('"' | '\'', None) => {
                quote = Some(c);
                current.get_or_insert_default();
            }
            (_, None) if c.is_whitespace() => arguments.extend(current.take()),
            _ => current.get_or_insert_default().push(c),
        }
    }
    arguments.extend(current);
    arguments
}

pub fn command_name(exec: &str) -> String {
    //the program's file name, skipping an env wrapper and its assignments
    let arguments = split_command(exec);
    let program = arguments.iter().find(|argument| !(argument.contains('=') || argument.ends_with("env"))).or(arguments.first());
    program.and_then(|program| program.rsplit('/').next()).unwrap_or_default().to_string()
}

pub fn expand_exec(entry: &AppEntry, exec: &str, targets: &[String]) -> Vec<String> {
    //fills in the field codes of a desktop entry's Exec line
    split_command(exec)
        .into_iter()
        .flat_map(|argument| match argument.as_str() {
            "%f" | "%u" => targets.iter().take(1).cloned().collect(),
            "%F" | "%U" => targets.to_vec(),
            "%i" if !entry.icon.is_empty() => vec!["--icon".to_string(), entry.icon.clone()],
            "%i" => vec![],
            "%c" => vec![entry.name.clone()],
            "%k" => vec![entry.file.to_string_lossy().into_owned()],
            _ => {
                let mut chars = argument.chars();
                vec![std::iter::from_fn(|| chars.next().map(|c| if c == '%' { chars.next().filter(|code| *code == '%').map(String::from).unwrap_or_default() } else { c.to_string() })).collect()]
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splitting_honors_quotes_and_escapes() {
        assert_eq!(split_command("a  'b c' \"d \\\" e\" f\\ g ''"), vec!["a", "b c", "d \" e", "f g", ""]);
        assert_eq!(split_command("  "), Vec::<String>::new());
    }

    #[test]
    fn command_names_skip_env() {
        assert_eq!(command_name("/usr/bin/firefox %u"), "firefox");
        assert_eq!(command_name("env GDK_BACKEND=x11 /opt/app/run --flag"), "run");
        assert_eq!(command_name(""), "");
    }

    #[test]
    fn field_codes() {
        let entry = AppEntry { name: "Editor".into(), icon: "edit".into(), file: "/a/e.desktop".into(), ..AppEntry::default() };
        let files = vec!["/x".to_string(), "/y".to_string()];
        assert_eq!(expand_exec(&entry, "ed %i --name %c %f --all %F 100%% --key=%k%d", &files), vec!["ed", "--icon", "edit", "--name", "Editor", "/x", "--all", "/x", "/y", "100%", "--key="]);
        assert_eq!(expand_exec(&entry, "ed %U", &[]), vec!["ed"]);
    }
}
