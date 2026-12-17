use std::cell::{Cell, RefCell};
use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use gtk::prelude::*;
use gtk::{gdk, gio, glib};
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use relm4::{Component, ComponentParts, ComponentSender};
use wasilah_core::keymap::{Combo, KeyPress, Keymap, format_combo};
use wasilah_core::position::{Length, Rect, parse_length, place};
use wasilah_desktop::item::{Icon, Item};
use wasilah_desktop::loading::{self, Kind, Part};
use wasilah_desktop::paths::Paths;
use wasilah_desktop::session::{Effect, Row, Session};
use wasilah_desktop::settings::Settings;
use wasilah_desktop::sources::text::with_copied;
use wasilah_desktop::{actions, copy, files, system, watch};

use crate::keys::{self, Sides};
use crate::upgrade::{self, Executable, Stamp};
use crate::x11::{Hotkeys, X};
use crate::{preferences, shape};

const PANEL_WIDTH: i32 = 640;
const RADIUS: i32 = 12;
//the panel's CSS margin, which holds its shadow
const SHADOW: i32 = 24;

#[derive(Debug)]
pub enum Msg {
    //show or hide, with the X time of the key press that asked, or 0
    Toggle(u32),
    Hide,
    Quit,
    Press(KeyPress, Option<char>),
    Clicked(usize),
    ClickedAt(f64, f64),
    Results(u64, Vec<Item>),
    Timeout(u64),
    Pasted(String),
    //the text field's text, selection, or cursor changed by the mouse or its menu
    FieldChanged,
    Copied(String),
    //something a part depends on changed; reload it once things settle
    Changed(Kind),
    Reload(Kind),
    Loaded(Part),
    ConfigChanged,
    Active(bool),
    Resized(i32, i32),
    Settle,
    Tick,
    Preferences,
    MenuClosed,
    Restyle,
    Taken(Vec<Combo>),
    //the folder holding the program's own file changed
    ExecutableChanged,
    //checks whether that file changed and has settled, with its stamp at the last check
    CheckExecutable(Option<Stamp>),
    Verified(Stamp, bool),
    Restart(Stamp),
    //the shortcut asked to show the window while a new program file was being checked, with the key press time, the file's stamp, and whether it starts
    ShowUpgraded(u32, Stamp, bool),
}

#[derive(Clone, Copy, PartialEq)]
struct Placed {
    //in application pixels
    monitor: Rect,
    scale: i32,
    x: i32,
    y: i32,
}

pub struct Launcher {
    session: Session,
    keymap: Keymap,
    paths: Paths,
    settings_text: String,
    keymap_text: String,
    x: Option<Arc<X>>,
    hotkeys: Option<Hotkeys>,
    //a full-screen layer surface on Wayland, with the panel placed inside it
    layer: bool,
    flat: Rc<Cell<bool>>,
    shown: bool,
    was_active: bool,
    placed: Option<Placed>,
    sent: Cell<(i32, i32)>,
    surface_size: (i32, i32),
    sides: Rc<Cell<Sides>>,
    pending: Vec<Kind>,
    scroll: Cell<f64>,
    drawn_rows: RefCell<Option<Vec<Row>>>,
    ticking: Option<glib::SourceId>,
    //set while the window updates the text field, so its own changes are not read back
    syncing: Rc<Cell<bool>>,
    rescan: Option<glib::SourceId>,
    theme: (Option<glib::GString>, bool),
    _watchers: Vec<notify::RecommendedWatcher>,
    index_watcher: Option<notify::RecommendedWatcher>,
    preferences: Option<gtk::Window>,
    executable: Option<Executable>,
    checking_executable: bool,
    //a new program file that failed to start, so it is not tried again
    broken_executable: Option<Stamp>,
    menu_open: Rc<Cell<bool>>,
    portal: Option<crate::portal::Binding>,
    portal_combos: Vec<Combo>,
    toggle: relm4::Sender<Msg>,
    _monitor: gio::AppInfoMonitor,
    _hold: gio::ApplicationHoldGuard,
}

pub struct Widgets {
    window: gtk::Window,
    wrapper: gtk::Box,
    panel: gtk::Box,
    text: gtk::Text,
    field: gtk::Box,
    field_icon: gtk::Image,
    field_scroll: gtk::ScrolledWindow,
    field_title: gtk::Label,
    description: gtk::Box,
    detail: gtk::Label,
    action: gtk::Label,
    list: gtk::Box,
    status: gtk::Label,
    footer: gtk::Label,
    outline: gtk::DrawingArea,
}

fn markup(title: &str, ranges: &[Range<usize>]) -> String {
    //underlines the matched characters
    let chars: Vec<char> = title.chars().collect();
    let piece = |range: Range<usize>| glib::markup_escape_text(&chars[range.start.min(chars.len())..range.end.min(chars.len())].iter().collect::<String>()).to_string();
    let (text, end) = ranges.iter().fold((String::new(), 0), |(text, from), range| (format!("{text}{}<u>{}</u>", piece(from..range.start.max(from)), piece(range.start.max(from)..range.end.max(from))), range.end.max(from)));
    format!("{text}{}", piece(end..chars.len()))
}

