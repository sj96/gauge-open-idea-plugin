//! Running specifications: the run configurations of a Gauge project, and the test results
//! read from what `gauge run --machine-readable` prints.

use crate::i18n::tr;
use crate::paths;
use crate::project::{GaugeProject, Workspace};
use openidea_plugin::{
    Debugger, Location, OutputMode, PluginExecutionConfiguration, PluginLaunchConfiguration, PluginRunConfiguration,
    PluginTestEvent, Position, Range, TestFailed, TestOutput, TestPassed, TestSkipped, TestStart, host,
};
use serde::Deserialize;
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

/// The arguments the settings add to every run.
pub fn options() -> Vec<String> {
    let mut out = Vec::new();
    let text = |key: &str| host::setting_string(key).map(|v| v.trim().to_owned()).filter(|v| !v.is_empty());
    let number = |key: &str| host::setting_number(key).filter(|n| *n >= 1.0).map(|n| n as u32);
    if let Some(environment) = text("environment") {
        out.extend(["--env".to_owned(), environment]);
    }
    if let Some(tags) = text("tags") {
        out.extend(["--tags".to_owned(), tags]);
    }
    if let Some(retries) = number("maxRetries").filter(|n| *n > 1) {
        out.extend(["--max-retries-count".to_owned(), retries.to_string()]);
        if let Some(only) = text("retryOnlyTags") {
            out.extend(["--retry-only".to_owned(), only]);
        }
    }
    if let Some(sort) = text("sort").filter(|s| s == "alpha" || s == "random") {
        out.push(format!("--sort={sort}"));
    }
    if let Some(level) = text("logLevel").filter(|l| l != "info") {
        out.extend(["--log-level".to_owned(), level]);
    }
    if host::setting_bool("installPlugins").unwrap_or(false) {
        out.push("--install-plugins".to_owned());
    }
    out.extend(text("arguments").map(|a| words(&a)).unwrap_or_default());
    out
}

/// The arguments of a parallel run.
pub fn parallel_options() -> Vec<String> {
    let mut out = vec!["--parallel".to_owned()];
    if let Some(streams) = host::setting_number("parallelStreams").filter(|n| *n >= 1.0) {
        out.extend(["-n".to_owned(), (streams as u32).to_string()]);
    }
    if let Some(strategy) = host::setting_string("parallelStrategy").filter(|s| s == "eager") {
        out.push(format!("--strategy={strategy}"));
    }
    // Experimental (`allow_filtered_parallel_execution`): only these tags run in parallel.
    if let Some(only) = host::setting_string("parallelOnlyTags").map(|t| t.trim().to_owned()).filter(|t| !t.is_empty())
    {
        out.extend(["--only".to_owned(), only]);
    }
    out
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
    let options = options();
    let with = |extra: Vec<String>| base().into_iter().chain(options.iter().cloned()).chain(extra).collect::<Vec<_>>();
    for gauge in workspace.all_in(&paths::join(&paths::normalize(root), "manifest.json")) {
        let gauge = &*gauge;
        let (env, debugger) = debugging(&gauge.config.runner);
        let run = tr("Gauge: Specifications", "Gauge: Chạy specification");
        out.push(configuration(gauge, RUN, run, with(Vec::new()), true, Vec::new(), None));
        let parallel = tr("Gauge: Specifications in Parallel", "Gauge: Chạy song song");
        out.push(configuration(gauge, PARALLEL, parallel, with(parallel_options()), true, Vec::new(), None));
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
    pub fn started(&mut self, config: &str) {
        self.runs.remove(config);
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
        Some(base().into_iter().chain(options()).chain(targets).collect())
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
        assert_eq!(run.launch.config.args, ["run", "--machine-readable", "--hide-suggestion", "--env", "ci"]);
        assert_eq!(run.launch.config.cwd, None);
        assert!(run.launch.config.test && run.launch.config.framework.as_deref() == Some("plugin"));
        assert!(find("gauge.parallel").launch.config.args.ends_with(&["--parallel".into(), "-n".into(), "4".into()]));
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
