//! Running specifications: the run configurations of a Gauge project, and the test results
//! read from what `gauge run --machine-readable` prints.

use crate::i18n::tr;
use crate::paths;
use crate::project::{GaugeProject, Workspace};
use openidea_plugin::{
    Debugger, Location, OutputMode, PluginExecutionConfiguration, PluginLaunchConfiguration, PluginRunConfiguration,
    PluginTestEvent, Position, Range, TestFailed, TestOutput, TestPassed, TestSkipped, TestStart, host,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub const PROGRAM: &str = "gauge";

/// The run configurations of a Gauge project, by what they do.
pub const RUN: &str = "gauge.run";
pub const PARALLEL: &str = "gauge.parallel";
pub const FAILED: &str = "gauge.failed";
pub const REPEAT: &str = "gauge.repeat";
pub const DEBUG: &str = "gauge.debug";
pub const VALIDATE: &str = "gauge.validate";

/// The id of a configuration of the Gauge project in directory `prefix` of its IDE project.
pub fn config_id(base: &str, prefix: &str) -> String {
    if prefix.is_empty() {
        return base.to_owned();
    }
    let safe: String =
        prefix.chars().take(40).map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect();
    format!("{base}--{safe}")
}

fn words(text: &str) -> Vec<String> {
    text.split_whitespace().map(str::to_owned).collect()
}

/// One set of `gauge run` options the user keeps under a name: "local, rows 1-3",
/// "smoke on staging, 4 streams". The active one applies to every run started from the IDE.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Profile {
    pub id: String,
    pub name: String,
    /// `--env`, in order: the first wins where two define the same property.
    pub environments: Vec<String>,
    /// `--tags`: an expression such as `smoke & !slow`.
    pub tags: String,
    /// `--table-rows`: `1-3` or `1,4`.
    pub table_rows: String,
    /// `--scenario`, one per line.
    pub scenarios: String,
    pub parallel: bool,
    /// `-n`; 0 leaves it to Gauge (one stream per CPU core).
    pub streams: u32,
    /// `--strategy`: `lazy` (Gauge's default) or `eager`.
    pub strategy: String,
    /// `--group`, with `-n`: only this group of the specifications; 0 for all.
    pub group: u32,
    /// `--only` (experimental): only these tags run in parallel.
    pub parallel_only_tags: String,
    /// `--max-retries-count`; 0 and 1 mean no retry.
    pub retries: u32,
    pub retry_only_tags: String,
    /// `--sort`: empty, `alpha` or `random`.
    pub sort: String,
    /// `--random-seed`, with `--sort=random`; empty for a new order every run.
    pub random_seed: String,
    pub verbose: bool,
    pub fail_safe: bool,
    pub install_plugins: bool,
    /// `--log-level`; empty for Gauge's `info`.
    pub log_level: String,
    /// Anything else, as typed on a command line.
    pub arguments: String,
}

/// The profiles of a Gauge project and the one in use.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Options {
    pub active: String,
    pub profiles: Vec<Profile>,
}

/// What a run is started for: decides which options of the profile apply.
#[derive(Clone, Copy, PartialEq)]
pub enum Purpose {
    Run,
    /// "Run in Parallel": parallel whatever the profile says.
    Parallel,
    /// One process to attach to: never parallel.
    Debug,
}

const LIMIT: usize = 20;

fn clean(text: &str, max: usize) -> String {
    text.chars().filter(|c| !c.is_control() || *c == '\n').take(max).collect::<String>().trim().to_owned()
}

/// `1-3`, `2,4`: what `--table-rows` takes.
pub fn valid_rows(rows: &str) -> bool {
    !rows.is_empty() && rows.len() <= 64 && rows.chars().all(|c| c.is_ascii_digit() || matches!(c, ',' | '-'))
}

