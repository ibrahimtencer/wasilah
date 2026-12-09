use std::path::PathBuf;
use std::sync::Arc;

use wasilah_core::editing;
use wasilah_core::history::{self, Browse};

use crate::actions::{self, Choice, Outcome};
use crate::item::{Icon, Item};
use crate::search;
use crate::store;
use crate::world::World;

//what the UI must do after a call into the session
#[derive(Clone, Debug, PartialEq)]
pub enum Effect {
    Hide,
    Quit,
    Preferences,
    Copy(String),
    //read the clipboard and pass its text to type_text
    Paste,
    //call timeout with this generation after this many milliseconds
    Timer(u64, u64),
    Notify(String, String),
    //run these arguments and show their output in a window titled with the command line
    Output(String, Vec<String>),
}

pub type Deliver = Arc<dyn Fn(u64, Vec<Item>) + Send + Sync>;

pub struct Session {
    pub world: World,
    pub query: String,
    //the cursor's place in the query, in characters
    pub cursor: usize,
    //where a selection started; the text between it and the cursor is selected
    anchor: Option<usize>,
    pub results: Vec<Item>,
    pub selected: usize,
    //the first row the list shows
    pub top: usize,
    pub list_open: bool,
    pub choices: Vec<Choice>,
    pub choice: usize,
    //slow sources still working on the current query
    pub pending: usize,
    //counts queries, so late results for an old query are dropped
    pub generation: u64,
    //fast results held back until slow ones arrive or the timeout passes
    waiting: Option<Vec<Item>>,
    browse: Browse,
    //the file being renamed while the typed text is its new name
    pub renaming: Option<PathBuf>,
    deliver: Deliver,
    clock: fn() -> i64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub title: String,
    pub ranges: Vec<std::ops::Range<usize>>,
    pub detail: String,
    pub icon: Icon,
    pub selected: bool,
    //the chosen action's name, on the selected row only
    pub action: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct View {
    pub typed: String,
    //the cursor's place in the typed text, in characters
    pub cursor: usize,
    //the selected characters, empty when nothing is selected
    pub selection: std::ops::Range<usize>,
    //shown dimmed in place of the typed text
    pub placeholder: String,
    //the focused match, shown while the list is closed
    pub field: Option<Row>,
    //the visible page of the list, when the list is open
    pub rows: Option<Vec<Row>>,
    pub status: String,
    pub footer: String,
}

pub fn unix_now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |elapsed| elapsed.as_secs() as i64)
}

impl Session {
    pub fn new(world: World, deliver: Deliver) -> Session {
        Session { world, query: String::new(), cursor: 0, anchor: None, results: vec![], selected: 0, top: 0, list_open: false, choices: vec![], choice: 0, pending: 0, generation: 0, waiting: None, browse: Browse::default(), renaming: None, deliver, clock: unix_now }
    }

    fn page(&self) -> usize {
        self.world.settings.results_per_page.max(1)
    }

    fn select(&mut self, index: usize) {
        //moves the selection, scrolls it into view, and reads the item's actions
        self.selected = index.min(self.results.len().saturating_sub(1));
        self.top = self.top.clamp((self.selected + 1).saturating_sub(self.page()), self.selected);
        self.choices = self.results.get(self.selected).map(|item| actions::choices(item, &self.world)).unwrap_or_default();
        self.choice = 0;
    }

    fn show(&mut self, results: Vec<Item>, keep: bool) {
        //replaces the results, keeping the selection on the same item when asked and the user had moved it
        let kept = self.results.get(self.selected).filter(|_| keep && self.selected > 0).and_then(|item| results.iter().position(|found| found.id == item.id));
        let choice = self.choice;
        self.results = results;
        self.select(kept.unwrap_or(0));
        self.choice = if kept.is_some() || keep { choice.min(self.choices.len().saturating_sub(1)) } else { 0 };
    }

