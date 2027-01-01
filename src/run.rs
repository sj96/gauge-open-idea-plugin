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
    PluginTestEvent, Project, host,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::time::{Duration, Instant};

pub const PROGRAM: &str = "gauge";
/// The variable that tells Gauge where its plugins and configuration are.
pub const HOME: &str = "GAUGE_HOME";

/// The folder set as Gauge's home in the settings, if any.
pub fn home() -> Option<String> {
    host::setting_string("gaugeHome").map(|home| home.trim().to_owned()).filter(|home| !home.is_empty())
}

thread_local! {
    /// The home of the settings that was last tried, and whether the IDE takes it.
    static HOME_TAKEN: std::cell::RefCell<Option<(String, bool)>> = const { std::cell::RefCell::new(None) };
}

/// The home of the settings, where the IDE lets the plugin give it. An IDE that was
/// itself started with GAUGE_HOME refuses a second one, for a command and for a run
/// configuration alike (a run configuration with it would not start at all): that is
/// found out once for a value, by starting `gauge --version` with it.
pub fn usable_home() -> Option<String> {
    let home = home()?;
    let known = HOME_TAKEN.with_borrow(|taken| taken.as_ref().filter(|(of, _)| *of == home).map(|(_, taken)| *taken));
    let taken = known.unwrap_or_else(|| {
        let probe = host::Command::new(PROGRAM).arg("--version").env(HOME, &home);
        let taken = !matches!(host::run_command(&probe, None, None), Err(openidea_plugin::Error::Invalid(why)) if why.contains(HOME));
        HOME_TAKEN.set(Some((home.clone(), taken)));
        taken
    });
    taken.then_some(home)
}

/// Does `start` with a gauge command that has the home of the settings; where the IDE's
/// own environment has that variable already, with the command as it is.
pub fn with_home<T>(
    command: &host::Command,
    start: impl Fn(&host::Command) -> Result<T, openidea_plugin::Error>,
) -> Result<T, openidea_plugin::Error> {
    let Some(home) = usable_home() else { return start(command) };
    match start(&command.clone().env(HOME, &home)) {
        Err(openidea_plugin::Error::Invalid(why)) if why.contains(HOME) => {
            HOME_TAKEN.set(Some((home, false)));
            start(command)
        }
        other => other,
    }
}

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