fn set_icon(image: &gtk::Image, icon: &Icon) {
    //a missing icon falls back to its symbolic variant, which takes the text color
    let theme = gtk::IconTheme::for_display(&image.display());
    match icon {
        Icon::Name(name) if name.starts_with('/') => image.set_from_file(Some(name)),
        Icon::Name(name) if theme.has_icon(name) => image.set_icon_name(Some(name)),
        Icon::Name(name) if theme.has_icon(&format!("{name}-symbolic")) => image.set_icon_name(Some(&format!("{name}-symbolic"))),
        Icon::ForFile(path) => image.set_from_gicon(&gio::content_type_get_icon(&gio::content_type_guess(Some(path), None::<&[u8]>).0)),
        _ => image.set_icon_name(Some(if theme.has_icon("application-x-executable") { "application-x-executable" } else { "application-x-executable-symbolic" })),
    }
}

fn label(class: &str) -> gtk::Label {
    let label = gtk::Label::builder().xalign(0.0).single_line_mode(true).build();
    label.add_css_class(class);
    label
}

fn filling_label(class: &str, ellipsize: gtk::pango::EllipsizeMode) -> gtk::Label {
    //a label as wide as its space whose text never widens the panel, since GTK sizes the panel by its labels' full text
    let label = label(class);
    label.set_ellipsize(ellipsize);
    label.set_max_width_chars(1);
    label.set_hexpand(true);
    label
}

fn row_widget(row: &Row) -> gtk::Box {
    let line = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    line.add_css_class("row");
    if row.selected {
        line.add_css_class("selected");
    }
    let icon = gtk::Image::builder().pixel_size(32).build();
    set_icon(&icon, &row.icon);
    let texts = gtk::Box::builder().orientation(gtk::Orientation::Vertical).hexpand(true).valign(gtk::Align::Center).build();
    let title = filling_label("title", gtk::pango::EllipsizeMode::End);
    title.set_markup(&markup(&row.title, &row.ranges));
    texts.append(&title);
    if !row.detail.is_empty() {
        let detail = filling_label("detail", gtk::pango::EllipsizeMode::Middle);
        detail.set_text(&row.detail);
        texts.append(&detail);
    }
    let action = label("action");
    action.set_text(&row.action);
    line.append(&icon);
    line.append(&texts);
    line.append(&action);
    line
}

fn display_of(window: &gtk::Window) -> gdk::Display {
    WidgetExt::display(window)
}

pub(crate) fn xid(window: &gtk::Window) -> Option<u32> {
    window.surface().and_downcast::<gdk4_x11::X11Surface>().map(|surface| surface.xid() as u32)
}

pub(crate) fn monitor_at(display: &gdk::Display, point: Option<(i32, i32)>) -> Option<(Rect, i32)> {
    //the monitor holding a point given in device pixels, or else the first monitor
    let monitors: Vec<gdk::Monitor> = display.monitors().iter::<gdk::Monitor>().flatten().collect();
    let described = |monitor: &gdk::Monitor| {
        let area = monitor.geometry();
        (Rect { x: area.x(), y: area.y(), width: area.width(), height: area.height() }, monitor.scale_factor().max(1))
    };
    let holds = |(area, scale): &(Rect, i32)| point.is_some_and(|(x, y)| x >= area.x * scale && x < (area.x + area.width) * scale && y >= area.y * scale && y < (area.y + area.height) * scale);
    monitors.iter().map(described).find(holds).or_else(|| monitors.first().map(described))
}

impl Launcher {
    fn settings(&self) -> &Settings {
        &self.session.world.settings
    }

    fn margin(&self) -> i32 {
        if self.flat.get() { 0 } else { SHADOW }
    }

    fn panel_height(&self, widgets: &Widgets) -> i32 {
        widgets.panel.measure(gtk::Orientation::Vertical, PANEL_WIDTH + 2 * self.margin()).1 - 2 * self.margin()
    }

    fn target(&self, monitor: Rect, height: i32) -> (i32, i32) {
        let settings = self.settings();
        let length = |text: &str| parse_length(text).unwrap_or(Length::Percent(50.0));
        place(&settings.position_anchor, length(&settings.position_x), length(&settings.position_y), monitor, (PANEL_WIDTH, height))
    }

    fn render(&self, widgets: &Widgets) {
        let view = self.session.view();
        let empty = view.typed.is_empty();
        self.syncing.set(true);
        if widgets.text.text() != view.typed {
            widgets.text.set_text(&view.typed);
        }
        if widgets.text.placeholder_text().as_deref() != Some(view.placeholder.as_str()) {
            widgets.text.set_placeholder_text(Some(&view.placeholder));
        }
        let anchor = if view.cursor == view.selection.start { view.selection.end } else { view.selection.start };
        widgets.text.select_region(anchor as i32, view.cursor as i32);
        self.syncing.set(false);
        let compact = view.rows.is_none() && !(self.settings().auto_show_list && empty);
        widgets.field.set_visible(compact);
        widgets.description.set_visible(compact && self.settings().extended_info);
        match &view.field {
            Some(row) => {
                let shown = markup(&row.title, &row.ranges);
                if widgets.field_title.label() != shown {
                    self.scroll.set(0.0);
                    widgets.field_scroll.hadjustment().set_value(0.0);
                }
                widgets.field_title.set_markup(&shown);
                set_icon(&widgets.field_icon, &row.icon);
                widgets.detail.set_text(&row.detail);
                widgets.action.set_text(&row.action);
            }
            None => {
                widgets.field_title.set_text("");
                widgets.field_icon.set_icon_name(None);
                widgets.detail.set_text("");
                widgets.action.set_text("");
            }
        }
        //rows are rebuilt only when they change, so a row under the pointer stays put between press and release
        let rows = view.rows.clone().unwrap_or_default();
        if self.drawn_rows.borrow().as_ref() != Some(&rows) {
            while let Some(child) = widgets.list.first_child() {
                widgets.list.remove(&child);
            }
            rows.iter().for_each(|row| widgets.list.append(&row_widget(row)));
            self.drawn_rows.replace(Some(rows));
        }
        widgets.list.set_visible(view.rows.as_ref().is_some_and(|rows| !rows.is_empty()));
        [(&widgets.status, &view.status), (&widgets.footer, &view.footer)].iter().for_each(|(label, text)| {
            label.set_text(text);
            label.set_visible(view.rows.is_some() && !text.is_empty());
        });
        let color = widgets.panel.color();
        if 0.299 * color.red() + 0.587 * color.green() + 0.114 * color.blue() > 0.6 { widgets.window.add_css_class("dark") } else { widgets.window.remove_css_class("dark") };
    }

