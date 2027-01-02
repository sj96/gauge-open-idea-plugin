//! The plugin: what the IDE calls, routed to the modules that do the work.

use crate::editor::{self, Cached, Ctx, actions, completion, diagnostics, features, syntax, table};
use crate::gauge::format::{self, FormatOptions};
use crate::gauge::impls;
use crate::gauge::parse::{Document as Parsed, FileKind, NoFiles, Options};
use crate::gauge::text::LineIndex;
use crate::gauge::{props, step};
use crate::i18n::tr;
use crate::libs;
use crate::paths;
use crate::preview;
use crate::project::{GaugeProject, JarFacts, Kind, Located, RunnerFacts, Used, Workspace};
use crate::run::{self, Results};
use crate::runner::{self, Job, Outcome};
use crate::shown::shown;
use openidea_plugin::diagnostics::DiagnosticsProvider;
use openidea_plugin::host::Command;
use openidea_plugin::hover::{Hover, HoverProvider};
use openidea_plugin::indexing::{self, DocumentIndexer, Edges};
use openidea_plugin::language_features as lf;
use openidea_plugin::providers::{self, CodeAction, CompletionList, Document, LineMarker, Providers};
use openidea_plugin::syntax::{Fold, Symbol, SyntaxProvider, Token};
use openidea_plugin::views::{Body, Button, TreeItem, View, ViewEvent, Viewport, Views};
use openidea_plugin::{
    Context, Diagnostic, Error, Event, EventKind, ExecutionConfigurations, Invocation, Location, McpProvider,
    NotificationLevel, PickItem, Plugin, PluginExecutionConfiguration, PluginTestEvent, Position, Project, Range,
    RunAnything, RunAnythingItem, RunConfigurationCompletion, RunConfigurationCompletionItem, TestResults, TextEdit,
    host,
};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::time::{Duration, Instant};

pub const SPECS_VIEW: &str = "specs";
/// The preview of a specification in a tab of its own (Open With): a page of the package
/// (`web/preview`).
pub const PREVIEW_VIEW: &str = "preview";
/// The same page as a tool window beside the code: it follows the specification in the
/// focused editor.
pub const PANEL_VIEW: &str = "preview-panel";
/// The mind map of the specifications: a page of the package (`web/mindmap`).
pub const MINDMAP_VIEW: &str = "mindmap";
/// Where the theme of the mind map is kept between sessions.
const MINDMAP_LOOK: &str = "mindmap.look";
/// The colours of the editor, part by part: a dialog (`web/colours`).
pub const COLOURS_VIEW: &str = "colours";
/// The dialog Edit Table: a table of a specification as a grid.
pub const TABLE_VIEW: &str = "table";

/// How the scenarios ended in the last run that had them.
#[derive(Clone, Default)]
pub struct Outcomes {
    /// By file and line of the scenario: whether it passed.
    ended: HashMap<(String, u32), bool>,
    /// The scenarios that are running: the test of the IDE, and where it is.
    running: HashMap<String, (String, u32)>,
    /// The scenarios that failed since their specification last started: a scenario run
    /// for each row of a table failed when one row did, whatever the later rows do.
    failed: HashSet<(String, u32)>,
    /// What the scenarios that failed said, as Gauge printed it.
    errors: HashMap<(String, u32), String>,
    /// A scenario started or ended since this was last asked: the preview shows it.
    moved: bool,
    /// The run the user just started, until it ends: a file or a folder, and the line of
    /// the scenario when it is one.
    launched: Option<(String, Option<u32>)>,
    /// The scenarios that ended since that run started: they do not wait for it any more.
    finished: HashSet<(String, u32)>,
}

impl Outcomes {
    /// Takes what a run told; whether anything of the tree changed.
    pub fn learn(&mut self, events: &[PluginTestEvent]) -> bool {
        let mut changed = false;
        for event in events {
            match event {
                PluginTestEvent::SuiteStarted(suite) => {
                    if let Some(at) = &suite.location {
                        self.failed.retain(|(file, _)| *file != at.path);
                    }
                }
                PluginTestEvent::TestStarted(test) => {
                    if let Some(at) = &test.location {
                        self.running.insert(test.id.clone(), (at.path.clone(), at.range.start.line));
                        self.moved = true;
                    }
                }
                PluginTestEvent::Passed(test) => {
                    if let Some(at) = self.running.remove(&test.id) {
                        self.moved = true;
                        self.finished.insert(at.clone());
                        if !self.failed.contains(&at) {
                            self.errors.remove(&at);
                            changed |= self.ended.insert(at, true) != Some(true);
                        }
                    }
                }
                PluginTestEvent::Failed(test) => {
                    if let Some(at) = self.running.remove(&test.id) {
                        self.moved = true;
                        self.finished.insert(at.clone());
                        // (Of a scenario run on every row of a table: what the first row
                        // that failed said.)
                        if self.failed.insert(at.clone()) {
                            self.errors.insert(at.clone(), test.message.clone());
                        }
                        changed |= self.ended.insert(at, false) != Some(false);
                    }
                }
                _ => {}
            }
        }
        changed
    }

    pub fn of(&self, file: &str, line: u32) -> Option<bool> {
        self.ended.get(&(paths::normalize(file), line)).copied()
    }

    /// The scenarios of a file that passed and that failed, when any of it ran.
    pub fn of_file(&self, file: &str) -> Option<(usize, usize)> {
        let file = paths::normalize(file);
        let mut count = (0, 0);
        for ((of, _), passed) in &self.ended {
            if *of == file {
                if *passed { count.0 += 1 } else { count.1 += 1 }
            }
        }
        (count != (0, 0)).then_some(count)
    }

    /// Whether the scenario is running now.
    pub fn runs(&self, file: &str, line: u32) -> bool {
        let at = (paths::normalize(file), line);
        let launched = self.launched.as_ref().is_some_and(|(path, scenario)| {
            (*path == at.0 || at.0.starts_with(&format!("{path}/"))) && scenario.is_none_or(|l| l == line)
        });
        (launched && !self.finished.contains(&at)) || self.running.values().any(|of| *of == at)
    }

    /// What the scenario said when it failed.
    pub fn error(&self, file: &str, line: u32) -> Option<&str> {
        self.errors.get(&(paths::normalize(file), line)).map(String::as_str)
    }

    /// A run that ended: nothing of it is running any more, whatever its log left open.
    pub fn stopped(&mut self) {
        self.moved |= !self.running.is_empty() || self.launched.is_some();
        self.running.clear();
        self.launched = None;
        self.finished.clear();
    }

    pub fn count(&self) -> (usize, usize) {
        let passed = self.ended.values().filter(|p| **p).count();
        (passed, self.ended.len() - passed)
    }
}

/// Whether the name of a file says what the heading says: `checkout.spec` for "Checkout",
/// `member_discount.spec` for "Member discount".
fn same_words(heading: &str, file: &str) -> bool {
    let plain = |text: &str| -> String { text.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect() };
    let stem = file.rsplit_once('.').map_or(file, |(stem, _)| stem);
    plain(heading) == plain(stem)
}
/// The page that only tells the theme of the IDE (web/theme), in the window all the time.
pub const THEME_VIEW: &str = "theme";
/// The form of Gauge's run configurations in Run › Edit Configurations…
pub const RUN_VIEW: &str = "run-config";
/// The icon of a specification in the tree: the one its file has everywhere in the IDE.
const SPEC_ICON: &str = "ext:fileIcon/sj96.gauge/spec";
const OUTPUT: &str = "Gauge";

/// Time an editor request gives to reading the project on.
/// The IDE's action Reformat Code (Ctrl+Alt+L).
const REFORMAT_CODE: &str = "code.reformat";
const SLICE: Duration = Duration::from_millis(12);
/// What an event of the editor (a file opened, saved, focused, typed in) may read of a project.
const EVENT_SLICE: Duration = Duration::from_millis(15);
/// More files than this left to read are read in one go, as a task: see `read_backlog`.
const BACKLOG: usize = 400;
/// How long one piece of reading a large project takes: see `read_backlog`.
const TASK_SLICE: Duration = Duration::from_millis(1500);
/// What a call of the IDE's indexer reads of the project besides.
const INDEX_SLICE: Duration = Duration::from_millis(20);
/// The runner of a project of more files than this is not asked for its steps.
const ASK_FILES: usize = 10_000;
/// Tags named in the box for a tag expression.
const TAGS_PROMPTED: usize = 30;
/// How many specifications the mind map draws.
const MINDMAP_SPECS: usize = 3000;
/// With more specifications than this the tool window sends a folder's content when opened.
const LAZY_TREE: usize = 2000;
/// How many specifications of one folder the tool window shows in a large project.
const FOLDER_SHOWN: usize = 5000;

#[derive(Default)]
pub struct Gauge {
    /// In a test: the runner is being asked and has not answered.
    #[cfg(test)]
    runner_pending: bool,
    /// In a test: the runners are asked as in the IDE (they are not, otherwise).
    #[cfg(test)]
    asks_in_test: bool,
    /// The build problems the user was told of (project and problem): each once.
    told: HashSet<(String, String)>,
    /// The command that asks the runner is at work: it says itself what came of it.
    commanded: bool,
    workspace: Workspace,
    cache: Option<Cached>,
    results: Results,
    /// How the scenarios ended in the last run that had them: by file and line. The tree
    /// of the tool window shows it (it showed nothing of a run: which specification
    /// failed was read in another window).
    outcomes: Outcomes,
    /// `allow_multiline_step` of the project last seen: the highlighter is not told the file.
    multiline: bool,
    /// Files whose problems were answered before the project was read completely.
    stale: BTreeSet<String>,
    /// Of those, the files whose problems were shown before the last specification was read.
    early: BTreeSet<String>,
    /// A file was answered for while its project was still being read.
    reading: bool,
    /// The preview beside the code is open and follows the typing: the plugin listens to the
    /// caret too, because the IDE hands over what was typed after 120 ms with a caret event in
    /// the batch and after 500 ms without.
    following: bool,
    /// The table the dialog Edit Table is open on: its file and its lines when it was read.
    table: Option<(String, table::Grid)>,
    /// What the grid of the dialog holds that is not written yet, as its page last told:
    /// a dialog closed with its own close button is opened again with it, and asks.
    table_draft: Option<Value>,
    /// The table an action of the editor asked the dialog for (file, language, text, line),
    /// until the next event opens it.
    table_wanted: Option<(String, String, String, usize)>,
    /// The text file of a step an action of the editor asked for (the argument of
    /// `open-data`), until the next event opens it.
    data_wanted: Option<String>,
    /// The step an implementation is to be made for: the file, its language and text, the line.
    step_wanted: Option<(String, String, String, usize)>,
    /// A step file or a concept file changed: once it is read again, the steps nothing
    /// implements are said again for the files they were checked for.
    steps_due: bool,
    /// The CSV file the table of the dialog is, when it is one (`<table:users.csv>`).
    csv: Option<CsvOpen>,
    /// What the user opened (`true`) and closed in the tree of specifications, by item.
    tree: HashMap<String, bool>,
    /// Files the plugin published the rest of the problems for.
    published: BTreeSet<String>,
    /// Files whose steps were published after the editor asked (`publish_stale`): said
    /// again with what is said about their data files.
    late: BTreeSet<String>,
    /// The files whose steps were checked for the editor, the last one last: the steps
    /// nothing implements are published for them (not answered), so that they can be said
    /// again when a dependency or a step file brings or takes a step.
    checked: Vec<String>,
    /// The data files the files in editors name (`<table:users.csv>`): what is wrong with
    /// them is published again when one of them changes.
    data: BTreeMap<String, BTreeSet<String>>,
    /// Gauge's runner being asked for its steps, by root of the Gauge project.
    /// The Gauge projects whose libraries were read since they last changed.
    libraries_read: HashSet<String>,
    asking: HashMap<String, Job>,
    /// The call the plugin asked for: see `call_again`.
    again: Again,
    /// The daemons that answered and were told to stop, with when.
    leaving: Vec<(host::Child, Instant)>,
    /// Gauge projects whose runner is to be asked again: an implementation or the build changed.
    ask_again: BTreeSet<String>,
    /// When the runner of a project last answered, and what went wrong on the way (if anything).
    asked: HashMap<String, (Instant, Option<String>)>,
    /// The runner is not asked: the plugin's pages run outside an IDE (examples/bridge.rs).
    offline: bool,
}

/// A runner is not asked again sooner than this after it answered.
const ASK_GAP: Duration = Duration::from_secs(3);
/// For how many files the steps nothing implements are said again when the steps change.
const CHECKED_FILES: usize = 24;
/// The actions of the IDE that load a Maven or Gradle build again.
const BUILD_RELOADS: [&str; 8] = [
    "maven.reload",
    "maven.importExternal",
    "maven.addProjects",
    "maven.addFileAsProject",
    "maven.generateSources",
    "gradle.reload",
    "gradle.linkProjects",
    "maven.unlinkProjects",
];
/// How long a daemon may take to stop after its answer.
const LEAVE_LIMIT: Duration = Duration::from_secs(5);

/// A place in a file, as commands take it from lenses, gutter buttons and menus.
struct Place {
    path: String,
    line: Option<usize>,
}

/// A CSV file open in the dialog Edit Table.
#[derive(Clone, Debug)]
struct CsvOpen {
    /// As the specification names it from the Gauge project.
    rel: String,
    /// The path the host's project calls take.
    host_path: String,
    /// What the file held when it was opened; `None`: the file is made on Apply.
    text: Option<String>,
    /// The comment lines before the first record, kept.
    leading: String,
    delimiter: String,
    /// What the user has to know before they press Apply.
    notes: Vec<String>,
}

fn failed(en: &str, vi: &str) -> Error {
    Error::Failed(tr(en, vi).to_owned())
}

thread_local! {
    /// When the log of a run was last handed over, and whether that run has ended. While a
    /// run prints, the plugin does nothing long: the IDE waits 50 ms for what the plugin
    /// makes of a piece of the log, and a piece it gets no answer for in that time ends
    /// the reading of the whole run — the test tree then says "No tests".
    static RUN_SEEN: std::cell::Cell<Option<(Instant, bool)>> = const { std::cell::Cell::new(None) };
}

/// Whether a run is printing its log now: a piece of it came in the last seconds, or the
/// run has not ended and printed in the last minutes.
fn run_is_live() -> bool {
    RUN_SEEN.get().is_some_and(|(at, over)| match over {
        true => at.elapsed() < Duration::from_secs(2),
        false => at.elapsed() < Duration::from_secs(180),
    })
}

/// How long a view may read on in a project for its answer: `ms`, a moment while a run prints.
fn slice(ms: u64) -> Duration {
    if run_is_live() { EVENT_SLICE } else { Duration::from_millis(ms) }
}

