# Wasilah

Wasilah is a launcher for Linux that works entirely from the keyboard. A hotkey shows a small window with a text field; typing searches your applications, commands, files, and bookmarks, and plugins answer things like arithmetic, unit conversions, and dates as you type. Enter acts on the chosen result, and Tab picks another action for it, such as opening a file's folder.

The search, ranking, and behavior live in shared Rust code, with a native GTK 4 window on top. Windows (WPF) and macOS (AppKit) apps sit on the same shared code, but they have not been built or tested yet.

## Features

- Fuzzy and initial-letter matching, so "ffx" and "ff" both find Firefox
- Ranking that learns from what you pick, including which result you choose for a given abbreviation
- Works under X11 (with or without a compositor) and Wayland
- Settings and keymap in plain text files that reload as soon as you save them, plus a preferences window that edits them in place and keeps your comments
- Starts once: launching it again shows or hides the running window

## Plugins

| Plugin                | What it does                                                                             |
| --------------------- | ---------------------------------------------------------------------------------------- |
| Applications          | Starts installed applications, with their extra actions such as New Private Window       |
| Commands              | Runs any program on your PATH, with arguments; Ctrl+Shift+X shows its output in a window |
| Directories           | Opens your user folders and the folders of recently used files                           |
| File Index            | Finds files and folders by name inside folders you list                                  |
| Recent Folders Search | Finds files by name in the folders of recently used documents                            |
| Open Path             | Opens a path or web address you type                                                     |
| Calculator            | Answers arithmetic, functions, and unit conversions                                      |
| Date and Time         | Offers the current date and time, and decodes Unix timestamps                            |
| Dice                  | Rolls dice such as `3d6+2` (needs `rolldice`)                                            |
| Clipboard History     | Remembers the last 50 texts copied during the session                                    |
| Snippets              | Copies the text files in your snippets folder                                            |
| Emoji and Symbols     | Copies emoji and symbols found by name after a colon, such as `:fire`                    |
| Password Store        | Copies passwords from [pass](https://www.passwordstore.org/) (needs `pass`)              |
| System                | Locks the screen, logs out, suspends, restarts, and shuts down                           |
| Bookmarks             | Opens Firefox and Chrome bookmarks                                                       |

Ctrl+S searches the web for the typed text with the engines listed in the settings file.

## Installing on Linux

Wasilah needs Rust (2024 edition), GTK 4, gtk4-layer-shell, and libqalculate's `qalc`, which does its calculating. The dice and password plugins also need `rolldice` and `pass`. On Arch Linux:

```sh
sudo pacman -S rust gtk4 gtk4-layer-shell libqalculate pass
```

Then build and install it:

```sh
cargo install --locked --path crates/linux
```

### Setting a hotkey

The hotkey that shows and hides the window is whatever key the keymap binds to `activate`, Ctrl+Space by default. On X11, Wasilah grabs that key itself, unless another program already holds it. Under Wayland on KDE, GNOME 48 or later, and Hyprland, it asks the desktop for the key through the GlobalShortcuts portal. On other Wayland compositors, bind a key to run `wasilah`, which shows or hides the running window.

## Configuration

Wasilah reads these files from `~/.config/wasilah` (or `$XDG_CONFIG_HOME/wasilah`):

- `wasilah.toml` holds the settings. Every key is optional; `wasilah --default-settings` prints the full file with a comment on each key.
- `wasilah_keymap.conf` holds the shortcuts, one `key = action` per line, laid over the defaults. `wasilah --default-keymap` prints the defaults, and `wasilah --check-keymap` reports problems in your file.
- `snippets/` holds the text files the Snippets plugin copies.

Ctrl+, opens the preferences window. Run `wasilah --help` for the command-line options.

## Building

`scripts/cargo` runs cargo with the build output in `~/.cache/wasilah/build`, trimming output older than three days first:

```sh
scripts/cargo build
scripts/cargo test
```

`scripts/build-windows` and `scripts/build-macos` cross-compile the Windows and macOS apps from Linux; the comment at the top of each lists what it needs.

## License

MIT. See [LICENSE](LICENSE).