    fn reposition(&mut self, widgets: &Widgets, force: bool) {
        //keeps the panel's top where it opened and the whole panel on the monitor as it grows
        let height = self.panel_height(widgets);
        let (wide, tall) = (widgets.window.width(), widgets.window.height());
        if self.layer && self.shown && wide > PANEL_WIDTH {
            //the layer surface covers the monitor, so its size is the monitor's
            let monitor = Rect { x: 0, y: 0, width: wide, height: tall };
            widgets.wrapper.set_opacity(1.0);
            let (x, y) = self.target(monitor, height);
            let placed = *self.placed.get_or_insert(Placed { monitor, scale: 1, x, y });
            widgets.wrapper.set_margin_start((placed.x - SHADOW).max(0));
            widgets.wrapper.set_margin_top((placed.y.min(monitor.height - height).max(0) - SHADOW).max(0));
        } else if let (Some(placed), Some(x), Some(window)) = (self.placed, &self.x, xid(&widgets.window)) {
            let y = placed.y.min(placed.monitor.y + placed.monitor.height - height).max(placed.monitor.y);
            let at = ((placed.x - self.margin()) * placed.scale, (y - self.margin()) * placed.scale);
            if force || self.sent.get() != at {
                x.place(window, at.0, at.1);
                self.sent.set(at);
            }
        }
    }

    fn reshape(&self, widgets: &Widgets) {
        //without a compositor the corners are cut with a window shape
        if let (Some(x), Some(window)) = (&self.x, xid(&widgets.window)) {
            let scale = widgets.window.scale_factor().max(1);
            let (width, height) = self.surface_size;
            let rows: Vec<(i32, i32, i32, i32)> = shape::rows(width, height, RADIUS).into_iter().map(|(x, y, wide, tall)| (x * scale, y * scale, wide * scale, tall * scale)).collect();
            x.shape(window, (self.flat.get() && width > 0).then_some(&rows[..]));
        }
        widgets.outline.queue_draw();
    }

    fn mark_shadow(&self, widgets: &Widgets) {
        if let (Some(x), Some(window)) = (&self.x, xid(&widgets.window)) {
            x.frame_extents(window, (self.margin() * widgets.window.scale_factor().max(1)) as u32);
        }
    }

    fn restyle(&mut self, widgets: &Widgets) {
        //applies the theme setting and switches between the shadowed and the cut-corner look
        let settings = gtk::Settings::default();
        let (name, dark) = &self.theme;
        if let Some(settings) = settings {
            match self.settings().theme.as_str() {
                "dark" => settings.set_gtk_application_prefer_dark_theme(true),
                "light" => {
                    settings.set_gtk_application_prefer_dark_theme(false);
                    settings.set_gtk_theme_name(name.as_ref().map(|name| name.trim_end_matches("-dark").trim_end_matches("-Dark").trim_end_matches(":dark")));
                }
                _ => {
                    settings.set_gtk_application_prefer_dark_theme(*dark);
                    settings.set_gtk_theme_name(name.as_deref());
                }
            }
        }
        //the icon theme may have changed, so rows are drawn afresh
        self.drawn_rows.replace(None);
        let display = display_of(&widgets.window);
        self.flat.set(self.x.is_some() && !display.is_composited());
        if self.flat.get() { widgets.window.add_css_class("flat") } else { widgets.window.remove_css_class("flat") };
        widgets.panel.set_width_request(PANEL_WIDTH + 2 * self.margin());
        self.mark_shadow(widgets);
        self.reshape(widgets);
    }

    fn upgraded(&self) -> Option<(std::path::PathBuf, Stamp)> {
        //the program file and its stamp when it changed since this process started, has not failed to start, and restarting would not close the preferences window
        let executable = self.executable.as_ref()?;
        let now = upgrade::stamp(&executable.path).filter(|now| *now != executable.started_as && Some(*now) != self.broken_executable)?;
        self.preferences.as_ref().is_none_or(|window| !window.is_visible()).then(|| (executable.path.clone(), now))
    }

