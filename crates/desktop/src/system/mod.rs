#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use linux::*;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
pub use macos::*;

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::*;

#[cfg(not(target_os = "linux"))]
mod shared;
#[cfg(not(target_os = "linux"))]
pub use shared::*;

#[derive(Clone, Debug, PartialEq)]
pub struct SystemAction {
    pub id: &'static str,
    pub command: Vec<String>,
}