impl Profile {
    /// The profile the settings describe: what every run used before profiles existed.
    fn from_settings() -> Self {
        let text = |key: &str| host::setting_string(key).map(|v| v.trim().to_owned()).unwrap_or_default();
        let number = |key: &str| host::setting_number(key).filter(|n| *n >= 1.0).map_or(0, |n| n as u32);
        let environment = text("environment");
        let environments = environment.split(',').map(str::trim).filter(|e| !e.is_empty());
        Profile {
            id: "default".to_owned(),
            name: "Default".to_owned(),
            environments: environments.map(str::to_owned).collect(),
            tags: text("tags"),
            streams: number("parallelStreams"),
            strategy: Some(text("parallelStrategy")).filter(|s| s == "eager").unwrap_or_default(),
            parallel_only_tags: text("parallelOnlyTags"),
            retries: number("maxRetries"),
            retry_only_tags: text("retryOnlyTags"),
            sort: Some(text("sort")).filter(|s| s == "alpha" || s == "random").unwrap_or_default(),
            log_level: Some(text("logLevel")).filter(|l| l != "info").unwrap_or_default(),
            install_plugins: host::setting_bool("installPlugins").unwrap_or(false),
            arguments: text("arguments"),
            ..Profile::default()
        }
    }

    /// What came from the page, made safe to put on a command line.
    fn tidy(mut self) -> Self {
        self.id = clean(&self.id, 40);
        self.name = clean(&self.name.replace('\n', " "), 60);
        self.environments = self.environments.iter().map(|e| clean(e, 80)).filter(|e| !e.is_empty()).collect();
        self.environments.truncate(LIMIT);
        self.tags = clean(&self.tags.replace('\n', " "), 512);
        self.table_rows = clean(&self.table_rows, 64).replace(' ', "");
        self.scenarios = clean(&self.scenarios, 2000);
        self.strategy = Some(clean(&self.strategy, 8)).filter(|s| s == "eager").unwrap_or_default();
        self.parallel_only_tags = clean(&self.parallel_only_tags.replace('\n', " "), 512);
        self.retry_only_tags = clean(&self.retry_only_tags.replace('\n', " "), 512);
        self.sort = Some(clean(&self.sort, 8)).filter(|s| s == "alpha" || s == "random").unwrap_or_default();
        self.random_seed = clean(&self.random_seed, 20);
        let levels = ["debug", "warning", "error", "critical"];
        self.log_level = Some(clean(&self.log_level, 10)).filter(|l| levels.contains(&l.as_str())).unwrap_or_default();
        self.arguments = clean(&self.arguments.replace('\n', " "), 1000);
        self.streams = self.streams.min(256);
        self.group = self.group.min(256);
        self.retries = self.retries.min(100);
        self
    }

    /// The arguments of this profile for a run, each flag with its value. A flag the run
    /// itself gives (`given`: the rows chosen in the preview, the tags of the mind map)
    /// replaces the profile's.
    pub fn arguments(&self, purpose: Purpose, given: &[String]) -> Vec<String> {
        let mut out: Vec<Vec<String>> = Vec::new();
        let mut flag = |name: &str, value: Option<String>| {
            out.push(std::iter::once(name.to_owned()).chain(value).collect());
        };
        if !self.environments.is_empty() {
            flag("--env", Some(self.environments.join(",")));
        }
        if !self.tags.is_empty() {
            flag("--tags", Some(self.tags.clone()));
        }
        if valid_rows(&self.table_rows) {
            flag("--table-rows", Some(self.table_rows.clone()));
        }
        for scenario in self.scenarios.lines().map(str::trim).filter(|s| !s.is_empty()).take(LIMIT) {
            flag("--scenario", Some(scenario.to_owned()));
        }
        if purpose == Purpose::Parallel || (self.parallel && purpose == Purpose::Run) {
            flag("--parallel", None);
            if self.streams >= 1 {
                flag("-n", Some(self.streams.to_string()));
                if self.group >= 1 && self.group <= self.streams {
                    flag("--group", Some(self.group.to_string()));
                }
            }
            if self.strategy == "eager" {
                flag("--strategy=eager", None);
            }
            if !self.parallel_only_tags.is_empty() {
                flag("--only", Some(self.parallel_only_tags.clone()));
            }
        }
        if self.retries > 1 {
            flag("--max-retries-count", Some(self.retries.to_string()));
            if !self.retry_only_tags.is_empty() {
                flag("--retry-only", Some(self.retry_only_tags.clone()));
            }
        }
        if !self.sort.is_empty() {
            flag(&format!("--sort={}", self.sort), None);
            if self.sort == "random" && self.random_seed.parse::<i64>().is_ok() {
                flag("--random-seed", Some(self.random_seed.clone()));
            }
        }
        if self.verbose {
            flag("--verbose", None);
        }
        if self.fail_safe {
            flag("--fail-safe", None);
        }
        if self.install_plugins {
            flag("--install-plugins", None);
        }
        if !self.log_level.is_empty() {
            flag("--log-level", Some(self.log_level.clone()));
        }
        let mut args: Vec<String> = out.into_iter().filter(|f| !given.iter().any(|g| g == &f[0])).flatten().collect();
        args.extend(words(&self.arguments));
        args
    }
}