    fn show(&mut self, widgets: &Widgets, sender: &ComponentSender<Self>, time: u32) {
        self.shown = true;
        self.was_active = false;
        self.placed = None;
        self.render(widgets);
        let display = display_of(&widgets.window);
        if let (false, Some((monitor, scale))) = (self.layer, monitor_at(&display, self.x.as_ref().and_then(|x| x.pointer()))) {
            let (x, y) = self.target(monitor, self.panel_height(widgets));
            self.placed = Some(Placed { monitor, scale, x, y });
            if let (Some(x), Some(window)) = (&self.x, xid(&widgets.window)) {
                x.prepare(window);
            }
            self.mark_shadow(widgets);
            self.reposition(widgets, true);
        }
        if self.layer {
            //invisible until the surface has a size and the panel can be placed
            widgets.wrapper.set_opacity(0.0);
        }
        widgets.window.present();
        widgets.text.settings().set_gtk_cursor_blink(self.settings().cursor_blink);
        widgets.text.grab_focus_without_selecting();
        self.reposition(widgets, true);
        if let (Some(x), Some(window)) = (&self.x, xid(&widgets.window)) {
            x.keep_above(window);
            x.focus(window, time);
        }
        //a compositor can drop the first paint, so the window settles and paints again shortly after
        [10, 60, 200].iter().for_each(|delay| {
            let sender = sender.clone();
            glib::timeout_add_local_once(Duration::from_millis(*delay), move || sender.input(Msg::Settle));
        });
        if self.settings().animation && self.ticking.is_none() {
            let sender = sender.clone();
            self.ticking = Some(glib::timeout_add_local(Duration::from_millis(40), move || {
                sender.input(Msg::Tick);
                glib::ControlFlow::Continue
            }));
        }
    }

    fn hide(&mut self, widgets: &Widgets) {
        //hiding clears the query and selection, so the window always opens empty
        self.shown = false;
        self.placed = None;
        widgets.window.set_visible(false);
        self.session.reset();
        self.sides.set(Sides::default());
        if let Some(ticking) = self.ticking.take() {
            ticking.remove();
        }
    }

    fn effects(&mut self, effects: Vec<Effect>, widgets: &Widgets, sender: &ComponentSender<Self>) {
        effects.into_iter().for_each(|effect| match effect {
            Effect::Hide => self.hide(widgets),
            Effect::Quit => relm4::main_application().quit(),
            Effect::Preferences => sender.input(Msg::Preferences),
            Effect::Copy(text) => display_of(&widgets.window).clipboard().set_text(&text),
            Effect::Paste => {
                let sender = sender.clone();
                display_of(&widgets.window).clipboard().read_text_async(gio::Cancellable::NONE, move |text| {
                    if let Ok(Some(text)) = text {
                        sender.input(Msg::Pasted(text.into()));
                    }
                });
            }
            Effect::Timer(generation, delay) => {
                let sender = sender.clone();
                glib::timeout_add_local_once(Duration::from_millis(delay), move || sender.input(Msg::Timeout(generation)));
            }
            Effect::Notify(summary, body) => system::notify(&summary, &body),
            Effect::Output(line, arguments) => crate::output::open(&line, &arguments, &self.paths.home, self.x.as_ref(), self.layer),
        });
    }

    fn load_keymap(&mut self) {
        //reads the keymap file, reports its problems, and grabs the global shortcut again
        let options = loading::keymap_options(self.settings(), keys::platform_name);
        let (keymap, warnings) = loading::read_keymap(&self.paths, &options);
        if !warnings.is_empty() {
            system::notify(copy::KEYMAP_UNREADABLE, &warnings.iter().map(|warning| warning.to_string()).collect::<Vec<_>>().join("\n"));
        }
        let activate: Vec<Combo> = keymap.combos("activate").cloned().collect();
        if let (Some(hotkeys), Some(x)) = (&self.hotkeys, &self.x) {
            hotkeys.set(x, activate);
        } else if self.layer && activate != self.portal_combos {
            //on Wayland the portal binds the shortcut where the desktop offers one; elsewhere the user binds a key to the wasilah command
            self.portal_combos = activate.clone();
            self.portal = None;
            if !activate.is_empty() && crate::portal::available() {
                let pressed = self.toggle.clone();
                self.portal = crate::portal::bind(&activate, copy::SHORTCUT_DESCRIPTION, move || pressed.emit(Msg::Toggle(0)));
            }
        }
        self.keymap = keymap;
    }

    fn reload_config(&mut self, widgets: &Widgets, sender: &ComponentSender<Self>) {
        //applies a saved change to the settings or keymap file; a file that fails to parse changes nothing
        let settings_text = files::read(&self.paths.settings()).unwrap_or_default();
        let keymap_text = files::read(&self.paths.keymap()).unwrap_or_default();
        let before = self.settings().clone();
        if settings_text != self.settings_text {
            self.settings_text = settings_text.clone();
            match wasilah_desktop::settings::parse(&settings_text) {
                Ok(settings) => {
                    let world = loading::with_settings(self.session.world.clone(), settings);
                    let effects = self.session.set_world(world);
                    self.effects(effects, widgets, sender);
                }
                Err(problem) => system::notify(copy::SETTINGS_MISTAKE, &copy::fill(copy::SETTINGS_KEPT, "problem", &problem)),
            }
        }
        let after = self.settings().clone();
        if after.file_index != before.file_index {
            sender.input(Msg::Reload(Kind::Index));
            self.schedule_rescan(sender);
        }
        if after.directory_home_only != before.directory_home_only {
            sender.input(Msg::Reload(Kind::Recent));
        }
        if after.theme != before.theme {
            self.restyle(widgets);
        }
        if keymap_text != self.keymap_text || (after.keymap_defaults, after.keymap_case_sensitive, after.keymap_separator) != (before.keymap_defaults, before.keymap_case_sensitive, before.keymap_separator) {
            self.keymap_text = keymap_text;
            self.load_keymap();
        }
    }