/// How the Run console colours the log Gauge prints. The log is Gauge's plain one (the
/// test tree is read from it, and Gauge's own colours do not reach a console that is not
/// a terminal on Windows): the IDE colours it by these rules, in Gauge's colours, a
/// specification cyan, a scenario yellow, what failed red, the totals green or red.
/// They are of every Run console of the window: each matches a line only Gauge prints so.
pub fn console_rules() -> Vec<openidea_plugin::ConsoleRule> {
    use openidea_plugin::ConsoleRule;
    let rule = |pattern: &str, colour: Option<&str>, styles: &[&str]| ConsoleRule {
        foreground: colour.map(str::to_owned),
        styles: styles.iter().map(|s| (*s).to_owned()).collect(),
        whole_line: true,
        ..ConsoleRule::new(pattern)
    };
    let mut rules = Vec::new();
    // (A run in parallel streams names the stream before each line.)
    for start in ["^", r"^\[runner: +\d+\] "] {
        rules.push(rule(&format!(r"{start}# \S.*$"), Some("cyan"), &["bold"]));
        rules.push(rule(&format!(r"{start}  ## \S.*$"), Some("yellow"), &["bold"]));
        // What went wrong, as Gauge lays it out under the step.
        rules.push(rule(&format!(r"{start} {{8}}Failed Step: .*$"), Some("red"), &["bold"]));
        rules.push(rule(&format!(r"{start} {{8}}Error Message: .*$"), Some("red"), &["bold"]));
        rules.push(rule(&format!(r"{start} {{8}}Specification: \S.*:\d+$"), Some("red"), &[]));
        rules.push(rule(&format!(r"{start} {{8}}Stacktrace: ?$"), Some("red"), &[]));
        // (Written so that the IDE takes it: it refuses a rule, and with it the whole list,
        // when two of its repetitions can match the same text, as `\S+\(.*\)` can.)
        rules.push(rule(&format!(r"{start} {{8}}\s*at [^(]*\([^)]*\)$"), Some("red"), &["dim"]));
    }
    // The totals: red when anything failed, green when nothing did.
    let totals = r"^(Specifications|Scenarios):\t\d+ executed\t\d+ passed\t";
    rules.push(rule(&format!(r"{totals}[1-9]\d* failed\t\d+ skipped$"), Some("red"), &["bold"]));
    rules.push(rule(&format!(r"{totals}0 failed\t\d+ skipped$"), Some("green"), &["bold"]));
    rules.push(rule(r"^Total time taken: \S.*$", None, &["dim"]));
    rules.push(rule(r"^Successfully generated \S+ to => .*$", None, &["dim"]));
    rules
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
    // The class path prepared for the runner of a Maven project: its dependencies are on it.
    let mut env = env;
    if let Some(classpath) = &gauge.runner().classpath {
        env.push((crate::runner::CLASSPATH.to_owned(), classpath.clone()));
    }
    if let Some(home) = usable_home() {
        env.push((HOME.to_owned(), home));
    }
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

/// How the class path of a project of the Java runner is prepared: by Maven or by Gradle.
pub fn build_of(project: &Project, gauge: &GaugeProject) -> Option<crate::runner::Build> {
    if !matches!(gauge.config.runner.as_str(), "java" | "kotlin") {
        return None;
    }
    crate::runner::Build::of(&|file| project.read_file(&gauge.host_path(file)).ok())
}

/// The class path of a project whose dependencies the plugin had Maven or Gradle copy (see
/// `runner`): known from the files alone, so a run has it as soon as the folder is there.
pub fn prepared_classpath(project: &Project, gauge: &GaugeProject) -> Option<String> {
    let build = build_of(project, gauge)?;
    let there =
        project.stat(&gauge.host_path(&build.libraries)).is_ok_and(|s| s.kind == openidea_plugin::FileKind::Directory);
    there.then(|| build.classpath(project, &gauge.root())).flatten()
}

/// How many specifications and folders get a configuration of their own. The IDE takes at
/// most 1000 configurations of a plugin; past this the run of a file uses the shared one.
const MAX_TARGETS: usize = 400;

/// The id of the configuration that runs the file or folder `rel` of a Gauge project. The
/// IDE names the tab of a run after its configuration: one for each is how a run of
/// `checkout.spec` is told from a run of `refund.spec`.
pub fn target_id(prefix: &str, rel: &str) -> String {
    // FNV-1a: ids are short (64 characters at most) and made of a-z, 0-9, '.', '-', '_'.
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in prefix.bytes().chain([0]).chain(rel.bytes()) {
        hash = (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("gauge.at.{:012x}", hash & 0xffff_ffff_ffff)
}

/// The files and folders of a Gauge project that have a configuration of their own, with the
/// name of each: folders first (outermost first), then specifications.
pub fn targets(gauge: &GaugeProject) -> Vec<(String, String)> {
    // (A project may hold a hundred thousand specifications and this is asked often: the
    // folders are taken where the folder changes, and only the files that get a
    // configuration are kept.)
    let mut files: Vec<&str> = Vec::new();
    let mut folders = std::collections::BTreeSet::new();
    let mut names: HashMap<&str, usize> = HashMap::new();
    let mut last = "";
    for (rel, _) in gauge.specs() {
        *names.entry(paths::name(rel)).or_default() += 1;
        let mut dir = paths::parent(rel);
        if dir != last {
            last = dir;
            while !dir.is_empty() && folders.insert(dir.to_owned()) {
                dir = paths::parent(dir);
            }
        }
        if files.len() < MAX_TARGETS {
            files.push(rel);
        }
    }
    let mut out: Vec<(String, String)> =
        folders.into_iter().map(|dir| (dir.clone(), format!("Gauge: {dir}"))).collect();
    for rel in files {
        let name = paths::name(rel);
        // Two files of the same name are told apart by their folder.
        let label = if names[name] > 1 && !paths::parent(rel).is_empty() {
            format!("Gauge: {name} ({})", paths::parent(rel))
        } else {
            format!("Gauge: {name}")
        };
        out.push((rel.to_owned(), label));
    }
    out.truncate(MAX_TARGETS);
    out
}

/// The file or folder the configuration `id` runs, when it is one of `gauge`'s own.
pub fn target_of(gauge: &GaugeProject, id: &str) -> Option<String> {
    let id = id.rsplit(':').next().unwrap_or(id);
    if !id.starts_with("gauge.at.") {
        return None;
    }
    targets(gauge).into_iter().map(|(rel, _)| rel).find(|rel| target_id(&gauge.prefix, rel) == id)
}

/// The arguments the user gave "Gauge: Specifications" in Edit Configurations… (the IDE
/// keeps them in `.openidea/run.toml`): the configurations of single files and folders run
/// with the same options.
fn saved_arguments(project: &Project, id: &str) -> Option<Vec<String>> {
    let wanted = format!("id = \"plugin:sj96.gauge:{id}\"");
    for file in [".openidea/run.local.toml", ".openidea/run.toml"] {
        let Ok(text) = project.read_file(file) else { continue };
        for block in text.split("[[configurations]]") {
            if !block.lines().any(|line| line.trim() == wanted) {
                continue;
            }
            let Some(at) = block.find("\nargs = [") else { continue };
            return Some(strings(&block[at + "\nargs = [".len()..]));
        }
    }
    None
}

/// The strings of a TOML array, from after its `[` to its `]`.
fn strings(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        match c {
            ']' => break,
            '\'' => out.push(chars.by_ref().take_while(|c| *c != '\'').collect()),
            '"' => {
                let mut word = String::new();
                while let Some(c) = chars.next() {
                    match c {
                        '"' => break,
                        '\\' => match chars.next() {
                            Some('n') => word.push('\n'),
                            Some('t') => word.push('\t'),
                            Some('u') => {
                                let code: String = chars.by_ref().take(4).collect();
                                word.extend(u32::from_str_radix(&code, 16).ok().and_then(char::from_u32));
                            }
                            Some(other) => word.push(other),
                            None => break,
                        },
                        other => word.push(other),
                    }
                }
                out.push(word);
            }
            _ => {}
        }
    }
    out
}

/// The configurations of every Gauge project in the IDE project at `root`.
pub fn configurations(workspace: &mut Workspace, root: &str) -> Vec<PluginExecutionConfiguration> {
    let mut out = Vec::new();
    // What the settings ask for is where a configuration starts; the user's own version of
    // it (Edit Configurations…) replaces it.
    let settings = Profile::from_settings();
    let with = |purpose: Purpose| base().into_iter().chain(settings.arguments(purpose, &[])).collect::<Vec<_>>();
    let manifest = paths::join(&paths::normalize(root), "manifest.json");
    let project = host::project_of(&manifest);
    for gauge in workspace.all_in(&manifest) {
        // The specifications are what the configurations of single files are made of.
        if let Some(project) = &project {
            gauge.pump(project, Instant::now() + Duration::from_millis(700));
            // Prepared in an earlier session, or a moment ago: the runs use it from now on.
            if gauge.runner().classpath.is_none()
                && let Some(classpath) = prepared_classpath(project, gauge)
            {
                let mut facts = gauge.runner().clone();
                facts.classpath = Some(classpath);
                let asked = gauge.runner_asked;
                gauge.set_runner(facts);
                gauge.runner_asked = asked;
            }
        }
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
        // One for each folder and each specification, with the options of "Gauge:
        // Specifications" as the user left them: the tab of a run carries its name.
        let saved = project.as_ref().and_then(|p| saved_arguments(p, &config_id(RUN, &gauge.prefix)));
        let shared = saved.filter(|args| shape(args) == Shape::Run).unwrap_or_else(|| with(Purpose::Run));
        for (rel, name) in targets(gauge) {
            let args = shared.iter().cloned().chain([rel.clone()]).collect();
            let mut one = configuration(gauge, RUN, &name, args, true, Vec::new(), None);
            one.launch.config.id = target_id(&gauge.prefix, &rel);
            out.push(one);
        }
    }
    out
}

/// The specifications of a Gauge project, for reading the log of a run in it: those in the
/// files and folders `under` (relative, a line after a colon is left out), all of them when
/// there are none. A run of one file in a project of a hundred thousand needs one.
pub fn catalog(gauge: &GaugeProject, under: &[String]) -> Catalog {
    let places: Vec<&str> = under
        .iter()
        .map(|place| match place.rsplit_once(':') {
            Some((file, line)) if !line.is_empty() && line.bytes().all(|b| b.is_ascii_digit()) => file,
            _ => place.as_str(),
        })
        .collect();
    let within = |rel: &str| {
        places.is_empty()
            || places.iter().any(|p| rel == *p || rel.strip_prefix(p).is_some_and(|rest| rest.starts_with('/')))
    };
    let specs = gauge.specs().filter(|(rel, _)| within(rel)).map(|(rel, spec)| SpecEntry {
        file: gauge.absolute(rel),
        rel: rel.to_owned(),
        heading: spec.heading.clone(),
        line: spec.line,
        scenarios: spec.detail.as_ref().map(|d| d.scenarios.iter().map(|s| (s.heading.clone(), s.line)).collect()),
    });
    Catalog { root: gauge.root(), specs: specs.collect(), read: Some(scenarios_in) }
}

/// The scenarios of the specification in `file`, read from the file: see `SpecEntry`.
fn scenarios_in(file: &str) -> Vec<(String, u32)> {
    let text = host::project_of(file).and_then(|project| project.read_file(file).ok());
    let Some(text) = text else { return Vec::new() };
    use crate::gauge::parse::{Document, FileKind, NoFiles};
    let doc = Document::parse(FileKind::Spec, &text, Default::default(), &NoFiles);
    doc.spec.scenarios.iter().map(|s| (s.heading.text.clone(), s.heading.line as u32)).collect()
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

    /// The log of a run in colours: each rule takes the lines Gauge prints so, and no line
    /// of what a runner or another program prints. (The console showed the log in one colour.)
    #[test]
    fn colours_the_log_gauge_prints_and_nothing_else() {
        let rules = console_rules();
        let colour = |line: &str| -> Option<(String, bool)> {
            rules.iter().find(|r| regex::Regex::new(&r.pattern).unwrap().is_match(line)).map(|r| {
                assert!(r.whole_line && r.enabled && r.pattern.len() <= 512, "{}", r.pattern);
                (r.foreground.clone().unwrap_or_default(), r.styles.iter().any(|s| s == "bold"))
            })
        };
        let is = |c: &str, bold: bool| Some((c.to_owned(), bold));
        let real = include_str!("../integration/gauge/console-verbose.txt");
        let parallel = include_str!("../integration/gauge/console-parallel.txt");
        let of = |text: &str, wanted: &str| -> Vec<Option<(String, bool)>> {
            text.lines().filter(|l| l.contains(wanted)).map(|l| colour(l)).collect()
        };
        assert_eq!(colour("# Refund"), is("cyan", true));
        assert_eq!(colour("  ## Refund more than was paid"), is("yellow", true));
        assert_eq!(colour("[runner:  1] # Login"), is("cyan", true));
        assert_eq!(colour("[runner:  1]   ## A customer signs in"), is("yellow", true));
        assert!(!of(real, "## ").is_empty() && of(real, "## ").iter().all(|c| *c == is("yellow", true)));
        assert!(!of(parallel, "## ").is_empty() && of(parallel, "## ").iter().all(|c| *c == is("yellow", true)));
        assert_eq!(of(real, "Failed Step: "), [is("red", true)]);
        assert_eq!(of(real, "Error Message: "), [is("red", true)]);
        assert_eq!(of(real, "        Specification: "), [is("red", false)]);
        assert_eq!(of(real, "Stacktrace:"), [is("red", false)]);
        assert!(of(real, "\tat shop.Steps.refund").iter().all(|c| *c == is("red", false)));
        assert_eq!(of(real, "Specifications:\t"), [is("red", true)]);
        assert_eq!(of(real, "Scenarios:\t"), [is("red", true)]);
        assert_eq!(colour("Specifications:\t4 executed\t4 passed\t0 failed\t0 skipped"), is("green", true));
        assert_eq!(of(real, "Total time taken"), [is("", false)]);
        // The steps and what the runner prints keep the colour of the console; so do lines
        // of other programs that only look alike.
        for plain in [
            "      * Sign in as \"An\"",
            "signed in as An",
            "#include <stdio.h>",
            "#!/bin/sh",
            "## a heading of a README",
            "    at main (app.js:3:1)",
            "Tests: 3 executed, 1 failed",
            "3 passed, 1 failed",
            "Specification: the draft",
            "Error Message: x",
        ] {
            assert_eq!(colour(plain), None, "{plain}");
        }
    }
    use openidea_plugin::mock::MockHost;

    #[test]
    fn a_file_and_a_folder_have_a_configuration_with_the_options_the_user_saved() {
        let host = MockHost::install();
        host.add_file("manifest.json", "{\"Language\": \"js\"}");
        host.add_file("specs/account/login.spec", "# Login\n## In\n* a\n");
        host.add_file("specs/admin/login.spec", "# Login\n## In\n* a\n");
        host.add_file("specs/orders/refund.spec", "# Refund\n## Full\n* a\n");
        // What Edit Configurations… wrote for "Gauge: Specifications".
        let saved = "[[configurations]]\nid = \"plugin:sj96.gauge:gauge.run\"\nname = \"Gauge: Specifications\"\nargs = [\"run\", \"--simple-console\", \"--verbose\", \"--tags\", 'smoke & \"a b\"']\ncwd = \"/project\"\n";
        host.add_file(".openidea/run.toml", saved);
        let mut workspace = Workspace::default();
        let all = configurations(&mut workspace, "/project");
        let named =
            |name: &str| all.iter().find(|c| c.launch.config.name == name).map(|c| c.launch.config.args.join(" "));
        assert_eq!(
            named("Gauge: refund.spec").unwrap(),
            "run --simple-console --verbose --tags smoke & \"a b\" specs/orders/refund.spec"
        );
        assert_eq!(
            named("Gauge: specs/orders").unwrap(),
            "run --simple-console --verbose --tags smoke & \"a b\" specs/orders"
        );
        // Two files of one name: the folder tells them apart.
        assert!(
            named("Gauge: login.spec (specs/account)").is_some() && named("Gauge: login.spec (specs/admin)").is_some()
        );
        let mut ids: Vec<&str> = all.iter().map(|c| c.launch.config.id.as_str()).collect();
        assert!(ids.iter().all(|id| id.len() <= 64 && id.starts_with("gauge.")));
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), all.len(), "every id once");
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