impl Options {
    fn key(root: &str) -> String {
        format!("run-options:{root}")
    }

    /// The options kept for the Gauge project at `root`; until the user saves some, one
    /// profile made of the settings.
    pub fn load(root: &str) -> Self {
        let stored = host::storage::get(&Self::key(root)).ok().flatten();
        let options: Option<Options> = stored.and_then(|json| serde_json::from_str(&json).ok());
        options.unwrap_or_default().tidy()
    }

    pub fn save(self, root: &str) -> Self {
        let options = self.tidy();
        if let Ok(json) = serde_json::to_string(&options) {
            let _ = host::storage::set(&Self::key(root), &json);
        }
        options
    }

    /// Always at least one profile, unique ids, and an active one that exists.
    fn tidy(mut self) -> Self {
        self.profiles.truncate(LIMIT);
        self.profiles = self.profiles.into_iter().map(Profile::tidy).collect();
        if self.profiles.is_empty() {
            self.profiles.push(Profile::from_settings());
        }
        let mut seen = std::collections::HashSet::new();
        for (i, profile) in self.profiles.iter_mut().enumerate() {
            if profile.id.is_empty() || !seen.insert(profile.id.clone()) {
                profile.id = format!("profile-{i}");
                seen.insert(profile.id.clone());
            }
            if profile.name.is_empty() {
                profile.name = format!("Profile {}", i + 1);
            }
        }
        if !self.profiles.iter().any(|p| p.id == self.active) {
            self.active = self.profiles[0].id.clone();
        }
        self
    }

    pub fn active(&self) -> &Profile {
        self.profiles.iter().find(|p| p.id == self.active).unwrap_or(&self.profiles[0])
    }
}

/// How a command line shows `arg`: quoted when a shell would split or expand it.
pub fn quoted(arg: &str) -> String {
    let plain = |c: char| c.is_alphanumeric() || "-_=.,:/@+".contains(c);
    if !arg.is_empty() && arg.chars().all(plain) { arg.to_owned() } else { format!("'{}'", arg.replace('\'', "'\\''")) }
}

/// What a runner needs in its environment to wait for a debugger, and how the IDE attaches.
pub fn debugging(runner: &str) -> (Vec<(String, String)>, Option<Debugger>) {
    let port = host::setting_number("debugPort").filter(|p| *p >= 1.0 && *p <= 65535.0).map_or(5005, |p| p as u32);
    let attach = |kind: &str| Some(Debugger::AttachChild { kind: kind.to_owned(), command_contains: None });
    // Only what a runner needs: a variable the IDE's own environment already has would make
    // the IDE refuse the configurations.
    let mut env = Vec::new();
    let mut set = |name: &str, value: &str| env.push((name.to_owned(), value.to_owned()));
    let debugger = match runner {
        "dotnet" | "csharp" => {
            set("GAUGE_CSHARP_PROJECT_CONFIG", "Debug");
            set("SHOULD_BUILD_PROJECT", "true");
            set("use_nested_specs", "false");
            attach("dotnet")
        }
        "js" | "ts" | "javascript" | "typescript" => attach("node"),
        "python" => attach("python"),
        "go" => attach("go"),
        "ruby" => {
            // The runner listens on a port for a debugger to attach to.
            set("DEBUGGING", "true");
            set("DEBUG_PORT", &port.to_string());
            None
        }
        _ => {
            // Java and Kotlin: the JVM of the runner waits for a remote debugger on the port.
            set("GAUGE_DEBUG_OPTS", &port.to_string());
            None
        }
    };
    (env, debugger)
}

