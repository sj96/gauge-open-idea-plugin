//! Running specifications: the run configurations of a Gauge project and the test results of
//! their runs (read from the log, see [`crate::console`]).
//!
//! The options of a run are the arguments of its run configuration: the user changes them
//! where the IDE keeps run configurations (Run › Edit Configurations…), in the form the
//! plugin contributes for them (`web/run`). The settings give the arguments a configuration
//! starts with.

use crate::console::{Catalog, Console, SpecEntry};
use crate::i18n::tr;
use crate::paths;
use crate::project::{GaugeProject, Workspace};
use openidea_plugin::{
    Debugger, OutputMode, PluginExecutionConfiguration, PluginLaunchConfiguration, PluginRunConfiguration,
    PluginTestEvent, host,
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
    pub fail_safe: bool,
    pub install_plugins: bool,
    /// `--log-level`; empty for Gauge's `info`.
    pub log_level: String,
    /// Anything else, as typed on a command line.
    pub arguments: String,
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
    /// The options the settings describe: what a run configuration starts with.
    pub fn from_settings() -> Self {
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
    pub fn tidy(mut self) -> Self {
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

/// What kind of command line a configuration has: decides what its form can change.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Shape {
    /// `gauge run` with options.
    Run,
    /// `gauge run --failed`: Gauge takes no other option with it.
    Failed,
    /// `gauge run --repeat`: the same.
    Repeat,
    /// Not a run (`gauge validate`).
    Other,
}

/// The kind of command line `args` are.
pub fn shape(args: &[String]) -> Shape {
    let has = |names: &[&str]| args.iter().any(|a| names.contains(&a.as_str()));
    match args.first().map(String::as_str) {
        Some("run") if has(&["--failed", "-f"]) => Shape::Failed,
        Some("run") if has(&["--repeat"]) => Shape::Repeat,
        Some("run") => Shape::Run,
        _ => Shape::Other,
    }
}

impl Profile {
    /// The options the arguments of a run configuration say: what its form shows. What
    /// the form has no field for stays, as typed, in "more arguments".
    pub fn from_arguments(args: &[String]) -> Self {
        let mut p = Profile::default();
        let mut rest: Vec<String> = Vec::new();
        let mut args = args.iter().skip_while(|a| a.as_str() == "run").peekable();
        while let Some(arg) = args.next() {
            let (name, inline) = match arg.split_once('=') {
                Some((name, value)) if name.starts_with('-') => (name, Some(value.to_owned())),
                _ => (arg.as_str(), None),
            };
            let mut value = |inline: Option<String>| inline.or_else(|| args.next().cloned()).unwrap_or_default();
            let number = |text: String| text.trim().parse::<u32>().unwrap_or(0);
            match name {
                // What every run of the IDE has: the log the test tree is read from.
                "--simple-console" | "--verbose" | "-v" | "--hide-suggestion" => {}
                "--env" | "-e" => {
                    let value = value(inline);
                    p.environments.extend(value.split(',').map(str::trim).filter(|e| !e.is_empty()).map(str::to_owned));
                }
                "--tags" | "-t" => p.tags = value(inline),
                "--table-rows" | "-r" => p.table_rows = value(inline),
                "--scenario" => {
                    let value = value(inline);
                    p.scenarios = if p.scenarios.is_empty() { value } else { format!("{}\n{value}", p.scenarios) };
                }
                "--parallel" | "-p" => p.parallel = inline.as_deref() != Some("false"),
                "-n" | "--n" => p.streams = number(value(inline)),
                "--group" | "-g" => p.group = number(value(inline)),
                // `--strategy` and `--sort` take their value only after `=`.
                "--strategy" => p.strategy = inline.filter(|s| s == "eager").unwrap_or_default(),
                "--only" => p.parallel_only_tags = value(inline),
                "--max-retries-count" | "-c" => p.retries = number(value(inline)),
                "--retry-only" => p.retry_only_tags = value(inline),
                "--sort" | "-s" => p.sort = inline.filter(|s| s == "random").unwrap_or_else(|| "alpha".to_owned()),
                "--random-seed" => p.random_seed = value(inline),
                "--fail-safe" => p.fail_safe = inline.as_deref() != Some("false"),
                "--install-plugins" | "-i" => p.install_plugins = inline.as_deref() != Some("false"),
                "--log-level" | "-l" => p.log_level = value(inline),
                _ => rest.push(quoted(arg)),
            }
        }
        p.arguments = rest.join(" ");
        p
    }

    /// The arguments of a run configuration with these options.
    pub fn command(self) -> Vec<String> {
        base().into_iter().chain(self.tidy().arguments(Purpose::Run, &[])).collect()
    }
}

/// Splits what was typed on a command line: quotes keep words together.
fn words(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut word = String::new();
    let mut open = false;
    let mut quote = None;
    for c in text.chars() {
        match quote {
            Some(q) if c == q => quote = None,
            Some(_) => word.push(c),
            None if c == '\'' || c == '"' => {
                quote = Some(c);
                open = true;
            }
            None if c.is_whitespace() => {
                if open || !word.is_empty() {
                    out.push(std::mem::take(&mut word));
                }
                open = false;
            }
            None => word.push(c),
        }
    }
    if open || !word.is_empty() {
        out.push(word);
    }
    out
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
    words("run --simple-console --verbose --hide-suggestion")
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
    // What the settings ask for is where a configuration starts; the user's own version of
    // it (Edit Configurations…) replaces it.
    let settings = Profile::from_settings();
    let with = |purpose: Purpose| base().into_iter().chain(settings.arguments(purpose, &[])).collect::<Vec<_>>();
    for gauge in workspace.all_in(&paths::join(&paths::normalize(root), "manifest.json")) {
        let gauge = &*gauge;
        let (env, debugger) = debugging(&gauge.config.runner);
        let run = tr("Gauge: Specifications", "Gauge: Chạy specification");
        out.push(configuration(gauge, RUN, run, with(Purpose::Run), true, Vec::new(), None));
        let parallel = tr("Gauge: Specifications in Parallel", "Gauge: Chạy song song");
        out.push(configuration(gauge, PARALLEL, parallel, with(Purpose::Parallel), true, Vec::new(), None));
        let failed = tr("Gauge: Failed Scenarios", "Gauge: Chạy lại scenario lỗi");
        out.push(configuration(
            gauge,
            FAILED,
            failed,
            words("run --failed --simple-console --verbose"),
            true,
            Vec::new(),
            None,
        ));
        let repeat = tr("Gauge: Repeat Last Run", "Gauge: Lặp lại lần chạy trước");
        out.push(configuration(
            gauge,
            REPEAT,
            repeat,
            words("run --repeat --simple-console --verbose"),
            true,
            Vec::new(),
            None,
        ));
        let debug = tr("Gauge: Debug Specifications", "Gauge: Gỡ lỗi specification");
        out.push(configuration(gauge, DEBUG, debug, with(Purpose::Debug), true, env, debugger));
        let validate = tr("Gauge: Validate", "Gauge: Kiểm tra dự án");
        out.push(configuration(gauge, VALIDATE, validate, words("validate"), false, Vec::new(), None));
    }
    out
}

/// The specifications of a Gauge project, for reading the log of a run in it.
pub fn catalog(gauge: &GaugeProject) -> Catalog {
    let specs = gauge.specs().map(|(rel, spec)| SpecEntry {
        file: gauge.absolute(rel),
        rel: rel.to_owned(),
        heading: spec.heading.clone(),
        line: spec.line,
        scenarios: spec.scenarios.iter().map(|s| (s.heading.clone(), s.line)).collect(),
    });
    Catalog { root: gauge.root(), specs: specs.collect() }
}

/// The test results of the runs, by configuration.
#[derive(Default)]
pub struct Results {
    runs: HashMap<String, Console>,
}

impl Results {
    /// A run of `config` starts: what the last one said is forgotten.
    pub fn started(&mut self, config: &str, catalog: Catalog) {
        self.runs.insert(config.to_owned(), Console::new(catalog));
    }

    /// Whether the run of `config` still needs the specifications of its project: a run
    /// the IDE started by itself (from its toolbar) was not announced.
    pub fn needs_catalog(&self, config: &str) -> bool {
        self.runs.get(config).is_none_or(|run| !run.known)
    }

    pub fn learn(&mut self, config: &str, catalog: Catalog) {
        self.runs.entry(config.to_owned()).or_default().learn(catalog);
    }

    pub fn parse(&mut self, config: &str, chunk: &str) -> Vec<PluginTestEvent> {
        self.runs.entry(config.to_owned()).or_default().parse(chunk)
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
        // The IDE takes these in place of the configuration's own: what the settings ask for.
        let settings = Profile::from_settings().arguments(Purpose::Run, &[]);
        Some(base().into_iter().chain(settings).chain(targets).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use openidea_plugin::mock::MockHost;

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
        // The log a person reads, not machine-readable events; then what the settings ask for.
        assert_eq!(
            run.launch.config.args,
            ["run", "--simple-console", "--verbose", "--hide-suggestion", "--env", "ci"]
        );
        assert_eq!(find("gauge.parallel").launch.config.args[4..], ["--env", "ci", "--parallel", "-n", "4"]);
        assert_eq!(run.launch.config.cwd, None);
        assert!(run.launch.config.test && run.launch.config.framework.as_deref() == Some("plugin"));
        assert_eq!(find("gauge.failed").launch.config.args, ["run", "--failed", "--simple-console", "--verbose"]);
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