    fn searched(&mut self) -> Vec<Effect> {
        //runs the query: fast results show at once unless slow sources are working, which get up to the timeout
        self.generation += 1;
        self.waiting = None;
        self.pending = 0;
        if self.renaming.is_some() {
            return vec![];
        }
        self.list_open = !self.query.is_empty() && (self.list_open || self.world.settings.auto_show_list);
        let now = (self.clock)();
        let fast = search::fast(&self.query, &self.world, now);
        let (generation, deliver) = (self.generation, self.deliver.clone());
        self.pending = search::slow(&self.query, &self.world, now, move |items| deliver(generation, items));
        if self.pending == 0 || self.world.settings.result_timeout == 0 {
            self.show(fast, false);
            vec![]
        } else {
            self.waiting = Some(fast);
            vec![Effect::Timer(generation, self.world.settings.result_timeout)]
        }
    }

    pub fn deliver(&mut self, generation: u64, items: Vec<Item>) {
        //takes one slow source's results for the query of that generation
        if generation == self.generation && self.pending > 0 {
            self.pending -= 1;
            match self.waiting.take() {
                Some(held) if self.pending > 0 => self.waiting = Some(search::merge(held, items)),
                Some(held) => self.show(search::merge(held, items), false),
                None => self.show(search::merge(self.results.clone(), items), true),
            }
        }
    }

    pub fn timeout(&mut self, generation: u64) {
        //shows what has arrived when slow sources took too long
        if generation == self.generation && let Some(held) = self.waiting.take() {
            self.show(held, false);
        }
    }

    pub fn set_world(&mut self, world: World) -> Vec<Effect> {
        //takes new settings or data and searches again
        self.world = world;
        if self.query.is_empty() { vec![] } else { self.searched() }
    }

    pub fn set_query(&mut self, query: String) -> Vec<Effect> {
        self.cursor = query.chars().count();
        self.anchor = None;
        self.query = query;
        self.searched()
    }

    fn edit(&mut self, start: usize, end: usize, added: &str) -> Vec<Effect> {
        //replaces the characters between two places with text and puts the cursor after it
        self.browse = Browse::default();
        let chars: Vec<char> = self.query.chars().collect();
        self.query = format!("{}{added}{}", chars[..start].iter().collect::<String>(), chars[end..].iter().collect::<String>());
        self.cursor = start + added.chars().count();
        self.anchor = None;
        self.searched()
    }

    fn selection(&self) -> Option<(usize, usize)> {
        self.anchor.filter(|&anchor| anchor != self.cursor).map(|anchor| (anchor.min(self.cursor), anchor.max(self.cursor)))
    }

    fn selected_text(&self) -> Option<String> {
        self.selection().map(|(start, end)| self.query.chars().skip(start).take(end - start).collect())
    }

    pub fn type_text(&mut self, text: &str) -> Vec<Effect> {
        //inserts typed or pasted text at the cursor in place of any selection, without line breaks
        let added: String = text.chars().filter(|c| !c.is_control()).collect();
        let (start, end) = self.selection().unwrap_or((self.cursor, self.cursor));
        self.edit(start, end, &added)
    }

    fn place(&mut self, at: usize, extend: bool) {
        //moves the cursor, extending the selection from where the cursor was when asked
        self.anchor = if extend { self.anchor.or(Some(self.cursor)) } else { None };
        self.cursor = at.min(self.query.chars().count());
    }

    pub fn edited(&mut self, query: String, anchor: usize, cursor: usize) -> Vec<Effect> {
        //takes the text, selection, and cursor of a text field the UI let the user change, as with the mouse
        let effects = if query == self.query {
            vec![]
        } else {
            self.browse = Browse::default();
            self.query = query;
            self.searched()
        };
        self.place(anchor, false);
        self.place(cursor, true);
        effects
    }

    pub fn reset(&mut self) {
        //forgets the query and selection, so the window opens empty
        self.renaming = None;
        self.browse = Browse::default();
        self.list_open = false;
        self.set_query(String::new());
    }

    pub fn click(&mut self, row: usize) -> Vec<Effect> {
        //runs the visible row that was clicked
        self.select(self.top + row);
        self.go(true)
    }

