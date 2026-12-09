use std::path::{MAIN_SEPARATOR, MAIN_SEPARATOR_STR};

pub fn tilde(path: &str, home: &str) -> String {
    //writes the home folder as ~
    match path.strip_prefix(home) {
        Some(rest) if !home.is_empty() && (rest.is_empty() || rest.starts_with(MAIN_SEPARATOR)) => format!("~{rest}"),
        _ => path.to_string(),
    }
}

pub fn file_line(path: &str, home: &str, limit: usize) -> String {
    //the full path, cut in the middle when longer than the limit
    let chars: Vec<char> = tilde(path, home).chars().collect();
    if chars.len() <= limit.max(3) {
        chars.into_iter().collect()
    } else {
        let head = (limit.max(3) - 1) / 2;
        let tail = limit.max(3) - 1 - head;
        chars[..head].iter().chain(&['…']).chain(&chars[chars.len() - tail..]).collect()
    }
}

pub fn folder_line(path: &str, home: &str) -> String {
    //the last four parts of the path, with the leading ~ or / kept only when it comes right before them
    let short = tilde(path, home);
    let parts: Vec<&str> = short.split(MAIN_SEPARATOR).filter(|part| !part.is_empty() && *part != "~").collect();
    if parts.len() <= 4 { short } else { format!("…{MAIN_SEPARATOR}{}", parts[parts.len() - 4..].join(MAIN_SEPARATOR_STR)) }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn home_becomes_a_tilde() {
        assert_eq!(tilde("/home/sam/notes.txt", "/home/sam"), "~/notes.txt");
        assert_eq!(tilde("/home/sam", "/home/sam"), "~");
        assert_eq!(tilde("/home/samantha/notes.txt", "/home/sam"), "/home/samantha/notes.txt");
    }

    #[test]
    fn long_file_paths_are_cut_in_the_middle() {
        assert_eq!(file_line("/home/sam/a.txt", "/home/sam", 40), "~/a.txt");
        assert_eq!(file_line("/home/sam/documents/reports/2026/summary.txt", "/home/sam", 21), "~/document…ummary.txt");
    }

    #[test]
    fn folders_show_their_last_four_parts() {
        assert_eq!(folder_line("/home/sam/a/b/c/d/e", "/home/sam"), "…/b/c/d/e");
        assert_eq!(folder_line("/home/sam/b/c/d/e", "/home/sam"), "~/b/c/d/e");
        assert_eq!(folder_line("/b/c/d/e", "/home/sam"), "/b/c/d/e");
        assert_eq!(folder_line("/a/b/c/d/e", "/home/sam"), "…/b/c/d/e");
        assert_eq!(folder_line("/home/sam", "/home/sam"), "~");
    }
}