/// What the views show changed: the tree is rendered again, the pages ask for their data again.
fn views_changed() {
    host::refresh_view(SPECS_VIEW);
    for view in [PREVIEW_VIEW, PANEL_VIEW, MINDMAP_VIEW, RUN_VIEW] {
        // Not an error when the page is not open.
        let _ = host::post_view_message(view, r#"{"op":"changed"}"#);
    }
}

fn not_gauge() -> Error {
    failed(
        "This is not a file of a Gauge project (no manifest.json found).",
        "Đây không phải file trong dự án Gauge (không tìm thấy manifest.json).",
    )
}

/// The set of decorations that says what the data files of the steps are.
const DATA_NOTES: &str = "gauge.data";

thread_local! {
    /// The files something is written after the steps of.
    static NOTED: std::cell::RefCell<BTreeSet<String>> = const { std::cell::RefCell::new(BTreeSet::new()) };
}

impl Gauge {
    /// The plugin without Gauge's runner: only what the sources of the project say.
    pub fn offline(mut self) -> Self {
        self.offline = true;
        self
    }

    /// The plugin starts: the Gauge projects of the open projects are read, and their runners
    /// asked, before a specification is opened. What was known of the libraries from the
    /// last session is there at once; a project seen for the first time is read to the end.
    fn index_open_projects(&mut self) {
        if self.offline || cfg!(test) {
            return;
        }
        // The IDE gives the start of a plugin five seconds, and a call that opened a task a
        // minute from each report. Finding the Gauge projects of a project of a hundred
        // thousand files takes longer than five seconds while the IDE has no index of it yet
        // (it then walks the disk for every question), so the task is opened first.
        let task = host::begin_task(tr("Looking for Gauge projects", "Đang tìm dự án Gauge"), false);
        for project in host::projects().unwrap_or_default() {
            if let Ok(root) = project.root() {
                // Looking for a file of the project finds the Gauge projects in it.
                let _ = self.workspace.locate(&paths::join(&paths::normalize(&root), "manifest.json"));
                task.report(0, None, None);
            }
        }
        drop(task);
        let roots: Vec<String> = self.workspace.known().map(|g| g.root()).collect();
        for root in &roots {
            let manifest = paths::join(root, "manifest.json");
            // A project known from an earlier session is looked at in pieces, as the editor
            // asks: the plugin starts again whenever the IDE let go of it (five minutes without
            // a call), often for a file being opened, and that file must get its colours.
            let known = self.workspace.locate(&manifest).is_some_and(|l| l.gauge.file_count() > 0);
            match known {
                true => self.advance(&manifest, EVENT_SLICE),
                // Never to the end here: the start of the plugin does not wait for a project.
                false => {
                    // The list of files of a large project takes the IDE longer than the five
                    // seconds a start may take: asked for in a task, for a few seconds.
                    let Some(located) = self.workspace.locate(&manifest) else { continue };
                    let (project, gauge) = (located.host, located.gauge);
                    let task = host::begin_task(tr("Reading the Gauge project", "Đang đọc dự án Gauge"), false);
                    let end = Instant::now() + 2 * TASK_SLICE;
                    while !gauge.pump(&project, Instant::now() + Duration::from_millis(300)) && Instant::now() < end {
                        task.report(gauge.file_count() as u32, None, None);
                    }
                }
            }
        }
        // The runner is asked now and not waited for: its answer is taken with the next event
        // or question of the editor. Waiting here (it was up to 40 s) held the plugin while the
        // IDE asked for the colours of the files being opened, and got none.
    }

    /// Reads the step implementations of each project that are not in its own step files (the
    /// files the runner said it reads, Go packages, referenced C# projects), where that is due.
    fn read_libraries(&mut self) {
        let due = |g: &&GaugeProject| g.knows_definitions() && !self.libraries_read.contains(&g.root());
        let roots: Vec<String> = self.workspace.known().filter(due).map(|g| g.root()).collect();
        let mut changed = false;
        for root in roots {
            let Some(mut located) = self.workspace.locate(&paths::join(&root, "manifest.json")) else { continue };
            changed |= Self::read_libraries_of(&mut located);
            self.libraries_read.insert(root);
        }
        if changed {
            self.cache = None;
            self.publish_stale();
            self.steps_changed();
            views_changed();
        }
    }

    /// Reads the libraries of one project; returns whether they differ from what was known.
    fn read_libraries_of(located: &mut Located) -> bool {
        let found = {
            let gauge = &*located.gauge;
            let root = gauge.root();
            let seeds = gauge.impl_files();
            // A file of a step folder the IDE does not list (`node_modules/shared-steps` in
            // STEP_IMPL_DIR) is not indexed: it is read as a library.
            let indexed: HashSet<&str> = seeds.iter().map(String::as_str).collect();
            let own = |path: &str| indexed.contains(path);
            let scope = libs::Scope {
                ide_root: &gauge.ide_root,
                root: &root,
                runner: &gauge.config.runner,
                seeds: &seeds,
                own: &own,
                runner_files: &gauge.runner().files,
            };
            libs::resolve(&ProjectTree(&located.host), &scope, gauge.libraries())
        };
        located.gauge.set_libraries(found)
    }

    /// Asks Gauge's runner of each project for the steps it has, where that is due, and takes
    /// the answers that arrived. Never waits unless `wait_ms` says so.
    fn ask_runners(&mut self, wait_ms: u32) {
        #[cfg(test)]
        if self.runner_pending {
            return;
        }
        self.read_libraries();
        #[cfg(test)]
        let in_ide = self.asks_in_test;
        #[cfg(not(test))]
        let in_ide = true;
        let enabled = !self.offline && in_ide && host::setting_bool("askRunner").unwrap_or(true);
        // Not before the list of files held still once: of a large project the IDE first
        // shows a small part, and Gauge's daemon must not be started for a large one.
        // (A project already known to be too large for the daemon has only its libraries
        // prepared, which needs no whole list: its list holds still after minutes.)
        let ready = |g: &&GaugeProject| {
            g.may_ask_runner() || (g.size() > ASK_FILES && g.knows_definitions()) || (cfg!(test) && g.is_complete())
        };
        // (A round that was started goes on, also while the list of files is looked at again.)
        let asking = &self.asking;
        let roots: Vec<String> =
            self.workspace.known().filter(|g| ready(g) || asking.contains_key(&g.root())).map(|g| g.root()).collect();
        // A daemon that was told to stop is let go once it did, or after a few seconds.
        self.leaving.retain(|(child, since)| {
            since.elapsed() < LEAVE_LIMIT && child.poll(1 << 16).is_ok_and(|chunk| chunk.status.is_none())
        });
        for root in roots {
            let manifest = paths::join(&root, "manifest.json");
            if !self.asking.contains_key(&root) {
                let Some(located) = self.workspace.locate(&manifest) else { continue };
                // Gauge's own daemon reads every specification into memory: for 20,000 of
                // them it took 3.4 GB here, for 100,000 more than 10 GB, and the machine
                // stopped it. A project that large is not asked; its steps are read from the
                // source files, as with the setting off.
                let asks = Self::asks_runner(enabled, located.gauge.size(), &located.gauge.config.runner);
                if !asks && !enabled {
                    located.gauge.runner_asked = true;
                    self.ask_again.remove(&root);
                    continue;
                }
                let rested = self.asked.get(&root).is_none_or(|(at, _)| at.elapsed() >= ASK_GAP);
                let due = !self.asked.contains_key(&root) || (self.ask_again.contains(&root) && rested);
                if !due {
                    continue;
                }
                self.ask_again.remove(&root);
                let gauge = &*located.gauge;
                // The Java runner of a Maven or Gradle project sees the dependencies through a class path.
                let build = run::build_of(&located.host, gauge);
                // A project too large for Gauge's daemon still has its libraries read: the
                // build tool copies the jars and the plugin reads the steps in them. (They
                // were not read at all: a project of 20,000 specifications showed every
                // step of a Maven dependency as not implemented.)
                if !asks && build.is_none() {
                    located.gauge.runner_asked = true;
                    self.asked.insert(root, (Instant::now(), None));
                    continue;
                }
                let specs_dir = gauge.config.specs_dirs.first().cloned().unwrap_or_default();
                let known = gauge.runner().jars.clone();
                let tells_files = runner::tells_files(&gauge.config.runner);
                let job = Job::start(&located.host, &root, &specs_dir, build, known, tells_files, asks);
                self.asking.insert(root.clone(), job);
            }
            let Some(located) = self.workspace.locate(&manifest) else { continue };
            // The project turned out to be large while its runner was being asked: the
            // daemon is stopped before it has read much of it.
            // (A job that only prepares the libraries starts no daemon and goes on.)
            if located.gauge.size() > ASK_FILES
                && self.asking.get(&root).is_some_and(Job::asks)
                && let Some(job) = self.asking.remove(&root)
            {
                job.stop();
                located.gauge.runner_asked = true;
                continue;
            }
            let Some(job) = self.asking.get_mut(&root) else { continue };
            let outcome = job.advance(&located.host, wait_ms);
            if outcome == Outcome::Pending {
                continue;
            }
            let mut job = self.asking.remove(&root);
            if let Some(child) = job.as_mut().and_then(|job| job.leaving.take()) {
                self.leaving.push((child, Instant::now()));
            }
            // The jars as Maven left them; without Maven, what was known of them stays.
            let jars = job.as_mut().and_then(|job| job.jars.take());
            let problem = job.and_then(|job| job.build_problem);
            drop(located);
            self.runner_said(root, outcome, jars, problem);
        }
        self.call_again();
    }

    /// Takes what came of asking the runner of the project at `root`: its answer, or why
    /// there is none.
    fn runner_said(
        &mut self,
        root: String,
        outcome: Outcome,
        jars: Option<Vec<JarFacts>>,
        mut problem: Option<String>,
    ) {
        let Some(mut located) = self.workspace.locate(&paths::join(&root, "manifest.json")) else { return };
        // Problems were held back for this answer: they are shown now, also when the
        // runner has nothing the sources do not have.
        let waited = !located.gauge.runner_asked;
        // The libraries could not be prepared: said once, with what to do. (It was said
        // only to who ran the command: the steps of a dependency stayed "not implemented"
        // without a word, through reloads of the build and restarts.)
        if let Some(build) = &problem
            && !self.commanded
            && self.told.insert((root.clone(), build.clone()))
        {
            // With a button for the next thing to do: the text alone ended in the name of
            // a command to look for.
            let again = openidea_plugin::NotificationAction::new(tr("Try again", "Thử lại"), "reload-steps");
            let advice = Self::build_advice(build);
            if host::notify_with_actions(NotificationLevel::Warning, "Gauge", &advice, &[again]).is_err() {
                host::notify(NotificationLevel::Warning, "Gauge", &advice);
            }
        }
        let changed = match outcome {
            Outcome::Answered(answer, classpath) => {
                let jars = jars.unwrap_or_else(|| located.gauge.runner().jars.clone());
                // The files the runner reads come first: the steps read from them are
                // known as their author wrote them.
                let known = located.gauge.runner().clone();
                let files = answer.files.clone().unwrap_or_else(|| known.files.clone());
                let mut read = false;
                if files != known.files {
                    located.gauge.set_runner(RunnerFacts { files, ..known });
                    read = Self::read_libraries_of(&mut located);
                }
                let facts = Self::runner_facts(&located.host, located.gauge, &answer, classpath, jars);
                located.gauge.set_runner(facts) || read || waited
            }
            other => {
                if let Outcome::Failed(why) = other {
                    problem = Some(problem.map_or(why.clone(), |build| format!("{build} {why}")));
                }
                // What was known stays; problems are no longer held back for an answer.
                let read = match jars {
                    // The jars were read even though the runner did not answer.
                    Some(jars) => {
                        let facts = RunnerFacts { jars, ..located.gauge.runner().clone() };
                        located.gauge.set_runner(facts)
                    }
                    None => false,
                };
                located.gauge.runner_asked = true;
                waited || read
            }
        };
        self.asked.insert(root, (Instant::now(), problem));
        if changed {
            self.cache = None;
            self.publish_stale();
            self.steps_changed();
            views_changed();
        }
    }

    /// What to tell the user when the build tool did not prepare the libraries: `problem`
    /// is `mvn: …` or `gradle: …`.
    fn build_advice(problem: &str) -> String {
        let tool = if problem.starts_with("gradle") { "gradle" } else { "mvn" };
        // The IDE refused the program: not allowed, or not on PATH when it was allowed.
        let refused = ["Denied", "not found on PATH", "NotFound", "Capability"].iter().any(|word| problem.contains(word));
        let advice = if refused {
            format!(
                "{} `{tool}` {} process:{tool} {}",
                tr("The plugin may not run", "Plugin chưa được phép chạy"),
                tr(
                    "(it copies the project's dependencies to read their steps). Put it on PATH, then in Settings › Plugins › Gauge clear the permission",
                    "(để chép các dependency của dự án và đọc step trong đó). Hãy đưa nó vào PATH, rồi trong Settings › Plugins › Gauge bỏ chọn quyền",
                ),
                tr("and select it again.", "và chọn lại."),
            )
        } else {
            format!(
                "{} `{tool} test-compile` {}",
                tr("Check that", "Hãy kiểm tra"),
                tr(
                    "works in a terminal in the project, then run “Gauge: Reload Steps from Libraries”.",
                    "chạy được trong terminal ở dự án, rồi chạy lệnh “Gauge: Reload Steps from Libraries”.",
                ),
            )
        };
        format!(
            "{} {problem} {advice}",
            tr(
                "The jars the project depends on could not be prepared, so the steps in them are not read:",
                "Chưa chuẩn bị được các jar mà dự án phụ thuộc, nên step trong đó chưa được đọc:",
            ),
        )
    }

    /// What the runner's answer adds to the sources: the steps only it has.
    fn runner_facts(
        project: &Project,
        gauge: &GaugeProject,
        answer: &runner::Answer,
        classpath: Option<String>,
        jars: Vec<JarFacts>,
    ) -> RunnerFacts {
        // The steps read from the jars are known as their author wrote them: the runner's
        // word for them (with a value in use for a parameter) is not needed.
        let texts = jars.iter().flat_map(|jar| &jar.methods).flat_map(|found| &found.method.texts);
        let in_jars: HashSet<String> = texts.map(|text| step::parse(text).value).collect();
        // The steps Gauge found no implementation for, from the places it named.
        let mut missing = HashSet::new();
        let mut files: HashMap<&str, Option<Parsed>> = HashMap::new();
        for (path, line) in &answer.missing {
            let doc = files.entry(path.as_str()).or_insert_with(|| {
                let rel = gauge.relative(path)?;
                let kind = match gauge.config.kind_of(rel)? {
                    Kind::Spec => FileKind::Spec,
                    Kind::Concept => FileKind::Concept,
                    Kind::Impl(_) => return None,
                };
                let text = project.read_file(&gauge.host_path(rel)).ok()?;
                Some(Parsed::parse(kind, &text, gauge.config.options(), &NoFiles))
            });
            if let Some(step) = doc.as_ref().and_then(|doc| doc.step_at(*line as usize)) {
                missing.insert(step.value());
            }
        }
        let mut library = BTreeMap::new();
        for label in &answer.steps {
            let parsed = step::parse(label);
            if parsed.error.is_some() || parsed.value.is_empty() || missing.contains(&parsed.value) {
                continue;
            }
            // Gauge also offers steps that are only used so far. Without its word on which of
            // them lack an implementation, a step in use is not taken for one of a library.
            // (Which steps the specifications use is not known: none of them is taken.)
            if !answer.diagnosed {
                continue;
            }
            // Nor is what the plugin read from the sources the step files load.
            if in_jars.contains(&parsed.value) || gauge.definitions(&parsed.value).iter().any(|d| !d.origin.is_empty())
            {
                continue;
            }
            if gauge.definitions(&parsed.value).iter().all(|d| d.library) {
                library.insert(parsed.value.clone(), parsed.signature());
            }
        }
        let library = library.into_iter().map(|(value, text)| Used::new(value, text)).collect();
        RunnerFacts { library, classpath, jars, files: gauge.runner().files.clone() }
    }

    /// Shows the problems that waited for the project or for the runner.
    ///
    /// A step is checked as soon as the concepts and the implementations are read and the
    /// runner answered: its problems are shown then (once), and again with the last
    /// specification, when what nothing uses is known too. Waiting for the last specification
    /// alone left a file that was opened in the first seconds of a large project without its
    /// problems for minutes.
    /// Writes after the steps that take a file what the file is (`users.csv: 2 columns × 3 rows`).
    fn note_data(path: &str, ctx: &Ctx) {
        let items: Vec<openidea_plugin::Decoration> = features::data_notes(ctx)
            .into_iter()
            .map(|(line, text)| {
                let end = ctx.index.line_span(line).end;
                let end = ctx.range(end..end);
                // What is wrong is in the colour of an error: grey, "file not found" read
                // as one more remark about the file.
                let style = if text.contains(features::not_found()) { "error" } else { "muted" };
                openidea_plugin::Decoration { range: end, style: style.to_owned(), hover: None, after: Some(text) }
            })
            .collect();
        if !items.is_empty() || NOTED.with_borrow(|noted| noted.contains(path)) {
            let _ = host::set_decorations(path, DATA_NOTES, &items);
            NOTED.with_borrow_mut(|noted| match items.is_empty() {
                true => noted.remove(path),
                false => noted.insert(path.to_owned()),
            });
        }
    }

    /// Data files changed (all of them when none is named): what the open files say about
    /// them is checked again. The IDE asks for the problems of a file when its own text
    /// changes, so a step kept "users.csv doesn't exist" after the file was made.
    fn data_changed(&mut self, changed: &[String]) {
        let touched = |files: &BTreeSet<String>| changed.is_empty() || changed.iter().any(|path| files.contains(path));
        let paths: Vec<String> = self.data.iter().filter(|(_, files)| touched(files)).map(|(p, _)| p.clone()).collect();
        self.say_again(paths);
    }

    /// The steps the project has may have changed (a dependency added or taken out, a step
    /// file changed): the steps nothing implements are said again for the files they were
    /// checked for. (They were answered to the editor, and an answer stays until the file
    /// is edited: a step kept its "not implemented" after its library was added.)
    fn steps_changed(&mut self) {
        let mut paths: Vec<String> = self.checked.clone();
        paths.extend(self.late.iter().filter(|path| !self.checked.contains(path)).cloned());
        self.say_again(paths);
    }

    /// Publishes again what the plugin publishes about each of `paths`.
    fn say_again(&mut self, paths: Vec<String>) {
        if paths.is_empty() {
            return;
        }
        let editors: Vec<String> =
            host::open_editors().unwrap_or_default().iter().map(|e| paths::normalize(&e.path)).collect();
        for path in paths {
            let Some(project) = host::project_of(&path) else { continue };
            // The text in the editor when there is one: the places are its.
            let root = project.root().map(|root| paths::normalize(&root)).unwrap_or_default();
            let open = paths::relative(&root, &path)
                .filter(|_| editors.contains(&path))
                .and_then(|rel| project.document(rel).ok())
                .map(|d| d.text);
            let Some(text) = open.or_else(|| project.read_file(&path).ok()) else { continue };
            let Some(ctx) = Ctx::open(&mut self.workspace, &mut None, &path, None, &text, Duration::ZERO) else {
                continue;
            };
            Self::note_data(&path, &ctx);
            let mut problems = diagnostics::data(&ctx);
            if self.late.contains(&path) {
                problems.extend(diagnostics::semantic(&ctx));
            } else if self.checked.contains(&path) {
                let steps = |p: &Diagnostic| p.code.as_deref() == Some(diagnostics::UNIMPLEMENTED);
                problems.extend(diagnostics::semantic(&ctx).into_iter().filter(steps));
            }
            drop(ctx);
            if (!problems.is_empty() || self.published.contains(&path))
                && host::publish_diagnostics(&path, &problems).is_ok()
            {
                match problems.is_empty() {
                    true => self.published.remove(&path),
                    false => self.published.insert(path),
                };
            }
        }
    }

    fn publish_stale(&mut self) {
        for path in std::mem::take(&mut self.stale) {
            // (Before the file is read: nothing new to say about it yet.)
            let state = |g: &GaugeProject| {
                (g.knows_definitions() && g.runner_asked && g.libraries_asked, g.is_complete() && g.runner_asked)
            };
            let (known, done) = self.workspace.locate(&path).map_or((true, true), |l| state(l.gauge));
            let known = known || done;
            if !done {
                self.stale.insert(path.clone());
            }
            if !known || (!done && self.early.contains(&path)) {
                continue;
            }
            let Some(project) = host::project_of(&path) else { continue };
            let Ok(text) = project.read_file(&path) else { continue };
            let Some(ctx) = Ctx::open(&mut self.workspace, &mut None, &path, None, &text, Duration::ZERO) else {
                continue;
            };
            let mut problems = diagnostics::semantic(&ctx);
            problems.extend(diagnostics::data(&ctx));
            drop(ctx);
            self.late.insert(path.clone());
            match done {
                true => self.early.remove(&path),
                false => self.early.insert(path.clone()),
            };
            if !problems.is_empty() && host::publish_diagnostics(&path, &problems).is_ok() {
                self.published.insert(path);
            }
        }
    }

    /// What the box for a tag expression says: an example, and the first tags of the project.
    fn tags_prompt(gauge: &GaugeProject) -> String {
        let known = gauge.tags_starting("", TAGS_PROMPTED);
        let ask = tr("Tag expression (e.g. smoke & !slow)", "Biểu thức tag (ví dụ smoke & !slow)");
        if known.is_empty() { ask.to_owned() } else { format!("{ask} — {}", known.join(", ")) }
    }

    /// Whether the runner of a project of this many files is asked for its steps. Gauge's
    /// own daemon reads every specification into memory: for 20,000 of them it took 3.4 GB
    /// here, for 100,000 more than 10 GB, and the machine stopped it. A project that large
    /// is not asked; its steps are read from the source files, as with the setting off.
    fn asks_runner(enabled: bool, files: usize, runner: &str) -> bool {
        enabled && files <= ASK_FILES && runner::answers(runner)
    }

    /// Whether something waits for a call that nothing the user does may bring: the answer
    /// of a runner, or the second list of files without which a runner is not asked.
    fn waits(&self) -> bool {
        // (Not for a project too large for its runner to be asked: its list is looked at
        // again for a minute and more, and no call has to be asked for that.)
        let unsure =
            |g: &GaugeProject| !g.is_paused() && g.file_count() <= ASK_FILES && g.is_listing() && !g.is_stable();
        self.table_wanted.is_some()
            || self.data_wanted.is_some()
            || self.step_wanted.is_some()
            // (Not for a project that large: it is read for minutes, and a call asked for
            // three to four times a second all that time left the editor none for its
            // questions — a file opened then had no colours. Its events call the plugin.)
            || (self.steps_due && self.workspace.known().all(|g| g.is_paused() || g.file_count() <= ASK_FILES))
            || !self.asking.is_empty()
            // (Dependencies that changed a moment after the last round: asked once it rested.)
            || !self.ask_again.is_empty()
            || self.workspace.known().any(unsure)
    }

    /// Asks for one more call. The IDE calls a plugin when the user or the project does
    /// something, and has no timer for one that is running: the answer of a runner that
    /// comes while the user reads was taken with their next key, and the problems that
    /// waited for it were not shown until then. So while something waits, the plugin writes
    /// a file in its own folder, which it watches: the IDE tells it of the change, a moment
    /// later, and that is the call. Nothing is written once nothing waits.
    fn call_again(&mut self) {
        if self.offline || cfg!(test) {
            return;
        }
        if !self.waits() {
            self.again.calls = 0;
            return;
        }
        // One at a time; a call that did not come is asked for again after a while.
        let out = self.again.asked.is_some_and(|at| at.elapsed() < Again::LOST);
        if out || self.again.calls >= Again::MOST {
            return;
        }
        let Ok(dir) = host::fs::plugin_dir() else { return };
        let file = format!("{dir}/again");
        if !self.again.watched {
            // The file has to be there to be watched, and the call has to be one for a
            // window (an event, a command): another call tries again.
            let _ = host::fs::write_file(&file, "");
            self.again.watched = host::watch_paths(&[&file]).is_ok();
        }
        if self.again.watched {
            self.again.calls += 1;
            if host::fs::write_file(&file, &self.again.calls.to_string()).is_ok() {
                self.again.asked = Some(Instant::now());
            }
        }
    }

    /// The Gauge projects of the Java runner: the ones a build tool gives dependencies.
    fn java_roots(&self) -> Vec<String> {
        let java = |g: &&GaugeProject| matches!(g.config.runner.to_ascii_lowercase().as_str(), "java" | "kotlin");
        self.workspace.known().filter(java).map(|g| g.root()).collect()
    }

    /// Whether a file says what a Maven or Gradle build depends on. Not a copy of one in
    /// the output of a build (the plugin's own run of the build tool writes there).
    fn is_build_file(path: &str) -> bool {
        Workspace::is_build_file(path)
            && !["/target/", "/build/", "/.gradle/", "/node_modules/"].iter().any(|made| path.contains(made))
    }

    /// The dependencies of the Java projects may have changed: the build tool copies them
    /// again and the steps in them are read again, as are the sources of the modules.
    fn dependencies_changed(&mut self) {
        for root in self.java_roots() {
            self.ask_again.insert(root.clone());
            self.libraries_read.remove(&root);
        }
        if !self.ask_again.is_empty() {
            self.call_again();
        }
    }

    /// Notes a change that can change what the runner has: the build file, an implementation.
    fn runner_may_differ(&mut self, path: &str) {
        let Some(located) = self.workspace.locate(path) else { return };
        let name = paths::name(&located.rel);
        let build = Self::is_build_file(path);
        // What says which packages, modules, gems or projects the step files can load.
        let packages = matches!(
            name,
            "package.json"
                | "package-lock.json"
                | "yarn.lock"
                | "pnpm-lock.yaml"
                | "requirements.txt"
                | "pyproject.toml"
                | "Pipfile.lock"
                | "pyvenv.cfg"
                | "Gemfile.lock"
                | "go.mod"
        ) || name.ends_with(".csproj");
        let implementation = matches!(located.gauge.config.kind_of(&located.rel), Some(Kind::Impl(_)));
        let root = located.gauge.root();
        if build || implementation {
            self.ask_again.insert(root.clone());
        }
        if packages || implementation {
            self.libraries_read.remove(&root);
        }
    }

    fn ctx<'a>(&'a mut self, doc: &'a Document, budget: Duration) -> Option<Ctx<'a>> {
        // A runner being asked is not waited for: every question of the editor takes what
        // arrived of its answer.
        if !self.asking.is_empty() {
            self.ask_runners(0);
        }
        let ctx = Ctx::open(&mut self.workspace, &mut self.cache, &doc.path, Some(doc.version), &doc.text, budget)?;
        if let Some(gauge) = ctx.gauge {
            self.multiline = gauge.config.multiline_steps;
        }
        Some(ctx)
    }

    /// Whether `path` is a properties file of a Gauge environment.
    fn is_environment_file(&mut self, path: &str) -> bool {
        let located = self.workspace.locate(path);
        located.is_some_and(|l| paths::is_within(&l.gauge.config.env_dir, &l.rel))
    }

    /// Reads the project of `path` to the end, then shows the problems that waited for it.
    fn settle(&mut self, path: &str) {
        let complete = {
            let Some(located) = self.workspace.locate(path) else { return };
            let (project, gauge) = (located.host, located.gauge);
            // A short look first: a project of ordinary size is read without a task flashing by.
            // The user asked for something of the whole project: it is read on, also past
            // the time it is read by itself.
            if gauge.is_paused() {
                gauge.resume();
            }
            if !gauge.is_settled() && !gauge.pump(&project, Instant::now() + Duration::from_millis(400)) {
                let task = host::begin_task(tr("Reading the Gauge project", "Đang đọc dự án Gauge"), false);
                // The task shows how far it is, and each report gives the call its budgets again.
                let end = Instant::now() + crate::project::READ_LIMIT;
                while !gauge.pump(&project, Instant::now() + Duration::from_millis(300)) && Instant::now() < end {
                    let done = gauge.file_count() as u32;
                    task.report(done, Some(done + gauge.pending() as u32), None);
                }
            }
            gauge.is_complete()
        };
        if !complete {
            return;
        }
        self.ask_runners(0);
        self.publish_stale();
        views_changed();
    }

    /// Reads a little more of the project of `path`, and no longer than `budget`: what an
    /// event of the editor may take. The IDE asks for the colours of a file the moment it
    /// opens it and waits 50 ms for them; a plugin busy reading a large project then leaves
    /// the file without colours until it is edited. So the reading goes on in pieces, with
    /// every event and every question of the editor, instead of in one go.
    fn advance(&mut self, path: &str, budget: Duration) {
        let finished = {
            let Some(located) = self.workspace.locate(path) else { return };
            let (project, gauge) = (located.host, located.gauge);
            if gauge.is_settled() && gauge.is_complete() && !gauge.is_unsaved() {
                return;
            }
            gauge.pump(&project, Instant::now() + budget) && gauge.is_complete()
        };
        if finished {
            self.cache = None;
            self.ask_runners(0);
            self.publish_stale();
            views_changed();
        }
    }

    /// Reads what short pieces would take too long to read: the thousands of files of a large
    /// project that the IDE listed only after the plugin started (it lists a project from its
    /// own index, which it fills for minutes). Nothing calls a plugin that has work left, so
    /// the pieces only go on while the user does something; here the rest is read in one go,
    /// as a task of the IDE that shows how far it is.
    fn read_backlog(&mut self) {
        if self.offline || cfg!(test) {
            return;
        }
        let waiting = |g: &&GaugeProject| !g.is_paused() && (g.pending() > BACKLOG || g.wants_time());
        let roots: Vec<String> = self.workspace.known().filter(waiting).map(|g| g.root()).collect();
        'roots: for root in roots {
            let manifest = paths::join(&root, "manifest.json");
            let finished = 'piece: {
                let Some(located) = self.workspace.locate(&manifest) else { continue 'roots };
                let (project, gauge) = (located.host, located.gauge);
                // A look that is over at once needs no task in the status bar.
                if gauge.pump(&project, Instant::now() + Duration::from_millis(300)) {
                    break 'piece gauge.is_complete();
                }
                let task = host::begin_task(tr("Reading the Gauge project", "Đang đọc dự án Gauge"), false);
                // In pieces of a second and a half: the editor's questions wait while a piece
                // runs, and the next piece comes with the next event.
                let end = Instant::now() + TASK_SLICE;
                let mut whole = false;
                while !whole && Instant::now() < end {
                    whole = gauge.pump(&project, Instant::now() + Duration::from_millis(300));
                    let done = gauge.file_count() as u32;
                    task.report(done, Some(done + gauge.pending() as u32), None);
                }
                whole && gauge.is_complete()
            };
            if !finished {
                // The tool window shows how far the reading is.
                host::refresh_view(SPECS_VIEW);
            }
            if finished {
                self.cache = None;
                self.ask_runners(0);
                self.publish_stale();
                views_changed();
            }
        }
    }

    /// In a call the plugin asked for: the list of files of a project that is read to the
    /// end is looked at again when that is due (the runner is asked only after it), in a
    /// short piece. Not of a project too large for its runner: see `waits`.
    fn look_again(&mut self) {
        let due = |g: &&GaugeProject| !g.is_paused() && g.file_count() <= ASK_FILES && g.wants_time();
        let roots: Vec<String> = self.workspace.known().filter(due).map(|g| g.root()).collect();
        for root in roots {
            let Some(located) = self.workspace.locate(&paths::join(&root, "manifest.json")) else { continue };
            let (project, gauge) = (located.host, located.gauge);
            if gauge.pump(&project, Instant::now() + Duration::from_millis(300)) && gauge.is_complete() {
                self.cache = None;
                self.publish_stale();
                views_changed();
            }
        }
    }

    /// The same for every Gauge project that is not read to the end.
    fn advance_all(&mut self, budget: Duration) {
        let unread = |g: &&GaugeProject| !(g.is_settled() && g.is_complete()) || g.is_unsaved();
        let roots: Vec<String> = self.workspace.known().filter(unread).map(|g| g.root()).collect();
        // A question of the editor read the last file: what waited for the whole project is due.
        if roots.is_empty() && std::mem::take(&mut self.reading) {
            self.publish_stale();
            views_changed();
        }
        let each = budget / roots.len().max(1) as u32;
        for root in roots {
            self.advance(&paths::join(&root, "manifest.json"), each);
        }
    }

    fn place(ctx: &Invocation, arg: Option<&str>) -> Result<Place, Error> {
        if let Some(arg) = arg.filter(|a| !a.trim().is_empty()) {
            if let Ok(value) = serde_json::from_str::<serde_json::Value>(arg)
                && let Some(path) = value.get("path").and_then(|p| p.as_str())
            {
                let line = value.get("line").and_then(|l| l.as_u64()).map(|l| l as usize);
                return Ok(Place { path: paths::normalize(path), line });
            }
            if let Some((kind, rest)) = arg.split_once(':')
                && matches!(kind, "spec" | "scenario" | "project" | "dir")
            {
                // An item of the specifications view.
                let (path, line) = match kind {
                    "scenario" => rest.rsplit_once(':').map_or((rest, None), |(p, l)| (p, l.parse().ok())),
                    _ => (rest, None),
                };
                return Ok(Place { path: path.to_owned(), line });
            }
            return Ok(Place { path: paths::normalize(arg), line: None });
        }
        if let Some(path) = ctx.selected_paths().first() {
            return Ok(Place { path: paths::normalize(path), line: None });
        }
        if let Some(editor) = ctx.editor() {
            let line = editor.selections().ok().and_then(|s| s.first().map(|r| r.start.line as usize));
            return Ok(Place { path: paths::normalize(&editor.path()), line });
        }
        let project = ctx.project().ok_or_else(|| failed("Open a project first.", "Hãy mở một dự án trước."))?;
        Ok(Place { path: paths::join(&paths::normalize(&project.root()?), "manifest.json"), line: None })
    }

    /// A path inside the Gauge project a command is about, whatever it was run on.
    fn anywhere(ctx: &Invocation, arg: Option<&str>) -> Result<String, Error> {
        let place = Self::place(ctx, arg)?;
        Ok(place.path)
    }

    /// Starts configuration `base` of the Gauge project `path` is in, for `path` (a
    /// specification, a scenario of it at `line`, or a directory).
    fn start(
        &mut self,
        base: &str,
        place: &Place,
        scenario: bool,
        extra: Vec<String>,
    ) -> Result<Option<String>, Error> {
        let started = self.start_all(base, std::slice::from_ref(place), scenario, extra)?;
        // Said in the preview at once: Gauge takes seconds to start, and prints a short
        // scenario only when it has ended.
        self.outcomes.launched = Some((place.path.clone(), place.line.filter(|_| scenario).map(|l| l as u32)));
        self.outcomes.finished.clear();
        for view in [PREVIEW_VIEW, PANEL_VIEW] {
            let _ = host::post_view_message(view, r#"{"op":"changed"}"#);
        }
        Ok(started)
    }

    /// What a command of the Project view is about: every file and folder selected there
    /// (the argument is the first of them), or the one path it was given.
    fn selection(ctx: &Invocation, arg: Option<&str>) -> Result<Vec<Place>, Error> {
        let mut paths: Vec<String> = ctx.selected_paths().iter().map(|p| paths::normalize(p)).collect();
        let first = Self::place(ctx, arg)?;
        if !paths.contains(&first.path) {
            // Not run from a selection (the palette, a key): the file in the editor.
            paths = vec![first.path];
        }
        // A folder covers what is selected inside it: Gauge would run those twice.
        let within = |path: &String| paths.iter().any(|other| other != path && path.starts_with(&format!("{other}/")));
        let kept: Vec<String> = paths.iter().filter(|path| !within(path)).cloned().collect();
        Ok(kept.into_iter().map(|path| Place { path, line: None }).collect())
    }

    /// One run of configuration `base` for all of `places`: the IDE's run, with one tab,
    /// one test tree, and Rerun / Stop / Rerun Failed for the whole of it.
    fn start_all(
        &mut self,
        base: &str,
        places: &[Place],
        scenario: bool,
        extra: Vec<String>,
    ) -> Result<Option<String>, Error> {
        let place = places.first().ok_or_else(not_gauge)?;
        let mut located = self.workspace.locate(&place.path);
        if located.is_none()
            && let Some(project) = host::project_of(&place.path)
        {
            // A folder or a file Gauge does not know: the project it is in.
            let root = paths::normalize(&project.root()?);
            let inside = self.workspace.all_in(&paths::join(&root, "manifest.json"));
            let prefix = inside.into_iter().find(|g| g.relative(&place.path).is_some()).map(|g| g.root());
            located = match prefix {
                Some(root) => self.workspace.locate(&paths::join(&root, "manifest.json")),
                None => None,
            };
        }
        let located = located.ok_or_else(not_gauge)?;
        // The log of the run is read with the specifications of the project (which file a
        // heading is): they are read now if they were not yet.
        located.gauge.pump(&located.host, Instant::now() + Duration::from_millis(1500));
        let gauge = &*located.gauge;
        let mut args = extra;
        let several = places.len() > 1;
        let mut skipped = 0;
        let mut whole = false;
        let mut targets = Vec::new();
        for place in places {
            // Of a selection, what is in this Gauge project and can be run is run; the rest
            // (a README, a file of another project) is counted and said.
            let Some(rel) = gauge.relative(&place.path).map(str::to_owned) else {
                skipped += 1;
                continue;
            };
            if rel.is_empty() || rel == "manifest.json" {
                whole = true;
                continue;
            }
            if matches!(base, run::FAILED | run::REPEAT | run::VALIDATE) {
                continue;
            }
            let is_dir = located
                .host
                .stat(&paths::join(&gauge.prefix, &rel))
                .is_ok_and(|s| s.kind == openidea_plugin::FileKind::Directory);
            if !is_dir && gauge.config.kind_of(&rel) != Some(Kind::Spec) {
                if several {
                    skipped += 1;
                    continue;
                }
                return Err(failed("Only specifications can be run.", "Chỉ chạy được file specification."));
            }
            let mut target = rel.clone();
            if scenario
                && !is_dir
                && let Some(line) = place.line
                && let Ok(text) = located.host.read_file(&paths::join(&gauge.prefix, &rel))
            {
                let doc = Parsed::parse(FileKind::Spec, &text, gauge.config.options(), &NoFiles);
                if let Some(found) = doc.scenario_at(line) {
                    target = format!("{rel}:{}", found.heading.line + 1);
                }
            }
            targets.push(target);
        }
        if several && targets.is_empty() && !whole {
            return Err(failed(
                "Nothing to run in the selection: select specifications (.spec) or folders of a Gauge project.",
                "Không có gì để chạy trong vùng chọn: hãy chọn file specification (.spec) hoặc thư mục của dự án Gauge.",
            ));
        }
        if skipped > 0 {
            let body = format!(
                "{skipped} {}",
                tr(
                    "selected item(s) are not specifications of this Gauge project and were left out.",
                    "mục đã chọn không phải specification của dự án Gauge này nên bị bỏ qua."
                )
            );
            host::notify(NotificationLevel::Info, "Gauge", &body);
        }
        let shared = run::config_id(base, &gauge.prefix);
        // One file or one folder has a configuration of its own, named after it: the IDE
        // names the tab of the run after the configuration. Its arguments end with the target.
        let single = (base == run::RUN && !whole && targets.len() == 1)
            .then(|| run::target_of(gauge, &run::target_id(&gauge.prefix, &targets[0])))
            .flatten()
            .map(|rel| run::target_id(&gauge.prefix, &rel));
        // The whole project selected with something of it: the whole project.
        let mut general = args.clone();
        if !whole {
            general.extend(targets.iter().cloned());
        }
        let id = single.clone().unwrap_or_else(|| shared.clone());
        if single.is_none() {
            args = general.clone();
        }
        let (_, debugger) = run::debugging(&gauge.config.runner);
        let debug = base == run::DEBUG && debugger.is_some();
        if base == run::DEBUG && debugger.is_none() {
            let port = host::setting_number("debugPort").map_or(5005, |p| p as u32);
            let body = format!(
                "{} {port}.",
                tr(
                    "The runner waits for a debugger: attach a remote debugger to port",
                    "Runner đang chờ debugger: hãy attach remote debugger vào cổng"
                )
            );
            host::notify(NotificationLevel::Info, "Gauge", &body);
        }
        // The options of the run are the arguments of its configuration (Edit
        // Configurations…); what this run asks for itself comes after them, and wins.
        let _ = base;
        let under: &[String] = if whole { &[] } else { &targets };
        self.results.started(&id, run::catalog(gauge, under));
        let mut started = host::start_run(&id, &args, debug);
        if single.is_some() && started.is_err() {
            // A file made since the IDE last read the configurations, or a project that was
            // not read to the end then (a large one is read in pieces): the shared one runs it.
            self.results.started(&shared, run::catalog(gauge, under));
            started = host::start_run(&shared, &general, debug);
        }
        if let Err(error) = started {
            // The IDE reads a plugin's run configurations when it opens the project, and
            // only for a `gauge` it was allowed to run: right after installing the plugin
            // into an open project, or without Gauge installed, it has none. Its own words
            // ("no owned run configuration with this id") tell the user nothing, and a
            // gutter click shows no error at all.
            let text = error.to_string();
            if !matches!(error, Error::NotFound(_)) && !text.contains("run configuration") {
                return Err(error);
            }
            let body = tr(
                "OpenIDEA has not loaded Gauge's run configurations for this project yet. Reopen the project (or restart the IDE) and run again. If it still fails, check that Gauge is installed and allowed in Settings \u{203a} Plugins \u{203a} Gauge.",
                "OpenIDEA chưa nạp cấu hình chạy của Gauge cho project này. Hãy mở lại project (hoặc khởi động lại IDE) rồi chạy lại. Nếu vẫn lỗi, kiểm tra Gauge đã được cài và được cho phép trong Settings \u{203a} Plugins \u{203a} Gauge.",
            );
            host::notify(NotificationLevel::Warning, "Gauge", body);
            return Err(Error::Failed(body.to_owned()));
        }
        Ok(None)
    }

    /// Opens a terminal that runs `gauge` with `args` in the Gauge project of `path`.
    fn terminal(&mut self, path: &str, title: &str, args: &[&str]) -> Result<Option<String>, Error> {
        let prefix = self.workspace.locate(path).map(|l| l.gauge.prefix.clone()).unwrap_or_default();
        let command = Command::new(run::PROGRAM).args(args.iter().copied());
        run::with_home(&command, |command| {
            host::open_terminal_session_in(&format!("gauge:{title}"), &format!("Gauge: {title}"), command, &prefix)
        })?;
        Ok(None)
    }

    /// The step the caret is on: its value and how it reads with named parameters.
    fn step_at(&mut self, place: &Place) -> Result<(String, String), Error> {
        let none = || failed("Put the caret on a step first.", "Hãy đặt con trỏ vào một step trước.");
        let line = place.line.ok_or_else(none)?;
        let located = self.workspace.locate(&place.path).ok_or_else(not_gauge)?;
        let text = located.host.read_file(&paths::join(&located.gauge.prefix, &located.rel))?;
        match located.gauge.config.kind_of(&located.rel).ok_or_else(not_gauge)? {
            Kind::Impl(lang) => {
                let index = LineIndex::new(&text);
                for binding in impls::scan(lang, &text) {
                    for literal in &binding.texts {
                        let lines =
                            index.line_of(binding.start.min(literal.span.start))..=index.line_of(literal.span.end);
                        let parsed = step::parse(&literal.text);
                        if lines.contains(&line) && parsed.error.is_none() {
                            return Ok((parsed.value.clone(), literal.text.trim().to_owned()));
                        }
                    }
                }
                Err(none())
            }
            kind => {
                let file = if kind == Kind::Concept { FileKind::Concept } else { FileKind::Spec };
                let doc = Parsed::parse(file, &text, located.gauge.config.options(), &NoFiles);
                if let Some(concept) = doc.concepts.iter().find(|c| c.heading.line == line && c.is_valid()) {
                    return Ok((concept.text.value.clone(), concept.text.signature()));
                }
                let step = doc.step_at(line).filter(|s| s.is_valid()).ok_or_else(none)?;
                Ok((step.value(), crate::project::signature(step)))
            }
        }
    }

    fn find_usages(&mut self, place: &Place) -> Result<Option<String>, Error> {
        let (value, shown) = self.step_at(place)?;
        self.settle(&place.path);
        let located = self.workspace.locate(&place.path).ok_or_else(not_gauge)?;
        let (project, gauge) = (located.host, &*located.gauge);
        let mut found: Vec<(String, u32, u32, String)> = Vec::new();
        for file in gauge.files_using(&value) {
            let Ok(text) = project.read_file(&paths::join(&gauge.prefix, &file)) else { continue };
            let doc = Parsed::parse(FileKind::of_path(&file), &text, gauge.config.options(), &NoFiles);
            let index = LineIndex::new(&text);
            for step in doc.steps().into_iter().filter(|s| s.is_valid() && s.value() == value) {
                let at = index.position(step.span.start);
                found.push((gauge.absolute(&file), at.line, at.character, format!("{file}:{}", at.line + 1)));
            }
        }
        // The specifications: their steps are not in the catalog, the IDE's search finds
        // the lines and the parser says which of them are this step.
        let include = gauge.config.spec_extensions.iter().map(|e| format!("**/*.{e}")).collect();
        let query = openidea_plugin::TextQuery {
            pattern: usage_pattern(&value),
            regex: true,
            case_sensitive: false,
            whole_word: false,
            include,
            exclude: Vec::new(),
        };
        let search = project.search_text(&query, USAGES_LIMIT)?;
        for hit in &search.matches {
            let path = paths::normalize(&hit.location.path);
            let Some(rel) = gauge.relative(&path) else { continue };
            if gauge.config.kind_of(rel) != Some(Kind::Spec) {
                continue;
            }
            let Some(text) = hit.line.trim().strip_prefix('*') else { continue };
            let parsed = step::parse(text.trim());
            if parsed.error.is_none() && parsed.value == value {
                let (line, column) = (hit.location.range.start.line, hit.location.range.start.character);
                found.push((path.clone(), line, column, format!("{rel}:{}", line + 1)));
            }
        }
        found.sort();
        found.dedup();
        match found.len() {
            0 => Ok(Some(format!("{} '{shown}'", tr("No usages of", "Không có chỗ nào dùng")))),
            1 => {
                host::open_location(&found[0].0, found[0].1, found[0].2)?;
                Ok(None)
            }
            _ => {
                let items: Vec<PickItem> =
                    found.iter().enumerate().map(|(i, f)| PickItem::new(&i.to_string(), &f.3)).collect();
                let title = format!("{} '{shown}'", tr("Usages of", "Các chỗ dùng"));
                if let Some(chosen) = host::pick(&title, &items)?.and_then(|key| key.parse::<usize>().ok())
                    && let Some(usage) = found.get(chosen)
                {
                    host::open_location(&usage.0, usage.1, usage.2)?;
                }
                Ok(None)
            }
        }
    }

    fn rename_step(&mut self, place: &Place) -> Result<Option<String>, Error> {
        let (_, shown) = self.step_at(place)?;
        let prompt = tr("New step text (keep the <parameters>)", "Nội dung step mới (giữ nguyên các <tham số>)");
        let new = host::input(prompt, Some(&shown))?.ok_or(Error::Cancelled)?;
        let new = new.trim();
        if new.is_empty() || new == shown {
            return Err(Error::Cancelled);
        }
        self.terminal(&place.path, "Refactor", &["refactor", &shown, new])
    }

    fn new_file(&mut self, ctx: &Invocation, concept: bool) -> Result<Option<String>, Error> {
        let place = Self::place(ctx, None)?;
        let located = self.workspace.locate(&place.path);
        let located = match located {
            Some(located) => located,
            None => {
                let project = ctx.project().ok_or_else(not_gauge)?;
                let root = paths::normalize(&project.root()?);
                self.workspace.at_root(&root).ok_or_else(not_gauge)?
            }
        };
        let (project, gauge) = (located.host, &*located.gauge);
        let prompt =
            if concept { tr("Concept name", "Tên concept") } else { tr("Specification name", "Tên specification") };
        let name = host::input(prompt, None)?.ok_or(Error::Cancelled)?;
        let name = name.trim();
        if name.is_empty() {
            return Err(Error::Cancelled);
        }
        let file: String = name
            .chars()
            .map(|c| if c.is_alphanumeric() { c.to_ascii_lowercase() } else { '_' })
            .collect::<String>()
            .split('_')
            .filter(|p| !p.is_empty())
            .collect::<Vec<_>>()
            .join("_");
        let file = if file.is_empty() { "untitled".to_owned() } else { file };
        // In the selected folder when it can hold the file, else where Gauge looks for it.
        let selected = gauge.relative(&place.path).map(str::to_owned).filter(|rel| {
            project.stat(&paths::join(&gauge.prefix, rel)).is_ok_and(|s| s.kind == openidea_plugin::FileKind::Directory)
        });
        let specs = gauge.config.specs_dirs.first().cloned().unwrap_or_else(|| "specs".to_owned());
        let directory = match (selected, concept) {
            (Some(directory), _) if !directory.is_empty() => directory,
            (_, true) => gauge.config.concepts_dirs.first().cloned().unwrap_or_else(|| paths::join(&specs, "concepts")),
            (_, false) => specs,
        };
        let rel = paths::join(&directory, &format!("{file}.{}", if concept { "cpt" } else { "spec" }));
        let host_path = paths::join(&gauge.prefix, &rel);
        if project.exists(&host_path)? {
            return Err(Error::Invalid(format!("{rel} {}", tr("already exists", "đã tồn tại"))));
        }
        let text = if concept {
            format!("# {name}\n\n* \n")
        } else {
            format!(
                "# {name}\n\n{}\n\n## Scenario\n\n* \n",
                tr("Describe what this specification is about.", "Mô tả ngắn về specification này.")
            )
        };
        project.write_file(&host_path, &text)?;
        let absolute = gauge.absolute(&rel);
        host::open_editor(&absolute, None)?;
        Ok(None)
    }

    fn format_editor(&mut self, ctx: &Invocation) -> Result<Option<String>, Error> {
        let editor = ctx
            .editor()
            .ok_or_else(|| failed("Open a specification first.", "Hãy mở một file specification trước."))?;
        let document = editor.document()?;
        let path = editor.path();
        let doc = Document { path, language: editor.language(), version: document.version, text: document.text };
        let edits =
            lf::LanguageFeatures::format(self, &doc, None, lf::FormatOptions { tab_size: 4, insert_spaces: true })?;
        if !edits.is_empty() {
            editor.apply_edits(document.version, &edits)?;
        }
        Ok(None)
    }

    /// The IDE's Reformat Code ran in a specification or a concept: the file is formatted as
    /// `gauge format` writes it. (The IDE itself asks a plugin's formatter only once the user
    /// chose it in Settings › Editor › Code Style › Formatter › Plugin Formatters; when they
    /// did, the file is already formatted here and nothing changes.)
    fn reformat_code(&mut self, ctx: &Invocation) {
        let Some(editor) = ctx.editor() else { return };
        if !matches!(editor.language().as_str(), "gauge" | "gauge-concept") {
            return;
        }
        if let Err(Error::Failed(why)) = self.format_editor(ctx) {
            host::notify(NotificationLevel::Warning, "Gauge", &why);
        }
    }

    /// The line above a step that takes a text file (`<file:email.txt>`): the file opens in
    /// an editor; one that is not there is made first, empty.
    fn open_data(&mut self, arg: Option<&str>) -> Result<Option<String>, Error> {
        let arg = arg.and_then(|a| serde_json::from_str::<Value>(a).ok()).unwrap_or(Value::Null);
        let (Some(from), Some(data)) = (arg["path"].as_str(), arg["data"].as_str()) else {
            return Err(Error::Invalid("open-data takes the path of a specification and of a data file".to_owned()));
        };
        let located = self.workspace.locate(from).ok_or_else(not_gauge)?;
        let (project, gauge) = (located.host, located.gauge);
        let rel = gauge
            .data_path(data)
            .ok_or_else(|| Error::Failed(format!("{data} {}", tr("is outside the project.", "nằm ngoài dự án."))))?;
        let host_path = gauge.host_path(&rel);
        if !project.exists(&host_path)? {
            project.write_file(&host_path, "").map_err(|error| match error {
                Error::Denied(_) => failed(
                    "The plugin is not allowed to create files in the project: grant \"project.write\" to Gauge in Settings › Plugins.",
                    "Plugin chưa được phép tạo file trong dự án: cấp \"project.write\" cho Gauge trong Settings › Plugins.",
                ),
                other => other,
            })?;
        }
        host::open_editor(&gauge.absolute(&rel), None)?;
        Ok(None)
    }

    /// Create step implementation, as the user goes through it: the step is red; they ask
    /// for its implementation; a list asks *where* (the files that have steps, the one used
    /// last on top, and a new file as the second line); the code is written and opens at the new
    /// method, its body selected to be typed over. (It was written into a file chosen only
    /// when there were several, none could be made, and the code was not shown.)
    fn create_step(&mut self, path: &str, language: &str, text: &str, line: usize) -> Result<String, Error> {
        const NEW: &str = "\u{0}new";
        let doc = syntax::parse(language, text, Options { multiline_steps: self.multiline });
        let steps = doc.steps();
        let step = steps.into_iter().find(|s| s.line <= line && line <= s.end_line).ok_or(Error::Stale)?;
        let signature = actions::signature(step);
        let shown = step.text.display();
        let located = self.workspace.locate(path).ok_or_else(not_gauge)?;
        let (project, gauge) = (located.host, located.gauge);
        let mut files: Vec<String> = gauge.implementation_files().into_iter().map(|(file, _)| file).collect();
        let most = files.clone();
        // The file used last comes first: steps of one feature are written one after another.
        let key = format!("step-file:{}", gauge.absolute(""));
        if let Some(last) = host::storage::get(&key).ok().flatten()
            && let Some(at) = files.iter().position(|f| *f == last)
        {
            let last = files.remove(at);
            files.insert(0, last);
        }
        // As the Gauge plugin of IntelliJ asks: "Create new file" first, then the files.
        let mut items = vec![
            PickItem::new(NEW, tr("Create new file", "Tạo file mới"))
                .description(tr("A new file for step implementations, beside the others", "Một file cài đặt step mới, cạnh các file đang có")),
        ];
        items.extend(files.iter().map(|f| PickItem::new(f, paths::name(f)).description(f)));
        let title = format!("{}: '{shown}'", tr("Choose implementation file", "Chọn file cài đặt"));
        let chosen = host::pick(&title, &items)?.ok_or(Error::Cancelled)?;
        let denied = |error: Error| match error {
            Error::Denied(_) => failed(
                "The plugin is not allowed to write in the project: grant \"project.write\" to Gauge in Settings › Plugins.",
                "Plugin chưa được phép ghi vào dự án: cấp \"project.write\" cho Gauge trong Settings › Plugins.",
            ),
            other => other,
        };
        let (rel, before) = if chosen == NEW {
            let offered = actions::new_path(&gauge.config.runner, &most, |rel| {
                project.exists(&gauge.host_path(rel)).unwrap_or(false)
            });
            // (Made without a question, as there: a name no file has, beside the file
            // that has most steps, or where the runner keeps them.)
            let rel = offered;
            let lang = impls::Lang::of_path(&rel);
            {
                let folder = paths::parent(&rel);
                let sibling = most
                    .iter()
                    .find(|f| paths::parent(f) == folder)
                    .and_then(|f| project.read_file(&gauge.host_path(f)).ok());
                let text = actions::new_file(lang.ok_or(Error::Stale)?, &rel, sibling.as_deref());
                (rel, text)
            }
        } else {
            let text = project.read_file(&gauge.host_path(&chosen))?;
            (chosen, text)
        };
        let lang = impls::Lang::of_path(&rel).ok_or_else(|| Error::Invalid(rel.clone()))?;
        let (after, body) = actions::placed(lang, &before, &signature);
        let host_path = gauge.host_path(&rel);
        match project.write_file(&host_path, &after) {
            // The file is open with changes that are not saved: the step is added to what
            // the tab has, and is saved with it.
            Err(Error::Invalid(_)) => {
                let document = project.document(&host_path)?;
                let (now, body) = actions::placed(lang, &document.text, &signature);
                let end = LineIndex::new(&document.text).position(document.text.len());
                let whole = Range { start: Position::new(0, 0), end };
                project.apply_document_edits(&host_path, document.version, &[TextEdit { range: whole, text: now }])?;
                host::open_editor(&gauge.absolute(&rel), Some(body))?;
            }
            Err(other) => return Err(denied(other)),
            Ok(()) => host::open_editor(&gauge.absolute(&rel), Some(body))?,
        }
        let _ = host::storage::set(&key, &rel);
        Ok(gauge.absolute(&rel))
    }

    /// Edit Table: the table at the caret (or at the line a caller names) opens as a grid in
    /// a dialog.
    fn edit_table(&mut self, ctx: &Invocation, arg: Option<&str>) -> Result<Option<String>, Error> {
        let editor = ctx
            .editor()
            .ok_or_else(|| failed("Open a specification first.", "Hãy mở một file specification trước."))?;
        let arg = arg.and_then(|a| serde_json::from_str::<Value>(a).ok()).unwrap_or(Value::Null);
        let caret = || editor.selections().ok().and_then(|s| s.first().map(|r| u64::from(r.start.line)));
        let line = arg["line"].as_u64().or_else(caret).unwrap_or(0) as usize;
        let text = editor.document()?.text;
        match arg["data"].as_str() {
            // The line above a step said which file (a step may name several).
            Some(data) => self.open_csv(&editor.path(), data)?,
            None => self.open_table(&editor.path(), &editor.language(), &text, line)?,
        }
        Ok(None)
    }

    /// Opens the dialog on the table `line` of the file is in, or on the CSV file the step
    /// of that line takes as a table (`<table:users.csv>`).
    fn open_table(&mut self, path: &str, language: &str, text: &str, line: usize) -> Result<(), Error> {
        let no_table = || {
            failed(
                "Put the caret in a table first (the lines that start with |), or on a step with <table:…>.",
                "Hãy đặt con trỏ vào một bảng trước (các dòng bắt đầu bằng |), hoặc vào step có <table:…>.",
            )
        };
        if !matches!(language, "gauge" | "gauge-concept") {
            return Err(no_table());
        }
        let doc = syntax::parse(language, text, Options { multiline_steps: self.multiline });
        let Some(grid) = table::at(&doc, line) else {
            let named = doc.steps().into_iter().filter(|s| s.line <= line && line <= s.end_line).find_map(|s| {
                features::data_files(s).into_iter().find(|(kind, _)| *kind == "table").map(|(_, path)| path)
            });
            return self.open_csv(path, &named.ok_or_else(no_table)?);
        };
        if grid.header.len() > table::MOST_COLUMNS || grid.rows.len() > table::MOST_ROWS {
            return Err(Error::Failed(table::problem(&grid.header, &grid.rows).unwrap_or_default()));
        }
        self.table = Some((paths::normalize(path), grid));
        self.csv = None;
        self.table_draft = None;
        host::reveal_view(TABLE_VIEW)?;
        // (A dialog that is being opened asks for its table itself; one left open gets it.)
        let _ = host::post_view_message(TABLE_VIEW, &self.table_reply().to_string());
        Ok(())
    }

    /// Opens the dialog on a CSV file a file of a Gauge project names. A file that is not
    /// there opens as an empty grid and is made on Apply: named, created and filled in one go.
    fn open_csv(&mut self, from: &str, data: &str) -> Result<(), Error> {
        let located = self.workspace.locate(from).ok_or_else(not_gauge)?;
        let (project, gauge) = (located.host, located.gauge);
        let outside = || {
            Error::Failed(format!(
                "{data} {}",
                tr(
                    "is outside the project: the plugin cannot read or write it.",
                    "nằm ngoài dự án: plugin không đọc hay ghi được."
                )
            ))
        };
        let rel = gauge.data_path(data).ok_or_else(outside)?;
        let host_path = gauge.host_path(&rel);
        let delimiter = gauge.config.csv_delimiter.clone();
        let mut notes = Vec::new();
        let (text, csv) = if project.exists(&host_path)? {
            let (_, text) = gauge.read_data(&project, data).map_err(Error::Failed)?;
            let csv = table::csv_read(&text, &delimiter);
            (Some(text), csv)
        } else {
            notes.push(format!("{rel} does not exist yet: Apply creates it."));
            (None, table::Csv { header: vec![String::new()], ..Default::default() })
        };
        let mut csv = csv;
        if csv.header.is_empty() {
            csv.header.push(String::new());
        }
        if csv.header.iter().chain(csv.rows.iter().flatten()).any(|c| c.contains(['\n', '\r'])) {
            return Err(Error::Failed(format!(
                "{rel} {}",
                tr(
                    "has values of several lines, which a grid cannot show: open the file to edit it.",
                    "có giá trị nhiều dòng, lưới không hiện được: hãy mở file để sửa."
                )
            )));
        }
        if csv.header.len() > table::MOST_COLUMNS || csv.rows.len() > table::MOST_ROWS {
            return Err(Error::Failed(table::csv_problem(&csv.header, &csv.rows).unwrap_or_default()));
        }
        if let Some(why) = &csv.refused {
            notes.push(format!(
                "Gauge does not read this file as it is ({why}). The grid shows what could be read; Apply writes a file Gauge reads."
            ));
        }
        if csv.comments > 0 {
            notes.push(format!(
                "{} comment line{} (#) between the rows {} not kept by Apply.",
                csv.comments,
                if csv.comments == 1 { "" } else { "s" },
                if csv.comments == 1 { "is" } else { "are" },
            ));
        }
        let grid = table::Grid { start: 0, end: 0, header: csv.header, rows: csv.rows };
        self.table = Some((gauge.absolute(&rel), grid));
        self.csv = Some(CsvOpen { rel, host_path, text, leading: csv.leading, delimiter, notes });
        self.table_draft = None;
        host::reveal_view(TABLE_VIEW)?;
        let _ = host::post_view_message(TABLE_VIEW, &self.table_reply().to_string());
        Ok(())
    }

    fn table_model(&self) -> Value {
        match &self.table {
            Some((_, grid)) if self.csv.is_some() => {
                let csv = self.csv.as_ref().expect("checked");
                json!({
                    "kind": "csv",
                    "file": csv.rel,
                    "new": csv.text.is_none(),
                    "notes": csv.notes,
                    "header": grid.header,
                    "rows": grid.rows,
                    "most": { "rows": table::MOST_ROWS, "columns": table::MOST_COLUMNS },
                })
            }
            Some((path, grid)) => json!({
                "file": paths::name(path),
                "line": grid.start + 1,
                "header": grid.header,
                "rows": grid.rows,
                "most": { "rows": table::MOST_ROWS, "columns": table::MOST_COLUMNS },
            }),
            None => json!({ "error": "Open this dialog from a table: Gauge › Edit Table… in the editor's menu." }),
        }
    }

    fn table_reply(&self) -> Value {
        let mut reply = self.table_model();
        reply["op"] = json!("data");
        if let Some(draft) = self.table_draft.as_ref().filter(|_| reply.get("error").is_none()) {
            reply["draft"] = draft.clone();
        }
        reply
    }

    /// The dialog was closed. With its own close button the IDE closes it at once, whatever
    /// was typed: it is opened again with what was typed and asks whether to discard it.
    /// (Cancel always asked; the close button threw the changes away without a word.)
    fn table_closed(&mut self) -> Result<(), Error> {
        if self.table_draft.is_none() || self.table.is_none() {
            self.table_draft = None;
            return Ok(());
        }
        host::reveal_view(TABLE_VIEW)?;
        let _ = host::post_view_message(TABLE_VIEW, &self.table_reply().to_string());
        Ok(())
    }

    /// Edit Table or a data file could not be opened: said in a notification, with a way
    /// on where there is one. (The words above a step and the gutter run the command, and
    /// the IDE shows nothing of a command's error there: a click did nothing at all.)
    fn not_opened(ctx: &Invocation, arg: Option<&str>, why: &str) {
        let arg = arg.and_then(|a| serde_json::from_str::<Value>(a).ok()).unwrap_or(Value::Null);
        let mut actions = Vec::new();
        if let (Some(data), Some(editor)) = (arg["data"].as_str(), ctx.editor()) {
            let open = json!({ "path": editor.path(), "data": data }).to_string();
            let label = format!("{} {}", tr("Open", "Mở"), paths::name(data));
            actions.push(openidea_plugin::NotificationAction::new(label, "open-data").argument(open));
        }
        if actions.is_empty() || host::notify_with_actions(NotificationLevel::Warning, "Gauge", why, &actions).is_err() {
            host::notify(NotificationLevel::Warning, "Gauge", why);
        }
    }

    /// The grid of the dialog replaces the lines of the table. The table is looked up again
    /// in the file as it is now: where its lines no longer hold the table that was opened,
    /// nothing is written.
    fn apply_table(&mut self, message: &Value, ctx: &Invocation) -> Result<(), Error> {
        let cells = |value: &Value| -> Vec<String> {
            value.as_array().into_iter().flatten().map(|c| c.as_str().unwrap_or_default().trim().to_owned()).collect()
        };
        let header = cells(&message["header"]);
        let rows: Vec<Vec<String>> = message["rows"].as_array().into_iter().flatten().map(cells).collect();
        let changed = || {
            failed(
                "The file changed since the table was opened: close this dialog and open the table again.",
                "File đã thay đổi từ lúc mở bảng: hãy đóng hộp thoại và mở lại bảng.",
            )
        };
        if let Some(csv) = self.csv.clone() {
            if let Some(problem) = table::csv_problem(&header, &rows) {
                return Err(Error::Failed(problem));
            }
            let project = ctx.project().ok_or_else(changed)?;
            let text = format!("{}{}", csv.leading, table::csv_write(&header, &rows, &csv.delimiter));
            let on_disk = project.exists(&csv.host_path)?.then(|| project.read_file(&csv.host_path)).transpose()?;
            if on_disk != csv.text {
                return Err(changed());
            }
            // The file is written on disk, where Gauge reads it: a tab that has it open shows
            // the file again. (It was put in that tab as an edit, and stayed unsaved there
            // without a word: the step kept its old data until the user found the tab.)
            project.write_file(&csv.host_path, &text).map_err(|error| match error {
                Error::Denied(_) => failed(
                    "The plugin is not allowed to write files of the project: grant \"project.write\" to Gauge in Settings › Plugins, then press Apply again.",
                    "Plugin chưa được phép ghi file của dự án: cấp \"project.write\" cho Gauge trong Settings › Plugins rồi bấm Apply lại.",
                ),
                Error::Invalid(_) => Error::Failed(format!(
                    "{} {}",
                    csv.rel,
                    tr(
                        "has unsaved changes in an editor tab: save or close that tab, then press Apply again.",
                        "có thay đổi chưa lưu trong một tab editor: hãy lưu hoặc đóng tab đó rồi bấm Apply lại."
                    )
                )),
                other => other,
            })?;
            self.table = None;
            self.csv = None;
            self.data_changed(&[]);
            return Ok(());
        }
        if let Some(problem) = table::problem(&header, &rows) {
            return Err(Error::Failed(problem));
        }
        let (path, opened) = self.table.clone().ok_or_else(|| Error::Failed("No table is open.".to_owned()))?;
        let project = ctx.project().ok_or_else(changed)?;
        // (The IDE names an open document by its path inside the project.)
        let root = paths::normalize(&project.root()?);
        let path = paths::relative(&root, &path).map(str::to_owned).ok_or_else(changed)?;
        let document = project.document(&path)?;
        let language = if paths::extension(&path) == "cpt" { "gauge-concept" } else { "gauge" };
        let doc = syntax::parse(language, &document.text, Options { multiline_steps: self.multiline });
        let now = table::at(&doc, opened.start).filter(|g| *g == opened).ok_or_else(changed)?;
        let index = LineIndex::new(&document.text);
        let start = index.offset(Position::new(now.start as u32, 0));
        let end = index.offset(Position::new(now.end as u32 + 1, 0)).min(document.text.len());
        let mut written = table::write(&header, &rows);
        if !document.text[start..end].ends_with('\n') {
            written.pop();
        }
        if document.text[start..end] != written {
            let edit = TextEdit { range: index.range(start..end), text: written };
            project.apply_document_edits(&path, document.version, &[edit])?;
        }
        self.table = None;
        Ok(())
    }

    fn open_report(&mut self, path: &str) -> Result<Option<String>, Error> {
        let located = self.workspace.locate(path).ok_or_else(not_gauge)?;
        let reports = props::value(&located.gauge.config.properties, props::REPORTS_DIR).unwrap_or("reports");
        let rel = paths::clean(&paths::join(reports, "html-report/index.html")).unwrap_or_default();
        if !located.host.exists(&paths::join(&located.gauge.prefix, &rel))? {
            return Err(failed(
                "No HTML report yet: run the specifications with the html-report plugin installed.",
                "Chưa có báo cáo HTML: hãy chạy specification với plugin html-report đã cài.",
            ));
        }
        let absolute = located.gauge.absolute(&rel);
        let url = if absolute.starts_with('/') { format!("file://{absolute}") } else { format!("file:///{absolute}") };
        if host::open_url(&url).is_err() {
            host::open_editor(&absolute, None)?;
        }
        Ok(None)
    }

    fn rebuild(&mut self, path: &str) -> Result<Option<String>, Error> {
        {
            let located = self.workspace.locate(path).ok_or_else(not_gauge)?;
            located.gauge.reset();
        }
        self.cache = None;
        self.settle(path);
        let located = self.workspace.locate(path).ok_or_else(not_gauge)?;
        let gauge = &*located.gauge;
        Ok(Some(format!(
            "Gauge: {} {}, {} {}, {} {}",
            gauge.specs().count(),
            tr("specifications", "specification"),
            gauge.concepts().count(),
            tr("concepts", "concept"),
            gauge.implementations().count(),
            tr("step implementations", "cài đặt step")
        )))
    }

    /// Runs `gauge` with `args` to the end and returns what it printed.
    fn capture(&mut self, path: &str, args: &[&str]) -> Result<String, Error> {
        let located = self.workspace.locate(path).ok_or_else(not_gauge)?;
        let root = located.gauge.root();
        let command = Command::new(run::PROGRAM).args(args.iter().copied()).arg("--dir").arg(&root);
        let _task = host::begin_task(&format!("gauge {}", args.join(" ")), true);
        // With the class path prepared for the runner; without it when the IDE's environment
        // has one already.
        let prepared =
            located.gauge.runner().classpath.as_ref().map(|path| command.clone().env(runner::CLASSPATH, path));
        let run = |command: &Command| run::with_home(command, |c| host::run_command(c, Some(&located.host), None));
        let output = match prepared.map(|command| run(&command)) {
            Some(Ok(output)) => output,
            _ => run(&command)?,
        };
        Ok(format!("{}{}", output.stdout, output.stderr))
    }

    /// The preview of the specification a preview page shows: its own document in a tab,
    /// the focused editor's in the tool window. There `idle` says the focused editor is not a
    /// specification: the page keeps what it shows.
    fn preview_model(&mut self, panel: bool, ctx: &Invocation) -> Result<Value, Error> {
        let Some(editor) = ctx.editor() else {
            if panel {
                return Ok(json!({ "idle": true, "panel": true }));
            }
            return Err(Error::Invalid("the preview needs its document".into()));
        };
        let doc = editor.document()?;
        let path = paths::normalize(&editor.path());
        let budget = slice(400);
        let mut model = match Ctx::open(&mut self.workspace, &mut None, &path, None, &doc.text, budget) {
            Some(ctx) if ctx.kind == FileKind::Spec => {
                let mut model = preview::model(&ctx);
                model["reading"] = json!(ctx.gauge.is_some_and(|g| !g.is_complete()));
                // How each scenario ended in the last run that had it, what it said when
                // it failed, and whether it runs now. (A run started from the preview
                // showed nothing in the preview: the user had to look in the Run window.)
                if let Some(scenarios) = model["scenarios"].as_array_mut() {
                    for scenario in scenarios {
                        let line = scenario["line"].as_u64().unwrap_or(0) as u32;
                        scenario["ended"] = json!(self.outcomes.of(&path, line));
                        scenario["running"] = json!(self.outcomes.runs(&path, line));
                        scenario["failure"] = json!(self.outcomes.error(&path, line));
                    }
                }
                model
            }
            _ if panel => json!({ "idle": true }),
            _ => {
                json!({ "error": tr("This file is not a Gauge specification.", "File này không phải specification của Gauge.") })
            }
        };
        model["version"] = json!(doc.version);
        model["panel"] = json!(panel);
        // Where the user is in the code: the preview beside it shows that scenario.
        model["caret"] = json!(editor.selections().ok().and_then(|s| s.first().map(|r| r.start.line)));
        // The window the model is of, by its project: a message to a view goes to that view
        // in every window of the IDE, and the tool window of another window showed this
        // one's specification when it was sent with a change (the page tells them apart).
        model["window"] = json!(ctx.project().and_then(|project| project.root().ok()));
        Ok(model)
    }

    /// The specifications and scenarios of the window's Gauge projects, for the mind map.
    fn mindmap_model(&mut self, ctx: &Invocation) -> Result<Value, Error> {
        let Some(project) = ctx.project() else {
            return Ok(
                json!({ "error": tr("Open a project to see its specifications.", "Hãy mở một dự án để xem các specification.") }),
            );
        };
        let mut reading = false;
        let mut projects = Vec::new();
        // The map draws every specification at once: a large project is drawn in part, and
        // says how much is left out.
        let (mut room, mut left) = (MINDMAP_SPECS, 0);
        for gauge in self.projects_of(&project)? {
            reading |= !gauge.pump(&project, Instant::now() + slice(300));
            let all = gauge.specs().count();
            let drawn = all.min(room);
            room -= drawn;
            left += all - drawn;
            // The scenarios of the specifications that are drawn: those the catalog of a
            // large project does not keep are read from the files, under a task when many.
            let unread = gauge.specs().take(drawn).filter(|(file, _)| !gauge.has_detail(file)).count();
            let task = (unread > 200).then(|| {
                host::begin_task(tr("Reading the specifications of the map", "Đang đọc specification"), false)
            });
            let specs: Vec<Value> = gauge
                .specs()
                .take(drawn)
                .enumerate()
                .map(|(at, (file, spec))| {
                    if let Some(task) = &task
                        && at % 200 == 0
                    {
                        task.report(at as u32, Some(drawn as u32), None);
                    }
                    let detail = gauge.detail(&project, file).unwrap_or_default();
                    let scenarios: Vec<Value> = detail
                        .scenarios
                        .iter()
                        .map(|s| json!({ "name": s.heading, "line": s.line, "tags": s.tags }))
                        .collect();
                    json!({
                        "file": gauge.absolute(file),
                        "path": file,
                        "name": if spec.heading.is_empty() { paths::name(file) } else { spec.heading.as_str() },
                        "line": spec.line,
                        "tags": detail.tags,
                        "scenarios": scenarios,
                    })
                })
                .collect();
            drop(task);
            projects.push(json!({
                "name": if gauge.prefix.is_empty() { paths::name(&gauge.root()).to_owned() } else { gauge.prefix.clone() },
                "root": gauge.root(),
                "runner": gauge.config.runner,
                "specs": specs,
            }));
        }
        if projects.is_empty() {
            let none = tr(
                "No Gauge project here. Run 'Gauge: Initialize Project' to create one.",
                "Chưa có dự án Gauge. Hãy chạy 'Gauge: Initialize Project' để tạo.",
            );
            return Ok(json!({ "error": none }));
        }
        Ok(json!({ "projects": projects, "reading": reading, "left": left }))
    }

    /// What the form of a run configuration shows (Run › Edit Configurations…): the options
    /// its arguments say, what the project offers to choose from, and the command they make.
    /// With `save`, the options as the user left them: the arguments they make come back.
    fn run_form_model(&mut self, message: &Value, ctx: &Invocation) -> Result<Value, Error> {
        let project = ctx.project().ok_or_else(|| failed("Open a project first.", "Hãy mở một dự án trước."))?;
        let cwd = message["cwd"].as_str().unwrap_or_default().trim_matches('/').to_owned();
        let mut projects = self.projects_of(&project)?;
        let at = projects.iter().position(|g| g.prefix == cwd).unwrap_or(0);
        if projects.is_empty() {
            return Ok(json!({ "error": "No Gauge project here." }));
        }
        let gauge = projects.swap_remove(at);
        // The tags to choose from: what was read of the project so far.
        let reading = !gauge.pump(&project, Instant::now() + slice(300));
        let given: Vec<String> = serde_json::from_value(message["args"].clone()).unwrap_or_default();
        let shape = run::shape(&given);
        let (options, args) = match serde_json::from_value::<run::Profile>(message["options"].clone()) {
            Ok(options) if shape == run::Shape::Run => {
                let args = options.command();
                (run::Profile::from_arguments(&args), args)
            }
            _ => (run::Profile::from_arguments(&given), given),
        };
        let line = std::iter::once(run::PROGRAM.to_owned()).chain(args.iter().cloned());
        Ok(json!({
            "project": if gauge.prefix.is_empty() { paths::name(&gauge.root()).to_owned() } else { gauge.prefix.clone() },
            "runner": gauge.config.runner,
            "environments": gauge.config.environments,
            // (A project with a tag for each scenario has a million of them.)
            "tags": gauge.tags_starting("", 2000),
            "shape": shape,
            "args": args,
            "command": line.map(|a| run::quoted(&a)).collect::<Vec<_>>().join(" "),
            "reading": reading,
            "options": options,
        }))
    }

    /// A message of the preview page or of the mind map page: a request for what it shows,
    /// or what the user did there.
    fn page_message(&mut self, view: &str, text: &str, ctx: &Invocation) -> Result<(), Error> {
        let Ok(message) = serde_json::from_str::<Value>(text) else { return Ok(()) };
        let op = message["op"].as_str().unwrap_or_default();
        let line = message["line"].as_u64().map(|l| l as usize);
        let file = message["file"].as_str().map(paths::normalize);
        let file = file.or_else(|| ctx.editor().map(|e| paths::normalize(&e.path())));
        match op {
            "load" => {
                let mut reply = match view {
                    RUN_VIEW => self.run_form_model(&message, ctx)?,
                    PREVIEW_VIEW | PANEL_VIEW => {
                        if view == PANEL_VIEW && !self.following {
                            self.following = host::subscribe(EventKind::CaretMoved).is_ok();
                        }
                        self.preview_model(view == PANEL_VIEW, ctx)?
                    }
                    COLOURS_VIEW => colours_model(),
                    // (With what was typed, for a dialog that is opened again after its close button.)
                    TABLE_VIEW => self.table_reply(),
                    // Turned off in the settings: the map is not made, and the page says so.
                    _ if !mind_map_on() => {
                        json!({ "error": mind_map_off(), "settings": tr("Open Settings…", "Mở Settings…") })
                    }
                    _ => {
                        let mut model = self.mindmap_model(ctx)?;
                        // The theme of the map, as the user left it: a page keeps nothing itself.
                        model["look"] = json!(host::storage::get(MINDMAP_LOOK).ok().flatten());
                        model
                    }
                };
                reply["op"] = json!("data");
                reply["id"] = message["id"].clone();
                reply["lang"] = json!(host::locale());
                if host::post_view_message(view, &reply.to_string()).is_err() {
                    let large = tr("There is too much to show.", "Quá nhiều dữ liệu để hiển thị.");
                    let reply = json!({ "op": "data", "id": message["id"], "lang": host::locale(), "error": large });
                    host::post_view_message(view, &reply.to_string())?;
                }
                Ok(())
            }
            // The theme of the IDE, as a page sees it (the IDE does not tell the plugin).
            "theme" => {
                if syntax::set_theme(message["theme"] == "dark") {
                    self.paint_open_editors();
                }
                Ok(())
            }
            // The scheme the editor uses: Auto (the IDE's theme), Light or Dark.
            "scheme" if view == COLOURS_VIEW => {
                syntax::set_scheme(message["mode"].as_str().unwrap_or("auto"));
                self.paint_open_editors();
                let mut reply = colours_model();
                reply["op"] = json!("data");
                host::post_view_message(view, &reply.to_string())
            }
            // Gauge Syntax Colours: a colour of the user for a part in the light or the dark
            // scheme (none: the IDE's again), or every part back to the IDE's.
            "set" | "reset" if view == COLOURS_VIEW => {
                let part = message["part"].as_str().filter(|_| op == "set");
                syntax::set_own_colour(part, message["scheme"] == "dark", message["colour"].as_str())?;
                self.paint_open_editors();
                let mut reply = colours_model();
                reply["op"] = json!("data");
                host::post_view_message(view, &reply.to_string())
            }
            // Edit Table: the grid of the dialog is written over the table it was read from.
            "apply" if view == TABLE_VIEW => {
                let reply = match self.apply_table(&message, ctx) {
                    Ok(()) => {
                        self.table_draft = None;
                        json!({ "op": "applied" })
                    }
                    Err(Error::Failed(why)) => json!({ "op": "refused", "error": why }),
                    Err(other) => json!({ "op": "refused", "error": other.to_string() }),
                };
                host::post_view_message(view, &reply.to_string())
            }
            // What is typed and not written, kept for a dialog closed with its close button.
            "draft" if view == TABLE_VIEW => {
                // (A dialog left with Discard or Apply has no table any more: what its
                // closing page still sends is not a change to ask about.)
                if self.table.is_none() {
                    return Ok(());
                }
                let clean = message["clean"].as_bool().unwrap_or(false) || !message["header"].is_array();
                self.table_draft =
                    (!clean).then(|| json!({ "header": message["header"], "rows": message["rows"] }));
                Ok(())
            }
            "discard" if view == TABLE_VIEW => {
                self.table = None;
                self.table_draft = None;
                // Heard: the page closes its window now (see the page).
                let _ = host::post_view_message(view, &json!({ "op": "left" }).to_string());
                Ok(())
            }
            // The button of the map that is turned off: Settings at the plugin's page.
            "settings" if view == MINDMAP_VIEW => host::open_settings(Some("general")),
            "look" if view == MINDMAP_VIEW => {
                let look = message["look"].as_str().unwrap_or_default();
                // Only a name comes from the page; what the name means is the page's.
                if !look.is_empty() && look.len() <= 32 && look.chars().all(|c| c.is_ascii_lowercase()) {
                    host::storage::set(MINDMAP_LOOK, look)?;
                }
                Ok(())
            }
            // The form of a run configuration: the options as the user left them. The page
            // gets back the arguments they make, and gives them to the IDE.
            "save" if view == RUN_VIEW => {
                let mut reply = self.run_form_model(&message, ctx)?;
                reply["op"] = json!("data");
                reply["id"] = message["id"].clone();
                host::post_view_message(view, &reply.to_string())
            }
            // Back to the code: the specification in the text editor, at the line asked for.
            "code" => {
                let file = file.ok_or_else(|| Error::Invalid("no file to open".into()))?;
                let at = line.map(|l| Position::new(l as u32, 0)).map(|p| Range::new(p, p));
                host::open_editor_as_text(&file, at)
            }
            "open" => {
                let file = file.ok_or_else(|| Error::Invalid("no file to open".into()))?;
                host::open_location(&file, line.unwrap_or(0) as u32, 0)
            }
            "run" | "debug" => {
                let path = file.ok_or_else(|| Error::Invalid("no specification to run".into()))?;
                // Rows of the data table to run on, as `--table-rows` takes them: 1, 2-4.
                let rows = message["rows"].as_str().filter(|r| {
                    !r.is_empty() && r.len() <= 64 && r.chars().all(|c| c.is_ascii_digit() || matches!(c, ',' | '-'))
                });
                let mut extra = rows.map(|r| vec!["--table-rows".to_owned(), r.to_owned()]).unwrap_or_default();
                // The tags the mind map is filtered by, as an expression: smoke | payment.
                let tags = message["tags"].as_str().map(str::trim);
                if let Some(tags) = tags.filter(|t| !t.is_empty() && t.len() <= 512 && !t.contains(char::is_control)) {
                    extra.extend(["--tags".to_owned(), tags.to_owned()]);
                }
                let base = if op == "debug" { run::DEBUG } else { run::RUN };
                self.start(base, &Place { path, line }, line.is_some(), extra).map(|_| ())
            }
            _ => Ok(()),
        }
    }

    fn projects_of(&mut self, project: &Project) -> Result<Vec<&mut GaugeProject>, Error> {
        let root = paths::normalize(&project.root()?);
        Ok(self.workspace.all_in(&paths::join(&root, "manifest.json")))
    }
}

/// The files of the IDE's project, for the resolvers of `libs`.
struct ProjectTree<'a>(&'a Project);

