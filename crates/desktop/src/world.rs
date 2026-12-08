use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use crate::apps::AppEntry;
use crate::paths::Paths;
use crate::settings::Settings;
use crate::store::{State, Usage};
use crate::system::SystemAction;

#[derive(Clone, Debug, PartialEq)]
pub struct Indexed {
    pub name: String,
    pub path: PathBuf,
    pub folder: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Bookmark {
    pub title: String,
    pub url: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SearchEngine {
    pub name: String,
    //a URL with {searchTerms} where the query goes
    pub template: String,
}

pub type Listings = Arc<Mutex<HashMap<PathBuf, (SystemTime, Vec<Indexed>)>>>;

//everything a search reads, cheap to clone into worker threads
#[derive(Clone, Default)]
pub struct World {
    pub settings: Arc<Settings>,
    pub paths: Arc<Paths>,
    pub apps: Arc<Vec<AppEntry>>,
    pub executables: Arc<Vec<String>>,
    //the Directories source's folders
    pub folders: Arc<Vec<PathBuf>>,
    //the folders where recently used documents live
    pub recent_folders: Arc<Vec<PathBuf>>,
    pub index: Arc<Vec<Indexed>>,
    pub usage: Arc<Usage>,
    pub state: Arc<State>,
    //newest first
    pub clipboard: Arc<Vec<String>>,
    pub passwords: Arc<Vec<String>>,
    pub bookmarks: Arc<Vec<Bookmark>>,
    pub engines: Arc<Vec<SearchEngine>>,
    pub system: Arc<Vec<SystemAction>>,
    //ids of plugins whose program is missing
    pub unavailable: Arc<Vec<&'static str>>,
    pub listings: Listings,
}

impl World {
    pub fn enabled(&self, plugin: &str) -> bool {
        !self.unavailable.contains(&plugin) && !self.settings.disabled_plugins.iter().any(|disabled| disabled == plugin)
    }
}
