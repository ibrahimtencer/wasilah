//wording shared by every app's windows and notifications; braces mark text filled in with fill

pub const MENU: &str = "Menu";
pub const PREFERENCES: &str = "Preferences";
pub const PREFERENCES_TITLE: &str = "Wasilah Preferences";
pub const GENERAL: &str = "General";
pub const PLUGINS: &str = "Plugins";
pub const LOGIN: &str = "Start Wasilah when you log in";
pub const SHOW_ON_STARTUP: &str = "Show the window when Wasilah starts";
pub const SETTINGS_WINDOW: &str = "Open this window for Preferences, instead of the settings file";
pub const AUTO_SHOW_LIST: &str = "Open the result list as you type";
pub const WRAP_AROUND: &str = "Wrap around from the last result to the first";
pub const FUZZY: &str = "Match letters anywhere in a name, in order (fuzzy matching)";
pub const INITIALS: &str = "Match the first letters of words (initials)";
pub const SHORTCUTS: &str = "Shortcuts";
pub const SHORTCUTS_HELP: &str = "Click a shortcut, then press the new keys. Backspace removes it, and Escape cancels.";
pub const RECORDING: &str = "Press a shortcut…";
pub const NO_SHORTCUT: &str = "None";
pub const DEFAULTS: &str = "Default files";
pub const DEFAULTS_HELP: &str = "Save a copy of the settings file or the keymap as they come, with every default written out.";
pub const EXPORT_SETTINGS: &str = "Save Default Settings…";
pub const EXPORT_KEYMAP: &str = "Save Default Keymap…";
pub const EXPORT_NOT_SAVED: &str = "The file was not saved";
pub const CONFIGURE: &str = "Configure";
pub const UNAVAILABLE: &str = "Unavailable: the {program} program is not installed.";
pub const SWITCH_TOOLTIP: &str = "Turn {plugin} on or off";
pub const CONFIG_TITLE: &str = "{plugin} settings";
pub const SETTING_NOT_SAVED: &str = "The setting was not saved";
pub const SHORTCUT_NOT_SAVED: &str = "The shortcut was not saved";
pub const LOGIN_NOT_CHANGED: &str = "Startup on login was not changed";
pub const SETTINGS_NOT_OPENED: &str = "The settings file did not open";
pub const SHORTCUT_TAKEN: &str = "A shortcut is taken";
pub const SHORTCUT_TAKEN_BODY: &str = "Another program already uses {shortcuts}, so it will not show the launcher.";
pub const KEYMAP_UNREADABLE: &str = "Some shortcuts could not be read";
pub const SETTINGS_MISTAKE: &str = "The settings file has a mistake";
pub const SETTINGS_KEPT: &str = "{problem}\nThe settings in use stay as they were.";
pub const SETTINGS_DEFAULT: &str = "{problem}\nThe default settings are in use.";
pub const TRAY_SHOW: &str = "Show Wasilah";
pub const TRAY_QUIT: &str = "Quit Wasilah";
pub const OUTPUT_RUNNING: &str = "Running… Escape closes the window and stops the command.";
pub const OUTPUT_FINISHED: &str = "Finished";
pub const OUTPUT_EMPTY: &str = "Finished with no output";
pub const OUTPUT_FAILED: &str = "Exited with status {status}";
pub const OUTPUT_KILLED: &str = "Stopped by signal {signal}";
pub const OUTPUT_CUT: &str = "\n[The rest of the output is not shown.]\n";
pub const OUTPUT_NOT_STARTED: &str = "The command did not start";
pub const HELP: &str = "Usage: wasilah [--show | --no-show]
       wasilah --default-settings | --default-keymap | --check-keymap

Starts the launcher, or shows or hides the window of the one already running.

  --show              show the window on start, whatever show-on-startup says
  --no-show           start hidden, whatever show-on-startup says
  --default-settings  print the default settings file, with its comments
  --default-keymap    print the default keymap file
  --check-keymap      print the problems in the keymap file, or say there are none
  --help              print this help
  --version           print the version

To save a default file, redirect it, as in: wasilah --default-keymap > wasilah_keymap.conf";

pub fn fill(template: &str, name: &str, value: &str) -> String {
    template.replace(&format!("{{{name}}}"), value)
}