impl libs::Tree for ProjectTree<'_> {
    fn read(&self, path: &str) -> Option<String> {
        self.0.read_file(path).ok()
    }

    fn stat(&self, path: &str) -> Option<libs::Stat> {
        let stat = self.0.stat(path).ok()?;
        let directory = match stat.kind {
            openidea_plugin::FileKind::Directory => true,
            // A link (a package of a workspace): a folder unless it reads as a file.
            openidea_plugin::FileKind::Symlink => self.0.read_file(path).is_err(),
            _ => false,
        };
        Some(libs::Stat { size: stat.size, modified: stat.modified, directory })
    }

    fn find(&self, glob: &str) -> Vec<String> {
        self.0.find_files(glob, 5000).unwrap_or_default()
    }
}

/// Whether the mind map is on in the settings.
/// What the page Gauge Syntax Colours shows: the parts, each with the colour of the IDE it
/// inherits (by name, and as the default light and dark schemes draw it) and the colours
/// the user gave it, and the example in pieces.
fn colours_model() -> Value {
    let own = syntax::own_colours();
    let parts: Vec<Value> = syntax::PARTS
        .iter()
        .map(|(id, title, inherits, light, dark)| {
            let (own_light, own_dark) = own.get(*id).cloned().unwrap_or_default();
            json!({
                "id": id, "title": title, "inherits": inherits,
                "ide": { "light": light, "dark": dark },
                "own": { "light": own_light, "dark": own_dark },
            })
        })
        .collect();
    let mode = match syntax::fixed_scheme() {
        None => "auto",
        Some(false) => "light",
        Some(true) => "dark",
    };
    json!({ "parts": parts, "sample": syntax::sample(), "mode": mode })
}

fn mind_map_on() -> bool {
    host::setting_bool("mindMap").unwrap_or(false)
}

fn mind_map_off() -> &'static str {
    tr(
        "The mind map is turned off. Turn it on in Settings › Plugins › Gauge › General › Enable mind map.",
        "Mind map đang tắt. Bật ở Settings › Plugins › Gauge › General › Enable mind map.",
    )
}

/// The most lines the IDE's search is asked for (it gives 10,000 at most).
const USAGES_LIMIT: u32 = 10_000;