    fn schedule_rescan(&mut self, sender: &ComponentSender<Self>) {
        if let Some(rescan) = self.rescan.take() {
            rescan.remove();
        }
        let sender = sender.clone();
        self.rescan = Some(glib::timeout_add_seconds_local((self.settings().file_index.rescan_minutes.max(1) * 60) as u32, move || {
            sender.input(Msg::Reload(Kind::Index));
            glib::ControlFlow::Continue
        }));
    }
}

impl Component for Launcher {
    type CommandOutput = ();
    type Input = Msg;
    type Output = ();
    //whether to show on start, when a flag says so
    type Init = Option<bool>;
    type Root = gtk::Window;
    type Widgets = Widgets;

    fn init_root() -> Self::Root {
        gtk::Window::builder().title("Wasilah").decorated(false).resizable(false).build()
    }

    fn init(show: Self::Init, root: Self::Root, sender: ComponentSender<Self>) -> ComponentParts<Self> {
        relm4::set_global_css(include_str!("style.css"));
        let paths = wasilah_desktop::paths::paths();
        let settings = loading::read_settings(&paths).unwrap_or_else(|problem| {
            system::notify(copy::SETTINGS_MISTAKE, &copy::fill(copy::SETTINGS_DEFAULT, "problem", &problem));
            Settings::default()
        });
        let display = display_of(&root);
        let x = display.downcast_ref::<gdk4_x11::X11Display>().and_then(|_| X::connect());
        let layer = x.is_none() && gtk4_layer_shell::is_supported();
        root.add_css_class("wasilah");
        if layer {
            //a fixed-size window would keep its own size instead of covering the monitor
            root.set_resizable(true);
            root.init_layer_shell();
            root.set_layer(Layer::Overlay);
            root.set_keyboard_mode(KeyboardMode::Exclusive);
            root.set_namespace(Some("wasilah"));
            [Edge::Left, Edge::Right, Edge::Top, Edge::Bottom].iter().for_each(|edge| root.set_anchor(*edge, true));
        }

        let panel = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(4).build();
        panel.add_css_class("panel");
        //keys never reach the text field, since the window takes them all for the keymap; the field shows the session's text and takes the mouse
        let text = gtk::Text::builder().hexpand(true).valign(gtk::Align::Center).build();
        text.add_css_class("typed");
        let syncing = Rc::new(Cell::new(false));
        let changed = |sender: ComponentSender<Launcher>, syncing: Rc<Cell<bool>>| {
            move || {
                if !syncing.get() {
                    sender.input(Msg::FieldChanged);
                }
            }
        };
        let on_change = changed(sender.clone(), syncing.clone());
        text.connect_changed(move |_| on_change());
        ["cursor-position", "selection-bound"].iter().for_each(|property| {
            let on_change = changed(sender.clone(), syncing.clone());
            text.connect_notify_local(Some(property), move |_, _| on_change());
        });
        let preferences = gtk::Button::builder().label(copy::PREFERENCES).has_frame(false).build();
        let popover = gtk::Popover::builder().child(&preferences).has_arrow(false).build();
        let menu = gtk::MenuButton::builder().icon_name("open-menu-symbolic").has_frame(false).focus_on_click(false).can_focus(false).tooltip_text(copy::MENU).popover(&popover).build();
        menu.add_css_class("menu");
        let top = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        top.append(&text);
        top.append(&menu);
        let field_icon = gtk::Image::builder().pixel_size(48).build();
        let field_title = label("field-title");
        let field_scroll = gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::External).vscrollbar_policy(gtk::PolicyType::Never).hexpand(true).child(&field_title).build();
        let field = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        field.append(&field_icon);
        field.append(&field_scroll);
        let detail = filling_label("detail", gtk::pango::EllipsizeMode::Middle);
        let action = label("action");
        let description = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        description.append(&detail);
        description.append(&action);
        let list = gtk::Box::new(gtk::Orientation::Vertical, 2);
        //rows are replaced as results change, so the list takes the click and finds the row under the pointer
        let click = gtk::GestureClick::new();
        let (clicked, rows) = (sender.clone(), list.downgrade());
        click.connect_released(move |_, _, x, y| {
            let Some(rows) = rows.upgrade() else { return };
            let row = rows.pick(x, y, gtk::PickFlags::DEFAULT).and_then(|target| std::iter::successors(Some(target), |widget| widget.parent()).find(|widget| widget.parent().as_ref() == Some(rows.upcast_ref())));
            if let Some(index) = row.and_then(|row| std::iter::successors(rows.first_child(), |child| child.next_sibling()).position(|child| child == row)) {
                clicked.input(Msg::Clicked(index));
            }
        });
        list.add_controller(click);
        let status = filling_label("status", gtk::pango::EllipsizeMode::End);
        let footer = filling_label("footer", gtk::pango::EllipsizeMode::End);
        [top.upcast_ref::<gtk::Widget>(), field.upcast_ref(), description.upcast_ref(), list.upcast_ref(), status.upcast_ref(), footer.upcast_ref()].iter().for_each(|child| panel.append(*child));
        let wrapper = gtk::Box::new(gtk::Orientation::Vertical, 0);
        if layer {
            wrapper.set_halign(gtk::Align::Start);
            wrapper.set_valign(gtk::Align::Start);
        }
        wrapper.append(&panel);
        let flat = Rc::new(Cell::new(false));
        let outline = gtk::DrawingArea::builder().can_target(false).build();
        let is_flat = flat.clone();
        outline.set_draw_func(move |area, context, width, height| {
            //a solid stepped line in the text color, following the cut corners
            if is_flat.get() {
                let color = area.color();
                context.set_source_rgba(color.red().into(), color.green().into(), color.blue().into(), 1.0);
                shape::outline(width, height, RADIUS).into_iter().for_each(|(x, y, wide, tall)| context.rectangle(x.into(), y.into(), wide.into(), tall.into()));
                let _ = context.fill();
            }
        });
        let overlay = gtk::Overlay::builder().child(&wrapper).build();
        overlay.add_overlay(&outline);
        root.set_child(Some(&overlay));