fn base() -> Vec<String> {
    words("run --machine-readable --hide-suggestion")
}

fn configuration(
    gauge: &GaugeProject,
    id: &str,
    name: &str,
    args: Vec<String>,
    test: bool,
    env: Vec<(String, String)>,
    debugger: Option<Debugger>,
) -> PluginExecutionConfiguration {
    let name = if gauge.prefix.is_empty() { name.to_owned() } else { format!("{name} ({})", gauge.prefix) };
    PluginExecutionConfiguration {
        launch: PluginLaunchConfiguration {
            config: PluginRunConfiguration {
                id: config_id(id, &gauge.prefix),
                name,
                program: PROGRAM.to_owned(),
                args,
                // Relative to the IDE project; none for the project itself.
                cwd: (!gauge.prefix.is_empty()).then(|| gauge.prefix.clone()),
                test,
                framework: test.then(|| "plugin".to_owned()),
            },
            env,
            debugger,
        },
        output_mode: OutputMode::Pipes,
    }
}

/// The configurations of every Gauge project in the IDE project at `root`.
pub fn configurations(workspace: &mut Workspace, root: &str) -> Vec<PluginExecutionConfiguration> {
    let mut out = Vec::new();
    // Only what every run needs: the options of the active profile are added when a run
    // starts, so that a change of profile applies at once.
    let with = |extra: Vec<String>| base().into_iter().chain(extra).collect::<Vec<_>>();
    for gauge in workspace.all_in(&paths::join(&paths::normalize(root), "manifest.json")) {
        let gauge = &*gauge;
        let (env, debugger) = debugging(&gauge.config.runner);
        let run = tr("Gauge: Specifications", "Gauge: Chạy specification");
        out.push(configuration(gauge, RUN, run, with(Vec::new()), true, Vec::new(), None));
        let parallel = tr("Gauge: Specifications in Parallel", "Gauge: Chạy song song");
        out.push(configuration(gauge, PARALLEL, parallel, with(Vec::new()), true, Vec::new(), None));
        let failed = tr("Gauge: Failed Scenarios", "Gauge: Chạy lại scenario lỗi");
        out.push(configuration(
            gauge,
            FAILED,
            failed,
            words("run --failed --machine-readable"),
            true,
            Vec::new(),
            None,
        ));
        let repeat = tr("Gauge: Repeat Last Run", "Gauge: Lặp lại lần chạy trước");
        out.push(configuration(
            gauge,
            REPEAT,
            repeat,
            words("run --repeat --machine-readable"),
            true,
            Vec::new(),
            None,
        ));
        let debug = tr("Gauge: Debug Specifications", "Gauge: Gỡ lỗi specification");
        out.push(configuration(gauge, DEBUG, debug, with(Vec::new()), true, env, debugger));
        let validate = tr("Gauge: Validate", "Gauge: Kiểm tra dự án");
        out.push(configuration(gauge, VALIDATE, validate, words("validate"), false, Vec::new(), None));
    }
    out
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Failure {
    text: String,
    filename: String,
    message: String,
    #[serde(rename = "lineNo")]
    line: String,
    #[serde(rename = "stackTrace")]
    stack: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Table {
    text: String,
    #[serde(rename = "rowIndex")]
    row: i64,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Outcome {
    status: String,
    time: i64,
    out: String,
    errors: Vec<Failure>,
    #[serde(rename = "beforeHookFailure")]
    before: Option<Failure>,
    #[serde(rename = "afterHookFailure")]
    after: Option<Failure>,
    table: Option<Table>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Line {
    #[serde(rename = "type")]
    kind: String,
    id: String,
    #[serde(rename = "parentId")]
    parent: String,
    name: String,
    filename: String,
    line: i64,
    message: String,
    result: Option<Outcome>,
}

#[derive(Default)]
struct Run {
    /// The options the run was started with.
    options: Vec<String>,
    /// Output that did not end with a line break yet.
    pending: String,
    /// The scenario that is running, which the runner's output belongs to.
    current: Option<String>,
    /// The suites announced, by id.
    suites: HashMap<String, String>,
    /// Suite name → file, and (suite name, test name) → `file:line`: what to run again.
    files: HashMap<String, String>,
    scenarios: HashMap<(String, String), String>,
}

/// The test results of the runs, by configuration.
#[derive(Default)]
pub struct Results {
    runs: HashMap<String, Run>,
}

fn place(file: &str, line: i64) -> Option<Location> {
    let line = u32::try_from(line.max(1) - 1).ok()?;
    let at = Position::new(line, 0);
    (!file.is_empty()).then(|| Location { path: paths::normalize(file), range: Range { start: at, end: at } })
}

fn describe(failure: &Failure) -> String {
    let mut out = String::new();
    for piece in [&failure.text, &failure.message, &failure.stack] {
        let piece = piece.trim();
        if !piece.is_empty() {
            if !out.is_empty() {
                out.push('\n');
            }
            out.push_str(piece);
        }
    }
    out
}

impl Results {
    /// A run of `config` starts: what the last one said is forgotten.
    /// `options`: what the profile added, used again when some of its tests are rerun.
    pub fn started(&mut self, config: &str, options: Vec<String>) {
        self.runs.insert(config.to_owned(), Run { options, ..Run::default() });
    }

    pub fn parse(&mut self, config: &str, chunk: &str) -> Vec<PluginTestEvent> {
        let run = self.runs.entry(config.to_owned()).or_default();
        run.pending.push_str(chunk);
        let mut events = Vec::new();
        while let Some(end) = run.pending.find('\n') {
            let line: String = run.pending.drain(..=end).collect();
            run.line(line.trim(), &mut events);
        }
        events
    }

    /// The arguments that run only the tests with these name paths again.
    pub fn select(&self, config: &str, tests: &[Vec<String>]) -> Option<Vec<String>> {
        let run = self.runs.get(config)?;
        let mut targets = Vec::new();
        for path in tests {
            let target = match path.as_slice() {
                [suite] => run.files.get(suite)?.clone(),
                [suite, test] => run.scenarios.get(&(suite.clone(), test.clone()))?.clone(),
                _ => return None,
            };
            if !targets.contains(&target) {
                targets.push(target);
            }
        }
        if targets.is_empty() {
            return None;
        }
        Some(base().into_iter().chain(run.options.iter().cloned()).chain(targets).collect())
    }
}

impl Run {
    fn line(&mut self, line: &str, events: &mut Vec<PluginTestEvent>) {
        if line.is_empty() {
            return;
        }
        let Ok(event) = serde_json::from_str::<Line>(line) else {
            // Not Gauge's: what a runner printed outside the protocol.
            self.output(line, events);
            return;
        };
        match event.kind.as_str() {
            "specStart" => {
                self.suites.insert(event.id.clone(), event.name.clone());
                self.files.insert(event.name.clone(), event.filename.clone());
                events.push(PluginTestEvent::SuiteStarted(TestStart {
                    id: event.id,
                    parent: None,
                    name: event.name,
                    location: place(&event.filename, event.line),
                }));
            }
            "scenarioStart" => {
                // A scenario run for each row of a data table is one test per row.
                let row = event.result.as_ref().and_then(|r| r.table.as_ref());
                let name = match row {
                    Some(table) if !table.text.trim().is_empty() => format!("{} [{}]", event.name, table.row + 1),
                    _ => event.name.clone(),
                };
                if let Some(suite) = self.suites.get(&event.parent) {
                    let target = format!("{}:{}", event.filename, event.line);
                    self.scenarios.insert((suite.clone(), name.clone()), target);
                }
                let id = self.test_id(&event, row);
                self.current = Some(id.clone());
                events.push(PluginTestEvent::TestStarted(TestStart {
                    id,
                    parent: Some(event.parent).filter(|p| self.suites.contains_key(p)),
                    name,
                    location: place(&event.filename, event.line),
                }));
            }
            "scenarioEnd" => {
                let outcome = event.result.as_ref();
                let id = self.test_id(&event, outcome.and_then(|r| r.table.as_ref()));
                self.current = None;
                let Some(outcome) = outcome else { return };
                let duration_ms = u32::try_from(outcome.time).ok();
                if !outcome.out.trim().is_empty() {
                    events.push(PluginTestEvent::Output(TestOutput {
                        id: id.clone(),
                        text: format!("{}\n", outcome.out),
                    }));
                }
                let failures: Vec<&Failure> =
                    outcome.before.iter().chain(&outcome.errors).chain(outcome.after.iter()).collect();
                events.push(match outcome.status.as_str() {
                    "pass" => PluginTestEvent::Passed(TestPassed { id, duration_ms }),
                    "skip" => {
                        let reason = failures.first().map(|f| describe(f)).filter(|r| !r.is_empty());
                        PluginTestEvent::Skipped(TestSkipped { id, reason })
                    }
                    _ => {
                        let first = failures.first();
                        let line = first.and_then(|f| f.line.trim().parse::<i64>().ok());
                        let file = first.map(|f| f.filename.as_str()).filter(|f| !f.is_empty());
                        PluginTestEvent::Failed(TestFailed {
                            id,
                            duration_ms,
                            message: failures.iter().map(|f| describe(f)).collect::<Vec<_>>().join("\n\n"),
                            expected: None,
                            actual: None,
                            location: file.zip(line).and_then(|(file, line)| place(file, line)),
                        })
                    }
                });
            }
            "specEnd" | "suiteEnd" => {
                let outcome = event.result.as_ref();
                let hooks = outcome.into_iter().flat_map(|r| r.before.iter().chain(r.after.iter()));
                let text: Vec<String> = hooks.map(describe).collect();
                if !text.is_empty() && self.suites.contains_key(&event.id) {
                    events.push(PluginTestEvent::Output(TestOutput {
                        id: event.id,
                        text: format!("{}\n", text.join("\n")),
                    }));
                }
            }
            "out" | "error" | "warning" | "info" | "debug" => self.output(&event.message, events),
            _ => {}
        }
    }

    fn test_id(&self, event: &Line, row: Option<&Table>) -> String {
        match row {
            Some(table) if !table.text.trim().is_empty() => format!("{}#{}", event.id, table.row),
            _ => event.id.clone(),
        }
    }

    fn output(&self, text: &str, events: &mut Vec<PluginTestEvent>) {
        if let Some(id) = &self.current
            && !text.trim().is_empty()
        {
            events.push(PluginTestEvent::Output(TestOutput { id: id.clone(), text: format!("{text}\n") }));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use openidea_plugin::mock::MockHost;

    const OUTPUT: &str = concat!(
        "{\"type\":\"suiteStart\"}\n",
        "{\"type\":\"specStart\",\"id\":\"/p/specs/a.spec\",\"name\":\"Login\",\"filename\":\"/p/specs/a.spec\",\"line\":1}\n",
        "{\"type\":\"scenarioStart\",\"id\":\"/p/specs/a.spec:3\",\"parentId\":\"/p/specs/a.spec\",\"filename\":\"/p/specs/a.spec\",\"line\":4,\"name\":\"Good\",\"result\":{\"time\":0}}\n",
        "{\"type\":\"out\",\"message\":\"hello\"}\n",
        "{\"type\":\"scenarioEnd\",\"id\":\"/p/specs/a.spec:3\",\"parentId\":\"/p/specs/a.spec\",\"filename\":\"/p/specs/a.spec\",\"line\":4,\"name\":\"Good\",\"result\":{\"status\":\"pass\",\"time\":12}}\n",
        "{\"type\":\"scenarioStart\",\"id\":\"/p/specs/a.spec:8\",\"parentId\":\"/p/specs/a.spec\",\"filename\":\"/p/specs/a.spec\",\"line\":9,\"name\":\"Bad\",\"result\":{\"time\":0}}\n",
        "{\"type\":\"scenarioEnd\",\"id\":\"/p/specs/a.spec:8\",\"parentId\":\"/p/specs/a.spec\",\"filename\":\"/p/specs/a.spec\",\"line\":9,\"name\":\"Bad\",\"result\":{\"status\":\"fail\",\"time\":5,\"errors\":[{\"text\":\"Step: Fail\",\"filename\":\"/p/specs/a.spec\",\"message\":\"boom\",\"lineNo\":\"10\",\"stackTrace\":\"at A.java:3\"}]}}\n",
        "{\"type\":\"specEnd\",\"id\":\"/p/specs/a.spec\",\"name\":\"Login\",\"filename\":\"/p/specs/a.spec\",\"line\":1,\"result\":{\"status\":\"fail\",\"time\":0}}\n",
        "{\"type\":\"suiteEnd\",\"result\":{\"status\":\"fail\",\"time\":0}}\n",
    );

    #[test]
    fn reads_test_results_from_chunks() {
        let _host = MockHost::install();
        let mut results = Results::default();
        let (first, second) = OUTPUT.split_at(OUTPUT.len() / 2 + 7);
        let mut events = results.parse("gauge.run", first);
        events.extend(results.parse("gauge.run", second));
        let kinds: Vec<&str> = events
            .iter()
            .map(|e| match e {
                PluginTestEvent::SuiteStarted(_) => "suite",
                PluginTestEvent::TestStarted(_) => "test",
                PluginTestEvent::Passed(_) => "pass",
                PluginTestEvent::Failed(_) => "fail",
                PluginTestEvent::Output(_) => "out",
                _ => "other",
            })
            .collect();
        assert_eq!(kinds, ["suite", "test", "out", "pass", "test", "fail"]);
        let PluginTestEvent::Failed(failed) = &events[5] else { panic!() };
        assert_eq!(failed.message, "Step: Fail\nboom\nat A.java:3");
        assert_eq!(failed.location.as_ref().unwrap().range.start.line, 9);
        let PluginTestEvent::TestStarted(test) = &events[1] else { panic!() };
        assert_eq!(test.parent.as_deref(), Some("/p/specs/a.spec"));
        assert_eq!(test.location.as_ref().unwrap().range.start.line, 3);

        let again = results.select("gauge.run", &[vec!["Login".into(), "Bad".into()]]).unwrap();
        assert_eq!(again, ["run", "--machine-readable", "--hide-suggestion", "/p/specs/a.spec:9"]);
        let spec = results.select("gauge.run", &[vec!["Login".into()]]).unwrap();
        assert_eq!(spec.last().unwrap(), "/p/specs/a.spec");
        assert!(results.select("gauge.run", &[vec!["Unknown".into()]]).is_none());
    }

    #[test]
    fn offers_configurations_with_the_settings() {
        let host = MockHost::install();
        host.add_file("manifest.json", "{\"Language\": \"js\"}");
        host.add_file("sub/manifest.json", "{\"Language\": \"java\"}");
        host.set_setting("environment", "\"ci\"");
        host.set_setting("parallelStreams", "4");
        let mut workspace = Workspace::default();
        let all = configurations(&mut workspace, "/project");
        let find = |id: &str| all.iter().find(|c| c.launch.config.id == id).unwrap();
        let run = find("gauge.run");
        // The options are not part of a configuration: the active profile adds them when a
        // run starts. Until the user saves profiles, the settings are the profile.
        assert_eq!(run.launch.config.args, ["run", "--machine-readable", "--hide-suggestion"]);
        let options = Options::load("/project");
        assert_eq!(options.active().arguments(Purpose::Run, &[]), ["--env", "ci"]);
        assert_eq!(options.active().arguments(Purpose::Parallel, &[]), ["--env", "ci", "--parallel", "-n", "4"]);
        assert_eq!(options.active().arguments(Purpose::Run, &["--env".to_owned()]), [] as [&str; 0]);
        assert_eq!(run.launch.config.cwd, None);
        assert!(run.launch.config.test && run.launch.config.framework.as_deref() == Some("plugin"));
        assert_eq!(find("gauge.failed").launch.config.args, ["run", "--failed", "--machine-readable"]);
        assert!(
            matches!(&find("gauge.debug").launch.debugger, Some(Debugger::AttachChild { kind, .. }) if kind == "node")
        );
        let nested = find("gauge.debug--sub");
        assert_eq!(nested.launch.config.cwd.as_deref(), Some("sub"));
        assert!(nested.launch.debugger.is_none());
        assert!(nested.launch.env.contains(&("GAUGE_DEBUG_OPTS".to_owned(), "5005".to_owned())));
        assert!(!find("gauge.validate").launch.config.test);
    }
}
