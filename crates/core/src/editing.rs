pub fn word_before(text: &[char], at: usize) -> usize {
    //the start of the word before a position, past any spaces in between
    let spaces = text[..at].iter().rev().take_while(|c| c.is_whitespace()).count();
    at - spaces - text[..at - spaces].iter().rev().take_while(|c| !c.is_whitespace()).count()
}

pub fn word_after(text: &[char], at: usize) -> usize {
    //the end of the word after a position, past any spaces in between
    let spaces = text[at..].iter().take_while(|c| c.is_whitespace()).count();
    at + spaces + text[at + spaces..].iter().take_while(|c| !c.is_whitespace()).count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_end_at_spaces() {
        let text: Vec<char> = "tool  one two".chars().collect();
        assert_eq!([13, 10, 9, 6, 3, 0].map(|at| word_before(&text, at)), [10, 6, 6, 0, 0, 0]);
        assert_eq!([0, 2, 4, 6, 10, 13].map(|at| word_after(&text, at)), [4, 4, 9, 9, 13, 13]);
    }
}