        let menu_open = Rc::new(Cell::new(false));
        let opened = menu_open.clone();
        popover.connect_show(move |_| opened.set(true));
        let closed = sender.clone();
        popover.connect_closed(move |_| {
            let closed = closed.clone();
            glib::timeout_add_local_once(Duration::from_millis(150), move || closed.input(Msg::MenuClosed));
        });
        let pressed = sender.clone();
        preferences.connect_clicked(move |_| {
            popover.popdown();
            pressed.input(Msg::Preferences);
        });
        let sides = Rc::new(Cell::new(Sides::default()));
        let controller = gtk::EventControllerKey::new();
        controller.set_propagation_phase(gtk::PropagationPhase::Capture);
        let (held, typing, window, menu) = (sides.clone(), sender.clone(), root.clone(), menu_open.clone());
        controller.connect_key_pressed(move |controller, key, keycode, state| {
            //the open menu gets its own keys, such as Escape to close it
            if menu.get() {
                return glib::Propagation::Proceed;
            }
            match keys::track(held.get(), key, true) {
                Some(updated) => held.set(updated),
                None => typing.input(Msg::Press(keys::press(key, keycode, controller.group(), state, held.get(), &display_of(&window)), keys::typed(key, state))),
            }
            glib::Propagation::Stop
        });
        let held = sides.clone();
        controller.connect_key_released(move |_, key, _, _| {
            if let Some(updated) = keys::track(held.get(), key, false) {
                held.set(updated);
            }
        });
        root.add_controller(controller);
        let click = gtk::GestureClick::new();
        let clicked = sender.clone();
        click.connect_pressed(move |_, _, x, y| clicked.input(Msg::ClickedAt(x, y)));
        root.add_controller(click);
        let closing = sender.clone();
        root.connect_close_request(move |_| {
            closing.input(Msg::Hide);
            glib::Propagation::Stop
        });
        let active = sender.clone();
        root.connect_is_active_notify(move |window| active.input(Msg::Active(window.is_active())));
        let resized = sender.clone();
        root.connect_realize(move |window| {
            if let Some(surface) = window.surface() {
                let resized = resized.clone();
                surface.connect_layout(move |_, width, height| resized.input(Msg::Resized(width, height)));
            }
        });
        let restyled = sender.clone();
        display.connect_composited_notify(move |_| restyled.input(Msg::Restyle));
        let restyled = sender.clone();
        gtk::IconTheme::for_display(&display).connect_changed(move |_| restyled.input(Msg::Restyle));
        let copied = sender.clone();
        display.clipboard().connect_changed(move |clipboard| {
            let copied = copied.clone();
            clipboard.read_text_async(gio::Cancellable::NONE, move |text| {
                if let Ok(Some(text)) = text {
                    copied.input(Msg::Copied(text.into()));
                }
            });
        });
        let quitting = sender.input_sender().clone();
        crate::signals::wait(move || quitting.emit(Msg::Quit));

        let toggled = sender.input_sender().clone();
        crate::instance::listen(move |_| toggled.emit(Msg::Toggle(0)));
        let (pressed, taken) = (sender.input_sender().clone(), sender.input_sender().clone());
        let hotkeys = x.as_ref().and_then(|_| crate::x11::hotkeys(move |time| pressed.emit(Msg::Toggle(time)), move |combos| taken.emit(Msg::Taken(combos))));
        let changed = sender.input_sender().clone();
        let config_folders: Vec<_> = watch::file_folders(&paths.settings()).into_iter().chain(watch::file_folders(&paths.keymap())).collect();
        let config = watch::folders(&config_folders, false, move || changed.emit(Msg::ConfigChanged));
        let changed = sender.input_sender().clone();
        let store = watch::folders(&[wasilah_desktop::indexing::password_store(&paths.home)], true, move || changed.emit(Msg::Changed(Kind::Passwords)));
        let changed = sender.input_sender().clone();
        let recent = watch::folders(&[glib::user_data_dir()], false, move || changed.emit(Msg::Changed(Kind::Recent)));
        let changed = sender.input_sender().clone();
        let path = watch::folders(&system::path_folders(), false, move || changed.emit(Msg::Changed(Kind::Executables)));
        let executable = upgrade::executable();
        let changed = sender.input_sender().clone();
        let own = executable.as_ref().and_then(|executable| watch::folders(&watch::file_folders(&executable.path), false, move || changed.emit(Msg::ExecutableChanged)));
        let monitor = gio::AppInfoMonitor::get();
        let changed = sender.clone();
        monitor.connect_changed(move |_| changed.input(Msg::Changed(Kind::Apps)));
        let timed = sender.clone();
        glib::timeout_add_seconds_local(600, move || {
            timed.input(Msg::Reload(Kind::Bookmarks));
            glib::ControlFlow::Continue
        });
        loading::KINDS.iter().for_each(|kind| sender.input(Msg::Reload(*kind)));