/// The pattern that finds the lines of the step with this value: its words, any
/// parameter where the value has one, any space where it has a space.
fn usage_pattern(value: &str) -> String {
    let mut pattern = String::from(r"\*\s*");
    for (number, part) in value.split("{}").enumerate() {
        if number > 0 {
            pattern.push_str(r#"(?:"[^"]*"|<[^>]*>)"#);
        }
        for (word, text) in part.split(' ').enumerate() {
            if word > 0 {
                pattern.push_str(r"\s+");
            }
            for c in text.chars() {
                // (Only what a pattern reads as a sign: a backslash before a letter or before
                // an accent written as a mark of its own is an error to the search.)
                if c.is_ascii_punctuation() && c != '_' {
                    pattern.push('\\');
                }
                pattern.push(c);
            }
        }
    }
    pattern
}

/// The call the plugin asked the IDE for, by changing a file it watches.
#[derive(Default)]
struct Again {
    /// The file is watched.
    watched: bool,
    /// When the file was last changed, until the call came.
    asked: Option<Instant>,
    /// How many calls were asked for in a row.
    calls: u32,
}

impl Again {
    /// A call asked for and not come after this long is asked for again.
    const LOST: Duration = Duration::from_secs(3);
    /// No more calls than this in a row: asking a runner ends by itself long before.
    const MOST: u32 = 4000;
}

impl Plugin for Gauge {
    fn activate(&mut self, _ctx: &Context) -> Result<(), Error> {
        for kind in [
            EventKind::FileOpened,
            EventKind::FileSaved,
            // Files created, changed or removed in the project (by the IDE or outside it),
            // and the end of a run: the tree and the pages show the project as it is now.
            EventKind::FilesChanged,
            EventKind::RunExited,
            EventKind::ProjectClosed,
            EventKind::SettingsChanged,
            // The preview tool window follows the focused editor and what is typed there.
            EventKind::EditorFocused,
            EventKind::DocumentChanged,
        ] {
            let _ = host::subscribe(kind);
        }
        // The IDE's Reformat Code asks a plugin's formatter only once the user chose it in
        // Settings; the plugin hears the action instead and formats the file itself.
        let _ = host::subscribe(EventKind::ActionPerformed);
        self.index_open_projects();
        Ok(())
    }

    fn deactivate(&mut self) {}

    fn run_command(&mut self, id: &str, ctx: &Invocation, arg: Option<&str>) -> Result<Option<String>, Error> {
        let whole = |path: String| Place { path, line: None };
        match id {
            // Project view and editor tab: everything selected there, in one run of the IDE.
            "run-selection" | "run-folder" => self.start_all(run::RUN, &Self::selection(ctx, arg)?, false, Vec::new()),
            "debug-selection" => self.start_all(run::DEBUG, &Self::selection(ctx, arg)?, false, Vec::new()),
            "run-file" | "run-item" => {
                let place = Self::place(ctx, arg)?;
                let scenario = id == "run-item" && place.line.is_some();
                self.start(run::RUN, &place, scenario, Vec::new())
            }
            "debug-file" | "debug-item" => {
                let place = Self::place(ctx, arg)?;
                let scenario = id == "debug-item" && place.line.is_some();
                self.start(run::DEBUG, &place, scenario, Vec::new())
            }
            "run-scenario" | "run-at" => self.start(run::RUN, &Self::place(ctx, arg)?, true, Vec::new()),
            "debug-scenario" | "debug-at" => self.start(run::DEBUG, &Self::place(ctx, arg)?, true, Vec::new()),
            "run-all" | "run-parallel" | "run-failed" | "run-repeat" | "validate" | "debug-all" => {
                let located = Self::anywhere(ctx, arg)?;
                let root = self.workspace.locate(&located).map(|l| l.gauge.root());
                let project_root = ctx.project().and_then(|p| p.root().ok()).map(|r| paths::normalize(&r));
                let root = root.or(project_root).ok_or_else(not_gauge)?;
                let base = match id {
                    "run-all" => run::RUN,
                    "run-parallel" => run::PARALLEL,
                    "run-failed" => run::FAILED,
                    "run-repeat" => run::REPEAT,
                    "debug-all" => run::DEBUG,
                    _ => run::VALIDATE,
                };
                self.start(base, &whole(paths::join(&root, "manifest.json")), false, Vec::new())
            }
            "run-tags" => {
                let path = Self::anywhere(ctx, arg)?;
                self.settle(&path);
                let prompt = self.workspace.locate(&path).map(|l| Self::tags_prompt(l.gauge)).unwrap_or_default();
                let tags = host::input(&prompt, None)?.ok_or(Error::Cancelled)?;
                if tags.trim().is_empty() {
                    return Err(Error::Cancelled);
                }
                let root = self.workspace.locate(&path).map(|l| l.gauge.root()).ok_or_else(not_gauge)?;
                self.start(
                    run::RUN,
                    &whole(paths::join(&root, "manifest.json")),
                    false,
                    vec!["--tags".to_owned(), tags.trim().to_owned()],
                )
            }
            "run-env" => {
                let path = Self::anywhere(ctx, arg)?;
                let located = self.workspace.locate(&path).ok_or_else(not_gauge)?;
                let root = located.gauge.root();
                let items: Vec<PickItem> =
                    located.gauge.config.environments.iter().map(|e| PickItem::new(e, e)).collect();
                let title = tr("Environments to run with", "Môi trường dùng khi chạy");
                let chosen = host::pick_many(title, &items)?.ok_or(Error::Cancelled)?;
                if chosen.is_empty() {
                    return Err(Error::Cancelled);
                }
                self.start(
                    run::RUN,
                    &whole(paths::join(&root, "manifest.json")),
                    false,
                    vec!["--env".to_owned(), chosen.join(",")],
                )
            }
            "format" => self.format_editor(ctx),
            "format-project" => {
                let path = Self::anywhere(ctx, arg)?;
                let dirs =
                    self.workspace.locate(&path).map(|l| l.gauge.config.specs_dirs.clone()).ok_or_else(not_gauge)?;
                let mut args = vec!["format"];
                args.extend(dirs.iter().map(String::as_str));
                self.terminal(&path, "Format", &args)
            }
            "new-spec" => self.new_file(ctx, false),
            "new-concept" => self.new_file(ctx, true),
            "init" => {
                let templates = [
                    "java",
                    "java_maven",
                    "java_gradle",
                    "java_maven_selenium",
                    "js",
                    "ts",
                    "python",
                    "python_selenium",
                    "ruby",
                    "ruby_selenium",
                    "dotnet",
                    "dotnet_selenium",
                    "js_simple",
                ];
                let items: Vec<PickItem> = templates.iter().map(|t| PickItem::new(t, t)).collect();
                let title = tr("Template of the new Gauge project", "Template cho dự án Gauge mới");
                let template = host::pick(title, &items)?.ok_or(Error::Cancelled)?;
                let command = Command::new(run::PROGRAM).arg("init").arg(&template);
                run::with_home(&command, |c| host::open_terminal_session_in("gauge:init", "Gauge: Init", c, ""))?;
                Ok(None)
            }
            "install-plugins" => self.terminal(&Self::anywhere(ctx, arg)?, "Install", &["install", "--all"]),
            "version" => {
                let command = Command::new(run::PROGRAM).arg("version");
                let output = run::with_home(&command, |c| host::run_command(c, ctx.project().as_ref(), None))?;
                let _ = host::output_append(OUTPUT, &format!("{}{}\n", output.stdout, output.stderr));
                let _ = host::output_reveal(OUTPUT);
                Ok(output.stdout.lines().next().map(str::to_owned))
            }
            "open-report" => self.open_report(&Self::anywhere(ctx, arg)?),
            "find-usages" | "usages-at" => self.find_usages(&Self::place(ctx, arg)?),
            "rename-step" => self.rename_step(&Self::place(ctx, arg)?),
            "rebuild-index" => self.rebuild(&Self::anywhere(ctx, arg)?),
            "colours" => host::reveal_view(COLOURS_VIEW).map(|()| None),
            "edit-table" | "open-data" => {
                let done = if id == "edit-table" { self.edit_table(ctx, arg) } else { self.open_data(arg) };
                match done {
                    Err(Error::Failed(why)) => {
                        Self::not_opened(ctx, arg.filter(|_| id == "edit-table"), &why);
                        Ok(None)
                    }
                    other => other,
                }
            }
            "mindmap" if !mind_map_on() => Ok(Some(mind_map_off().to_owned())),
            "mindmap" => host::reveal_view(MINDMAP_VIEW).map(|()| None),
            "preview" => {
                host::reveal_view(PANEL_VIEW)?;
                let _ = host::post_view_message(PANEL_VIEW, r#"{"op":"changed"}"#);
                Ok(None)
            }
            "refresh" => {
                if let Some(project) = ctx.project() {
                    for gauge in self.projects_of(&project)? {
                        gauge.recheck();
                    }
                }
                views_changed();
                Ok(None)
            }
            // Gauge's runner is asked now, and the answer waited for.
            "reload-steps" => {
                let path = Self::anywhere(ctx, arg)?;
                self.settle(&path);
                let root = self.workspace.locate(&path).map(|l| l.gauge.root()).ok_or_else(not_gauge)?;
                if self.offline || !host::setting_bool("askRunner").unwrap_or(true) {
                    return Err(failed(
                        "Reading steps from libraries is turned off (Settings › Plugins › Gauge › General › Read steps from libraries).",
                        "Việc đọc step từ thư viện đang tắt (Settings › Plugins › Gauge › General › Read steps from libraries).",
                    ));
                }
                self.ask_again.insert(root.clone());
                self.asked.remove(&root);
                let task =
                    host::begin_task(tr("Gauge: reading the steps of libraries", "Gauge: đang đọc step của thư viện"), true);
                let end = Instant::now() + Duration::from_secs(360);
                let mut rounds = 0;
                self.commanded = true;
                loop {
                    self.ask_runners(400);
                    rounds += 1;
                    task.report(rounds, None, None);
                    if !self.asking.contains_key(&root) || task.is_cancelled() || Instant::now() >= end {
                        break;
                    }
                }
                self.commanded = false;
                self.asking.remove(&root);
                let problem = self.asked.get(&root).and_then(|(_, problem)| problem.clone());
                let located = self.workspace.locate(&path).ok_or_else(not_gauge)?;
                let library = located.gauge.defined_steps().iter().filter(|(_, d)| d.library).count();
                let steps = located.gauge.defined_steps().iter().filter(|(_, d)| !d.concept).count();
                let asked = runner::answers(&located.gauge.config.runner);
                let source = match asked {
                    true => tr("Gauge's runner", "Runner của Gauge"),
                    false => tr(
                        "Read from the sources and the packages they import (Gauge's Go runner cannot be asked)",
                        "Đọc từ mã nguồn và các package được import (không hỏi được runner Go của Gauge)",
                    ),
                };
                let mut message = format!(
                    "{}: {steps} {}, {library} {}.",
                    source,
                    tr("step implementations", "cài đặt step"),
                    tr("of them in libraries the project depends on", "trong số đó nằm ở thư viện mà dự án phụ thuộc"),
                );
                let level = match &problem {
                    Some(problem) => {
                        message.push_str(&format!(" {problem}"));
                        NotificationLevel::Warning
                    }
                    None => NotificationLevel::Info,
                };
                host::notify(level, "Gauge", &message);
                views_changed();
                Ok(Some(message))
            }
            _ => Err(Error::NotFound(format!("command {id}"))),
        }
    }

    fn handle_events(&mut self, events: &[Event], ctx: &Invocation) {
        if let Some((path, language, text, line)) = self.table_wanted.take()
            && let Err(Error::Failed(why)) = self.open_table(&path, &language, &text, line)
        {
            host::notify(NotificationLevel::Warning, "Gauge", &why);
        }
        if let Some(arg) = self.data_wanted.take()
            && let Err(Error::Failed(why)) = self.open_data(Some(&arg))
        {
            host::notify(NotificationLevel::Warning, "Gauge", &why);
        }
        // (What the plugin wrote itself is a change of the project as any other: the step
        // stayed underlined until the file was touched again.)
        let mut written = Vec::new();
        if let Some((path, language, text, line)) = self.step_wanted.take() {
            match self.create_step(&path, &language, &text, line) {
                Ok(file) => written.push(Event::FilesChanged(openidea_plugin::FilesChanged {
                    modified: vec![file],
                    ..Default::default()
                })),
                Err(Error::Failed(why)) => host::notify(NotificationLevel::Warning, "Gauge", &why),
                Err(Error::Cancelled) => {}
                Err(other) => host::notify(NotificationLevel::Warning, "Gauge", &other.to_string()),
            }
        }
        let mut refresh = false;
        let mut follow = false;
        // How many of the events are calls the plugin asked for itself.
        let mut own = 0;
        for event in events.iter().chain(&written) {
            match event {
                Event::FilesChanged(batch) => {
                    let (mut builds, mut modules) = (false, false);
                    for path in batch.created.iter().chain(&batch.modified).chain(&batch.removed) {
                        let path = paths::normalize(path);
                        self.runner_may_differ(&path);
                        // A step may have got its implementation, or lost it. (Said again
                        // only when the runner's answer or a library changed: a step made
                        // by Create step implementation kept its underline whenever the
                        // runner answered as before, about one time in three.)
                        self.steps_due |= self.workspace.locate(&path).is_some_and(|l| {
                            matches!(l.gauge.config.kind_of(&l.rel), Some(Kind::Impl(_) | Kind::Concept))
                        });
                        // A build file anywhere in the IDE's project: the dependencies of a
                        // Java project are also said by a parent pom, by another module, by
                        // the settings of a Gradle build. (Only the build file of the Gauge
                        // project itself was looked at: a dependency added in the parent
                        // pom brought no step until the IDE was restarted.)
                        builds |= Self::is_build_file(&path);
                        // A source outside the Gauge projects: a Maven module a Java
                        // project depends on may have changed.
                        modules |=
                            (path.ends_with(".java") || path.ends_with(".kt")) && self.workspace.locate(&path).is_none();
                    }
                    if builds {
                        self.dependencies_changed();
                    } else if modules {
                        for root in self.java_roots() {
                            self.libraries_read.remove(&root);
                        }
                    }
                    self.workspace.files_changed(batch);
                    self.cache = None;
                    refresh = true;
                    // (Nothing to look at for a project whose open files name no data file:
                    // the batches of a large project are thousands of paths.)
                    if !self.data.is_empty() {
                        let all = batch.created.iter().chain(&batch.modified).chain(&batch.removed);
                        let named = |path: &String| self.data.values().any(|files| files.contains(path));
                        let changed: Vec<String> = all.map(|path| paths::normalize(path)).filter(named).collect();
                        if !changed.is_empty() {
                            self.data_changed(&changed);
                        }
                    }
                }
                Event::FileOpened(path) => {
                    self.paint_open_editors();
                    let path = paths::normalize(path);
                    if self.workspace.knows(&path) != Some(false) {
                        self.advance(&path, EVENT_SLICE);
                    }
                }
                // Saved in the IDE: what the plugin knows of the file is read again at
                // once, without waiting for the file watcher.
                Event::FileSaved(path) => {
                    let path = paths::normalize(path);
                    // A build file saved in the IDE, wherever it is in the build.
                    if Self::is_build_file(&path) {
                        self.dependencies_changed();
                    }
                    if self.workspace.knows(&path) != Some(false) {
                        self.advance(&path, EVENT_SLICE);
                        self.runner_may_differ(&path);
                        let batch = openidea_plugin::FilesChanged { modified: vec![path], ..Default::default() };
                        self.workspace.files_changed(&batch);
                        self.cache = None;
                        refresh = true;
                    }
                }
                // The watch of the file that brings a call was the window's.
                Event::ProjectClosed(root) => {
                    self.workspace.project_closed(root);
                    self.again = Again::default();
                }
                // The call the plugin asked for.
                Event::WatchedFilesChanged(_) => {
                    self.again.asked = None;
                    own += 1;
                }
                Event::EditorFocused(_) | Event::DocumentChanged(_) => follow = true,
                Event::ActionPerformed(done) if done.action == REFORMAT_CODE => self.reformat_code(ctx),
                // The IDE loads the build again (Reload All Maven Projects, a project added
                // or linked): its dependencies may be others, or newer.
                Event::ActionPerformed(done) if BUILD_RELOADS.contains(&done.action.as_str()) => {
                    self.dependencies_changed();
                }
                // The mind map turned on or off, another home for Gauge: the views and
                // the run configurations are made again.
                Event::Other { kind, .. } if kind == "settings-changed" => {
                    self.cache = None;
                    refresh = true;
                }
                // The preview beside the code goes with the caret: the scenario the user
                // is in is the one it shows.
                Event::Other { kind, data } if kind == "caret-moved" => {
                    if self.following
                        && let Ok(at) = serde_json::from_str::<Value>(data)
                        && at["settled"].as_bool() != Some(false)
                    {
                        let message = json!({ "op": "caret", "path": at["path"], "line": at["line"] });
                        let _ = host::post_view_message(PANEL_VIEW, &message.to_string());
                    }
                }
                other => {
                    if other.run_exited().is_some() {
                        // (Its last lines may still be on their way.)
                        RUN_SEEN.set(RUN_SEEN.get().map(|(at, _)| (at, true)));
                        self.outcomes.stopped();
                        self.outcomes.moved = false;
                        refresh = true;
                    }
                }
            }
        }
        // Every event is a chance to read on, and to see whether a runner answered.
        self.advance_all(EVENT_SLICE);
        // What a step is checked against may be read by now: the files that wait are looked at.
        if self.stale.iter().any(|path| !self.early.contains(path)) {
            self.publish_stale();
        }
        // Not while the user types: a piece of reading would hold the completion back. And
        // not in a call the plugin asked for: these come three to four times a second, and
        // a piece of a second and a half in each (a large project in another window) left
        // the editor no time for its questions — a file opened then had no colours.
        // And not while a run prints: see `run_seen`. (The reports Gauge writes at the end
        // of a run are a change of the project; reading on then, for 300 ms and more, met
        // the last lines of the log, and the test tree of that run was empty.)
        if run_is_live() {
        } else if !follow && own < events.len() {
            self.read_backlog();
        } else if !follow {
            self.look_again();
        }
        // (Never waiting for a runner here: a question of the editor that comes meanwhile
        // has 50 ms for its answer, and what misses them is not asked again — the run
        // markers of the gutter, the colours of a file. The pace of the calls the plugin
        // asks for is the IDE's own, which gathers changes of files for a moment.)
        self.ask_runners(0);
        if self.steps_due && self.workspace.known().all(|g| g.is_settled() || g.is_paused()) {
            self.steps_due = false;
            self.cache = None;
            self.steps_changed();
        }
        self.call_again();
        if refresh {
            views_changed();
        } else if follow {
            // Not an error when the tool window is not open: nothing follows the typing then,
            // and the caret is no longer listened to.
            // The new text goes with the word of the change when the window's editor is
            // known here: the page then shows it without asking back (one round less).
            let pushed =
                if self.following && ctx.editor().is_some() { self.preview_model(true, ctx).ok() } else { None };
            let message = match pushed {
                Some(mut model) => {
                    model["op"] = json!("data");
                    model["pushed"] = json!(true);
                    model.to_string()
                }
                None => r#"{"op":"changed"}"#.to_owned(),
            };
            if host::post_view_message(PANEL_VIEW, &message).is_err() && self.following {
                host::unsubscribe(EventKind::CaretMoved);
                self.following = false;
            }
        }
    }
}

/// The set of editor decorations that carries the colours of the user.
const OWN_COLOURS: &str = "syntax-colours";

thread_local! {
    /// Whether colours of the user were painted: they are taken away once when none is left.
    static PAINTED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

impl Gauge {
    /// Paints the colours of a file as decorations of the editor, under the colours of the
    /// IDE's scheme: those the user gave parts of it (Gauge Syntax Colours), and for the
    /// rest what the default scheme has, which shows only where the IDE has no colours for
    /// the file (it dropped the plugin's answer, see `syntax::own_marks`).
    fn paint_own_colours(&self, path: &str, language: &str, text: &str) {
        if !matches!(language, "gauge" | "gauge-concept") {
            return;
        }
        // While a project is read (in any window) the IDE may have dropped the colours of
        // the file: every part is painted then.
        let all = self.workspace.known().any(|g| !(g.is_settled() && g.is_complete()));
        let marks = match syntax::dark_scheme() {
            Some(dark) if all || !syntax::own_colours().is_empty() => {
                let doc = syntax::parse(language, text, Options { multiline_steps: self.multiline });
                syntax::own_marks(&doc, text, dark, all)
            }
            _ => Vec::new(),
        };
        if marks.is_empty() {
            if PAINTED.replace(false) {
                let _ = host::clear_decorations(OWN_COLOURS);
            }
            return;
        }
        let index = LineIndex::new(text);
        let items: Vec<openidea_plugin::StyledDecoration> = marks
            .into_iter()
            .take(5000)
            .map(|(range, colour)| openidea_plugin::StyledDecoration {
                range: Range::new(index.position(range.start), index.position(range.end)),
                style: String::new(),
                hover: None,
                after: None,
                markdown_hover: None,
                colors: Some(openidea_plugin::DecorationColors { foreground: Some(colour), background: None }),
            })
            .collect();
        PAINTED.set(host::set_styled_decorations(path, OWN_COLOURS, &items).is_ok() || PAINTED.get());
    }

    /// The same for every Gauge file open in the window: after a colour was given, the
    /// theme changed, or a file was opened.
    fn paint_open_editors(&self) {
        let projects = host::projects().unwrap_or_default();
        for editor in host::open_editors().unwrap_or_default() {
            if !matches!(editor.language.as_str(), "gauge" | "gauge-concept") {
                continue;
            }
            // The text as the editor has it (unsaved lines too): the colours of the file
            // on disk stood a line off in a file that was being edited.
            let path = paths::normalize(&editor.path);
            let text = projects.iter().find_map(|project| {
                let root = paths::normalize(&project.root().ok()?);
                let rel = paths::relative(&root, &path)?;
                project.document(rel).ok().map(|d| d.text).or_else(|| project.read_file(rel).ok())
            });
            let text = text.or_else(|| projects.iter().find_map(|project| project.read_file(&editor.path).ok()));
            if let Some(text) = text {
                self.paint_own_colours(&editor.path, &editor.language, &text);
            }
        }
    }
}

impl SyntaxProvider for Gauge {
    fn highlights(&mut self, language: &str, text: &str) -> Vec<Token> {
        let doc = syntax::parse(language, text, Options { multiline_steps: self.multiline });
        syntax::highlights(&doc, text)
    }

    fn outline(&mut self, language: &str, text: &str) -> Vec<Symbol> {
        let doc = syntax::parse(language, text, Options { multiline_steps: self.multiline });
        syntax::outline(&doc, text)
    }

    fn folding(&mut self, language: &str, text: &str) -> Vec<Fold> {
        syntax::folding(&syntax::parse(language, text, Options { multiline_steps: self.multiline }))
    }
}

impl Providers for Gauge {
    fn completion_list(&mut self, doc: &Document, at: Position, _trigger: Option<&str>) -> CompletionList {
        if paths::extension(&doc.path) == "properties" {
            let offered = self.is_environment_file(&doc.path);
            return if offered { completion::properties(&doc.text, at) } else { Vec::new() }.into();
        }
        self.ctx(doc, SLICE).map(|ctx| completion::complete(&ctx, at)).unwrap_or_default()
    }

    fn completion(&mut self, doc: &Document, at: Position, trigger: Option<&str>) -> Vec<providers::CompletionItem> {
        self.completion_list(doc, at, trigger).items
    }

    fn code_actions(&mut self, doc: &Document, selection: Range) -> Vec<CodeAction> {
        self.ctx(doc, SLICE).map(|ctx| actions::offer(&ctx, selection)).unwrap_or_default()
    }

    fn resolve_code_action(&mut self, doc: &Document, action: CodeAction) -> Result<CodeAction, Error> {
        // Edit Table…: nothing is edited by the action itself, it opens the dialog.
        if let Some(line) = actions::table_line(&action) {
            // A dialog is opened from a command or an event only, and this is neither: the
            // table waits for the call the plugin asks for here, which is an event.
            self.table_wanted = Some((doc.path.clone(), doc.language.clone(), doc.text.clone(), line));
            self.call_again();
            return Ok(action);
        }
        if let Some((command, line, data)) = actions::data_file(&action) {
            match command {
                features::OPEN_DATA => {
                    self.data_wanted = Some(json!({ "path": doc.path, "line": line, "data": data }).to_string());
                }
                // (The CSV file of the step on that line.)
                _ => self.table_wanted = Some((doc.path.clone(), doc.language.clone(), doc.text.clone(), line)),
            }
            self.call_again();
            return Ok(action);
        }
        // Create step implementation: asks where, writes, and opens the code. Asking and
        // opening are for a command or an event, as the dialog above.
        if let Some(line) = actions::implement_line(&action) {
            self.step_wanted = Some((doc.path.clone(), doc.language.clone(), doc.text.clone(), line));
            self.call_again();
            return Ok(action);
        }
        match self.ctx(doc, SLICE) {
            Some(ctx) => actions::resolve(&ctx, action),
            None => Ok(action),
        }
    }

    fn definition(&mut self, doc: &Document, at: Position) -> Vec<Location> {
        self.ctx(doc, SLICE).map(|ctx| features::definition(&ctx, at)).unwrap_or_default()
    }

    fn line_markers(&mut self, doc: &Document) -> Vec<LineMarker> {
        self.ctx(doc, SLICE).map(|ctx| features::markers(&ctx)).unwrap_or_default()
    }
}

impl HoverProvider for Gauge {
    fn hover(&mut self, doc: &Document, at: Position) -> Option<Hover> {
        if paths::extension(&doc.path) == "properties" {
            if !self.is_environment_file(&doc.path) {
                return None;
            }
            let index = LineIndex::new(&doc.text);
            let offset = index.offset(at);
            let property =
                props::parse(&doc.text).into_iter().find(|p| p.key_span.start <= offset && offset <= p.key_span.end)?;
            let known = props::known_property(&property.key)?;
            let text = tr(known.doc, known.doc_vi);
            let note = if known.experimental { tr("*Experimental.* ", "*Thử nghiệm.* ") } else { "" };
            let default = if known.default.is_empty() {
                String::new()
            } else {
                format!("\n\n{}: `{}`", tr("Default", "Mặc định"), known.default)
            };
            return Some(
                Hover::new(format!("**{}**\n\n{note}{text}{default}", known.key)).range(index.range(property.key_span)),
            );
        }
        let ctx = self.ctx(doc, SLICE)?;
        // The popup has the IDE's font, not the editor's: letters composed, as in the tree.
        let mut hover = features::hover(&ctx, at)?;
        if let std::borrow::Cow::Owned(composed) = shown(&hover.markdown) {
            hover.markdown = composed;
        }
        Some(hover)
    }
}

impl DiagnosticsProvider for Gauge {
    fn diagnostics(&mut self, doc: &Document) -> Vec<Diagnostic> {
        self.ask_runners(0);
        let path = paths::normalize(&doc.path);
        let shown = self.published.remove(&path);
        self.late.remove(&path);
        // Asked with every change of the text: the colours of the user follow it.
        self.paint_own_colours(&doc.path, &doc.language, &doc.text);
        let Some(ctx) = self.ctx(doc, Duration::from_millis(25)) else {
            if shown {
                let _ = host::publish_diagnostics(&path, &[]);
            }
            self.data.remove(&path);
            return Vec::new();
        };
        let mut out = diagnostics::syntax(&ctx);
        // What is wrong with a data file is published, not answered: the plugin can say it
        // again when the data file changes, where an answer stays until this file is edited.
        let (data, files) = (diagnostics::data(&ctx), diagnostics::data_files(&ctx));
        Self::note_data(&path, &ctx);
        // A step is checked against the concepts and the implementations: they are read
        // first, and the check does not wait for the specifications of a large project.
        let read = ctx.gauge.is_none_or(|g| g.knows_definitions());
        // Until the runner answered, a step that is not in the sources may be one of a library.
        // And until what the step files load was read, it may be one of a package.
        let asked = ctx.gauge.is_none_or(|g| g.runner_asked && g.libraries_asked);
        // A step nothing implements is published, not answered: an answer stays until this
        // file is edited, and the step may get its implementation from elsewhere (a
        // dependency added to the build, a step file).
        let mut steps = Vec::new();
        if read {
            for problem in diagnostics::semantic(&ctx) {
                match problem.code.as_deref() == Some(diagnostics::UNIMPLEMENTED) {
                    true if asked => steps.push(problem),
                    true => {}
                    false => out.push(problem),
                }
            }
        }
        let mut data = data;
        data.extend(steps);

        // (What nothing uses is known with the last specification: asked again then.)
        let complete = read && asked && ctx.gauge.is_none_or(|g| g.is_complete() || g.is_paused());
        drop(ctx);
        self.checked.retain(|known| *known != path);
        if read && asked {
            self.checked.push(path.clone());
            // (The files the user works in: not every file opened in a long session.)
            if self.checked.len() > CHECKED_FILES {
                self.checked.remove(0);
            }
        }
        if (shown || !data.is_empty()) && host::publish_diagnostics(&path, &data).is_ok() && !data.is_empty() {
            self.published.insert(path.clone());
        }
        match files.is_empty() {
            true => self.data.remove(&path),
            false => self.data.insert(path.clone(), files),
        };
        self.reading |= !read;
        // The steps of the file were checked here: not shown a second time before the end.
        match read && asked && !complete {
            true => self.early.insert(path.clone()),
            false => self.early.remove(&path),
        };
        match complete {
            true => self.stale.remove(&path),
            false => self.stale.insert(path),
        };
        out
    }
}

impl lf::LanguageFeatures for Gauge {
    fn format(
        &mut self,
        doc: &Document,
        _range: Option<Range>,
        _options: lf::FormatOptions,
    ) -> Result<Vec<TextEdit>, Error> {
        let skip = host::setting_bool("formatSkipEmptyLines").unwrap_or(false);
        let Some(ctx) = self.ctx(doc, SLICE) else { return Ok(Vec::new()) };
        let formatted = format::format(&ctx.doc, ctx.text, FormatOptions { skip_empty_line_insertions: skip })
            .ok_or_else(|| {
                failed(
                    "The file has errors: fix them before formatting.",
                    "File đang có lỗi: hãy sửa trước khi format.",
                )
            })?;
        let edit = format::difference(ctx.text, &formatted);
        Ok(edit.map(|(span, text)| TextEdit { range: ctx.range(span), text }).into_iter().collect())
    }

    fn document_highlights(&mut self, doc: &Document, at: Position) -> Vec<lf::Highlight> {
        self.ctx(doc, SLICE).map(|ctx| features::occurrences(&ctx, at)).unwrap_or_default()
    }

    fn document_links(&mut self, doc: &Document) -> Vec<lf::DocumentLink> {
        self.ctx(doc, SLICE).map(|ctx| features::links(&ctx)).unwrap_or_default()
    }

    fn code_lenses(&mut self, doc: &Document) -> Vec<lf::CodeLens> {
        if !host::setting_bool("codeLens").unwrap_or(true) {
            return Vec::new();
        }
        self.ctx(doc, SLICE).map(|ctx| features::lenses(&ctx)).unwrap_or_default()
    }

    fn folding(&mut self, doc: &Document) -> Vec<lf::FoldRange> {
        let Some(ctx) = self.ctx(doc, SLICE) else { return Vec::new() };
        let folds = syntax::folds(&ctx.doc).into_iter();
        folds
            .map(|(from, to)| lf::FoldRange { start_line: from as u32, end_line: to as u32, kind: "region".to_owned() })
            .collect()
    }

    fn document_symbols(&mut self, doc: &Document) -> Vec<lf::DocumentSymbol> {
        self.ctx(doc, SLICE).map(|ctx| features::symbols(&ctx)).unwrap_or_default()
    }

    fn implementation(&mut self, doc: &Document, at: Position) -> Vec<Location> {
        let Some(ctx) = self.ctx(doc, SLICE) else { return Vec::new() };
        match features::target_at(&ctx, at) {
            Some(features::Target::Step(_)) => features::definition(&ctx, at),
            _ => Vec::new(),
        }
    }

    fn gutter_actions(&mut self, doc: &Document) -> Vec<lf::GutterAction> {
        self.ctx(doc, SLICE).map(|ctx| features::gutter(&ctx)).unwrap_or_default()
    }
}

impl DocumentIndexer for Gauge {
    fn index(&mut self, doc: &indexing::Document) -> Edges {
        // The IDE indexes a project file by file after it is opened, by itself: every one
        // of its calls reads a little more of the project, without holding anything back.
        // Only reading: the list of files is asked for where there is time for the answer
        // (a question of 20 ms that waits seconds for the IDE's list holds the tool window back).
        if !self.offline && !cfg!(test) {
            let reading = |g: &&GaugeProject| g.is_listed() && g.pending() > 0 && !g.is_paused();
            let roots: Vec<String> = self.workspace.known().filter(reading).map(|g| g.root()).collect();
            for root in roots {
                self.advance(&paths::join(&root, "manifest.json"), INDEX_SLICE);
            }
        }
        editor::index::index(&mut self.workspace, &paths::normalize(&doc.path), &doc.text)
    }
}

impl ExecutionConfigurations for Gauge {
    fn execution_configurations(&mut self, root: &str) -> Vec<PluginExecutionConfiguration> {
        run::configurations(&mut self.workspace, root)
    }
}

impl TestResults for Gauge {
    fn parse(&mut self, config: &str, chunk: &str) -> Vec<PluginTestEvent> {
        if self.results.needs_catalog(config) {
            // A run the IDE started by itself (its toolbar, its test tree): the project of
            // the configuration says which file a heading of the log is.
            let bases = [run::RUN, run::PARALLEL, run::DEBUG, run::FAILED, run::REPEAT];
            let own = |g: &&GaugeProject| {
                bases.iter().any(|base| config.ends_with(&run::config_id(base, &g.prefix)))
                    || run::target_of(g, config).is_some()
            };
            if let Some(gauge) = self.workspace.known().filter(own).max_by_key(|g| g.prefix.len()) {
                self.results.learn(config, run::catalog(gauge, &[]));
            }
        }
        RUN_SEEN.set(Some((Instant::now(), false)));
        let events = self.results.parse(config, chunk);
        if self.outcomes.learn(&events) {
            host::refresh_view(SPECS_VIEW);
        }
        // The preview shows how each scenario ended, and which one runs now.
        if std::mem::take(&mut self.outcomes.moved) {
            for view in [PREVIEW_VIEW, PANEL_VIEW] {
                let _ = host::post_view_message(view, r#"{"op":"changed"}"#);
            }
        }
        events
    }

    fn select_tests(&mut self, config: &str, tests: &[Vec<String>]) -> Option<Vec<String>> {
        self.results.select(config, tests)
    }
}

/// What `gauge` can be asked from Run Anything, with what each does.
const LINES: &[(&str, &str)] = &[
    ("gauge run specs", "Run the specifications"),
    ("gauge run --parallel specs", "Run the specifications in parallel"),
    ("gauge run --failed", "Run the scenarios that failed last time"),
    ("gauge run --repeat", "Repeat the last run"),
    ("gauge run --tags ", "Run the scenarios with these tags"),
    ("gauge run --env ", "Run with an environment"),
    ("gauge validate", "Check the specifications for errors"),
    ("gauge format specs", "Format the specifications"),
    ("gauge install --all", "Install the plugins the project needs"),
    ("gauge list --specs", "List the specifications"),
    ("gauge list --scenarios", "List the scenarios"),
    ("gauge list --tags", "List the tags"),
    ("gauge list --steps", "List the steps"),
    ("gauge refactor ", "Rename a step everywhere"),
    ("gauge version", "Versions of Gauge and its plugins"),
    ("gauge update --all", "Update the plugins"),
    ("gauge docs ", "Generate documentation with a plugin"),
    ("gauge config --list", "Show Gauge's configuration"),
    ("gauge telemetry status", "Whether telemetry is on"),
];

/// A command line as words, honouring quotes.
fn split_line(line: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut quote: Option<char> = None;
    let mut any = false;
    for ch in line.chars() {
        match (quote, ch) {
            (Some(open), c) if c == open => quote = None,
            (None, '"' | '\'') => {
                quote = Some(ch);
                any = true;
            }
            (None, c) if c.is_whitespace() => {
                if any || !word.is_empty() {
                    words.push(std::mem::take(&mut word));
                }
                any = false;
            }
            (_, c) => word.push(c),
        }
    }
    if any || !word.is_empty() {
        words.push(word);
    }
    words
}

impl RunAnything for Gauge {
    fn suggest(&mut self, project: &str, prefix: &str, text: &str) -> Vec<RunAnythingItem> {
        let typed = text.trim_start().to_lowercase();
        let mut items: Vec<RunAnythingItem> = LINES
            .iter()
            .filter(|(line, _)| {
                line.starts_with(&typed) || typed.starts_with(line.trim_end()) || prefix.starts_with(&typed)
            })
            .map(|(line, detail)| RunAnythingItem {
                label: (*line).to_owned(),
                detail: Some((*detail).to_owned()),
                line: None,
            })
            .collect();
        // Specifications the plugin already knows of: nothing is read while the user types.
        if typed.starts_with("gauge run") {
            let root = paths::normalize(project);
            if self.workspace.knows(&paths::join(&root, "manifest.json")) == Some(true)
                && let Some(located) = self.workspace.at_root(&root)
            {
                let wanted = typed.strip_prefix("gauge run").unwrap_or_default().trim().to_owned();
                let specs = located.gauge.specs().filter(|(file, _)| file.to_lowercase().contains(&wanted));
                items.extend(specs.take(60).map(|(file, spec)| RunAnythingItem {
                    label: format!("gauge run {file}"),
                    detail: Some(shown(&spec.heading).into_owned()),
                    line: None,
                }));
            }
        }
        items
    }

    fn run(&mut self, project: &str, _prefix: &str, line: &str) -> bool {
        let words = split_line(line);
        let rest: Vec<&str> = words.iter().skip(1).map(String::as_str).collect();
        let root = paths::normalize(project);
        let place = Place { path: paths::join(&root, "manifest.json"), line: None };
        match rest.split_first() {
            Some((&"run", arguments)) if self.workspace.at_root(&root).is_some() => {
                let base = match arguments.iter().find(|a| matches!(**a, "--failed" | "--repeat")) {
                    Some(&"--failed") => run::FAILED,
                    Some(_) => run::REPEAT,
                    None => run::RUN,
                };
                let extra =
                    if base == run::RUN { arguments.iter().map(|a| (*a).to_owned()).collect() } else { Vec::new() };
                self.start(base, &place, false, extra).is_ok()
            }
            Some(_) => self.terminal(&place.path, "Run Anything", &rest).is_ok(),
            None => false,
        }
    }
}

const FLAGS: &[(&str, &str)] = &[
    ("--tags", "Only the specifications and scenarios with these tags"),
    ("--env", "The environments to run with"),
    ("--parallel", "Run the specifications in parallel"),
    ("-n", "Number of parallel streams"),
    ("--strategy", "How specifications are spread over streams: lazy or eager"),
    ("--only", "Experimental: only these tags run in parallel"),
    ("--group", "The group of specifications to run"),
    ("--table-rows", "The rows of the data table to run for"),
    ("--scenario", "Only the scenarios with this name"),
    ("--max-retries-count", "How often a failed scenario is run again"),
    ("--retry-only", "Only scenarios with these tags are run again"),
    ("--sort", "Run the specifications in alphabetical or random order"),
    ("--random-seed", "Seed of a random order"),
    ("--verbose", "Report every step"),
    ("--fail-safe", "Exit with 0 even when scenarios fail"),
    ("--install-plugins", "Install missing plugins first"),
    ("--log-level", "debug, info, warning, error or critical"),
];

impl RunConfigurationCompletion for Gauge {
    fn complete(
        &mut self,
        project: &str,
        _config: &str,
        field: &str,
        text: &str,
        caret: u32,
    ) -> Vec<RunConfigurationCompletionItem> {
        if field != "arguments" {
            return Vec::new();
        }
        // The caret counts UTF-16 units: the word before it is what is completed.
        let units: Vec<u16> = text.encode_utf16().collect();
        let caret = (caret as usize).min(units.len());
        let start = units[..caret].iter().rposition(|u| *u == u16::from(b' ')).map_or(0, |i| i + 1);
        let word = String::from_utf16_lossy(&units[start..caret]).to_lowercase();
        let item = |label: &str, detail: &str| RunConfigurationCompletionItem {
            label: label.to_owned(),
            detail: Some(detail.to_owned()),
            insert: None,
            replace_start: start as u32,
            replace_end: caret as u32,
        };
        let mut out: Vec<RunConfigurationCompletionItem> = Vec::new();
        if word.starts_with('-') {
            out.extend(
                FLAGS.iter().filter(|(flag, _)| flag.starts_with(&word)).map(|(flag, detail)| item(flag, detail)),
            );
        } else if let Some(located) = self.workspace.at_root(&paths::normalize(project)) {
            let gauge = &*located.gauge;
            out.extend(
                gauge
                    .config
                    .specs_dirs
                    .iter()
                    .filter(|d| d.to_lowercase().contains(&word))
                    .map(|d| item(d, "Directory")),
            );
            let specs = gauge.specs().filter(|(file, _)| file.to_lowercase().contains(&word));
            out.extend(specs.take(80).map(|(file, spec)| item(file, &shown(&spec.heading))));
            out.extend(
                gauge.tag_names().filter(|t| t.to_lowercase().starts_with(&word)).take(40).map(|t| item(t, "Tag")),
            );
        }
        out
    }
}

impl Views for Gauge {
    fn render(&mut self, view: &str, _viewport: Option<Viewport>, ctx: &Invocation) -> Result<View, Error> {
        if matches!(view, PREVIEW_VIEW | PANEL_VIEW | MINDMAP_VIEW | RUN_VIEW | COLOURS_VIEW | THEME_VIEW | TABLE_VIEW)
        {
            // Shown by a page of the package; nothing is rendered here.
            return Ok(View::new(Body::Message("This view is shown by the plugin's page.".to_owned())));
        }
        let Some(project) = ctx.project() else {
            return Ok(View::new(Body::Message("Open a project to see its specifications.".to_owned())));
        };
        let tree = self.tree.clone();
        let outcomes = self.outcomes.clone();
        let projects = self.projects_of(&project)?;
        if projects.is_empty() {
            return Ok(View::new(Body::Message(
                "No Gauge project here. Run 'Gauge: Initialize Project' to create one.".to_owned(),
            )));
        }
        let several = projects.len() > 1;
        let mut items = Vec::new();
        let (mut specs, mut scenarios, mut reading) = (0, 0, false);
        let (mut left, mut waiting, mut full) = (0, 0, false);
        for gauge in projects {
            reading |= !gauge.pump(&project, Instant::now() + slice(250));
            left += gauge.pending();
            if gauge.is_paused() {
                waiting += gauge.pending();
            }
            full |= gauge.is_full();
            let parent = several.then(|| format!("project:{}", paths::join(&gauge.root(), "manifest.json")));
            if let Some(key) = &parent {
                let label = if gauge.prefix.is_empty() { "." } else { gauge.prefix.as_str() };
                items.push(TreeItem::new(key, label).icon("folder").detail(&gauge.config.runner).expandable(true));
            }
            // Folder, then file: two specifications may have the same heading, and where a
            // file is tells them apart. A folder with nothing but one folder in it is shown
            // on one line with that one ("specs/orders").
            let files: Vec<(&str, &crate::project::SpecFacts)> = gauge.specs().collect();
            // For every folder: the folders and the specifications directly in it.
            let mut folders: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
            let mut run: Option<(&str, usize)> = None;
            fn count<'a>(folders: &mut BTreeMap<&'a str, (usize, usize)>, (mut dir, specs): (&'a str, usize)) {
                folders.entry(dir).or_default().1 += specs;
                while !dir.is_empty() && !folders.contains_key(paths::parent(dir)) {
                    dir = paths::parent(dir);
                    folders.entry(dir).or_default();
                }
            }
            for (file, _) in &files {
                let dir = paths::parent(file);
                match &mut run {
                    Some((of, specs)) if *of == dir => *specs += 1,
                    _ => {
                        if let Some(done) = run.replace((dir, 1)) {
                            count(&mut folders, done);
                        }
                    }
                }
            }
            if let Some(done) = run {
                count(&mut folders, done);
            }
            let inside: Vec<&str> = folders.keys().copied().filter(|d| !d.is_empty()).map(paths::parent).collect();
            for dir in inside {
                folders.entry(dir).or_default().0 += 1;
            }
            let shown =
                |dir: &str| !dir.is_empty() && folders.get(dir).is_some_and(|(dirs, specs)| *specs > 0 || *dirs != 1);
            let dir_key = |dir: &str| format!("dir:{}", gauge.absolute(dir));
            // A large project is shown folder by folder: what is in a folder, and in a
            // specification, is sent when it is opened (a hundred thousand specifications
            // are half a million lines otherwise, more than the plugin has memory for).
            let lazy = files.len() > LAZY_TREE;
            let open = |key: &str, default: bool| tree.get(key).copied().unwrap_or(default);
            let mut sent: BTreeMap<String, usize> = BTreeMap::new();
            // The folder shown that holds `dir`, if any.
            fn holder_of<'a>(dir: &'a str, shown: &dyn Fn(&str) -> bool) -> Option<&'a str> {
                let mut up = paths::parent(dir);
                while !up.is_empty() && !shown(up) {
                    up = paths::parent(up);
                }
                (!up.is_empty() && !dir.is_empty()).then_some(up)
            }
            let holder = |dir| holder_of(dir, &shown);
            for dir in folders.keys().copied().filter(|d| shown(d)) {
                let above = holder(dir);
                let label = above.map_or(dir, |up| &dir[up.len() + 1..]);
                // Of a large project the folders that hold folders start open.
                let key = dir_key(dir);
                let mut item =
                    TreeItem::new(&key, label).icon("folder").expandable(open(&key, !lazy || folders[dir].0 > 0));
                if let Some(up) = above.map(dir_key).or_else(|| parent.clone()) {
                    item = item.parent(&up);
                }
                items.push(item);
            }
            // (The files come folder by folder: where a folder's specifications go, and
            // whether they are sent at all, is worked out once for the folder. Going through
            // a hundred thousand specifications is what drawing this tree costs.)
            let mut of_folder: Option<(&str, Option<String>, bool)> = None;
            for (file, spec) in files {
                specs += 1;
                scenarios += spec.count as usize;
                let dir = paths::parent(file);
                if of_folder.as_ref().is_none_or(|(of, _, _)| *of != dir) {
                    let folder = if shown(dir) { Some(dir) } else { holder(dir) };
                    let up = folder.map(dir_key).or_else(|| parent.clone());
                    let starts_open = folder.is_some_and(|d| folders[d].0 > 0);
                    let closed = lazy && up.as_deref().is_some_and(|up| !open(up, starts_open));
                    of_folder = Some((dir, up, closed));
                }
                let Some((_, up, closed)) = &of_folder else { continue };
                if lazy {
                    if *closed {
                        continue;
                    }
                    let count = sent.entry(up.clone().unwrap_or_default()).or_default();
                    *count += 1;
                    if *count > FOLDER_SHOWN {
                        continue;
                    }
                }
                let key = format!("spec:{}", gauge.absolute(file));
                let name = paths::name(file);
                let label = if spec.heading.is_empty() { name } else { spec.heading.as_str() };
                let is_open = open(&key, false);
                // The file name is said only where the heading does not already say it
                // ("Checkout  checkout.spec" was cut to "Checkout  checkou…" in a narrow
                // window: the same word twice, and the end that tells files apart lost).
                let ended = outcomes.of_file(&gauge.absolute(file));
                let icon = match ended {
                    Some((_, 1..)) => "test-failed",
                    Some((1.., 0)) => "test-passed",
                    _ => SPEC_ICON,
                };
                let said = match ended {
                    Some((_, failed @ 1..)) => format!("{failed} failed"),
                    _ if same_words(label, name) => String::new(),
                    _ => name.to_owned(),
                };
                let mut item = TreeItem::new(&key, &crate::shown::shown(label)).icon(icon).expandable(is_open);
                if !said.is_empty() {
                    item = item.detail(&said);
                }
                if let Some(up) = &up {
                    item = item.parent(up);
                }
                items.push(item);
                if lazy && !is_open {
                    continue;
                }
                let detail = gauge.detail(&project, file).unwrap_or_default();
                for scenario in &detail.scenarios {
                    let own = format!("scenario:{}:{}", gauge.absolute(file), scenario.line);
                    let tags = scenario.tags.join(", ");
                    let icon = match outcomes.of(&gauge.absolute(file), scenario.line as u32) {
                        Some(true) => "test-passed",
                        Some(false) => "test-failed",
                        None => "run",
                    };
                    let mut item =
                        TreeItem::new(&own, &crate::shown::shown(&scenario.heading)).icon(icon).parent(&key);
                    if !tags.is_empty() {
                        item = item.detail(&tags);
                    }
                    items.push(item);
                }
            }
            // A folder with more specifications than are shown says so.
            for (up, count) in sent.into_iter().filter(|(_, count)| *count > FOLDER_SHOWN) {
                let label = format!("… {} more: open a file, or search, to reach them", count - FOLDER_SHOWN);
                let mut item = TreeItem::new(&format!("more:{up}"), &label);
                if !up.is_empty() {
                    item = item.parent(&up);
                }
                items.push(item);
            }
        }
        let mut view = View::new(Body::Tree(items));
        view.toolbar = vec![
            // Each button its own picture, and words that say what it does. (Run All and
            // Run in Parallel were the same triangle side by side.)
            Button::new("run-all", "Run all specifications").icon("run"),
            Button::new("run-parallel", "Run all specifications in parallel streams").icon("gutter-run-all"),
            Button::new("run-failed", "Run again the scenarios that failed").icon("gutter-run-failed"),
            Button::new("validate", "Validate: check the specifications without running them").icon("check"),
            Button::new("mindmap", "Mind Map").icon("icons/mindmap.svg"),
            Button::new("refresh", "Read the project again").icon("refresh"),
        ];
        if !mind_map_on() {
            view.toolbar.retain(|button| button.id != "mindmap");
        }
        // While the tool window is in view it keeps the reading going: drawn again, it reads
        // the next piece and shows how far that got. Nothing else calls a plugin by itself.
        if reading && waiting == 0 && !full && !self.offline && !cfg!(test) {
            host::refresh_view(SPECS_VIEW);
        }
        let reading = match (reading, waiting) {
            _ if full => {
                " — the project is larger than the memory the IDE gives a plugin (256 MiB): the rest is not read"
                    .to_owned()
            }
            (_, 1..) => format!(" — {waiting} files not read yet: they are read when opened, Refresh reads on"),
            (true, _) if left > 0 => format!(" — reading the project… {left} files left"),
            (true, _) => " — reading the project…".to_owned(),
            _ => String::new(),
        };
        let ended = match outcomes.count() {
            (0, 0) => String::new(),
            (passed, 0) => format!(" — last run: {passed} passed"),
            (passed, failed) => format!(" — last run: {failed} failed, {passed} passed"),
        };
        view.status = Some(format!("{specs} specifications, {scenarios} scenarios{ended}{reading}"));
        Ok(view)
    }

    fn handle(&mut self, view: &str, event: ViewEvent, ctx: &Invocation) -> Result<(), Error> {
        if matches!(view, PREVIEW_VIEW | PANEL_VIEW | MINDMAP_VIEW | RUN_VIEW | COLOURS_VIEW | THEME_VIEW | TABLE_VIEW)
        {
            return match event {
                ViewEvent::Message(text) => self.page_message(view, &text, ctx),
                ViewEvent::Other { kind, .. } if view == TABLE_VIEW && kind == "closed" => self.table_closed(),
                _ => Ok(()),
            };
        }
        match event {
            ViewEvent::Activate(key) => {
                let place = Self::place(ctx, Some(&key))?;
                if !key.starts_with("project:") && !key.starts_with("dir:") {
                    host::open_location(&place.path, place.line.unwrap_or(0) as u32, 0)?;
                }
                Ok(())
            }
            ViewEvent::Button(id) => self.run_command(&id, ctx, None).map(|_| ()),
            // What the user opened and closed stays so when the tree is drawn again, and a
            // large project sends what is in a folder when it is opened.
            ViewEvent::Expand(key) | ViewEvent::Collapse(key) if key.starts_with("more:") => Ok(()),
            ViewEvent::Expand(key) => {
                // The specifications of an opened folder are read before the others.
                if let (Some(dir), Some(project)) = (key.strip_prefix("dir:"), ctx.project()) {
                    for gauge in self.projects_of(&project)? {
                        if let Some(rel) = gauge.relative(dir).map(str::to_owned).filter(|_| gauge.pending() > 0) {
                            let task = host::begin_task(tr("Reading the folder", "Đang đọc thư mục"), false);
                            gauge.read_folder(&project, &rel, Instant::now() + TASK_SLICE);
                            drop(task);
                        }
                    }
                }
                self.tree.insert(key, true);
                views_changed();
                Ok(())
            }
            ViewEvent::Collapse(key) => {
                self.tree.insert(key, false);
                views_changed();
                Ok(())
            }
            _ => Ok(()),
        }
    }
}

impl McpProvider for Gauge {
    fn call(&mut self, tool: &str, arguments: &str, ctx: &Invocation) -> Result<String, Error> {
        let arguments: serde_json::Value = serde_json::from_str(arguments).unwrap_or(serde_json::Value::Null);
        let project = ctx.project().ok_or_else(|| Error::Failed("No project is open.".to_owned()))?;
        let root = paths::normalize(&project.root()?);
        let manifest = paths::join(&root, "manifest.json");
        if tool == "gauge_validate" {
            return self.capture(&manifest, &["validate", "--hide-suggestion"]);
        }
        self.settle(&manifest);
        let projects = self.projects_of(&project)?;
        if projects.is_empty() {
            return Err(Error::NotFound("No Gauge project (manifest.json) in this project.".to_owned()));
        }
        let mut out = Vec::new();
        for gauge in projects {
            let gauge = &*gauge;
            let value = match tool {
                "gauge_list_specs" => {
                    let specs: Vec<_> = gauge
                        .specs()
                        .map(|(file, spec)| {
                            // (Of a large project the scenarios are listed for the
                            // specifications that have them at hand; all are counted.)
                            let mut one = serde_json::json!({ "file": file, "name": spec.heading, "tags": spec.tags, "scenario_count": spec.count });
                            if let Some(detail) = gauge.detail_at_hand(file) {
                                let scenarios: Vec<_> = detail
                                    .scenarios
                                    .iter()
                                    .map(|s| serde_json::json!({ "name": s.heading, "line": s.line + 1, "tags": s.tags }))
                                    .collect();
                                one["tags"] = serde_json::json!(detail.tags);
                                one["errors"] = serde_json::json!(detail.errors);
                                one["scenarios"] = serde_json::json!(scenarios);
                            }
                            one
                        })
                        .collect();
                    serde_json::json!({ "root": gauge.root(), "language": gauge.config.runner, "specifications": specs })
                }
                "gauge_list_steps" => {
                    let wanted = arguments.get("query").and_then(|q| q.as_str()).unwrap_or_default().to_lowercase();
                    let steps: Vec<_> = gauge
                        .defined_steps()
                        .into_iter()
                        .filter(|(_, d)| d.text.to_lowercase().contains(&wanted))
                        .map(|(_, d)| {
                            serde_json::json!({
                                "step": d.text, "kind": if d.library { "library" } else if d.concept { "concept" } else { "implementation" },
                                "file": d.file, "line": d.line + 1, "name": d.name,
                            })
                        })
                        .collect();
                    serde_json::json!({ "root": gauge.root(), "steps": steps })
                }
                _ => return Err(Error::NotFound(format!("tool {tool}"))),
            };
            out.push(value);
        }
        serde_json::to_string_pretty(&out).map_err(|e| Error::Failed(e.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use openidea_plugin::language_features::LanguageFeatures;
    use openidea_plugin::mock::MockHost;

    const JAVA: &str = "class A {\n    @Step(\"Open <page> page\")\n    public void open(String p) {}\n}\n";
    const SPEC: &str = "# Login\ntags: smoke\n\n## Good\n* Open \"home\" page\n\n## Bad\n* Missing step\n";

    fn project() -> (MockHost, Gauge) {
        let granted =
            ["project.read", "project.write", "editor.read", "editor.write", "storage", "events", "process:gauge"];
        let host = MockHost::install().with_capabilities(&granted);
        host.add_file("manifest.json", "{\"Language\": \"java\"}");
        host.add_file("env/default/default.properties", "gauge_reports_dir = reports\n");
        host.add_file("src/A.java", JAVA);
        host.add_file("specs/login.spec", SPEC);
        let mut plugin = Gauge::default();
        host.set_execution_configurations(run::configurations(&mut plugin.workspace, "/project"));
        (host, plugin)
    }

    /// What the editor shows for a file: what the plugin answers and what it publishes
    /// (the steps nothing implements, the data files), in the order of the lines.
    fn shown(plugin: &mut Gauge, host: &MockHost, doc: &Document) -> Vec<Diagnostic> {
        let mut all = plugin.diagnostics(doc);
        all.extend(host.diagnostics().get(&doc.path).cloned().unwrap_or_default());
        all.sort_by_key(|p| (p.range.start.line, p.range.start.character));
        all
    }

    fn document(path: &str, text: &str) -> Document {
        Document { path: path.to_owned(), language: "gauge".to_owned(), version: 1, text: text.to_owned() }
    }

    #[test]
    fn reports_problems_once_the_project_is_read() {
        let (host, mut plugin) = project();
        let doc = document("/project/specs/login.spec", SPEC);
        let problems = shown(&mut plugin, &host, &doc);
        assert_eq!(problems.len(), 1);
        assert_eq!(problems[0].range.start.line, 7);
        assert_eq!(problems[0].code.as_deref(), Some(diagnostics::UNIMPLEMENTED));
        assert_eq!(plugin.line_markers(&doc).len(), 0, "a step of the project's own code has no marker");
        assert_eq!(plugin.gutter_actions(&doc).len(), 3);
        assert_eq!(plugin.highlights("gauge", SPEC).first().map(|t| t.range.clone()), Some(0..2));
    }

    #[test]
    fn formats_through_the_provider() {
        let (_host, mut plugin) = project();
        let text = "#Login\n##Good\n*Open \"home\" page\n";
        let edits = plugin.format(
            &document("/project/specs/x.spec", text),
            None,
            lf::FormatOptions { tab_size: 4, insert_spaces: true },
        );
        let edits = edits.unwrap();
        assert_eq!(edits.len(), 1);
        assert!(edits[0].text.starts_with("# Login\n"), "{:?}", edits[0].text);
    }

    /// The IDE's Reformat Code (Ctrl+Alt+L) in a specification: the IDE asks no formatter of
    /// a plugin the user did not choose in Settings, so the plugin formats on the action.
    #[test]
    fn the_reformat_code_of_the_ide_formats_a_specification() {
        let granted = ["project.read", "editor.read", "editor.write", "storage", "events", "events.input"];
        let host = MockHost::install().with_capabilities(&granted);
        host.add_file("manifest.json", "{\"Language\": \"java\"}");
        let mut plugin = Gauge::default();
        plugin.activate(&host.context("sj96.gauge")).unwrap();
        let action = |id: &str| {
            Event::ActionPerformed(openidea_plugin::ActionPerformed {
                action: id.into(),
                title: String::new(),
                source: openidea_plugin::ActionSource::Keyboard,
                shortcut: None,
            })
        };
        let messy = "#Format\n\n|name|words|\n|-|-|\n|amy|Hello, amy|\n\n##Greets\n*   Sign in as <name>\n";
        host.add_file("specs/format.spec", messy);
        host.open_editor("/project/specs/format.spec", "gauge", messy, &[]);
        // Another action of the IDE changes nothing.
        plugin.handle_events(&[action("editor.duplicate-line")], &host.invocation());
        assert_eq!(host.editor_text(), messy);
        plugin.handle_events(&[action("code.reformat")], &host.invocation());
        let tidy = "# Format\n\n   |name|words     |\n   |----|----------|\n   |amy |Hello, amy|\n\n## Greets\n* Sign in as <name>\n";
        assert_eq!(host.editor_text(), tidy);
        // Once more (the IDE's own formatter may have run too): nothing changes.
        plugin.handle_events(&[action("code.reformat")], &host.invocation());
        assert_eq!(host.editor_text(), tidy);
        // A concept too; a file of another language is left alone.
        host.open_editor("/project/specs/a.cpt", "gauge-concept", "#Sign in as <name>\n*   Open \"home\" page\n", &[]);
        plugin.handle_events(&[action("code.reformat")], &host.invocation());
        assert_eq!(host.editor_text(), "# Sign in as <name>\n* Open \"home\" page\n");
        host.open_editor("/project/src/A.java", "java", "class  A {}\n", &[]);
        plugin.handle_events(&[action("code.reformat")], &host.invocation());
        assert_eq!(host.editor_text(), "class  A {}\n");
    }

    /// Create step implementation asks where: a file that has steps, or a new one; writes
    /// the method and opens the code at its body. (The step was written into the only file
    /// without a question, a new file could not be made, and the code was not opened.)
    #[test]
    fn a_missing_step_is_created_where_the_user_says_and_the_code_opens() {
        let (host, mut plugin) = project();
        let doc = document("/project/specs/login.spec", SPEC);
        let at = Range::new(Position::new(7, 3), Position::new(7, 3));
        let offered = plugin.code_actions(&doc, at);
        let create = offered.iter().find(|a| a.title.starts_with("Create step implementation")).expect("the quick fix").clone();
        // The action edits nothing by itself: the plugin asks first.
        let resolved = plugin.resolve_code_action(&doc, create).unwrap();
        assert!(resolved.edits.is_empty());
        let wanted = plugin.step_wanted.clone().expect("the step is remembered for the question");
        assert_eq!((wanted.0.as_str(), wanted.3), ("/project/specs/login.spec", 7));
        let disk = |rel: &str| host::projects().unwrap()[0].read_file(rel);
        let create = |plugin: &mut Gauge| plugin.create_step("/project/specs/login.spec", "gauge", SPEC, 7);

        // The list is dismissed: nothing is written, nothing opens.
        assert!(matches!(create(&mut plugin), Err(Error::Cancelled)));
        assert_eq!(disk("src/A.java").unwrap(), JAVA);
        let open = || {
            let editor = host.invocation().editor().expect("an editor is open");
            let at = editor.selections().unwrap()[0];
            (editor.path(), at.start.line, at.start.character, at.end.character)
        };

        // A file that has steps: the method goes into its class and the code opens at the body.
        host.answer_next_prompt(Some(&["src/A.java"]));
        create(&mut plugin).unwrap();
        let java = disk("src/A.java").unwrap();
        assert!(java.ends_with("\n    @Step(\"Missing step\")\n    public void missingStep() {\n        throw new UnsupportedOperationException(\"Not implemented\");\n    }\n}\n"), "{java}");
        assert!(java.starts_with("class A {\n    @Step(\"Open <page> page\")"), "what was there is kept: {java}");
        // (The whole body is selected: typing replaces "not implemented".)
        assert_eq!(open(), ("/project/src/A.java".to_owned(), 6, 8, 67));

        // "Create new file": made without a question, beside the file that has the steps,
        // with what the runner needs; it opens at the body.
        host.answer_next_prompt(Some(&["\u{0}new"]));
        let written = create(&mut plugin).unwrap();
        assert_eq!(written, "/project/src/StepImplementation.java");
        assert_eq!(
            disk("src/StepImplementation.java").unwrap(),
            "import com.thoughtworks.gauge.Step;\n\npublic class StepImplementation {\n    @Step(\"Missing step\")\n    public void missingStep() {\n        throw new UnsupportedOperationException(\"Not implemented\");\n    }\n}\n"
        );
        assert_eq!(open(), ("/project/src/StepImplementation.java".to_owned(), 5, 8, 67));
        // Once more: a name no file has, nothing is written over.
        host.answer_next_prompt(Some(&["\u{0}new"]));
        assert_eq!(create(&mut plugin).unwrap(), "/project/src/StepImplementation2.java");

        // The step is known as soon as it is written: what the plugin writes is a change
        // of the project (the step stayed underlined until the file was touched again).
        let doc = document("/project/specs/login.spec", SPEC);
        assert!(shown(&mut plugin, &host, &doc).iter().any(|p| p.message.contains("not found")), "before");
        let (host, mut plugin) = project();
        let doc = document("/project/specs/login.spec", SPEC);
        assert!(shown(&mut plugin, &host, &doc).iter().any(|p| p.message.contains("not found")));
        plugin.step_wanted = Some(("/project/specs/login.spec".into(), "gauge".into(), SPEC.into(), 7));
        host.answer_next_prompt(Some(&["src/A.java"]));
        plugin.handle_events(&[], &host.invocation());
        // Said by the plugin itself: the editor does not ask about a file nobody typed in.
        // (The step kept its underline whenever the runner's answer did not change.)
        for _ in 0..5 {
            plugin.handle_events(&[], &host.invocation());
        }
        let said = host.diagnostics().get(&doc.path).cloned().unwrap_or_default();
        assert!(!said.iter().any(|p| p.message.contains("not found")), "{said:?}");
        assert!(!shown(&mut plugin, &host, &doc).iter().any(|p| p.message.contains("not found")));
    }

    /// Edit Table: the table at the caret opens as a grid in a dialog; what the dialog sends
    /// back replaces the lines of the table, lined up, and nothing else of the file.
    #[test]
    fn the_dialog_edits_a_table_as_a_grid() {
        let (host, mut plugin) = project();
        let text = "# Shop\n\n|name|words|\n|-|-|\n|amy|Hello, amy|\n\n## Greets\n* Open \"home\" page\n";
        let file = "/project/specs/shop.spec";
        host.add_file("specs/shop.spec", text);
        let say = |plugin: &mut Gauge, message: Value| {
            plugin.handle(TABLE_VIEW, ViewEvent::Message(message.to_string()), &host.invocation()).unwrap();
            posted(&host, TABLE_VIEW)
        };
        // Not in a table: said so, no dialog.
        host.open_editor(file, "gauge", text, &[(7, 2, 7, 2)]);
        plugin.run_command("edit-table", &host.invocation(), None).unwrap();
        let told: Vec<String> = host.notifications().into_iter().map(|n| n.body).collect();
        assert!(told.iter().any(|why| why.contains("caret in a table")), "{told:?}");
        assert!(host.revealed_views().is_empty());
        // The caret in a row of the table.
        host.open_editor(file, "gauge", text, &[(4, 3, 4, 3)]);
        plugin.run_command("edit-table", &host.invocation(), None).unwrap();
        assert_eq!(host.revealed_views(), [TABLE_VIEW]);
        let model = say(&mut plugin, json!({ "op": "load" }));
        assert_eq!(model["op"], "data");
        assert_eq!((model["file"].as_str(), model["line"].as_u64()), (Some("shop.spec"), Some(3)));
        assert_eq!(model["header"], json!(["name", "words"]));
        assert_eq!(model["rows"], json!([["amy", "Hello, amy"]]));
        // What cannot be a table of Gauge is refused with the reason, and nothing is written.
        let bad = say(&mut plugin, json!({ "op": "apply", "header": ["name", ""], "rows": [] }));
        assert_eq!(bad["op"], "refused");
        assert!(bad["error"].as_str().unwrap().contains("Column 2 has no name"), "{bad}");
        assert_eq!(host.editor_text(), text);
        // A cell changed, a row and a column added.
        let rows = json!([["amy", "Hello, amy", ""], ["bo", " Hi ", "vi"]]);
        let done = say(&mut plugin, json!({ "op": "apply", "header": ["name", "words", "lang"], "rows": rows }));
        assert_eq!(done["op"], "applied");
        let table = "   |name|words     |lang|\n   |----|----------|----|\n   |amy |Hello, amy|    |\n   |bo  |Hi        |vi  |\n";
        assert_eq!(host.editor_text(), format!("# Shop\n\n{table}\n## Greets\n* Open \"home\" page\n"));
        // Applied once: the dialog has no table any more.
        assert_eq!(say(&mut plugin, json!({ "op": "apply", "header": ["a"], "rows": [] }))["op"], "refused");

        // The file changed under the dialog: nothing is written over another text.
        plugin.run_command("edit-table", &host.invocation(), Some(r#"{"line":2}"#)).unwrap();
        let other = host.editor_text().replace("amy ", "anna");
        host.open_editor(file, "gauge", &other, &[]);
        let stale = say(&mut plugin, json!({ "op": "apply", "header": ["name"], "rows": [] }));
        assert_eq!(stale["op"], "refused");
        assert!(stale["error"].as_str().unwrap().contains("changed since"), "{stale}");
        assert_eq!(host.editor_text(), other);
    }

    /// A click on "Edit big.csv" did nothing at all: the IDE shows nothing of a command's
    /// error where the words above a step are clicked. Why the grid does not open is said,
    /// with a button that opens the file as text.
    #[test]
    fn a_data_file_the_grid_cannot_show_says_why_and_offers_the_file() {
        let (host, mut plugin) = project();
        let rows: String = (0..=table::MOST_ROWS).map(|i| format!("u{i},w\n")).collect();
        host.add_file("big.csv", &format!("name,words\n{rows}"));
        host.add_file("multi.csv", "name,words\namy,\"two\nlines\"\n");
        let text = "# Shop\n\n## Greets\n* Greet <table:big.csv>\n* Greet <table:multi.csv>\n";
        let file = "/project/specs/shop.spec";
        host.add_file("specs/shop.spec", text);
        plugin.workspace = Workspace::default();
        host.open_editor(file, "gauge", text, &[(3, 4, 3, 4)]);
        for (line, data, why) in [(3, "big.csv", "2000"), (4, "multi.csv", "several lines")] {
            let arg = json!({ "path": file, "line": line, "data": data }).to_string();
            plugin.run_command("edit-table", &host.invocation(), Some(&arg)).unwrap();
            let told = host.notifications_with_actions();
            let last = told.last().unwrap_or_else(|| panic!("nothing was said of {data}"));
            assert!(last.notification.body.contains(why), "{:?}", last.notification);
            let buttons: Vec<(&str, &str)> =
                last.actions.iter().map(|a| (a.label.as_str(), a.command.as_str())).collect();
            assert_eq!(buttons, [(format!("Open {data}").as_str(), "open-data")]);
            // The button opens the file in an editor.
            plugin.run_command("open-data", &host.invocation(), last.actions[0].argument.as_deref()).unwrap();
        }
        assert!(host.revealed_views().is_empty());
    }

    /// The close button of the dialog closed it with what was typed, without a question
    /// (Cancel asked). The dialog comes back with what was typed and asks.
    #[test]
    fn a_dialog_closed_with_unwritten_changes_comes_back_and_asks() {
        let (host, mut plugin) = project();
        let text = "# Shop\n\n|name|words|\n|-|-|\n|amy|Hello, amy|\n\n## Greets\n* Open \"home\" page\n";
        let file = "/project/specs/shop.spec";
        host.add_file("specs/shop.spec", text);
        host.open_editor(file, "gauge", text, &[(4, 3, 4, 3)]);
        let say = |plugin: &mut Gauge, message: Value| {
            plugin.handle(TABLE_VIEW, ViewEvent::Message(message.to_string()), &host.invocation()).unwrap();
        };
        let closed = |plugin: &mut Gauge| {
            let event = ViewEvent::Other { kind: "closed".into(), data: String::new() };
            plugin.handle(TABLE_VIEW, event, &host.invocation()).unwrap();
        };
        plugin.run_command("edit-table", &host.invocation(), None).unwrap();
        assert_eq!(host.revealed_views().len(), 1);
        // Closed with nothing typed: it stays closed.
        closed(&mut plugin);
        assert_eq!(host.revealed_views().len(), 1);
        // Typed, then the close button.
        plugin.run_command("edit-table", &host.invocation(), None).unwrap();
        let typed = json!({ "header": ["name", "words"], "rows": [["amy", "Hello"], ["bo", "Hi"]] });
        say(&mut plugin, json!({ "op": "draft", "header": typed["header"], "rows": typed["rows"] }));
        closed(&mut plugin);
        assert_eq!(host.revealed_views().len(), 3, "the dialog is opened again");
        let model = posted(&host, TABLE_VIEW);
        assert_eq!(model["draft"], typed, "{model}");
        assert_eq!(model["rows"], json!([["amy", "Hello, amy"]]), "what is in the file is still told");
        // The page of a dialog that is opened asks for its table itself: the same answer.
        say(&mut plugin, json!({ "op": "load" }));
        assert_eq!(posted(&host, TABLE_VIEW)["draft"], typed);
        // Discard: closed for good. (Cancel and Apply say so before they close.)
        // A page that is closing may still send what it holds (it loses the focus): that
        // word comes after the discard and must not bring the dialog back.
        say(&mut plugin, json!({ "op": "discard" }));
        assert_eq!(posted(&host, TABLE_VIEW)["op"], "left", "the page waits for this word to close its window");
        say(&mut plugin, json!({ "op": "draft", "header": typed["header"], "rows": typed["rows"] }));
        closed(&mut plugin);
        assert_eq!(host.revealed_views().len(), 3);
        // What was typed and taken back is no change.
        plugin.run_command("edit-table", &host.invocation(), None).unwrap();
        say(&mut plugin, json!({ "op": "draft", "header": typed["header"], "rows": typed["rows"] }));
        say(&mut plugin, json!({ "op": "draft", "clean": true }));
        closed(&mut plugin);
        assert_eq!(host.revealed_views().len(), 4);
    }

    /// Apply on a CSV file a tab has open never leaves the table in that tab as an unsaved
    /// edit (it did, and nothing said so: Gauge went on reading the old file). The file on
    /// disk is written; where the tab holds unsaved changes, Apply says what to do.
    /// (That a tab without changes shows the written file is checked in the real window.)
    #[test]
    fn apply_never_leaves_a_csv_file_unsaved_in_a_tab() {
        let (host, mut plugin) = project();
        let csv = "name,words\namy,Hello\n";
        host.add_file("users.csv", csv);
        let text = "# Shop\n\n## Greets\n* Greet <table:users.csv>\n";
        let file = "/project/specs/shop.spec";
        host.add_file("specs/shop.spec", text);
        plugin.workspace = Workspace::default();
        host.open_editor(file, "gauge", text, &[(3, 4, 3, 4)]);
        plugin.run_command("edit-table", &host.invocation(), None).unwrap();
        // (The mock's open editor counts as one with unsaved changes.)
        host.open_editor("/project/users.csv", "csv", csv, &[(0, 0, 0, 0)]);
        let message = json!({ "op": "apply", "header": ["name", "words"], "rows": [["amy", "Hello"], ["bo", "Hi"]] });
        plugin.handle(TABLE_VIEW, ViewEvent::Message(message.to_string()), &host.invocation()).unwrap();
        let reply = posted(&host, TABLE_VIEW);
        assert_eq!(reply["op"], "refused", "{reply}");
        assert!(reply["error"].as_str().unwrap().contains("save or close that tab"), "{reply}");
        assert_eq!(host.editor_text(), csv, "nothing was put in the tab");
        // The tab closed (or saved): Apply writes the file.
        host.open_editor(file, "gauge", text, &[(3, 4, 3, 4)]);
        plugin.handle(TABLE_VIEW, ViewEvent::Message(message.to_string()), &host.invocation()).unwrap();
        assert_eq!(posted(&host, TABLE_VIEW)["op"], "applied");
        let on_disk = host::project_of("/project/manifest.json").and_then(|p| p.read_file("users.csv").ok());
        assert_eq!(on_disk.as_deref(), Some("name,words\namy,Hello\nbo,Hi\n"));
    }

    /// A step that takes a CSV file (`<table:users.csv>`): the line above it says what the
    /// file is and opens it in the dialog Edit Table; Apply writes the file as Gauge reads
    /// it, with the project's delimiter. A file that is not there is offered to be made.
    #[test]
    fn the_csv_file_of_a_step_is_edited_as_a_grid() {
        let (host, mut plugin) = project();
        host.add_file("env/default/default.properties", "csv_delimiter = ;\n");
        host.add_file("users.csv", "# the users\nname;words\namy;\"Hello; amy\"\n");
        let text = "# Shop\n\n## Greets\n* Greet <table:users.csv>\n* Read <file:mail.txt>\n* Load <table:new.csv>\n";
        let file = "/project/specs/shop.spec";
        host.add_file("specs/shop.spec", text);
        plugin.workspace = Workspace::default();
        let doc = document(file, text);
        // Words to click only where they stand above their own step: the first step of the
        // scenario. (The IDE drew those of every step in one line above the first, in the
        // order of the alphabet: which word was whose was a guess.) Every step has its
        // button in the gutter of its line, and after the line what the file is.
        let words: Vec<(String, String)> = plugin
            .code_lenses(&doc)
            .into_iter()
            .filter(|l| l.command != "run-at" && l.command != "debug-at")
            .map(|l| (l.title, l.command))
            .collect();
        let word = |title: &str, command: &str| (title.to_owned(), command.to_owned());
        assert_eq!(
            words,
            [word("Edit users.csv", "edit-table")]
        );
        let buttons: Vec<(u32, String, String, String)> = plugin
            .gutter_actions(&doc)
            .into_iter()
            .filter(|a| a.line > 2)
            .map(|a| (a.line, a.icon.unwrap_or_default(), a.tooltip, a.command))
            .collect();
        let button = |line: u32, icon: &str, tooltip: &str, command: &str| {
            (line, icon.to_owned(), tooltip.to_owned(), command.to_owned())
        };
        assert_eq!(
            buttons,
            [
                button(3, "db-table", "Edit Table: users.csv", "edit-table"),
                button(4, "file-text", "Create mail.txt", "open-data"),
                button(5, "db-table", "Create new.csv", "edit-table"),
            ]
        );
        // What is wrong with the files is published, not answered to the editor.
        // (As are the steps nothing implements, which are not looked at here.)
        let said = |host: &MockHost| -> Vec<String> {
            let all = host.diagnostics().get(file).cloned().unwrap_or_default();
            let data = |d: &&Diagnostic| d.code.as_deref() != Some(diagnostics::UNIMPLEMENTED);
            all.iter().filter(data).map(|d| d.message.clone()).collect()
        };
        let answered: Vec<String> = plugin.diagnostics(&doc).into_iter().map(|d| d.message).collect();
        assert!(!answered.iter().any(|m| m.contains("could not be resolved")), "{answered:?}");
        assert_eq!(
            said(&host),
            [
                // (The file as the project names it: the path on this machine filled two lines.)
                "Dynamic parameter <file:mail.txt> could not be resolved: File mail.txt doesn't exist",
                "Dynamic parameter <table:new.csv> could not be resolved: File new.csv doesn't exist",
            ]
        );
        let say = |plugin: &mut Gauge, message: Value| -> Value {
            plugin.handle(TABLE_VIEW, ViewEvent::Message(message.to_string()), &host.invocation()).unwrap();
            posted(&host, TABLE_VIEW)
        };
        let on_disk = |rel: &str| host::project_of("/project/manifest.json").and_then(|p| p.read_file(rel).ok());
        let notes = |host: &MockHost| -> Vec<(u32, String)> {
            let all = host.decorations();
            let set = all.get(&(DATA_NOTES.to_owned(), file.to_owned())).cloned().unwrap_or_default();
            set.into_iter().map(|d| (d.range.start.line, d.after.unwrap_or_default())).collect()
        };
        assert_eq!(
            notes(&host),
            [(3, "2 columns × 1 row".to_owned()), (4, "file not found".to_owned()), (5, "file not found".to_owned()),]
        );
        // What is wrong is not grey like a remark.
        let styles: Vec<String> = {
            let all = host.decorations();
            let set = all.get(&(DATA_NOTES.to_owned(), file.to_owned())).cloned().unwrap_or_default();
            set.into_iter().map(|d| d.style).collect()
        };
        assert_eq!(styles, ["muted", "error", "error"]);
        // Run is the first word above a heading: the IDE orders the words of a line by
        // the alphabet, which put Debug first.
        // (A mark sorts before a letter there; the order in the window is checked in it.)
        let above: Vec<String> =
            plugin.code_lenses(&doc).into_iter().filter(|l| l.range.start.line == 2).map(|l| l.title).collect();
        assert_eq!(above, ["▶ Run", "Debug"]);
        // Alt+Enter on such a step: what its button does, by name.
        let offered = |plugin: &mut Gauge, line: u32| -> Vec<CodeAction> {
            let at = Range::new(Position::new(line, 4), Position::new(line, 4));
            let all = plugin.code_actions(&doc, at);
            all.into_iter().filter(|a| !a.title.contains(" '")).collect()
        };
        let titles = |plugin: &mut Gauge, line: u32| -> Vec<String> {
            offered(plugin, line).into_iter().map(|a| a.title).collect()
        };
        assert_eq!(titles(&mut plugin, 3), ["Edit Table: users.csv…"]);
        assert_eq!(titles(&mut plugin, 4), ["Create mail.txt"]);
        assert_eq!(titles(&mut plugin, 5), ["Create new.csv…"]);
        // The caret on the step: the same command as in a table opens the file.
        host.open_editor(file, "gauge", text, &[(3, 4, 3, 4)]);
        plugin.run_command("edit-table", &host.invocation(), None).unwrap();
        let model = say(&mut plugin, json!({ "op": "load" }));
        assert_eq!(
            (model["kind"].as_str(), model["file"].as_str(), model["new"].as_bool()),
            (Some("csv"), Some("users.csv"), Some(false))
        );
        assert_eq!((&model["header"], &model["rows"]), (&json!(["name", "words"]), &json!([["amy", "Hello; amy"]])));
        // A | is an ordinary character in a CSV file; the comment at its top is kept.
        let rows = json!([["amy", "Hello; amy"], ["bo", "a|b"]]);
        let applied = say(&mut plugin, json!({ "op": "apply", "header": ["name", "words"], "rows": rows }));
        assert_eq!(applied["op"], "applied", "{applied}");
        assert_eq!(on_disk("users.csv").as_deref(), Some("# the users\nname;words\namy;\"Hello; amy\"\nbo;a|b\n"));
        // A file that is not there: an empty grid, made on Apply.
        let arg = json!({ "path": file, "line": 5, "data": "new.csv" }).to_string();
        plugin.run_command("edit-table", &host.invocation(), Some(&arg)).unwrap();
        let model = say(&mut plugin, json!({ "op": "load" }));
        assert_eq!((model["new"].as_bool(), &model["header"], &model["rows"]), (Some(true), &json!([""]), &json!([])));
        assert!(model["notes"][0].as_str().unwrap().contains("Apply creates it"), "{model}");
        let applied = say(&mut plugin, json!({ "op": "apply", "header": ["id"], "rows": [["1"]] }));
        assert_eq!(applied["op"], "applied", "{applied}");
        assert_eq!(on_disk("new.csv").as_deref(), Some("id\n1\n"));
        // The step is no error any more, without a change of the specification: the IDE
        // asks for the problems of a file only when its text changes, so what is wrong
        // with a data file is published and said again when that file changes.
        assert!(!said(&host).iter().any(|m| m.contains("new.csv")), "{:?}", said(&host));
        assert_eq!(
            said(&host),
            ["Dynamic parameter <file:mail.txt> could not be resolved: File mail.txt doesn't exist"]
        );
        // Create mail.txt from Alt+Enter: the file is made and opened, the error goes.
        let create = offered(&mut plugin, 4).remove(0);
        plugin.resolve_code_action(&doc, create).unwrap();
        plugin.handle_events(&[], &host.invocation());
        assert_eq!(on_disk("mail.txt").as_deref(), Some(""));
        // (The IDE tells of the new file; a data file changed outside the IDE does the same.)
        let batch = openidea_plugin::FilesChanged { created: vec!["/project/mail.txt".into()], ..Default::default() };
        plugin.handle_events(&[Event::FilesChanged(batch)], &host.invocation());
        assert_eq!(said(&host), [""; 0]);
        assert_eq!(notes(&host)[1], (4, "0 lines".to_owned()));
        // The file changed under the open dialog: nothing is written over it.
        plugin.run_command("edit-table", &host.invocation(), Some(&arg)).unwrap();
        host.add_file("new.csv", "id\n2\n");
        let stale = say(&mut plugin, json!({ "op": "apply", "header": ["id"], "rows": [] }));
        assert_eq!(stale["op"], "refused");
        assert_eq!(on_disk("new.csv").as_deref(), Some("id\n2\n"));
    }

    /// Above a table: the line **Edit Table**, one click to the dialog, as Run and Debug stand
    /// above a scenario. Nothing is reported about a table (a note on it, tried first for a
    /// link in the popup of the pointer, made each table a row of Problems, and a link of
    /// its own there would have cost the file its "no problems" mark). The same action is
    /// in the list of Alt+Enter, and opens the dialog with the next event (a dialog is not
    /// opened from an action of the editor itself).
    #[test]
    fn a_table_carries_the_action_to_edit_it() {
        let (host, mut plugin) = project();
        let text = "# Shop\n\n|name|words|\n|-|-|\n|amy|Hello, amy|\n\n## Greets\n* Open \"home\" page\n";
        let file = "/project/specs/shop.spec";
        host.add_file("specs/shop.spec", text);
        let doc = document(file, text);
        assert!(!plugin.diagnostics(&doc).iter().any(|d| d.message.contains("Table")), "nothing reported");
        let lenses: Vec<lf::CodeLens> =
            plugin.code_lenses(&doc).into_iter().filter(|l| l.command == "edit-table").collect();
        assert_eq!(lenses.len(), 1, "{lenses:?}");
        assert_eq!((lenses[0].title.as_str(), lenses[0].range.start.line), ("Edit Table", 2));
        // Every table has the button in the gutter of its first line. The lens of the table
        // of a step says which step: the IDE draws a lens above the lines of a `*` list that
        // end just above it, so it stands above the first step of the scenario, and two
        // tables of a scenario both read "Edit Table" there.
        let under = "# Shop\n\n## Greets\n* Open \"home\" page\n* Greet each of\n   |name|\n   |-|\n   |amy|\n";
        host.add_file("specs/under.spec", under);
        let step_table = document("/project/specs/under.spec", under);
        let named: Vec<String> = plugin
            .code_lenses(&step_table)
            .into_iter()
            .filter(|l| l.command == "edit-table")
            .map(|l| l.title)
            .collect();
        assert_eq!(named, ["Edit table of “Greet each of”"]);
        let button = |plugin: &mut Gauge, doc: &Document| -> Vec<(u32, String)> {
            let all = plugin.gutter_actions(doc);
            all.into_iter().filter(|a| a.command == "edit-table").map(|a| (a.line, a.tooltip)).collect()
        };
        assert_eq!(button(&mut plugin, &step_table), [(5, "Edit Table".to_owned())]);
        assert_eq!(button(&mut plugin, &doc), [(2, "Edit Table".to_owned())]);
        // The action is offered in the table only.
        let at = |line: u32| Range::new(Position::new(line, 1), Position::new(line, 1));
        let titles = |plugin: &mut Gauge, line: u32| -> Vec<String> {
            plugin.code_actions(&doc, at(line)).into_iter().map(|a| a.title).collect()
        };
        assert!(!titles(&mut plugin, 7).iter().any(|t| t == "Edit Table…"));
        let action = plugin.code_actions(&doc, at(3)).into_iter().find(|a| a.title == "Edit Table…").unwrap();
        let resolved = plugin.resolve_code_action(&doc, action).unwrap();
        assert!(resolved.edits.is_empty() && host.revealed_views().is_empty());
        plugin.handle_events(&[], &host.invocation());
        assert_eq!(host.revealed_views(), [TABLE_VIEW]);
        host.open_editor(file, "gauge", text, &[]);
        plugin.handle(TABLE_VIEW, ViewEvent::Message(r#"{"op":"load"}"#.into()), &host.invocation()).unwrap();
        assert_eq!(posted(&host, TABLE_VIEW)["rows"], json!([["amy", "Hello, amy"]]));
        // The click on the line above the table: the command with the line of the table,
        // wherever the caret is.
        host.open_editor(file, "gauge", text, &[(7, 2, 7, 2)]);
        plugin.table = None;
        plugin.run_command("edit-table", &host.invocation(), lenses[0].argument.as_deref()).unwrap();
        assert_eq!(plugin.table.as_ref().map(|(_, grid)| grid.start), Some(2));
    }

    #[test]
    fn the_form_of_a_run_configuration_reads_and_writes_its_arguments() {
        let (host, mut plugin) = project();
        let ask = |message: Value| ViewEvent::Message(message.to_string());
        // The form opens on a configuration: its arguments become fields.
        let args = ["run", "--simple-console", "--verbose", "--hide-suggestion", "--env", "ci", "-p", "--color"];
        plugin.handle(RUN_VIEW, ask(json!({ "op": "load", "id": "1", "args": args })), &host.invocation()).unwrap();
        let model = posted(&host, RUN_VIEW);
        assert_eq!(model["shape"], "run");
        assert_eq!(model["options"]["environments"], json!(["ci"]));
        assert_eq!(model["options"]["parallel"], true);
        // What the form has no field for is kept.
        assert_eq!(model["options"]["arguments"], "--color");
        // The user changes fields: the arguments of the configuration follow.
        let options = json!({ "environments": ["staging", "ci"], "tags": "smoke & !slow", "tableRows": "1-3",
            "parallel": true, "streams": 4, "strategy": "eager", "retries": 2, "sort": "random", "randomSeed": "7",
            "arguments": "--color 'a b'" });
        let save = json!({ "op": "save", "id": "2", "args": args, "options": options });
        plugin.handle(RUN_VIEW, ask(save), &host.invocation()).unwrap();
        let model = posted(&host, RUN_VIEW);
        assert_eq!(
            model["command"],
            "gauge run --simple-console --verbose --hide-suggestion --env staging,ci --tags 'smoke & !slow' \
             --table-rows 1-3 --parallel -n 4 --strategy=eager --max-retries-count 2 --sort=random --random-seed 7 \
             --color 'a b'"
        );
        assert_eq!(model["args"][4], "--env");
        assert_eq!(model["args"].as_array().unwrap().last().unwrap(), "a b");
        // Read again from those arguments, the form shows the same.
        let again = json!({ "op": "load", "id": "3", "args": model["args"] });
        plugin.handle(RUN_VIEW, ask(again), &host.invocation()).unwrap();
        let read = posted(&host, RUN_VIEW);
        assert_eq!(read["options"]["tags"], "smoke & !slow");
        assert_eq!(read["options"]["sort"], "random");
        assert_eq!(read["options"]["arguments"], "--color 'a b'");
        // `gauge run --failed` takes no other option: nothing to change there.
        let failed =
            json!({ "op": "save", "id": "4", "args": ["run", "--failed", "--simple-console"], "options": options });
        plugin.handle(RUN_VIEW, ask(failed), &host.invocation()).unwrap();
        let model = posted(&host, RUN_VIEW);
        assert_eq!(model["shape"], "failed");
        assert_eq!(model["args"], json!(["run", "--failed", "--simple-console"]));
    }

    #[test]
    fn what_a_run_asks_for_comes_after_the_configuration() {
        let (host, mut plugin) = project();
        let ask = |text: &str| ViewEvent::Message(text.to_owned());
        let row = r#"{"op":"run","line":7,"rows":"2","file":"/project/specs/login.spec"}"#;
        plugin.handle(PREVIEW_VIEW, ask(row), &host.invocation()).unwrap();
        plugin.run_command("run-failed", &host.invocation(), None).unwrap();
        let runs = host.configuration_runs();
        let line = |i: usize| runs[i].2.join(" ");
        assert!(line(0).contains("--table-rows 2 specs/login.spec"), "{}", line(0));
        // `gauge run --failed` takes no other option.
        assert_eq!(line(1), "");
    }

    #[test]
    fn runs_the_scenario_under_the_caret() {
        let (host, mut plugin) = project();
        let argument = features::place_argument("/project/specs/login.spec", 7);
        plugin.run_command("run-at", &host.invocation(), Some(&argument)).unwrap();
        plugin.run_command("run-file", &host.invocation(), Some("/project/specs/login.spec")).unwrap();
        plugin.run_command("run-failed", &host.invocation(), None).unwrap();
        plugin.run_command("debug-at", &host.invocation(), Some(&argument)).unwrap();
        let runs = host.configuration_runs();
        let shown: Vec<(String, Vec<String>, bool)> = runs.iter().map(|r| (r.1.clone(), r.2.clone(), r.3)).collect();
        assert_eq!(shown[0], ("gauge.run".to_owned(), vec!["specs/login.spec:7".to_owned()], false));
        // A file has a configuration of its own (the tab of the run is named after the file);
        // a scenario of it is run by the shared one.
        assert_eq!(shown[1], (run::target_id("", "specs/login.spec"), vec![], false));
        let own = run::configurations(&mut plugin.workspace, "/project");
        let own = own.iter().find(|c| c.launch.config.id == shown[1].0).expect("declared to the IDE");
        assert_eq!(own.launch.config.name, "Gauge: login.spec");
        assert_eq!(own.launch.config.args.last().map(String::as_str), Some("specs/login.spec"));
        let folder = run::configurations(&mut plugin.workspace, "/project");
        assert!(
            folder
                .iter()
                .any(|c| c.launch.config.name == "Gauge: specs" && c.launch.config.args.last().unwrap() == "specs")
        );
        assert_eq!(shown[2], ("gauge.failed".to_owned(), vec![], false));
        assert_eq!(shown[3], ("gauge.debug".to_owned(), vec!["specs/login.spec:7".to_owned()], false));
        assert!(host.notifications().iter().any(|n| format!("{n:?}").contains("5005")));
    }

    /// A project with a tag for each scenario: the editor is not sent all of them, the log
    /// of a run of one file is read with that file, and a concept's lens counts its files.
    #[test]
    fn a_large_project_answers_with_a_part_of_what_it_knows() {
        let (host, mut plugin) = project();
        for n in 0..1200 {
            let text = format!("# Bill {n}\ntags: team-{}\n\n## Pay {n}\ntags: TC-{n:04}\n* Sign in as \"a\"\n", n % 4);
            host.add_file(&format!("specs/module-{}/TC_{n:05}.spec", n % 4), &text);
        }
        host.add_file("specs/sign.cpt", "# Sign in as <name>\n* Open the shop\n");
        plugin.workspace = Workspace::default();
        let text = "# Bill\ntags: TC-11\n\n## Pay\n* Open the shop\n";
        let doc = Document {
            path: "/project/specs/new.spec".into(),
            text: text.into(),
            language: "gauge".into(),
            version: 1,
        };
        plugin.settle(&doc.path);
        let list = plugin.completion_list(&doc, Position::new(1, 11), None);
        let labels: Vec<&str> = list.items.iter().map(|i| i.label.as_str()).collect();
        assert_eq!(labels.len(), 100, "TC-1100 to TC-1199: {}", labels.len());
        assert!(labels.iter().all(|l| l.starts_with("TC-11")));
        // With nothing typed: the first of them, and the IDE is told there are more.
        let empty = Document { text: text.replace("TC-11", ""), ..doc.clone() };
        let list = plugin.completion_list(&empty, Position::new(1, 6), None);
        assert!(list.incomplete && list.items.len() <= 500, "{}", list.items.len());

        let gauge = &*plugin.workspace.locate("/project/manifest.json").unwrap().gauge;
        assert!(gauge.specs().all(|(_, spec)| spec.steps.is_empty()), "no step of a specification is kept");
        // The box for a tag expression names a few tags, not the thousand of the project.
        let prompt = Gauge::tags_prompt(gauge);
        assert_eq!(prompt.split(", ").count(), TAGS_PROMPTED, "{prompt}");
        let one = run::catalog(gauge, &["specs/module-1/TC_00001.spec:4".to_owned()]);
        assert_eq!(one.specs.len(), 1);
        assert_eq!(run::catalog(gauge, &["specs/module-1".to_owned()]).specs.len(), 300);
        assert_eq!(run::catalog(gauge, &[]).specs.len(), 1202);
        // 4 folders and specs/, then specifications up to the limit.
        let targets = run::targets(gauge);
        assert_eq!(targets.len(), 400);
        assert_eq!(targets[0].0, "specs");
        assert!(targets.iter().any(|(rel, _)| rel == "specs/module-3"), "every folder");
        assert!(targets.iter().any(|(rel, _)| rel == "specs/module-0/TC_00000.spec"));
    }

    /// The same project at every size the plugin changes its ways at (the catalog kept in
    /// storage or in files, the tree whole or folder by folder, scenarios kept or read when
    /// asked for, the list of files in one answer or in parts): the answers are the same.
    fn answers_at_size(specs: usize) {
        let (host, mut plugin) = project();
        let text = |n: usize| {
            format!(
                "# Bill {n}\ntags: team-{}\n\n## Pay {n}\ntags: TC-{n}\n* Sign in as \"a\"\n* Open \"home\" page\n\n## Refund {n}\n* Sign in as \"b\"\n",
                n % 4
            )
        };
        for n in 0..specs {
            host.add_file(&format!("specs/module-{}/TC_{n:05}.spec", n % 4), &text(n));
        }
        host.add_file("specs/sign.cpt", "# Sign in as <name>\n* Open \"login\" page\n");
        plugin.workspace = Workspace::default();
        let last = specs - 1;
        let rel = format!("specs/module-{}/TC_{last:05}.spec", last % 4);
        let path = format!("/project/{rel}");
        // The last specification, with a step nothing implements.
        let mine = format!("{}* Nobody wrote this\n", text(last));
        host.add_file(&rel, &mine);
        let doc = document(&path, &mine);
        plugin.settle(&doc.path);
        let at = format!("{specs} specifications");

        // The editor: the one problem, the concept behind a step, its usages counted.
        let problems = shown(&mut plugin, &host, &doc);
        assert_eq!(problems.len(), 1, "{at}: {problems:?}");
        assert_eq!(problems[0].range.start.line, 10, "{at}");
        let found = plugin.definition(&doc, Position::new(5, 6));
        assert!(found.iter().any(|l| l.path.ends_with("specs/sign.cpt")), "{at}: {found:?}");
        let gauge = plugin.workspace.locate("/project/manifest.json").unwrap().gauge;
        assert!(gauge.is_complete(), "{at}");
        // The steps of the specifications are not in the catalog, at any size; what the
        // concept uses is.
        assert!(gauge.specs().all(|(_, spec)| spec.steps.is_empty()), "{at}");
        assert_eq!(gauge.usage_count("Sign in as {}"), 0, "{at}");
        assert_eq!(gauge.files_using("Open {} page"), ["specs/sign.cpt"], "{at}");

        // The run: the scenarios of the file and their lines, the whole project counted.
        let one = run::catalog(&gauge, &[rel.clone()]);
        assert_eq!(one.specs.len(), 1, "{at}");
        let scenarios = one.specs[0].scenarios.clone().unwrap_or_else(|| (one.read.unwrap())(&path));
        assert_eq!(scenarios, [(format!("Pay {last}"), 3), (format!("Refund {last}"), 8)], "{at}");
        assert_eq!(run::catalog(&gauge, &[]).specs.len(), specs + 1, "{at}");
        drop(gauge);

        // The tool window: every specification counted, the last one reached with its scenarios.
        let tree = |plugin: &mut Gauge| loop {
            let view = plugin.render(SPECS_VIEW, None, &host.invocation()).unwrap();
            if !view.status.as_deref().unwrap_or_default().contains("reading") {
                let Body::Tree(items) = view.body else { panic!("a tree") };
                break (items, view.status.unwrap());
            }
        };
        let (mut items, status) = tree(&mut plugin);
        let counted = format!("{} specifications, {} scenarios", specs + 1, specs * 2 + 2);
        assert!(status.starts_with(&counted), "{at}: {status}");
        for label in [format!("module-{}", last % 4), format!("Bill {last}")] {
            let item = items.iter().find(|i| i.label.starts_with(&label)).unwrap_or_else(|| panic!("{at}: {label}"));
            if item.expandable && !item.expanded {
                let key = item.key.clone();
                plugin.handle(SPECS_VIEW, ViewEvent::Expand(key), &host.invocation()).unwrap();
                items = tree(&mut plugin).0;
            }
        }
        let spec = items.iter().find(|i| i.label.starts_with(&format!("Bill {last}"))).unwrap().key.clone();
        let under: Vec<&str> =
            items.iter().filter(|i| i.parent.as_deref() == Some(spec.as_str())).map(|i| i.label.as_str()).collect();
        assert_eq!(under, [format!("Pay {last}"), format!("Refund {last}")], "{at}");

        // The mind map: what it draws has its scenarios and tags, what it leaves out is counted.
        let map = plugin.mindmap_model(&host.invocation()).unwrap();
        let drawn = map["projects"][0]["specs"].as_array().unwrap();
        assert_eq!(drawn.len(), (specs + 1).min(MINDMAP_SPECS), "{at}");
        assert_eq!(map["left"], (specs + 1).saturating_sub(MINDMAP_SPECS), "{at}");
        assert!(drawn.iter().all(|s| s["scenarios"].as_array().unwrap().len() == 2), "{at}");
        assert!(
            drawn.iter().filter(|s| s["name"] != "Login").all(|s| s["tags"][0].as_str().unwrap().starts_with("team-")),
            "{at}"
        );

        // The tools of an assistant.
        let listed = plugin.call("gauge_list_specs", "{}", &host.invocation()).unwrap();
        assert!(listed.contains("\"name\": \"Login\""), "{at}");

        // Typing: a scenario more in the last file is counted at once, and found by a run.
        let more = format!("{mine}\n## Cancel {last}\n* Sign in as \"c\"\n");
        let doc = document(&path, &more);
        assert_eq!(shown(&mut plugin, &host, &doc).len(), 1, "{at}");
        let (_, status) = tree(&mut plugin);
        let counted = format!("{} specifications, {} scenarios", specs + 1, specs * 2 + 3);
        assert!(status.starts_with(&counted), "{at}: {status}");
    }

    #[test]
    fn answers_the_same_in_a_small_project() {
        for specs in [1, 3, 40] {
            answers_at_size(specs);
        }
    }

    #[test]
    fn answers_the_same_around_a_thousand_files() {
        // The catalog moves from the IDE's storage into files of its own; the list of files
        // is asked for again before a runner is started.
        for specs in [990, 999, 1005] {
            answers_at_size(specs);
        }
    }

    #[test]
    fn answers_the_same_around_two_thousand_specifications() {
        // The tool window goes from the whole tree to folder by folder.
        for specs in [1997, 2003] {
            answers_at_size(specs);
        }
    }

    #[test]
    fn answers_the_same_around_three_thousand_specifications() {
        // The scenarios of a specification are kept up to here, and read when asked for after;
        // the mind map draws this many.
        for specs in [2995, 3004, 3600] {
            answers_at_size(specs);
        }
    }

    /// A project too large for Gauge's daemon (more than 10,000 files) had no step of its
    /// Maven dependencies read: neither the daemon nor the build was started, whatever was
    /// reloaded or restarted. The build tool is started for it, Gauge is not, and a build
    /// that cannot be started is told once.
    #[test]
    fn the_libraries_of_a_project_too_large_for_the_daemon_are_still_read() {
        let large = |granted: &[&str]| {
            let host = MockHost::install().with_capabilities(granted);
            host.add_file("manifest.json", "{\"Language\": \"java\"}");
            host.add_file("env/default/default.properties", "gauge_reports_dir = reports\n");
            host.add_file("pom.xml", "<project><artifactId>shop</artifactId></project>");
            host.add_file("src/A.java", JAVA);
            // (Fewer than the IDE gives for one pattern of each kind: the list is whole at once.)
            for n in 0..ASK_FILES / 2 + 20 {
                host.add_file(&format!("specs/m{}/TC_{n:05}.spec", n % 7), "# Bill\n\n## Pay\n* Sign out\n");
                host.add_file(&format!("specs/c{}/C_{n:05}.cpt", n % 7), &format!("# Concept {n}\n* Sign out\n"));
            }
            let mut plugin = Gauge { asks_in_test: true, ..Gauge::default() };
            // (The project is listed in parts.)
            for _ in 0..40 {
                plugin.settle("/project/specs/m0/TC_00000.spec");
                plugin.advance("/project/specs/m0/TC_00000.spec", EVENT_SLICE);
            }
            let size = plugin.workspace.locate("/project/manifest.json").unwrap().gauge.size();
            assert!(size > ASK_FILES, "{size}");
            (host, plugin)
        };
        let base = ["project.read", "editor.read", "storage", "events", "process:gauge"];

        // With Maven allowed: the build runs for the libraries.
        let (_host, mut plugin) = large(&[&base[..], &["process:mvn"]].concat());
        plugin.ask_runners(0);
        assert!(plugin.asking.contains_key("/project"), "the build for the libraries is not started");
        assert!(!plugin.workspace.locate("/project/manifest.json").unwrap().gauge.runner_asked);

        // Without it: said once, with what to do; Gauge's daemon is not started.
        let (host, mut plugin) = large(&base);
        for _ in 0..3 {
            plugin.ask_runners(0);
        }
        assert!(plugin.asking.is_empty());
        assert!(plugin.workspace.locate("/project/manifest.json").unwrap().gauge.runner_asked);
        let told: Vec<String> = host.notifications().into_iter().map(|n| n.body).collect();
        assert_eq!(told.len(), 1, "{told:?}");
        assert!(told[0].contains("could not be prepared") && told[0].contains("process:mvn"), "{told:?}");
        assert!(!told[0].contains("daemon"), "{told:?}");
        // With a button for what to do next (the text ended in the name of a command).
        let buttons: Vec<(String, String)> = host
            .notifications_with_actions()
            .into_iter()
            .flat_map(|n| n.actions)
            .map(|a| (a.label, a.command))
            .collect();
        assert_eq!(buttons, [("Try again".to_owned(), "reload-steps".to_owned())]);
    }

    /// Reported: a dependency added to the build brought no step. Only the build file of
    /// the Gauge project itself started another round: not a parent pom, another module's
    /// pom or the settings of a Gradle build, and not the IDE's own reload of the build.
    #[test]
    fn dependencies_are_read_again_when_any_build_file_changes_or_the_ide_reloads_the_build() {
        let host = MockHost::install().with_capabilities(&["project.read", "editor.read", "storage", "events"]);
        host.add_file("pom.xml", "<project><artifactId>parent</artifactId></project>");
        host.add_file("tests/pom.xml", "<project><artifactId>tests</artifactId></project>");
        host.add_file("tests/manifest.json", "{\"Language\": \"java\"}");
        host.add_file("tests/specs/a.spec", "# A\n\n## B\n* Sign out\n");
        host.add_file("tests/src/test/java/A.java", JAVA);
        let fresh = || {
            let mut plugin = Gauge { asks_in_test: true, ..Gauge::default() };
            plugin.settle("/project/tests/specs/a.spec");
            plugin.libraries_read.insert("/project/tests".into());
            // The runner was asked a minute ago.
            plugin.asked.insert("/project/tests".into(), (Instant::now() - Duration::from_secs(60), None));
            plugin
        };
        let changed = |path: &str| {
            Event::FilesChanged(openidea_plugin::FilesChanged { modified: vec![path.to_owned()], ..Default::default() })
        };
        let action = |id: &str| {
            Event::ActionPerformed(openidea_plugin::ActionPerformed {
                action: id.into(),
                title: String::new(),
                source: openidea_plugin::ActionSource::Keyboard,
                shortcut: None,
            })
        };
        // The IDE is asked to tell of build files at all, as of step files.
        let _ = fresh();
        let asked = &host.path_subscriptions()["files-changed"];
        for name in ["pom.xml", "*.gradle", "*.gradle.kts", "gradle.properties", "*.versions.toml"] {
            assert!(asked.contains(&format!("**/{name}")), "{name} is not asked for: {asked:?}");
        }
        let again = [
            Event::FileSaved("/project/pom.xml".into()),
            changed("/project/build.gradle"),
            changed("/project/gradle/libs.versions.toml"),
            changed("/project/pom.xml"),
            changed("/project/tests/pom.xml"),
            changed("/project/other/pom.xml"),
            changed("/project/settings.gradle.kts"),
            action("maven.reload"),
            action("gradle.reload"),
        ];
        for event in again {
            let mut plugin = fresh();
            plugin.handle_events(std::slice::from_ref(&event), &host.invocation());
            let round = |plugin: &Gauge| plugin.asking.contains_key("/project/tests") || plugin.asked["/project/tests"].0.elapsed() < Duration::from_secs(30);
            assert!(round(&plugin), "{event:?}: the build is not run again");
        }
        // What a build writes, and what has nothing to do with the dependencies, does not.
        for event in [changed("/project/tests/target/classes/META-INF/maven/t/tests/pom.xml"), changed("/project/notes.txt"), action("maven.collapseAll")] {
            let mut plugin = fresh();
            plugin.handle_events(std::slice::from_ref(&event), &host.invocation());
            assert!(plugin.asked["/project/tests"].0.elapsed() > Duration::from_secs(30), "{event:?}");
            assert!(plugin.asking.is_empty(), "{event:?}");
        }
    }

    /// Reported: a dependency added to the build left its step "not implemented" in the
    /// open specification. The problem had been answered to the editor, and an answer
    /// stays until the file is edited; it is published now, and said again when the steps
    /// of the project change.
    #[test]
    fn a_step_a_dependency_brings_loses_its_problem_without_an_edit() {
        let (host, mut plugin) = project();
        let doc = document("/project/specs/login.spec", SPEC);
        plugin.settle(&doc.path);
        let none = || Outcome::Answered(runner::Answer::default(), None);
        plugin.runner_said("/project".into(), none(), None, None);
        // Long after the start: the editor asks, the runner was asked before.
        assert_eq!(plugin.diagnostics(&doc), [], "the step nothing implements is not answered");
        let published = |host: &MockHost| host.diagnostics().get(&doc.path).cloned().unwrap_or_default();
        assert_eq!(published(&host).len(), 1);
        assert_eq!(published(&host)[0].range.start.line, 7, "* Missing step");
        // A dependency brings the step: nothing is typed, the editor does not ask again.
        let with = runner::Answer { steps: vec!["Missing step".into()], diagnosed: true, ..Default::default() };
        plugin.runner_said("/project".into(), Outcome::Answered(with, None), None, None);
        assert_eq!(published(&host), [], "the step of the dependency is still a problem");
        // And taken out of the build again.
        plugin.runner_said("/project".into(), none(), None, None);
        assert_eq!(published(&host).len(), 1, "the step that went with the dependency is no problem");
    }

    /// The scope of a dependency does not limit where steps are read from.
    #[test]
    fn steps_are_read_from_dependencies_of_every_scope() {
        // As `mvn dependency:list` wrote it for a pom with these scopes (Maven 3.9).
        let list = "\nThe following files have been resolved:\n   com.thoughtworks.gauge:gauge-java:jar:1.0.5:test -- module gauge.java (auto)\n   test.gauge.openidea:shared-steps:jar:1.0.0:provided -- module shared.steps (auto)\n   org.slf4j:slf4j-api:jar:1.7.36:runtime -- module org.slf4j [auto]\n   t:sys-steps:jar:9:system -- module sys.steps (auto)\n   junit:junit:jar:4.13.2:compile (optional) -- module junit [auto]\n";
        let names: Vec<String> = runner::listed_jars(list).into_iter().map(|(_, name)| name).collect();
        assert_eq!(names, ["gauge-java-1.0.5.jar", "shared-steps-1.0.0.jar", "slf4j-api-1.7.36.jar", "sys-steps-9.jar", "junit-4.13.2.jar"]);
        // And the modules of the build, whatever scope or profile names them.
        let pom = "<project><artifactId>tests</artifactId><dependencies><dependency><artifactId>a</artifactId><scope>provided</scope></dependency><dependency><artifactId>b</artifactId><scope>system</scope><systemPath>x.jar</systemPath></dependency><dependency><artifactId>c</artifactId><scope>runtime</scope><optional>true</optional></dependency></dependencies><profiles><profile><id>p</id><dependencies><dependency><artifactId>d</artifactId><scope>test</scope></dependency></dependencies></profile></profiles></project>";
        assert_eq!(libs::pom_facts(pom).1, ["a", "b", "c", "d"]);
    }

    /// A file opened while the runner is asked has its step problems held back: a step not
    /// in the sources may be one of a library. They are shown when the runner answers,
    /// also when it has nothing the sources lack (they stayed hidden until the file was
    /// edited: seen in projects of 2,500 and 3,500 specifications, whose runner answers late).
    #[test]
    fn shows_the_problems_held_back_once_the_runner_answers_nothing_new() {
        for outcome in [Outcome::Answered(runner::Answer::default(), None), Outcome::Failed("no gauge".into())] {
            let (host, mut plugin) = project();
            plugin.runner_pending = true;
            let doc = document("/project/specs/login.spec", SPEC);
            plugin.settle(&doc.path);
            assert!(!plugin.workspace.locate(&doc.path).unwrap().gauge.runner_asked);
            assert_eq!(plugin.diagnostics(&doc), [], "held back while the runner is asked");
            assert!(host.diagnostics().get(&doc.path).is_none_or(|shown| shown.is_empty()));
            plugin.runner_said("/project".into(), outcome.clone(), None, None);
            let shown = host.diagnostics();
            let shown = shown.get(&doc.path).unwrap_or_else(|| panic!("{outcome:?}: nothing shown"));
            assert_eq!(shown.len(), 1, "{outcome:?}");
            assert_eq!(shown[0].range.start.line, 7, "* Missing step");
            // And the editor's own question has it from now on.
            plugin.runner_pending = false;
            assert_eq!(super::tests::shown(&mut plugin, &host, &doc).len(), 1);
        }
    }

    /// A file opened in the first moments of a large project, before the step implementations
    /// are read, has its step problems held back. They are shown as soon as the
    /// implementations are read, not only with the last specification (minutes later in a
    /// project of 20,000: the step nobody wrote stayed without its underline).
    #[test]
    fn shows_the_problems_of_a_file_once_the_implementations_are_read() {
        // (A project nothing is known of yet: no catalog of a session before.)
        let granted = ["project.read", "editor.read", "editor.write", "storage", "events", "process:gauge"];
        let host = MockHost::install().with_capabilities(&granted);
        host.add_file("manifest.json", "{\"Language\": \"java\"}");
        host.add_file("src/A.java", JAVA);
        host.add_file("specs/login.spec", SPEC);
        let mut plugin = Gauge::default();
        // More text than one piece of reading takes: three step files, then specifications.
        let filler = format!("// {}\n", "x".repeat(98)).repeat(4000);
        for name in ["B", "C", "D"] {
            host.add_file(&format!("src/{name}.java"), &format!("class {name} {{}}\n{filler}"));
        }
        let long = "* Open \"home\" page\n".repeat(20_000);
        for i in 0..4 {
            host.add_file(&format!("specs/big{i}.spec"), &format!("# Big {i}\n\n## One\n{long}"));
        }
        let doc = document("/project/specs/login.spec", SPEC);
        // The first piece of reading: one step file. The file is asked about then, and its
        // problems wait (as `diagnostics` leaves it when the implementations are not read).
        {
            let located = plugin.workspace.locate(&doc.path).unwrap();
            located.gauge.pump(&located.host, Instant::now());
            located.gauge.runner_asked = true;
            located.gauge.libraries_asked = true;
        }
        let state = |plugin: &mut Gauge| {
            let gauge = plugin.workspace.locate("/project/specs/login.spec").unwrap().gauge;
            (gauge.knows_definitions(), gauge.is_complete())
        };
        assert_eq!(state(&mut plugin), (false, false));
        plugin.asked.insert("/project".into(), (Instant::now(), None));
        plugin.libraries_read.insert("/project".into());
        plugin.stale.insert(doc.path.clone());
        // Events come; each reads a piece. With the implementations read, and specifications
        // still left to read, the step nobody wrote is shown.
        let mut shown = Vec::new();
        for _ in 0..40 {
            plugin.handle_events(&[Event::FileSaved("/project/other.txt".into())], &host.invocation());
            shown = host.diagnostics().get(&doc.path).cloned().unwrap_or_default();
            if !shown.is_empty() || state(&mut plugin).1 {
                break;
            }
        }
        assert_eq!(state(&mut plugin), (true, false), "the specifications are not all read");
        assert_eq!(shown.len(), 1, "{shown:?}");
        assert_eq!(shown[0].range.start.line, 7, "* Missing step");
        // Not shown a second time by the events that follow, until the project is read.
        plugin.handle_events(&[Event::FileSaved("/project/other.txt".into())], &host.invocation());
        assert_eq!(host.diagnostics().get(&doc.path).map(Vec::len), Some(1));
    }

    /// Gauge's daemon was started for a project of 100,000 specifications and took all
    /// the memory of the machine: above 10,000 files the runner is not asked.
    #[test]
    fn the_runner_of_a_very_large_project_is_not_asked() {
        assert!(Gauge::asks_runner(true, 4, "java"));
        assert!(Gauge::asks_runner(true, ASK_FILES, "java"));
        assert!(!Gauge::asks_runner(true, ASK_FILES + 1, "java"));
        assert!(!Gauge::asks_runner(true, 100_000, "python"));
        assert!(!Gauge::asks_runner(false, 4, "java"), "the setting is off");
    }

    /// A file made after the IDE read the run configurations (or a project not read to its
    /// end then) has none of its own: running it failed with the IDE's "not found". The
    /// shared configuration runs it.
    #[test]
    fn a_file_without_a_run_configuration_of_its_own_is_run_by_the_shared_one() {
        let (host, mut plugin) = project();
        host.add_file("specs/new.spec", "# New\n\n## One\n* Open \"home\" page\n");
        plugin.workspace = Workspace::default();
        plugin.run_command("run-file", &host.invocation(), Some("/project/specs/new.spec")).unwrap();
        let runs = host.configuration_runs();
        let last = runs.last().unwrap();
        assert_eq!((last.1.as_str(), last.2.clone()), ("gauge.run", vec!["specs/new.spec".to_owned()]));
    }

    /// Right after installing into an open project the IDE has none of Gauge's run
    /// configurations: a run showed the IDE's internal error. It says what to do.
    #[test]
    fn a_run_the_ide_has_no_configuration_for_says_what_to_do() {
        let (host, mut plugin) = project();
        host.set_execution_configurations(Vec::new());
        let argument = features::place_argument("/project/specs/login.spec", 3);
        let error = plugin.run_command("run-at", &host.invocation(), Some(&argument)).unwrap_err().to_string();
        assert!(error.contains("Reopen the project") && !error.contains("gauge.run"), "{error}");
        let told = host.notifications();
        assert!(told.iter().any(|n| format!("{n:?}").contains("Reopen the project")), "{told:?}");
    }

    /// The first question of the editor in a large project does a bounded piece of reading
    /// (the IDE stopped the plugin at start and in a question that read or indexed it all),
    /// and the text of an editor is read for the catalog once, not with every question.
    #[test]
    fn a_question_of_the_editor_reads_a_piece_and_the_text_once() {
        let (host, mut plugin) = project();
        for n in 0..3600 {
            let text = format!("# Bill {n}\n\n## Pay {n}\n* Open \"home\" page\n");
            host.add_file(&format!("specs/module-{}/TC_{n:05}.spec", n % 4), &text);
        }
        plugin.workspace = Workspace::default();
        let doc = document("/project/specs/login.spec", SPEC);
        let clock = Instant::now();
        plugin.diagnostics(&doc);
        plugin.code_lenses(&doc);
        assert!(clock.elapsed() < Duration::from_millis(400), "{:?}", clock.elapsed());
        {
            let gauge = plugin.workspace.locate(&doc.path).unwrap().gauge;
            assert!(gauge.file_count() < 3600, "{} files read in the first question", gauge.file_count());
        }
        crate::project::NOTES.set(0);
        for _ in 0..5 {
            plugin.diagnostics(&doc);
            plugin.code_lenses(&doc);
            plugin.document_symbols(&doc);
        }
        assert!(crate::project::NOTES.get() <= 1, "read {} times", crate::project::NOTES.get());
        let changed = document(&doc.path, &format!("{SPEC}\n## More\n* Open \"x\" page\n"));
        plugin.diagnostics(&changed);
        plugin.diagnostics(&changed);
        assert!(crate::project::NOTES.get() <= 2);
        // Read to the end where there is time for it, the whole project is there.
        plugin.settle(&doc.path);
        assert!(plugin.workspace.locate(&doc.path).unwrap().gauge.file_count() > 3600);
    }

    #[test]
    fn shows_a_large_project_folder_by_folder() {
        let (host, mut plugin) = project();
        for n in 0..LAZY_TREE + 40 {
            let text = format!("# Bill {n}\n\n## Pay {n}\n* Open the shop\n\n## Refund {n}\n* Open the shop\n");
            host.add_file(&format!("specs/module-{}/TC_{n:05}.spec", n % 4), &text);
        }
        plugin.workspace = Workspace::default();
        let tree = |plugin: &mut Gauge| loop {
            let view = plugin.render(SPECS_VIEW, None, &host.invocation()).unwrap();
            if !view.status.as_deref().unwrap_or_default().contains("reading") {
                let Body::Tree(items) = view.body else { panic!("a tree") };
                break (items, view.status.unwrap());
            }
        };
        // Every specification is counted, and none of the folders' is sent.
        let (items, status) = tree(&mut plugin);
        assert!(status.starts_with(&format!("{} specifications", LAZY_TREE + 41)), "{status}");
        let module = items.iter().find(|i| i.label == "module-1").expect("the folder").clone();
        assert!(module.expandable && !module.expanded);
        assert!(items.len() < 20, "{} items", items.len());
        // Opened, a folder shows its specifications, and a specification its scenarios.
        plugin.handle(SPECS_VIEW, ViewEvent::Expand(module.key.clone()), &host.invocation()).unwrap();
        let (items, _) = tree(&mut plugin);
        let inside: Vec<&TreeItem> =
            items.iter().filter(|i| i.parent.as_deref() == Some(module.key.as_str())).collect();
        assert_eq!(inside.len(), (LAZY_TREE + 40) / 4);
        assert!(items.iter().find(|i| i.key == module.key).unwrap().expanded);
        assert!(!items.iter().any(|i| i.label.starts_with("Pay ")));
        let spec = inside[0].key.clone();
        plugin.handle(SPECS_VIEW, ViewEvent::Expand(spec.clone()), &host.invocation()).unwrap();
        let (items, _) = tree(&mut plugin);
        assert_eq!(items.iter().filter(|i| i.parent.as_deref() == Some(spec.as_str())).count(), 2);
        // Closed again, it is sent without them.
        plugin.handle(SPECS_VIEW, ViewEvent::Collapse(module.key.clone()), &host.invocation()).unwrap();
        let (items, _) = tree(&mut plugin);
        assert!(items.len() < 20);
    }

    /// What drawing the tool window takes in a large project:
    /// `cargo test --release --lib time_of_the_tree -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn time_of_the_tree() {
        let (host, mut plugin) = project();
        for n in 0..20_000 {
            let mut text = format!("# Bill {n}\ntags: team-{}\n\n", n % 40);
            for s in 0..10 {
                text.push_str(&format!("## Case {s} of bill {n}\ntags: TC-{}\n* Open the shop\n\n", n * 10 + s));
            }
            host.add_file(&format!("specs/module-{:02}/TC_{n:05}.spec", n % 50), &text);
        }
        let seventh = {
            let mut text = "# Bill 7\ntags: team-7\n\n".to_owned();
            for s in 0..10 {
                text.push_str(&format!("## Case {s} of bill 7\ntags: TC-{}\n* Open the shop\n\n", 70 + s));
            }
            text
        };
        plugin.workspace = Workspace::default();
        loop {
            let view = plugin.render(SPECS_VIEW, None, &host.invocation()).unwrap();
            if !view.status.as_deref().unwrap_or_default().contains("reading") {
                break;
            }
        }
        let clock = Instant::now();
        for _ in 0..10 {
            plugin.render(SPECS_VIEW, None, &host.invocation()).unwrap();
        }
        println!("tree of 20000, folders closed: {:?} each", clock.elapsed() / 10);
        let doc = Document {
            path: "/project/specs/module-07/TC_00007.spec".into(),
            text: seventh,
            language: "gauge".into(),
            version: 1,
        };
        {
            let clock = Instant::now();
            for _ in 0..100 {
                plugin.workspace.locate(&doc.path).unwrap();
            }
            println!("locate: {:?}", clock.elapsed() / 100);
            let located = plugin.workspace.locate(&doc.path).unwrap();
            let clock = Instant::now();
            for _ in 0..100 {
                located.gauge.pump(&located.host, Instant::now() + Duration::from_millis(20));
            }
            println!("pump: {:?}", clock.elapsed() / 100);
            let clock = Instant::now();
            for _ in 0..100 {
                located.gauge.note_text(&located.rel, &doc.text);
            }
            println!("note_text: {:?}", clock.elapsed() / 100);
            let clock = Instant::now();
            for _ in 0..100 {
                drop(located.gauge.files(&located.host));
            }
            println!("files: {:?}", clock.elapsed() / 100);
        }
        // A long file: 400 scenarios of 8 steps, and a concept file of 300 concepts.
        let mut long = "# Long\n\n".to_owned();
        for s in 0..400 {
            long.push_str(&format!("## Case {s}\ntags: TC-{s}\n"));
            for step in 0..8 {
                long.push_str(&format!("* Pay \"{step}\" with <card> and \"{s}\"\n"));
            }
            long.push('\n');
        }
        let long = Document { path: "/project/specs/long.spec".into(), text: long, ..doc.clone() };
        let mut cpt = String::new();
        for c in 0..300 {
            cpt.push_str(&format!("# Concept {c} with <a>\n* Open the shop\n* Step {c} of the shop\n\n"));
        }
        let cpt = Document { path: "/project/specs/many.cpt".into(), text: cpt, ..doc.clone() };
        for (which, doc) in [("a specification", &doc), ("3,600 steps", &long), ("300 concepts", &cpt)] {
            for (name, run) in [
                (
                    "diagnostics",
                    &(|p: &mut Gauge, d: &Document| drop(p.diagnostics(d))) as &dyn Fn(&mut Gauge, &Document),
                ),
                ("code lenses", &|p, d| drop(p.code_lenses(d))),
                ("completion", &|p, d| drop(p.completion_list(d, Position { line: 6, character: 3 }, None))),
                ("line markers", &|p, d| drop(p.line_markers(d))),
                ("folding", &|p, d| drop(lf::LanguageFeatures::folding(p, d))),
                ("symbols", &|p, d| drop(p.document_symbols(d))),
                ("links", &|p, d| drop(p.document_links(d))),
                ("gutter", &|p, d| drop(p.gutter_actions(d))),
                ("highlights", &|p, d| drop(p.document_highlights(d, Position { line: 6, character: 3 }))),
                ("hover", &|p, d| drop(p.hover(d, Position { line: 6, character: 3 }))),
                ("definition", &|p, d| drop(p.definition(d, Position { line: 6, character: 3 }))),
            ] {
                let clock = Instant::now();
                run(&mut plugin, doc);
                let first = clock.elapsed();
                let clock = Instant::now();
                run(&mut plugin, doc);
                println!("{which}: {name} {first:?}, again {:?}", clock.elapsed());
            }
        }
    }

    /// The preview shows how each scenario ended in its last run, what the failed one said,
    /// which one runs now, and where the caret of the code is. (A run started from the
    /// preview showed nothing in it; the preview beside the code did not go with the caret.)
    #[test]
    fn the_preview_shows_the_last_run_and_goes_with_the_caret() {
        let (host, mut plugin) = project();
        // (The plugin gives the IDE no rule that colours the log: the colours of a run are
        // the ones the program prints, and no others.)
        plugin.activate(&Context::default()).unwrap();
        assert!(host.console_rules().is_empty());
        host.open_editor("/project/specs/login.spec", "gauge", SPEC, &[(7, 2, 7, 2)]);
        let load = |plugin: &mut Gauge| {
            let ask = json!({ "op": "load", "id": "p:1" }).to_string();
            plugin.handle(PANEL_VIEW, ViewEvent::Message(ask), &host.invocation()).unwrap();
            posted(&host, PANEL_VIEW)
        };
        let model = load(&mut plugin);
        assert_eq!(model["caret"], 7);
        let of = |model: &Value, i: usize| {
            let s = &model["scenarios"][i];
            (s["ended"].clone(), s["running"].clone(), s["failure"].as_str().map(str::to_owned))
        };
        assert_eq!(of(&model, 0), (Value::Null, json!(false), None));
        // A run, as Gauge prints it: while the second scenario runs…
        let config = run::config_id(run::RUN, "");
        TestResults::parse(&mut plugin, &config, "# Login\n  ## Good\n      * Open \"home\" page\n  ## Bad\n");
        let model = posted(&host, PANEL_VIEW);
        assert_eq!(model["op"], "changed", "the page is told to ask again");
        let model = load(&mut plugin);
        assert_eq!(of(&model, 0), (json!(true), json!(false), None));
        assert_eq!(of(&model, 1), (Value::Null, json!(true), None));
        // …and when it has failed.
        let rest = "      * Missing step\n        \n        Failed Step: Missing step\n        \
                    Specification: specs/login.spec:8\n        Error Message: boom\n        Stacktrace: \n        boom\n\n\
                    Specifications:\t1 executed\t0 passed\t1 failed\t0 skipped\n";
        // While the run prints, the plugin keeps its calls short (the IDE waits 50 ms for
        // what it makes of a piece of the log, and gave the whole run up: "No tests").
        assert!(run_is_live());
        assert_eq!(slice(300), EVENT_SLICE, "what a view may take to read on");
        let told = TestResults::parse(&mut plugin, &config, rest);
        // The IDE is told the failure once: its message, which it shows after the output of
        // the test. (The report of the failed step was output as well: shown twice.) No
        // colour is added: the text is as Gauge printed it.
        let message = told.iter().find_map(|e| if let PluginTestEvent::Failed(f) = e { Some(f.message.clone()) } else { None });
        let message = message.expect("the failure");
        assert!(message.starts_with("boom\n") && !message.contains('\u{1b}'), "{message:?}");
        let output = |e: &PluginTestEvent| if let PluginTestEvent::Output(o) = e { Some(o.text.clone()) } else { None };
        assert_eq!(told.iter().filter_map(output).collect::<Vec<_>>(), ["* Missing step"]);
        let model = load(&mut plugin);
        let (ended, running, failure) = of(&model, 1);
        assert_eq!((ended, running), (json!(false), json!(false)));
        let failure = failure.expect("what the scenario said");
        assert!(failure.contains("boom") && failure.contains("Missing step"), "{failure}");
        // Run pressed in the preview: the scenario says it runs at once (Gauge takes seconds
        // to start, and prints a short scenario only when it has ended); the other does not.
        let run = json!({ "op": "run", "line": 6, "file": "/project/specs/login.spec" }).to_string();
        plugin.handle(PANEL_VIEW, ViewEvent::Message(run), &host.invocation()).unwrap();
        assert_eq!(posted(&host, PANEL_VIEW)["op"], "changed");
        let model = load(&mut plugin);
        assert_eq!((of(&model, 0).1, of(&model, 1).1), (json!(false), json!(true)));
        // The run ends, whatever it printed: nothing runs any more; how it ended before stays.
        let exited = json!({ "id": "1", "config": config, "status": 1, "killed": false }).to_string();
        plugin.handle_events(&[Event::Other { kind: "run-exited".into(), data: exited }], &host.invocation());
        let model = load(&mut plugin);
        assert_eq!(of(&model, 1).0, json!(false));
        assert_eq!((of(&model, 0).1, of(&model, 1).1), (json!(false), json!(false)));
        // The caret moves in the code: the page is told where, and nothing else is read.
        let moved = json!({ "path": "/project/specs/login.spec", "line": 3, "col": 0, "settled": true }).to_string();
        plugin.handle_events(&[Event::Other { kind: "caret-moved".into(), data: moved }], &host.invocation());
        assert_eq!(posted(&host, PANEL_VIEW), json!({ "op": "caret", "path": "/project/specs/login.spec", "line": 3 }));
    }


    /// The tree of the tool window showed nothing of a run: which specification failed was
    /// read in another window. Each scenario and specification shows how it last ended, and
    /// the buttons above the tree have each their own picture.
    #[test]
    fn the_tree_shows_how_the_last_run_ended() {
        let (host, mut plugin) = project();
        let tree = |plugin: &mut Gauge| -> (Vec<(String, String, String)>, String) {
            let view = plugin.render(SPECS_VIEW, None, &host.invocation()).unwrap();
            let Body::Tree(items) = view.body else { panic!("a tree") };
            let line = |i: TreeItem| (i.label, i.icon.unwrap_or_default(), i.detail.unwrap_or_default());
            (items.into_iter().skip(1).map(line).collect(), view.status.unwrap_or_default())
        };
        let row = |label: &str, icon: &str, detail: &str| (label.to_owned(), icon.to_owned(), detail.to_owned());
        let (before, status) = tree(&mut plugin);
        assert_eq!(before, [row("Login", SPEC_ICON, ""), row("Good", "run", ""), row("Bad", "run", "")]);
        assert_eq!(status, "1 specifications, 2 scenarios");
        // A run, as Gauge prints it.
        let log = "# Login\n  ## Good\n      * Open \"home\" page\n  ## Bad\n      * Missing step\n        \n        \
                   Failed Step: Missing step\n        Specification: specs/login.spec:8\n        \
                   Error Message: boom\n        Stacktrace: \n        boom\n\n\
                   Specifications:\t1 executed\t0 passed\t1 failed\t0 skipped\n";
        let config = run::config_id(run::RUN, "");
        TestResults::parse(&mut plugin, &config, log);
        let (after, status) = tree(&mut plugin);
        assert_eq!(
            after,
            [row("Login", "test-failed", "1 failed"), row("Good", "test-passed", ""), row("Bad", "test-failed", "")]
        );
        assert_eq!(status, "1 specifications, 2 scenarios — last run: 1 failed, 1 passed");
        // The buttons: no picture twice.
        let view = plugin.render(SPECS_VIEW, None, &host.invocation()).unwrap();
        let icons: BTreeSet<String> = view.toolbar.iter().filter_map(|b| b.icon.clone()).collect();
        assert_eq!(icons.len(), view.toolbar.len(), "{:?}", view.toolbar);
    }

    #[test]
    fn shows_the_specifications() {
        let (host, mut plugin) = project();
        let view = plugin.render(SPECS_VIEW, None, &host.invocation()).unwrap();
        let Body::Tree(items) = view.body else { panic!("a tree") };
        let labels: Vec<&str> = items.iter().map(|i| i.label.as_str()).collect();
        // The folder, the specification, its scenarios. The file name is not said again
        // beside a heading that says the same ("Login  login.spec" was cut to
        // "Login  login.sp…" in a narrow window).
        assert_eq!(labels, ["specs", "Login", "Good", "Bad"]);
        assert_eq!((items[1].detail.as_deref(), items[1].parent.as_deref()), (None, Some("dir:/project/specs")));
        assert!(same_words("Member discount", "member_discount.spec") && !same_words("Sign in", "login.spec"));
        assert_eq!(items[3].key, "scenario:/project/specs/login.spec:6");
        assert_eq!(view.status.as_deref(), Some("1 specifications, 2 scenarios"));
        plugin.handle(SPECS_VIEW, ViewEvent::Activate(items[3].key.clone()), &host.invocation()).unwrap();
        assert_eq!(host.opened_locations().len(), 1);
        plugin.run_command("run-item", &host.invocation(), Some(&items[3].key)).unwrap();
        assert_eq!(host.configuration_runs()[0].2, ["specs/login.spec:7"]);
    }

    #[test]
    fn a_step_only_the_runner_has_is_a_step_of_a_library() {
        let (host, mut plugin) = project();
        let spec = "# Shop\n\n## Buying\n* Open the shop as \"An\"\n* Open \"home\" page\n* Pay with a card\n";
        host.add_file("specs/shop.spec", spec);
        plugin.run_command("refresh", &host.invocation(), None).unwrap();
        let doc = document("/project/specs/shop.spec", spec);
        // From the sources alone, the two steps that are not in src/ have no implementation.
        let lines = |problems: &[Diagnostic]| problems.iter().map(|p| p.range.start.line).collect::<Vec<_>>();
        assert_eq!(lines(&shown(&mut plugin, &host, &doc)), [3, 5]);

        // Gauge offers the steps of the project, of its library, and the ones only used; it
        // found no implementation for line 6 of shop.spec and line 8 of login.spec.
        let answer = runner::Answer {
            steps: ["Open the shop as <An>", "Open <home> page", "Pay with a card", "Missing step", "Close the shop"]
                .map(str::to_owned)
                .to_vec(),
            missing: vec![("/project/specs/shop.spec".to_owned(), 5), ("/project/specs/login.spec".to_owned(), 7)],
            diagnosed: true,
            files: None,
        };
        let located = plugin.workspace.locate("/project/specs/shop.spec").unwrap();
        let facts = Gauge::runner_facts(&located.host, located.gauge, &answer, None, Vec::new());
        let library: Vec<&str> = facts.library.iter().map(|s| s.text.as_str()).collect();
        assert_eq!(library, ["Close the shop", "Open the shop as <An>"]);
        assert!(located.gauge.set_runner(facts.clone()));
        assert!(!located.gauge.set_runner(facts), "the same answer changes nothing");
        plugin.cache = None;

        assert_eq!(lines(&shown(&mut plugin, &host, &doc)), [5], "only the step nobody implements is a problem");
        let hover = plugin.hover(&doc, Position::new(3, 6)).unwrap();
        assert!(hover.markdown.contains("Step of a library"), "{}", hover.markdown);
        assert!(plugin.definition(&doc, Position::new(3, 6)).is_empty(), "no source to go to");
        let markers = plugin.line_markers(&doc);
        assert_eq!(markers[0].tooltip, "Implemented in a library: Open the shop as <An>");
        assert!(markers[0].target.is_none());
        assert_eq!(markers.len(), 1, "the step of the project's own code has no marker");
        // A step of the library nobody uses yet is offered.
        let typed = "# Shop\n\n## Buying\n* Clos";
        let list = plugin.completion_list(&document("/project/specs/other.spec", typed), Position::new(3, 6), None);
        let offer = list.items.iter().find(|i| i.label == "Close the shop").expect("the step of the library");
        assert_eq!(offer.detail.as_deref(), Some("Library"));

        // Without Gauge's word on what lacks an implementation, no step is taken for one of
        // a library: Gauge also names steps that are only used, and which steps the
        // specifications use is not known.
        let located = plugin.workspace.locate("/project/specs/shop.spec").unwrap();
        located.gauge.set_runner(RunnerFacts::default());
        let unsure = runner::Answer { diagnosed: false, missing: Vec::new(), ..answer };
        let facts = Gauge::runner_facts(&located.host, located.gauge, &unsure, None, Vec::new());
        assert!(facts.library.is_empty());
    }

    #[test]
    fn a_step_read_from_a_jar_reads_as_its_author_wrote_it_and_opens_its_source() {
        let (host, mut plugin) = project();
        let spec = "# Shop\n\n## Buying\n* Open the shop as \"An\"\n* Shut the shop\n";
        host.add_file("specs/shop.spec", spec);
        plugin.run_command("refresh", &host.invocation(), None).unwrap();
        let doc = document("/project/specs/shop.spec", spec);

        // What the plugin read from the jar Maven copied, and where Maven unpacked its sources.
        let method = |name: &str, texts: &[&str], line: u32| crate::project::LibraryMethod {
            method: crate::jar::Method {
                texts: texts.iter().map(|t| (*t).to_owned()).collect(),
                class: "com.acme.steps.SharedSteps".to_owned(),
                name: name.to_owned(),
                source: "com/acme/steps/SharedSteps.java".to_owned(),
                line: line + 2,
            },
            file: "target/gauge-openidea/1a2b3c4d-sources/com/acme/steps/SharedSteps.java".to_owned(),
            lines: texts.iter().map(|_| line).collect(),
        };
        let jars = vec![
            JarFacts {
                name: "shared-steps-1.0.0.jar".to_owned(),
                artifact: "shared-steps".to_owned(),
                methods: vec![
                    method("open", &["Open the shop as <user>"], 5),
                    method("close", &["Close the shop", "Shut the shop"], 8),
                ],
                ..Default::default()
            },
            // A library that comes without sources.
            JarFacts {
                name: "closed-steps-2.0.jar".to_owned(),
                methods: vec![crate::project::LibraryMethod {
                    method: crate::jar::Method {
                        texts: vec!["Pay <amount> by card".to_owned()],
                        class: "pay.Card".to_owned(),
                        name: "pay".to_owned(),
                        ..Default::default()
                    },
                    ..Default::default()
                }],
                ..Default::default()
            },
        ];
        // The runner names the step by a value in use; the jar has the author's name for it.
        let answer = runner::Answer {
            steps: ["Open the shop as <An>", "Shut the shop", "Open <home> page"].map(str::to_owned).to_vec(),
            missing: Vec::new(),
            diagnosed: true,
            files: None,
        };
        let located = plugin.workspace.locate("/project/specs/shop.spec").unwrap();
        let facts = Gauge::runner_facts(&located.host, located.gauge, &answer, None, jars);
        assert!(facts.library.is_empty(), "what the jars tell is not asked of the runner: {:?}", facts.library);
        located.gauge.set_runner(facts);
        plugin.cache = None;

        assert!(plugin.diagnostics(&doc).is_empty());
        let hover = plugin.hover(&doc, Position::new(3, 6)).unwrap().markdown;
        assert!(hover.contains("`Open the shop as <user>`"), "the parameter as its author named it: {hover}");
        assert!(hover.contains("From `shared-steps-1.0.0.jar`, method `SharedSteps.open`"), "{hover}");
        assert!(hover.contains("(file:///project/target/gauge-openidea/1a2b3c4d-sources/com/acme/steps/SharedSteps.java#L6)"), "{hover}");
        let source = "/project/target/gauge-openidea/1a2b3c4d-sources/com/acme/steps/SharedSteps.java";
        let targets = plugin.definition(&doc, Position::new(3, 6));
        assert_eq!(targets.len(), 1);
        assert_eq!((targets[0].path.as_str(), targets[0].range.start.line), (source, 5));
        // An alias goes to the same method.
        let alias = plugin.definition(&doc, Position::new(4, 6));
        assert_eq!((alias[0].path.as_str(), alias[0].range.start.line), (source, 8));
        let markers = plugin.line_markers(&doc);
        assert_eq!(markers[0].tooltip, "Implemented in a library: SharedSteps.open (shared-steps-1.0.0.jar)");
        assert_eq!(markers[0].target.as_ref().map(|t| t.path.as_str()), Some(source));

        // Offered while typing with the author's parameter, whatever value a file uses.
        let typed = "# Shop\n\n## Buying\n* shop";
        let list = plugin.completion_list(&document("/project/specs/other.spec", typed), Position::new(3, 6), None);
        let labels: Vec<&str> = list.items.iter().map(|i| i.label.as_str()).collect();
        assert!(
            labels.contains(&"Open the shop as <user>") && !labels.contains(&"Open the shop as <An>"),
            "{labels:?}"
        );

        // Without sources: known, named, nowhere to go.
        let card = "# Pay\n\n## Card\n* Pay \"3\" by card\n";
        host.add_file("specs/pay.spec", card);
        plugin.run_command("refresh", &host.invocation(), None).unwrap();
        let doc = document("/project/specs/pay.spec", card);
        assert!(plugin.diagnostics(&doc).is_empty());
        let hover = plugin.hover(&doc, Position::new(3, 6)).unwrap().markdown;
        assert!(
            hover.contains("From `closed-steps-2.0.jar`, method `Card.pay`") && hover.contains("without its sources"),
            "{hover}"
        );
        assert!(plugin.definition(&doc, Position::new(3, 6)).is_empty());
    }

    #[test]
    fn a_step_of_a_file_the_runner_reads_opens_its_source_and_one_only_required_is_a_problem() {
        let granted = ["project.read", "editor.read", "editor.write", "storage", "events", "process:gauge"];
        let host = MockHost::install().with_capabilities(&granted);
        host.add_file("manifest.json", "{\"Language\": \"js\"}");
        host.add_file(
            "tests/step_implementation.js",
            "require('only-required');\nstep('Buy <n> apples', (n) => {});\n",
        );
        // Gauge does not take the steps of a package that is merely required.
        host.add_file("node_modules/only-required/index.js", "step('Pay with a card', () => {});\n");
        host.add_file("node_modules/shared-steps/package.json", "{\"name\": \"shared-steps\", \"version\": \"1.2.0\"}");
        let library = "'use strict';\n\nstep('Open the shop as <user>', async (user) => {});\nstep(['Close the shop', 'Shut the shop'], () => {});\n";
        host.add_file("node_modules/shared-steps/index.js", library);
        let spec =
            "# Shop\n\n## Buying\n* Open the shop as \"An\"\n* Buy \"3\" apples\n* Shut the shop\n* Pay with a card\n";
        host.add_file("specs/shop.spec", spec);
        // The IDE does not list the files of `node_modules`, so the plugin knows that step folder
        // from the runner only; here the properties leave it out to the same effect.
        host.add_file("env/default/js.properties", "STEP_IMPL_DIR = tests\n");
        let mut plugin = Gauge::default();
        host.set_execution_configurations(run::configurations(&mut plugin.workspace, "/project"));
        let doc = document("/project/specs/shop.spec", spec);
        // What the runner answers `gauge/getImplFiles` with.
        let files = ["/project/tests/step_implementation.js", "/project/node_modules/shared-steps/index.js"];
        let located = plugin.workspace.locate("/project/manifest.json").unwrap();
        located.gauge.set_runner(RunnerFacts { files: files.map(str::to_owned).to_vec(), ..RunnerFacts::default() });

        // Only the step nobody implements is a problem: the package's steps are the project's.
        let lines: Vec<u32> = shown(&mut plugin, &host, &doc).iter().map(|p| p.range.start.line).collect();
        assert_eq!(lines, [6]);
        let hover = plugin.hover(&doc, Position::new(3, 6)).unwrap().markdown;
        assert!(hover.contains("**Step of a library** `Open the shop as <user>`"), "{hover}");
        assert!(hover.contains("`shared-steps@1.2.0`"), "{hover}");
        let link = "[node_modules/shared-steps/index.js:3](file:///project/node_modules/shared-steps/index.js#L3)";
        assert!(hover.contains(link), "{hover}");
        let targets = plugin.definition(&doc, Position::new(3, 6));
        assert_eq!(targets.len(), 1);
        assert_eq!(targets[0].path, "/project/node_modules/shared-steps/index.js");
        assert_eq!((targets[0].range.start.line, targets[0].range.start.character), (2, 6));
        let alias = plugin.definition(&doc, Position::new(5, 6));
        assert_eq!(
            (alias[0].path.as_str(), alias[0].range.start.line),
            ("/project/node_modules/shared-steps/index.js", 3)
        );
        let markers = plugin.line_markers(&doc);
        assert_eq!(markers[0].tooltip, "Implemented in a library: Open the shop as <user> (shared-steps@1.2.0)");
        assert!(markers[0].target.is_some());
        // Offered while typing, with the package it comes from.
        let typed = "# Shop\n\n## Buying\n* shop";
        let list = plugin.completion_list(&document("/project/specs/other.spec", typed), Position::new(3, 6), None);
        let offer = list.items.iter().find(|i| i.label == "Close the shop").expect("the step of the package");
        assert_eq!(offer.detail.as_deref(), Some("Library"));
        // The project's own step is not one of a library.
        assert!(plugin.hover(&doc, Position::new(4, 6)).unwrap().markdown.contains("Implemented "));
    }

    #[test]
    fn a_library_file_opened_in_an_editor_does_not_define_its_steps_twice() {
        let granted = ["project.read", "editor.read", "editor.write", "storage", "events", "process:gauge"];
        let host = MockHost::install().with_capabilities(&granted);
        host.add_file("manifest.json", "{\"Language\": \"js\"}");
        host.add_file("tests/step_implementation.js", "step('Buy <n> apples', (n) => {});\n");
        let spec = "# Shop\n\n## Buying\n* Open the shop as \"An\"\n";
        host.add_file("specs/shop.spec", spec);
        host.add_file("env/default/js.properties", "STEP_IMPL_DIR = tests, node_modules/shared-steps\n");
        let mut plugin = Gauge::default();
        let doc = document("/project/specs/shop.spec", spec);
        // The IDE does not list the files of `node_modules`: the runner told of this one, and
        // it was read as a library.
        let library = "step('Open the shop as <user>', async (user) => {});\n";
        let located = plugin.workspace.locate("/project/manifest.json").unwrap();
        let path = "/project/node_modules/shared-steps/index.js".to_owned();
        located.gauge.set_libraries(vec![libs::LibraryFile {
            path: path.clone(),
            origin: "shared-steps@1.2.0".to_owned(),
            size: library.len() as u64,
            modified: Some(1),
            steps: crate::project::impl_facts(crate::gauge::impls::Lang::JavaScript, library),
            refs: Vec::new(),
        }]);
        plugin.libraries_read.insert("/project".to_owned());
        assert_eq!(plugin.definition(&doc, Position::new(3, 6)).len(), 1);
        // The user followed the step into the package: the file is open in an editor, and
        // being in a step folder it is one of the project's own files from then on.
        let located = plugin.workspace.locate("/project/manifest.json").unwrap();
        located.gauge.note_text("node_modules/shared-steps/index.js", library);
        let targets = plugin.definition(&doc, Position::new(3, 6));
        assert_eq!(targets.len(), 1, "{targets:?}");
        assert_eq!(targets[0].path, path);
    }

    #[test]
    fn specifications_with_the_same_heading_are_told_apart_by_where_they_are() {
        let (host, mut plugin) = project();
        host.add_file("specs/shop/web/account/login.spec", "# Login\n\n## Customer signs in\n* Open \"home\" page\n");
        host.add_file("specs/shop/web/admin/login.spec", "# Login\n\n## Admin signs in\n* Open \"home\" page\n");
        plugin.run_command("refresh", &host.invocation(), None).unwrap();
        let view = plugin.render(SPECS_VIEW, None, &host.invocation()).unwrap();
        let Body::Tree(items) = view.body else { panic!("a tree") };
        let line = |i: &TreeItem| {
            let parent = i.parent.as_deref().unwrap_or("").replace("/project/", "");
            format!("{} [{}] < {}", i.label, i.detail.as_deref().unwrap_or(""), parent)
        };
        let lines: Vec<String> = items.iter().filter(|i| !i.key.starts_with("scenario:")).map(line).collect();
        assert_eq!(
            lines,
            [
                "specs [] < ",
                // A folder with only a folder in it takes no line of its own.
                "shop/web [] < dir:specs",
                "account [] < dir:specs/shop/web",
                "admin [] < dir:specs/shop/web",
                "Login [] < dir:specs",
                "Login [] < dir:specs/shop/web/account",
                "Login [] < dir:specs/shop/web/admin",
            ]
        );
    }

    fn posted(host: &MockHost, view: &str) -> Value {
        let messages = host.view_messages();
        let last = messages.iter().rev().find(|(to, _)| to == view).expect("a message to the page");
        serde_json::from_str(&last.1).unwrap()
    }

    #[test]
    fn sends_the_preview_its_specification() {
        let (host, mut plugin) = project();
        let spec =
            "# Login\n\n   |user|\n   |----|\n   |amy |\n   |bob |\n\n## Good\n* Open \"home\" page\n* Greet <user>\n";
        host.add_file("specs/login.spec", spec);
        host.open_editor("/project/specs/login.spec", "gauge", spec, &[(0, 0, 0, 0)]);
        let ask = ViewEvent::Message(r#"{"op":"load","id":"7:1"}"#.to_owned());
        plugin.handle(PREVIEW_VIEW, ask, &host.invocation()).unwrap();
        let model = posted(&host, PREVIEW_VIEW);
        assert_eq!((model["op"].as_str(), model["id"].as_str()), (Some("data"), Some("7:1")));
        assert_eq!(model["data"]["rows"], json!([["amy"], ["bob"]]));
        assert_eq!(model["scenarios"][0]["steps"][0]["impl"]["file"], "/project/src/A.java");
        assert_eq!(model["scenarios"][0]["steps"][1]["undefined"], true);
        assert_eq!(model["reading"], false);

        // The second row of the table, for the scenario the page names.
        let run = ViewEvent::Message(r#"{"op":"run","line":7,"rows":"2"}"#.to_owned());
        plugin.handle(PREVIEW_VIEW, run, &host.invocation()).unwrap();
        assert_eq!(host.configuration_runs()[0].2, ["--table-rows", "2", "specs/login.spec:8"]);
        let open = ViewEvent::Message(r#"{"op":"open","line":9}"#.to_owned());
        plugin.handle(PREVIEW_VIEW, open, &host.invocation()).unwrap();
        assert_eq!(host.opened_locations(), [("/project/specs/login.spec".to_owned(), 9, 0)]);
        // What is not a row list is not passed on.
        let run = ViewEvent::Message(r#"{"op":"run","rows":"1 --env x"}"#.to_owned());
        plugin.handle(PREVIEW_VIEW, run, &host.invocation()).unwrap();
        // The whole specification: its own configuration, whose arguments end with the file.
        let whole = &host.configuration_runs()[1];
        assert_eq!((whole.1.as_str(), whole.2.len()), (run::target_id("", "specs/login.spec").as_str(), 0));
    }

    #[test]
    fn switches_between_code_and_preview() {
        let (host, mut plugin) = project();
        host.open_editor("/project/specs/login.spec", "gauge", SPEC, &[(0, 0, 0, 0)]);
        // From the code: the command shows the preview tool window, which then asks.
        plugin.run_command("preview", &host.invocation(), None).unwrap();
        assert_eq!(host.revealed_views(), [PANEL_VIEW]);
        let ask = ViewEvent::Message(r#"{"op":"load","id":"p"}"#.to_owned());
        plugin.handle(PANEL_VIEW, ask.clone(), &host.invocation()).unwrap();
        let model = posted(&host, PANEL_VIEW);
        assert_eq!(model["panel"], true);
        assert_eq!(model["name"], "Login");
        // The model names its window: the IDE sends a message for a view to every window,
        // and the page of another window does not take what was sent with a change here.
        assert_eq!(model["window"], "/project");
        // Another kind of file gets the focus: the page is told to keep what it shows.
        host.open_editor("/project/src/Steps.java", "java", "class Steps {}", &[(0, 0, 0, 0)]);
        plugin.handle(PANEL_VIEW, ask, &host.invocation()).unwrap();
        assert_eq!(posted(&host, PANEL_VIEW)["idle"], true);
        // From the preview in a tab: back to the code, in the text editor.
        let code = ViewEvent::Message(r#"{"op":"code","file":"/project/specs/login.spec","line":6}"#.to_owned());
        plugin.handle(PREVIEW_VIEW, code, &host.invocation()).unwrap();
        assert_eq!(host.opened_as_text(), ["/project/specs/login.spec"]);
    }

    #[test]
    fn sends_the_mind_map_its_specifications() {
        let (host, mut plugin) = project();
        host.set_setting("mindMap", "true");
        let ask = ViewEvent::Message(r#"{"op":"load","id":"m"}"#.to_owned());
        plugin.handle(MINDMAP_VIEW, ask, &host.invocation()).unwrap();
        let map = posted(&host, MINDMAP_VIEW);
        let spec = &map["projects"][0]["specs"][0];
        assert_eq!((spec["name"].as_str(), spec["file"].as_str()), (Some("Login"), Some("/project/specs/login.spec")));
        assert_eq!(spec["tags"], json!(["smoke"]));
        assert_eq!(spec["scenarios"][1], json!({ "name": "Bad", "line": 6, "tags": [] }));
        let run = ViewEvent::Message(r#"{"op":"run","file":"/project/specs/login.spec","line":6}"#.to_owned());
        plugin.handle(MINDMAP_VIEW, run, &host.invocation()).unwrap();
        assert_eq!(host.configuration_runs()[0].2, ["specs/login.spec:7"]);
        let run =
            ViewEvent::Message(r#"{"op":"run","file":"/project/manifest.json","tags":"smoke | fast"}"#.to_owned());
        plugin.handle(MINDMAP_VIEW, run, &host.invocation()).unwrap();
        assert_eq!(host.configuration_runs()[1].2, ["--tags", "smoke | fast"]);
        plugin.run_command("mindmap", &host.invocation(), None).unwrap();
        assert_eq!(host.revealed_views(), [MINDMAP_VIEW]);
    }

    /// Gauge Syntax Colours: the page gets the parts and the example and says the theme of
    /// the IDE; a colour given there for a scheme is kept, comes back with the next answer
    /// and is painted in the open editor when that scheme is the IDE's; Reset makes every
    /// part inherit again and takes the paint away.
    #[test]
    fn the_page_of_the_colours_gives_a_part_a_colour_and_resets() {
        let (host, mut plugin) = project();
        syntax::forget_colours();
        PAINTED.set(false);
        let file = "/project/specs/login.spec";
        host.open_editor(file, "gauge", SPEC, &[]);
        plugin.run_command("colours", &host.invocation(), None).unwrap();
        assert_eq!(host.revealed_views(), [COLOURS_VIEW]);
        let say = |plugin: &mut Gauge, text: &str| {
            plugin.handle(COLOURS_VIEW, ViewEvent::Message(text.to_owned()), &host.invocation()).unwrap();
            posted(&host, COLOURS_VIEW)
        };
        plugin
            .handle(COLOURS_VIEW, ViewEvent::Message(r#"{"op":"theme","theme":"dark"}"#.into()), &host.invocation())
            .unwrap();
        let first = say(&mut plugin, r#"{"op":"load","id":"c"}"#);
        assert_eq!(first["parts"].as_array().map(Vec::len), Some(10));
        assert_eq!(
            first["parts"][0],
            json!({ "id": "specHeading", "title": "Specification heading", "inherits": "Keyword", "ide": { "light": "#0033b3", "dark": "#cf8e6d" }, "own": { "light": null, "dark": null } })
        );
        assert_eq!(first["sample"][0][1][1], "specHeading");
        let painted =
            || host.styled_decorations().get(&(OWN_COLOURS.to_owned(), file.to_owned())).cloned().unwrap_or_default();
        // The project is read to its end, so the IDE has its colours for the file: nothing
        // is painted while the user gave no colour.
        plugin.handle_events(&[Event::FileOpened(file.into())], &host.invocation());
        assert!(painted().is_empty());

        // A colour for the light scheme only, the IDE dark: kept; the dark IDE draws the
        // part as its default dark scheme does.
        let given = say(&mut plugin, r##"{"op":"set","part":"specHeading","scheme":"light","colour":"#0000aa"}"##);
        assert_eq!(given["parts"][0]["own"], json!({ "light": "#0000aa", "dark": null }));
        assert_eq!(painted()[0].colors.as_ref().and_then(|c| c.foreground.as_deref()), Some("#cf8e6d"));
        let given = say(&mut plugin, r##"{"op":"set","part":"specHeading","scheme":"dark","colour":"#ff8800"}"##);
        assert_eq!(given["parts"][0]["own"], json!({ "light": "#0000aa", "dark": "#ff8800" }));
        let marks = painted();
        assert_eq!(marks.len(), 2, "{marks:?}");
        assert_eq!(marks[0].colors.as_ref().and_then(|c| c.foreground.as_deref()), Some("#ff8800"));
        assert_eq!((marks[1].range.start.line, marks[1].range.start.character), (0, 2));
        // The IDE goes light, as the page that is always in the window says: the colour of
        // the light scheme is painted in the open file at once.
        plugin
            .handle(THEME_VIEW, ViewEvent::Message(r#"{"op":"theme","theme":"light"}"#.into()), &host.invocation())
            .unwrap();
        assert_eq!(painted()[0].colors.as_ref().and_then(|c| c.foreground.as_deref()), Some("#0000aa"));
        // A change of the text is followed (the diagnostics are asked with every change).
        let doc = Document { path: file.into(), language: "gauge".into(), version: 2, text: format!("\n{SPEC}") };
        plugin.diagnostics(&doc);
        assert_eq!(painted()[0].range.start.line, 1);

        // The scheme is Auto until the user fixes one: Dark is then used in a light IDE.
        assert_eq!(first["mode"], "auto");
        let fixed = say(&mut plugin, r#"{"op":"scheme","mode":"dark"}"#);
        assert_eq!(fixed["mode"], "dark");
        assert_eq!(painted()[0].colors.as_ref().and_then(|c| c.foreground.as_deref()), Some("#ff8800"));
        assert_eq!(say(&mut plugin, r#"{"op":"scheme","mode":"auto"}"#)["mode"], "auto");
        assert_eq!(painted()[0].colors.as_ref().and_then(|c| c.foreground.as_deref()), Some("#0000aa"));

        let reset = say(&mut plugin, r#"{"op":"reset"}"#);
        assert_eq!(reset["parts"][0]["own"], json!({ "light": null, "dark": null }));
        assert!(painted().is_empty());
    }

    /// A step written with separate accent marks (as macOS types them): the popup over it
    /// names it with composed letters. The popup has the IDE's font, which draws a separate
    /// mark beside its letter.
    #[test]
    fn the_hover_names_a_step_with_composed_letters() {
        use unicode_normalization::UnicodeNormalization;
        let (host, mut plugin) = project();
        let text: String = "# Phổ biến\n\n## Chọn điểm đến\n* Thanh toán bằng nguồn tiền\n".nfd().collect();
        assert!(text.contains('\u{300}'));
        host.add_file("specs/pho-bien.spec", &text);
        let doc = Document { path: "/project/specs/pho-bien.spec".into(), language: "gauge".into(), version: 1, text };
        let hover = plugin.hover(&doc, Position::new(3, 6)).expect("a hover over the step");
        assert!(hover.markdown.contains("Thanh toán bằng nguồn tiền"), "{}", hover.markdown);
        assert!(!hover.markdown.chars().any(|c| ('\u{300}'..='\u{36f}').contains(&c)), "{}", hover.markdown);
    }

    /// The mind map is a setting, off until the user turns it on: off, the map is not made —
    /// its page says where to turn it on, the command says the same, and the Gauge tool
    /// window has no button for it.
    #[test]
    fn the_mind_map_is_off_until_turned_on() {
        let (host, mut plugin) = project();
        let ask = ViewEvent::Message(r#"{"op":"load","id":"m"}"#.to_owned());
        plugin.handle(MINDMAP_VIEW, ask.clone(), &host.invocation()).unwrap();
        let map = posted(&host, MINDMAP_VIEW);
        assert!(map["error"].as_str().is_some_and(|e| e.contains("turned off")), "{map}");
        assert!(map["projects"].is_null() && map["id"] == "m", "{map}");
        // The page has a button that opens Settings at the plugin's page.
        assert_eq!(map["settings"], "Open Settings…");
        let press = ViewEvent::Message(r#"{"op":"settings"}"#.to_owned());
        plugin.handle(MINDMAP_VIEW, press, &host.invocation()).unwrap();
        assert_eq!(host.opened_settings(), [Some("general".to_owned())]);
        let said = plugin.run_command("mindmap", &host.invocation(), None).unwrap();
        assert!(
            said.is_some_and(|s| s.contains("Settings › Plugins › Gauge › General"))
                && host.revealed_views().is_empty()
        );
        let view = plugin.render(SPECS_VIEW, None, &host.invocation()).unwrap();
        assert!(view.toolbar.iter().all(|b| b.id != "mindmap") && view.toolbar.len() == 5);

        host.set_setting("mindMap", "true");
        plugin.handle(MINDMAP_VIEW, ask, &host.invocation()).unwrap();
        assert!(posted(&host, MINDMAP_VIEW)["projects"].is_array());
        let view = plugin.render(SPECS_VIEW, None, &host.invocation()).unwrap();
        assert!(view.toolbar.iter().any(|b| b.id == "mindmap"));
    }

    /// Gauge's home is a setting: every gauge the plugin starts gets it as GAUGE_HOME, the
    /// run configurations too. The IDE refuses a variable its own environment has: then
    /// the command is started as it is.
    #[test]
    fn gauge_is_started_with_the_home_of_the_settings() {
        let (host, mut plugin) = project();
        let command = Command::new(run::PROGRAM).arg("version");
        let seen = std::cell::RefCell::new(Vec::new());
        let note = |c: &Command| {
            seen.borrow_mut().push(format!("{c:?}").contains("GAUGE_HOME"));
            Ok::<_, Error>(())
        };
        run::with_home(&command, note).unwrap();
        assert_eq!(seen.take(), [false], "no setting, no variable");
        let none = |c: &PluginExecutionConfiguration| c.launch.env.iter().all(|(name, _)| name != "GAUGE_HOME");
        assert!(run::configurations(&mut plugin.workspace, "/project").iter().all(none));

        host.set_setting("gaugeHome", "\" /opt/gauge-home \"");
        run::with_home(&command, note).unwrap();
        assert_eq!(seen.take(), [true]);
        let home = ("GAUGE_HOME".to_owned(), "/opt/gauge-home".to_owned());
        assert!(run::configurations(&mut plugin.workspace, "/project").iter().all(|c| c.launch.env.contains(&home)));
        let refuse = |c: &Command| {
            let with = format!("{c:?}").contains("GAUGE_HOME");
            seen.borrow_mut().push(with);
            match with {
                true => Err(Error::Invalid("environment variable \"GAUGE_HOME\" already exists".into())),
                false => Ok(()),
            }
        };
        run::with_home(&command, refuse).unwrap();
        assert_eq!(seen.take(), [true, false], "started again as it is");
        // Refused once, the home is left out: a run configuration with a variable the IDE
        // refuses would not start.
        run::with_home(&command, note).unwrap();
        assert_eq!(seen.take(), [false]);
        assert!(run::configurations(&mut plugin.workspace, "/project").iter().all(none));

        // Another home is tried again; taken, the run configurations have it.
        host.set_setting("gaugeHome", "\"/opt/other-home\"");
        let configurations = run::configurations(&mut plugin.workspace, "/project");
        let home = ("GAUGE_HOME".to_owned(), "/opt/other-home".to_owned());
        assert!(!configurations.is_empty() && configurations.iter().all(|c| c.launch.env.contains(&home)));
    }

    #[test]
    fn answers_tools_and_run_anything() {
        let (host, mut plugin) = project();
        let specs = plugin.call("gauge_list_specs", "{}", &host.invocation()).unwrap();
        assert!(specs.contains("\"name\": \"Login\"") && specs.contains("\"Bad\""), "{specs}");
        let steps = plugin.call("gauge_list_steps", "{\"query\": \"\"}", &host.invocation()).unwrap();
        assert!(steps.contains("Open <page> page") && !steps.contains("unimplemented"), "{steps}");

        let offered = plugin.suggest("/project", "gauge", "gauge run log");
        assert!(offered.iter().any(|i| i.label == "gauge run specs/login.spec"));
        assert!(plugin.run("/project", "gauge", "gauge run --tags \"smoke & fast\" specs"));
        assert_eq!(host.configuration_runs()[0].2, ["--tags", "smoke & fast", "specs"]);
        let flags =
            RunConfigurationCompletion::complete(&mut plugin, "/project", "gauge.run", "arguments", "specs --tag", 11);
        assert_eq!(flags.iter().map(|f| (f.label.as_str(), f.replace_start)).collect::<Vec<_>>(), [("--tags", 6)]);
    }

    #[test]
    fn finds_usages_from_an_implementation() {
        let (host, mut plugin) = project();
        // The steps of the specifications are not in the catalog: the IDE's search is asked
        // for the lines, with any parameter where the step has one, and gives what its
        // pattern matches. Which of the lines are this step is the parser's word.
        host.on_search(|query, _| {
            assert!(query.regex && query.include == ["**/*.spec", "**/*.md"], "{query:?}");
            assert_eq!(query.pattern, r#"\*\s*Open\s+(?:"[^"]*"|<[^>]*>)\s+page"#);
            let hit = |line: u32, text: &str| openidea_plugin::TextMatch {
                location: openidea_plugin::Location {
                    path: "/project/specs/login.spec".to_owned(),
                    range: Range::new(Position::new(line, 0), Position::new(line, 1)),
                },
                line: text.to_owned(),
            };
            let matches = vec![hit(4, "* Open \"home\" page"), hit(9, "* Open \"home\" page of another step")];
            Ok(openidea_plugin::TextSearch { matches, limit_hit: false })
        });
        let argument = features::place_argument("/project/src/A.java", 1);
        plugin.run_command("usages-at", &host.invocation(), Some(&argument)).unwrap();
        assert_eq!(host.opened_locations().len(), 1, "the one line that is this step");
        // Accents written as marks of their own (as macOS writes names) are not signs of the
        // pattern: escaped, the search refused the pattern and no usage was found.
        assert_eq!(
            usage_pattern("mo\u{31b}\u{309} {} (a.b)"),
            "\\*\\s*mo\u{31b}\u{309}\\s+(?:\"[^\"]*\"|<[^>]*>)\\s+\\(a\\.b\\)"
        );
        assert_eq!(split_line("gauge refactor \"a b\" 'c d' e"), ["gauge", "refactor", "a b", "c d", "e"]);
    }
}