    fn outcome(&mut self, outcome: Outcome, hide: bool) -> Vec<Effect> {
        //records what an action did and turns the rest into effects
        let now = (self.clock)();
        if let Some(id) = &outcome.used {
            self.world.usage = Arc::new(store::with_use((*self.world.usage).clone(), id, now, &self.world.paths.usage()));
            self.world.learned = Arc::new(store::with_learned((*self.world.learned).clone(), &self.query, id, now, &self.world.paths.learned()));
        }
        if let Some(command) = &outcome.command {
            self.world.state = Arc::new(store::with_command((*self.world.state).clone(), command, &self.world.paths.state_file()));
        }
        self.world.state = Arc::new(store::with_query((*self.world.state).clone(), &self.query, self.world.settings.history_size, &self.world.paths.state_file()));
        match (outcome.failed, outcome.rename) {
            (Some(problem), _) => vec![Effect::Notify("That did not work".to_string(), problem)],
            (None, Some(path)) => {
                self.renaming = Some(path);
                self.list_open = false;
                self.results = vec![];
                self.select(0);
                self.set_query(String::new())
            }
            (None, None) => outcome.copy.map(Effect::Copy).into_iter().chain(hide.then_some(Effect::Hide)).collect(),
        }
    }

    fn go(&mut self, hide: bool) -> Vec<Effect> {
        //acts on results still held back for slow sources instead of on nothing
        self.timeout(self.generation);
        match (self.renaming.take(), self.results.get(self.selected).cloned(), self.choices.get(self.choice).cloned()) {
            (Some(path), _, _) => match actions::rename(&path, &self.query) {
                Ok(()) => vec![Effect::Hide],
                Err(problem) => {
                    self.renaming = Some(path);
                    vec![Effect::Notify("The file was not renamed".to_string(), problem)]
                }
            },
            (None, Some(item), Some(choice)) => {
                let outcome = actions::perform(&item, &choice.act, &self.world);
                self.outcome(outcome, hide)
            }
            _ => vec![],
        }
    }

    fn browsed(&mut self, step: Option<(Browse, String)>) -> Vec<Effect> {
        match step {
            Some((browse, query)) => {
                self.browse = browse;
                self.set_query(query)
            }
            None => vec![],
        }
    }

    pub fn run(&mut self, action: &str) -> Vec<Effect> {
        //carries out one of the keymap's actions
        let last = self.results.len().saturating_sub(1);
        let wrap = self.world.settings.wrap_around;
        let cycle = self.choices.len().max(1);
        match action {
            "activate" => vec![Effect::Hide],
            "exit" => vec![Effect::Quit],
            "preferences" => vec![Effect::Preferences],
            "go" => self.go(true),
            "go-without-hide" => self.go(false),
            "execute" if !self.query.trim().is_empty() && self.renaming.is_none() => {
                let outcome = actions::run_command(self.query.trim(), false, &self.world);
                self.outcome(outcome, true)
            }
            "execute-with-output" if !self.query.trim().is_empty() && self.renaming.is_none() => {
                let line = self.query.trim().to_string();
                match actions::shell_command(&line, &self.world) {
                    Ok(arguments) => self.outcome(Outcome { command: Some(line.clone()), ..Outcome::default() }, true).into_iter().chain([Effect::Output(line, arguments)]).collect(),
                    Err(problem) => self.outcome(Outcome { failed: Some(problem), ..Outcome::default() }, true),
                }
            }
            "search" if !self.query.trim().is_empty() && self.renaming.is_none() => {
                let outcome = actions::search_web(self.query.trim(), &self.world);
                self.outcome(outcome, true)
            }
            "next-action" => {
                self.choice = (self.choice + 1) % cycle;
                vec![]
            }
            "prev-action" => {
                self.choice = (self.choice + cycle - 1) % cycle;
                vec![]
            }
            "next-match" if !self.list_open && !self.query.is_empty() && self.renaming.is_none() => {
                self.list_open = true;
                vec![]
            }
            "next-match" | "prev-match" | "first-match" | "last-match" | "next-match-page" | "prev-match-page" => {
                self.select(match action {
                    "next-match" if wrap && self.selected >= last => 0,
                    "next-match" => (self.selected + 1).min(last),
                    "prev-match" if wrap && self.selected == 0 => last,
                    "prev-match" => self.selected.saturating_sub(1),
                    "first-match" => 0,
                    "last-match" => last,
                    "next-match-page" => (self.selected + self.page()).min(last),
                    _ => self.selected.saturating_sub(self.page()),
                });
                vec![]
            }
            "select-all" => {
                self.anchor = Some(0);
                self.cursor = self.query.chars().count();
                vec![]
            }
            "cursor-left" | "cursor-right" | "cursor-word-left" | "cursor-word-right" | "cursor-start" | "cursor-end" | "select-left" | "select-right" | "select-word-left" | "select-word-right" | "select-start" | "select-end" => {
                //moving without Shift collapses a selection, Left and Right to its edge
                let chars: Vec<char> = self.query.chars().collect();
                let (selecting, place) = action.split_once('-').map_or((false, action), |(kind, place)| (kind == "select", place));
                let edges = self.selection().filter(|_| !selecting);
                let at = match place {
                    "left" => edges.map_or(self.cursor.saturating_sub(1), |(start, _)| start),
                    "right" => edges.map_or((self.cursor + 1).min(chars.len()), |(_, end)| end),
                    "word-left" => editing::word_before(&chars, self.cursor),
                    "word-right" => editing::word_after(&chars, self.cursor),
                    "start" => 0,
                    _ => chars.len(),
                };
                self.place(at, selecting);
                vec![]
            }
            "copy" => self.selected_text().map(Effect::Copy).into_iter().collect(),
            "cut" => match (self.selected_text(), self.selection()) {
                (Some(text), Some((start, end))) => [Effect::Copy(text)].into_iter().chain(self.edit(start, end, "")).collect(),
                _ => vec![],
            },
            "delete-char" | "delete-next-char" | "delete-word" | "delete-next-word" => {
                let chars: Vec<char> = self.query.chars().collect();
                let (start, end) = self.selection().unwrap_or(match action {
                    "delete-char" => (self.cursor.saturating_sub(1), self.cursor),
                    "delete-next-char" => (self.cursor, (self.cursor + 1).min(chars.len())),
                    "delete-word" => (editing::word_before(&chars, self.cursor), self.cursor),
                    _ => (self.cursor, editing::word_after(&chars, self.cursor)),
                });
                if start == end { vec![] } else { self.edit(start, end, "") }
            }
            "clear" if self.query.is_empty() && self.renaming.is_none() => vec![Effect::Hide],
            "clear" => {
                self.reset();
                vec![]
            }
            "paste" => vec![Effect::Paste],
            "history-prev" if self.renaming.is_none() => self.browsed(history::previous(&self.world.state.queries, &self.browse, &self.query)),
            "history-next" if self.renaming.is_none() => self.browsed(history::next(&self.world.state.queries, &self.browse)),
            _ => vec![],
        }
    }

