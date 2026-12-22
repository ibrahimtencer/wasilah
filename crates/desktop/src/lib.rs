//highlight ranges are lists, and a list of one range is common
#![allow(clippy::single_range_in_vec_init)]

pub mod actions;
pub mod apps;
#[cfg(target_os = "linux")]
pub mod autostart;
pub mod copy;
pub mod files;
pub mod indexing;
pub mod item;
pub mod loading;
pub mod paths;
pub mod plugins;
pub mod process;
pub mod search;
pub mod session;
pub mod settings;
pub mod sources;
pub mod store;
pub mod system;
pub mod watch;
pub mod world;

pub const VERSION: &str = env!("WASILAH_VERSION");