        let results = sender.input_sender().clone();
        let session = Session::new(loading::initial(paths.clone(), settings), Arc::new(move |generation, items| results.emit(Msg::Results(generation, items))));
        let gtk_settings = gtk::Settings::default();
        let mut model = Launcher {
            keymap: Keymap::default(),
            settings_text: files::read(&paths.settings()).unwrap_or_default(),
            keymap_text: files::read(&paths.keymap()).unwrap_or_default(),
            x,
            hotkeys,
            layer,
            flat,
            shown: false,
            was_active: false,
            placed: None,
            sent: Cell::new((i32::MIN, i32::MIN)),
            surface_size: (0, 0),
            sides,
            pending: vec![],
            scroll: Cell::new(2.0),
            drawn_rows: RefCell::new(None),
            ticking: None,
            syncing,
            rescan: None,
            theme: (gtk_settings.as_ref().and_then(|settings| settings.gtk_theme_name()), gtk_settings.as_ref().is_some_and(|settings| settings.is_gtk_application_prefer_dark_theme())),
            _watchers: config.into_iter().chain(store).chain(recent).chain(path).chain(own).collect(),
            index_watcher: None,
            preferences: None,
            executable,
            checking_executable: false,
            broken_executable: None,
            menu_open,
            portal: None,
            portal_combos: vec![],
            toggle: sender.input_sender().clone(),
            _monitor: monitor,
            _hold: relm4::main_application().hold(),
            session,
            paths,
        };
        let widgets = Widgets { window: root.clone(), wrapper, panel, text, field, field_icon, field_scroll, field_title, description, detail, action, list, status, footer, outline };
        model.load_keymap();
        model.schedule_rescan(&sender);
        if !layer {
            WidgetExt::realize(&root);
        }
        model.restyle(&widgets);
        model.render(&widgets);
        if show.unwrap_or(model.settings().show_on_startup) {
            sender.input(Msg::Toggle(0));
        }
        ComponentParts { model, widgets }
    }

    fn update_with_view(&mut self, widgets: &mut Self::Widgets, message: Self::Input, sender: ComponentSender<Self>, _root: &Self::Root) {
        match message {
            Msg::Toggle(time) if self.shown => {
                let _ = time;
                self.hide(widgets)
            }
            Msg::Toggle(time) => match self.upgraded() {
                Some((path, stamp)) => {
                    let verified = sender.input_sender().clone();
                    std::thread::spawn(move || verified.emit(Msg::ShowUpgraded(time, stamp, upgrade::runs(&path))));
                }
                None => self.show(widgets, &sender, time),
            },
            Msg::ShowUpgraded(time, stamp, runs) => {
                if let Some(executable) = self.executable.as_ref().filter(|executable| runs && upgrade::stamp(&executable.path) == Some(stamp)) {
                    eprintln!("wasilah: cannot restart into the new program file: {}", upgrade::restart(&executable.path, true));
                }
                if !runs {
                    self.broken_executable = Some(stamp);
                }
                self.show(widgets, &sender, time);
            }
            Msg::Hide => self.hide(widgets),
            Msg::Quit => relm4::main_application().quit(),
            Msg::Press(press, typed) => {
                let effects = match (self.keymap.action(&press).map(String::from), typed) {
                    (Some(action), _) => self.session.run(&action),
                    (None, Some(c)) => self.session.type_text(&c.to_string()),
                    (None, None) => vec![],
                };
                self.effects(effects, widgets, &sender);
            }
            Msg::Clicked(row) => {
                let effects = self.session.click(row);
                self.effects(effects, widgets, &sender);
            }
            Msg::ClickedAt(x, y) => {
                //a click on the transparent part of a full-screen layer surface is a click outside
                let target = widgets.window.pick(x, y, gtk::PickFlags::DEFAULT);
                if self.layer && target.is_none_or(|target| !target.is_ancestor(&widgets.panel) && target != *widgets.panel.upcast_ref::<gtk::Widget>()) {
                    self.hide(widgets);
                }
            }
            Msg::Results(generation, items) => self.session.deliver(generation, items),
            Msg::Timeout(generation) => self.session.timeout(generation),
            Msg::FieldChanged => {
                let field = &widgets.text;
                let effects = self.session.edited(field.text().to_string(), field.property::<i32>("selection-bound").max(0) as usize, field.position().max(0) as usize);
                self.effects(effects, widgets, &sender);
            }
            Msg::Pasted(text) => {
                let effects = self.session.type_text(&text);
                self.effects(effects, widgets, &sender);
            }
            Msg::Copied(text) => self.session.world.clipboard = Arc::new(with_copied(&self.session.world.clipboard, &text)),
            Msg::Changed(kind) => {
                if !self.pending.contains(&kind) {
                    self.pending.push(kind);
                    let sender = sender.clone();
                    glib::timeout_add_local_once(Duration::from_millis(500), move || sender.input(Msg::Reload(kind)));
                }
            }
            Msg::Reload(kind) => {
                self.pending.retain(|pending| *pending != kind);
                let (world, loaded) = (self.session.world.clone(), sender.input_sender().clone());
                std::thread::spawn(move || loaded.emit(Msg::Loaded(loading::load(kind, &world))));
            }
            Msg::Loaded(part) => {
                if let Part::Index(_, folders) = &part {
                    let changed = sender.input_sender().clone();
                    self.index_watcher = watch::folders(folders, false, move || changed.emit(Msg::Changed(Kind::Index)));
                }
                let effects = self.session.set_world(loading::apply(self.session.world.clone(), part));
                self.effects(effects, widgets, &sender);
            }
            Msg::ConfigChanged => self.reload_config(widgets, &sender),
            Msg::Active(true) => self.was_active = true,
            Msg::Active(false) => {
                //losing focus after having had it means the user clicked elsewhere; a layer surface sees such clicks itself
                if self.shown && self.was_active && !self.menu_open.get() && !self.layer {
                    self.hide(widgets);
                }
            }
            Msg::MenuClosed => {
                //the menu counts as open until here, since the focus change from closing it arrives after it closes
                self.menu_open.set(false);
                //the menu held the focus: another application having it now means the user clicked elsewhere, and otherwise the launcher takes it back
                if let (true, false, Some(x), Some(window)) = (self.shown, widgets.window.is_active(), &self.x, xid(&widgets.window)) {
                    if x.other_client_focused(window) {
                        self.hide(widgets);
                    } else {
                        x.focus(window, 0);
                    }
                }
            }
            Msg::Resized(width, height) => {
                self.surface_size = (width, height);
                self.reshape(widgets);
                //a size change that crossed a newer request leaves the window too big, so it is asked again
                if !self.layer && height > self.panel_height(widgets) + 2 * self.margin() {
                    let window = widgets.window.clone();
                    glib::idle_add_local_once(move || window.queue_resize());
                }
            }
            Msg::Settle => {
                if self.shown {
                    self.reposition(widgets, true);
                    self.reshape(widgets);
                    crate::repaint::whole(&widgets.window);
                }
            }
            Msg::Tick => {
                //slides a title too long for the field back and forth
                let sliding = widgets.field_scroll.hadjustment();
                let limit = sliding.upper() - sliding.page_size();
                let next = (sliding.value() + self.scroll.get()).clamp(0.0, limit.max(0.0));
                if next <= 0.0 || next >= limit {
                    self.scroll.set(if next <= 0.0 { 2.0 } else { -2.0 });
                }
                sliding.set_value(next);
                return;
            }
            Msg::Preferences => {
                //the launcher hides first so it cannot sit over the preferences
                self.hide(widgets);
                if self.settings().settings_window {
                    let changed = sender.clone();
                    preferences::open(&mut self.preferences, preferences::Context { paths: self.paths.clone(), unavailable: self.session.world.unavailable.to_vec(), changed: Box::new(move || changed.input(Msg::ConfigChanged)) });
                } else if let Err(problem) = actions::open_file(&self.paths.settings(), None, &self.session.world) {
                    system::notify(copy::SETTINGS_NOT_OPENED, &files::message(&problem));
                }
            }
            Msg::Restyle => self.restyle(widgets),
            Msg::Taken(combos) => {
                let options = loading::keymap_options(self.settings(), keys::platform_name);
                system::notify(copy::SHORTCUT_TAKEN, &copy::fill(copy::SHORTCUT_TAKEN_BODY, "shortcuts", &combos.iter().map(|combo| format_combo(combo, &options)).collect::<Vec<_>>().join(", ")));
            }
            Msg::ExecutableChanged if !self.checking_executable => {
                self.checking_executable = true;
                let sender = sender.clone();
                glib::timeout_add_local_once(Duration::from_secs(2), move || sender.input(Msg::CheckExecutable(None)));
            }
            Msg::ExecutableChanged => {}
            Msg::CheckExecutable(last) => {
                //a new file counts once it has stayed the same for two seconds, since package managers may write it in pieces
                if let Some(executable) = &self.executable {
                    let now = upgrade::stamp(&executable.path);
                    if now == Some(executable.started_as) {
                        self.checking_executable = false;
                    } else if let Some(settled) = now.filter(|_| now == last) {
                        let (path, verified) = (executable.path.clone(), sender.input_sender().clone());
                        std::thread::spawn(move || verified.emit(Msg::Verified(settled, upgrade::runs(&path))));
                    } else {
                        let sender = sender.clone();
                        glib::timeout_add_local_once(Duration::from_secs(2), move || sender.input(Msg::CheckExecutable(now)));
                    }
                }
            }
            Msg::Verified(settled, runs) => {
                self.checking_executable = false;
                if runs {
                    sender.input(Msg::Restart(settled));
                } else {
                    self.broken_executable = Some(settled);
                    eprintln!("wasilah: the program file changed, but the new one does not start; staying on this one");
                }
            }
            Msg::Restart(settled) => {
                //restarts only while nothing is on screen, and checks again later otherwise
                if let Some(executable) = &self.executable {
                    if upgrade::stamp(&executable.path) != Some(settled) {
                        sender.input(Msg::ExecutableChanged);
                    } else if self.shown || self.preferences.as_ref().is_some_and(|window| window.is_visible()) {
                        let sender = sender.clone();
                        glib::timeout_add_local_once(Duration::from_secs(5), move || sender.input(Msg::Restart(settled)));
                    } else {
                        eprintln!("wasilah: cannot restart into the new program file: {}", upgrade::restart(&executable.path, false));
                    }
                }
            }
        }
        self.render(widgets);
        self.reposition(widgets, false);
    }
}