    fn row(&self, index: usize) -> Option<Row> {
        let item = self.results.get(index)?;
        let selected = index == self.selected;
        let extended = self.world.settings.extended_info;
        Some(Row { title: item.title.clone(), ranges: item.ranges.clone(), detail: if extended { item.detail.clone() } else { String::new() }, icon: item.icon.clone(), selected, action: self.choices.get(self.choice).filter(|_| selected).map(|choice| choice.label.clone()).unwrap_or_default() })
    }

    pub fn view(&self) -> View {
        //everything the window shows, for the UI to draw as is
        let file_name = |path: &PathBuf| path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
        let searching = self.pending > 0;
        View {
            typed: self.query.clone(),
            cursor: self.cursor,
            selection: self.selection().map_or(self.cursor..self.cursor, |(start, end)| start..end),
            placeholder: match &self.renaming {
                Some(path) => format!("New name for {}", file_name(path)),
                None => "Type to search".to_string(),
            },
            field: if self.list_open { None } else { self.row(self.selected) },
            rows: self.list_open.then(|| (self.top..self.top + self.page()).filter_map(|index| self.row(index)).collect()),
            status: if self.list_open && !self.results.is_empty() { format!("{} of {}", self.selected + 1, self.results.len()) } else { String::new() },
            footer: match () {
                _ if self.query.is_empty() || self.renaming.is_some() => String::new(),
                _ if searching => "Searching…".to_string(),
                _ if self.results.is_empty() && self.waiting.is_none() => "No results".to_string(),
                _ => String::new(),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::apps::AppEntry;
    use crate::paths::Paths;
    use crate::settings::Settings;
    use crate::store::State;

    fn session(settings: Settings, folder: &str) -> Session {
        let root = std::env::temp_dir().join(format!("wasilah-session-{folder}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let apps = (1..=12).map(|number| AppEntry { id: format!("{number}.desktop"), name: format!("Tool {number:02}"), exec: "true".into(), visible: true, ..AppEntry::default() }).collect();
        let world = World { apps: Arc::new(apps), paths: Arc::new(Paths { home: root.clone(), config: root.join("config"), data: root.join("data"), state: root.join("state") }), settings: Arc::new(Settings { disabled_plugins: vec!["recent-folders".into()], ..settings }), state: Arc::new(State { queries: vec!["old".into(), "older".into()], commands: vec![] }), ..World::default() };
        Session::new(world, Arc::new(|_, _| ()))
    }

    fn titles(view: &View) -> Vec<String> {
        view.rows.iter().flatten().map(|row| row.title.clone()).collect()
    }

    #[test]
    fn down_opens_the_list_and_it_stays_open_until_the_query_clears() {
        let mut session = session(Settings::default(), "open");
        session.type_text("tool");
        assert_eq!((session.view().rows, session.view().field.map(|row| row.title)), (None, Some("Tool 01".to_string())));
        session.run("next-match");
        assert_eq!((session.selected, titles(&session.view()).len(), session.view().field), (0, 5, None));
        ["prev-match", "prev-match-page", "first-match"].iter().for_each(|action| {
            session.run(action);
        });
        assert!(session.list_open);
        session.run("clear");
        assert_eq!((session.list_open, session.query.as_str()), (false, ""));
        assert_eq!(session.run("clear"), vec![Effect::Hide]);        assert_eq!(session.run("preferences"), vec![Effect::Preferences]);
    }

    #[test]
    fn moving_scrolls_the_page_and_reports_the_position() {
        let mut session = session(Settings::default(), "move");
        session.type_text("tool");
        ["next-match", "next-match", "next-match-page"].iter().for_each(|action| {
            session.run(action);
        });
        assert_eq!((session.selected, session.view().status.as_str()), (6, "7 of 12"));
        assert_eq!(titles(&session.view()), ["Tool 03", "Tool 04", "Tool 05", "Tool 06", "Tool 07"]);
        session.run("last-match");
        assert_eq!((session.selected, titles(&session.view())[4].as_str()), (11, "Tool 12"));
        session.run("next-match-page");
        assert_eq!(session.selected, 11);
        session.run("first-match");
        assert_eq!((session.selected, session.top), (0, 0));
    }

    #[test]
    fn moving_past_either_end_wraps_unless_turned_off() {
        let mut session = session(Settings::default(), "wrap");
        session.type_text("tool");
        session.run("next-match");
        session.run("prev-match");
        assert_eq!((session.selected, titles(&session.view())[4].as_str()), (11, "Tool 12"));
        session.run("next-match");
        assert_eq!((session.selected, session.top), (0, 0));
        let mut clamped = self::session(Settings { wrap_around: false, ..Settings::default() }, "nowrap");
        clamped.type_text("tool");
        ["next-match", "prev-match"].iter().for_each(|action| {
            clamped.run(action);
        });
        assert_eq!(clamped.selected, 0);
        clamped.run("last-match");
        clamped.run("next-match");
        assert_eq!(clamped.selected, 11);
    }

    #[test]
    fn auto_show_list_keeps_the_list_open_with_no_results() {
        let mut session = session(Settings { auto_show_list: true, ..Settings::default() }, "auto");
        assert_eq!(session.view().rows, None);
        session.type_text("zzzz");
        assert_eq!((session.view().rows, session.view().footer.as_str()), (Some(vec![]), "No results"));
    }

    #[test]
    fn deleting_and_history() {
        let mut session = session(Settings::default(), "edit");
        session.type_text("tool  one two\n");
        assert_eq!(session.query, "tool  one two");
        session.run("delete-word");
        assert_eq!(session.query, "tool  one ");
        session.run("delete-word");
        session.run("delete-char");
        assert_eq!(session.query, "tool ");
        session.run("history-prev");
        session.run("history-prev");
        assert_eq!(session.query, "old");
        session.run("history-next");
        session.run("history-next");
        assert_eq!(session.query, "tool ");
    }

    #[test]
    fn editing_happens_at_the_cursor() {
        let mut session = session(Settings::default(), "cursor");
        session.type_text("tool one two");
        ["cursor-word-left", "cursor-left"].iter().for_each(|action| {
            session.run(action);
        });
        session.type_text("s");
        assert_eq!((session.query.as_str(), session.cursor), ("tool ones two", 9));
        session.run("delete-next-word");
        assert_eq!(session.query, "tool ones");
        session.run("cursor-start");
        session.run("delete-next-char");
        session.run("cursor-word-right");
        session.run("delete-char");
        assert_eq!((session.query.as_str(), session.cursor), ("oo ones", 2));
        session.run("cursor-end");
        session.run("cursor-right");
        session.run("delete-word");
        assert_eq!((session.query.as_str(), session.view().cursor), ("oo ", 3));
    }

    #[test]
    fn selections_are_replaced_copied_and_collapsed() {
        let mut session = session(Settings::default(), "select");
        session.type_text("tool one two");
        session.run("select-word-left");
        session.run("select-left");
        assert_eq!(session.view().selection, 8..12);
        assert_eq!(session.run("cut"), vec![Effect::Copy(" two".to_string())]);
        assert_eq!(session.query, "tool one");
        session.edited("tool one".to_string(), 4, 0);
        assert_eq!(session.run("copy"), vec![Effect::Copy("tool".to_string())]);
        session.run("cursor-right");
        assert_eq!((session.cursor, session.view().selection), (4, 4..4));
        session.edited("tool one".to_string(), 0, 5);
        session.type_text("s");
        assert_eq!(session.query, "sone");
        session.run("select-all");
        session.run("delete-char");
        assert_eq!(session.run("copy"), vec![]);
        assert_eq!(session.query, "");
    }

    #[test]
    fn running_records_usage_and_the_query_and_hides() {
        let mut session = session(Settings::default(), "run");
        session.type_text("tool 03");
        assert_eq!(session.run("go"), vec![Effect::Hide]);
        assert!(session.world.usage.contains_key("app:3.desktop"));
        assert!(store::load_learned(&session.world.paths.learned())["tool 03"].contains_key("app:3.desktop"));
        assert_eq!(store::load_state(&session.world.paths.state_file()).queries.last().map(String::as_str), Some("tool 03"));
        assert_eq!(session.run("go-without-hide"), vec![]);
        session.reset();
        assert_eq!((session.query.as_str(), session.results.len()), ("", 0));
        assert_eq!(session.run("execute"), vec![]);
        session.type_text("rm -rf /tmp/x");
        assert!(matches!(session.run("execute")[..], [Effect::Notify(..)]));
        assert!(matches!(session.run("execute-with-output")[..], [Effect::Notify(..)]));
    }

    #[test]
    fn running_with_output_hides_then_asks_for_the_output_and_remembers_the_command() {
        let mut session = session(Settings::default(), "output");
        assert_eq!(session.run("execute-with-output"), vec![]);
        session.type_text(" echo hi ");
        match &session.run("execute-with-output")[..] {
            [Effect::Hide, Effect::Output(line, arguments)] => assert_eq!((line.as_str(), arguments.last().map(String::as_str)), ("echo hi", Some("echo hi"))),
            effects => panic!("unexpected effects {effects:?}"),
        }
        assert_eq!(session.world.state.commands.last().map(String::as_str), Some("echo hi"));
    }

    #[test]
    fn slow_results_wait_for_the_timeout_and_stale_ones_are_dropped() {
        let mut session = session(Settings::default(), "slow");
        session.type_text("tool");
        let extra = |title: &str| vec![crate::sources::plain("dice", format!("x:{title}"), title.to_string(), "", "", 5000, crate::item::Target::Text(String::new()))];
        session.pending = 1;
        session.deliver(session.generation - 1, extra("stale"));
        assert_eq!((session.pending, session.results.len()), (1, 12));
        session.run("next-match");
        session.run("next-match");
        session.waiting = Some(extra("held"));
        session.timeout(session.generation - 1);
        assert_eq!(session.waiting.as_ref().map(|held| held[0].title.as_str()), Some("held"));
        session.waiting = None;
        session.deliver(session.generation, extra("late"));
        assert_eq!((session.pending, session.results[0].title.as_str(), session.results[session.selected].title.as_str()), (0, "late", "Tool 02"));
    }
}
