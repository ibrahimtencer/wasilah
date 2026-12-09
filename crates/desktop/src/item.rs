use std::ops::Range;
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq)]
pub enum Icon {
    None,
    //an icon theme name or an image file's path
    Name(String),
    //the icon for this file's type
    ForFile(PathBuf),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Target {
    //an application, by its id
    App(String),
    Command(String),
    File(PathBuf),
    Url(String),
    Text(String),
    //an emoji or symbol, copied and counted as a use
    Character(String),
    Snippet(PathBuf),
    Password(String),
    System(Vec<String>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    //stable across sessions; equal ids from two sources mean the same thing
    pub id: String,
    pub title: String,
    //character ranges of the title to highlight
    pub ranges: Vec<Range<usize>>,
    pub detail: String,
    pub icon: Icon,
    pub rank: u32,
    pub plugin: &'static str,
    pub target: Target,
}
