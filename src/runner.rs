//! What Gauge's own runner knows: the steps it would run, wherever they are implemented.
//!
//! The plugin reads step implementations from the sources of the project. A runner finds more:
//! steps in a library the project depends on (a Maven dependency), or registered in a way the
//! source does not show. So the plugin also asks Gauge: it starts `gauge daemon --lsp` (what
//! Gauge's editor plugins talk to), which starts the runner, and asks two things — every step
//! the runner has (a completion request on an empty step) and the steps of the specifications
//! that have no implementation (its diagnostics). A step Gauge has and the sources do not is a
//! step from a library.
//!
//! A Java runner needs the class path of the project to see its dependencies. For a Maven
//! project the plugin has Maven compile the tests and copy the dependencies to one folder
//! (`target/gauge-openidea/<pom>`), so that the class path is short: the IDE passes at most
//! 4 KiB in an environment variable, a list of the jars of a real project is longer.

use crate::project::{JarFacts, LibraryMethod};
use openidea_plugin::host::{self, Child, Command, Project};
use serde_json::{Value, json};
use std::time::{Duration, Instant};

/// The program that builds a Maven project (`process:mvn`, optional).
pub const MAVEN: &str = "mvn";
/// Gauge's Java runner takes its class path from here instead of compiling the project itself.
pub const CLASSPATH: &str = "gauge_custom_classpath";
/// Longest value of an environment variable the IDE passes to a program.
const MAX_ENV: usize = 4096;
/// A build that takes longer is given up (Maven downloading the dependencies the first time).
const BUILD_LIMIT: Duration = Duration::from_secs(300);
/// A runner that has not answered by then is given up.
const ASK_LIMIT: Duration = Duration::from_secs(60);
/// The diagnostics come one file after the other: this long without one means they are all in.
const QUIET: Duration = Duration::from_millis(700);
/// How long the diagnostics are waited for after the steps arrived.
const DIAGNOSTICS_LIMIT: Duration = Duration::from_secs(8);

/// What Gauge answered.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Answer {
    /// Every step Gauge offers: implemented ones, and ones only used so far.
    pub steps: Vec<String>,
    /// Places (absolute path, 0-based line) of steps without an implementation.
    pub missing: Vec<(String, u32)>,
    /// Gauge told the problems of the files: `missing` is all there is.
    pub diagnosed: bool,
    /// The files the runner reads for steps (absolute), when it told them.
    pub files: Option<Vec<String>>,
}

/// The messages of one conversation with `gauge daemon --lsp`.
pub struct Session {
    root: String,
    probe: String,
    buffer: String,
    steps: Option<Vec<String>>,
    missing: Vec<(String, u32)>,
    answered: Option<Instant>,
    last_diagnostics: Option<Instant>,
    /// Gauge told the problems of the files at least once.
    diagnosed: bool,
    /// What Gauge said the last time it was asked, and how many times it was.
    said: Option<(Vec<String>, Vec<(String, u32)>)>,
    rounds: u32,
    /// The files the runner reads for steps. Not every runner tells (Go's does not answer),
    /// so nothing waits for it.
    files: Option<Vec<String>>,
    asks_files: bool,
}

/// Gauge is asked until it says the same twice, at most this many times: a runner that is
/// still reading the class path answers with the steps it has so far.
const ROUNDS: u32 = 5;

fn frame(message: &Value) -> String {
    let body = message.to_string();
    format!("Content-Length: {}\r\n\r\n{body}", body.len())
}

fn uri_of(path: &str) -> String {
    let mut out = String::from(if path.starts_with('/') { "file://" } else { "file:///" });
    for byte in path.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'/' | b'-' | b'_' | b'.' | b'~' | b':' => out.push(byte as char),
            other => out.push_str(&format!("%{other:02X}")),
        }
    }
    out
}

fn path_of(uri: &str) -> String {
    let rest = uri.strip_prefix("file://").unwrap_or(uri);
    let mut bytes = Vec::with_capacity(rest.len());
    let raw = rest.as_bytes();
    let mut at = 0;
    while at < raw.len() {
        let hex = (raw[at] == b'%').then(|| rest.get(at + 1..at + 3)).flatten();
        match hex.and_then(|h| u8::from_str_radix(h, 16).ok()) {
            Some(byte) => {
                bytes.push(byte);
                at += 3;
            }
            None => {
                bytes.push(raw[at]);
                at += 1;
            }
        }
    }
    let path = String::from_utf8_lossy(&bytes).replace('\\', "/");
    // file:///C:/project → C:/project
    match path.as_bytes() {
        [b'/', drive, b':', ..] if drive.is_ascii_alphabetic() => path[1..].to_owned(),
        _ => path,
    }
}

impl Session {
    /// The conversation about the Gauge project at `root`, with a specifications directory of
    /// it, and the first message to send.
    pub fn open(root: &str, specs_dir: &str) -> (Self, String) {
        let root = root.trim_end_matches('/').to_owned();
        let dir = specs_dir.trim_matches('/');
        // A specification that is not on disk: an empty step to complete.
        let probe = format!("{root}/{}{}openidea-probe.spec", dir, if dir.is_empty() { "" } else { "/" });
        let first = json!({
            "jsonrpc": "2.0", "id": 1, "method": "initialize",
            "params": {
                "processId": null, "rootPath": root, "rootUri": uri_of(&root),
                "capabilities": { "textDocument": { "publishDiagnostics": {} } },
            },
        });
        let session = Self {
            root,
            probe,
            buffer: String::new(),
            steps: None,
            missing: Vec::new(),
            answered: None,
            last_diagnostics: None,
            diagnosed: false,
            said: None,
            rounds: 0,
            files: None,
            asks_files: true,
        };
        (session, frame(&first))
    }

    /// For a runner that cannot tell the files it reads: Gauge's daemon ends when it is asked
    /// for them with such a runner (checked with gauge 1.6 and the Go runner).
    pub fn without_files(mut self) -> Self {
        self.asks_files = false;
        self
    }

    /// Takes what the daemon printed and returns what to send it.
    pub fn feed(&mut self, output: &str, now: Instant) -> Vec<String> {
        self.buffer.push_str(output);
        let mut send = Vec::new();
        while let Some(message) = self.next_message() {
            let id = message.get("id").cloned().unwrap_or(Value::Null);
            match message.get("method").and_then(Value::as_str) {
                // What the daemon asks of an editor (watching files): granted, nothing done.
                Some(_) if !id.is_null() => send.push(frame(&json!({ "jsonrpc": "2.0", "id": id, "result": null }))),
                Some("textDocument/publishDiagnostics") => {
                    self.last_diagnostics = Some(now);
                    self.diagnosed = true;
                    let path = path_of(message["params"]["uri"].as_str().unwrap_or_default());
                    // Told again for a file: what was said before is replaced.
                    self.missing.retain(|(file, _)| *file != path);
                    for problem in message["params"]["diagnostics"].as_array().into_iter().flatten() {
                        let text = problem["message"].as_str().unwrap_or_default();
                        if text.contains("implementation not found") && path != self.probe {
                            let line = problem["range"]["start"]["line"].as_u64().unwrap_or(0) as u32;
                            self.missing.push((path.clone(), line));
                        }
                    }
                }
                Some(_) => {}
                None if id == json!(1) => {
                    let document = uri_of(&self.probe);
                    send.push(frame(&json!({ "jsonrpc": "2.0", "method": "initialized", "params": {} })));
                    send.push(frame(&json!({
                        "jsonrpc": "2.0", "method": "textDocument/didOpen",
                        "params": { "textDocument": {
                            "uri": document, "languageId": "gauge", "version": 1, "text": "# Probe\n\n## Probe\n* ",
                        } },
                    })));
                    send.push(self.completion());
                }
                None if id == json!(2) => {
                    let items = message["result"]["items"].as_array().cloned().unwrap_or_default();
                    let steps = items.iter().filter(|item| item["detail"].as_str() != Some("Concept"));
                    self.steps = Some(steps.filter_map(|item| item["label"].as_str().map(str::to_owned)).collect());
                    self.answered = Some(now);
                }
                None if id == json!(4) => {
                    if let Some(files) = message["result"].as_array() {
                        let paths = files.iter().filter_map(Value::as_str);
                        let paths =
                            paths.map(|file| if file.starts_with("file:") { path_of(file) } else { file.to_owned() });
                        self.files = Some(paths.collect());
                    }
                }
                None => {}
            }
        }
        send
    }

    fn next_message(&mut self) -> Option<Value> {
        loop {
            let header = self.buffer.find("Content-Length:")?;
            let body = header + self.buffer[header..].find("\r\n\r\n")? + 4;
            let length: usize = self.buffer[header + 15..body].lines().next()?.trim().parse().ok()?;
            let end = body + length;
            if self.buffer.len() < end {
                return None;
            }
            // A length that does not end on a character: not a message, skip its header.
            let message = self.buffer.is_char_boundary(end).then(|| self.buffer[body..end].to_owned());
            self.buffer.drain(..if message.is_some() { end } else { body });
            if let Some(Ok(value)) = message.map(|m| serde_json::from_str(&m)) {
                return Some(value);
            }
        }
    }

    /// Whether Gauge said all it has to say for this round: its steps, and the problems of
    /// the files.
    fn settled(&self, now: Instant) -> bool {
        let Some(answered) = self.answered else { return false };
        match self.last_diagnostics {
            Some(last) => now.duration_since(last) >= QUIET && now.duration_since(answered) >= QUIET,
            // No problems were told the first time: none are waited for again.
            None if self.rounds > 0 && !self.diagnosed => now.duration_since(answered) >= QUIET,
            None => now.duration_since(answered) >= DIAGNOSTICS_LIMIT,
        }
    }

    /// Whether Gauge is done: it said the same twice. Otherwise, once it said all it has to
    /// say, `Err` holds what asks it again.
    pub fn is_done(&mut self, now: Instant) -> Result<bool, String> {
        if !self.settled(now) {
            return Ok(false);
        }
        let mut steps = self.steps.clone().unwrap_or_default();
        steps.sort_unstable();
        let mut missing = self.missing.clone();
        missing.sort_unstable();
        let said = Some((steps, missing));
        self.rounds += 1;
        if self.said == said || self.rounds >= ROUNDS {
            return Ok(true);
        }
        self.said = said;
        self.answered = None;
        self.last_diagnostics = None;
        let document = uri_of(&self.probe);
        // A change of the probe makes Gauge tell the problems of the files again.
        let change = frame(&json!({
            "jsonrpc": "2.0", "method": "textDocument/didChange",
            "params": {
                "textDocument": { "uri": document, "version": self.rounds + 1 },
                "contentChanges": [{ "text": "# Probe\n\n## Probe\n* " }],
            },
        }));
        Err(change + &self.completion())
    }

    /// Asks for the steps, and for the files the runner reads for them.
    fn completion(&self) -> String {
        let files = frame(&json!({ "jsonrpc": "2.0", "id": 4, "method": "gauge/getImplFiles", "params": {} }));
        let files = if self.asks_files { files } else { String::new() };
        let steps = frame(&json!({
            "jsonrpc": "2.0", "id": 2, "method": "textDocument/completion",
            "params": { "textDocument": { "uri": uri_of(&self.probe) }, "position": { "line": 3, "character": 2 } },
        }));
        files + &steps
    }

    /// What ends the conversation.
    pub fn close(&self) -> String {
        let shutdown = frame(&json!({ "jsonrpc": "2.0", "id": 3, "method": "shutdown", "params": null }));
        shutdown + &frame(&json!({ "jsonrpc": "2.0", "method": "exit", "params": null }))
    }

    pub fn answer(self) -> Option<Answer> {
        let _ = &self.root;
        Some(Answer { steps: self.steps?, missing: self.missing, diagnosed: self.diagnosed, files: self.files })
    }
}

/// The folder Maven copies the dependencies of the project with this `pom.xml` to, relative to
/// the Gauge project: another folder when the pom changes, so that a dependency that was
/// removed is not on the class path.
pub fn libraries_dir(pom: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in pom.bytes() {
        hash = (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("target/gauge-openidea/{:08x}", hash as u32)
}

/// The class path of a Maven project at `root` whose dependencies are in `libraries`: its
/// compiled tests and classes, and every jar of that folder. `None` when it is too long to
/// pass on.
pub fn classpath(root: &str, libraries: &str) -> Option<String> {
    let root = root.trim_end_matches('/');
    // C:/project: the entries of a Windows class path are separated by `;`.
    let windows = matches!(root.as_bytes(), [drive, b':', ..] if drive.is_ascii_alphabetic());
    let separator = if windows { ";" } else { ":" };
    let entries =
        [format!("{root}/target/test-classes"), format!("{root}/target/classes"), format!("{root}/{libraries}/*")];
    let path = entries.join(separator);
    (path.len() <= MAX_ENV).then_some(path)
}

/// The program that builds a Gradle project (`process:gradle`, optional).
pub const GRADLE: &str = "gradle";
/// The Gradle init script that copies the class path of the tests (see the file).
const GRADLE_SCRIPT: &str = include_str!("classpath.gradle");

/// How the class path of a project of the Java runner is prepared.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Build {
    /// The folder the dependencies are copied to, relative to the Gauge project.
    pub libraries: String,
    /// A Gradle project: where the plugin wrote its init script. `None`: Maven.
    gradle: Option<String>,
}

impl Build {
    /// The build of the Gauge project whose files `read` gives (by their path in it): Maven
    /// when it has a `pom.xml`, Gradle when it has a build script.
    pub fn of(read: &dyn Fn(&str) -> Option<String>) -> Option<Self> {
        if let Some(pom) = read("pom.xml") {
            return Some(Self { libraries: libraries_dir(&pom), gradle: None });
        }
        let script = read("build.gradle").or_else(|| read("build.gradle.kts"))?;
        let libraries = libraries_dir(&script).replacen("target/", "build/", 1);
        // The init script is the plugin's own file, outside the project.
        let path = format!("{}/classpath.gradle", host::fs::plugin_dir().ok()?.replace('\\', "/"));
        Some(Self { libraries, gradle: Some(path) })
    }

    fn program(&self) -> &'static str {
        if self.gradle.is_some() { GRADLE } else { MAVEN }
    }

    /// Compiles the tests and copies the class path, with the list of what was copied.
    fn copy(&self, root: &str) -> Result<Command, String> {
        let libraries = &self.libraries;
        let Some(script) = &self.gradle else {
            return Ok(Command::new(MAVEN).args([
                "-q",
                "-B",
                "-f",
                &format!("{root}/pom.xml"),
                "test-compile",
                "dependency:copy-dependencies",
                "dependency:list",
                &format!("-DoutputDirectory={root}/{libraries}"),
                &format!("-DoutputFile={root}/{}", list_file(libraries)),
            ]));
        };
        host::fs::write_file(script, GRADLE_SCRIPT).map_err(|error| format!("gradle: {error:?}"))?;
        Ok(Command::new(GRADLE).args([
            "-q",
            "--console=plain",
            "-p",
            root,
            "--init-script",
            script,
            "gaugeOpenideaClasspath",
            &format!("-PgaugeOpenideaOut={root}/{libraries}"),
        ]))
    }

    /// Unpacks the sources of the artifacts `wanted` next to the copied dependencies.
    fn sources(&self, root: &str, wanted: &[String]) -> Command {
        let libraries = &self.libraries;
        match &self.gradle {
            None => Command::new(MAVEN).args([
                "-q",
                "-B",
                "-f",
                &format!("{root}/pom.xml"),
                "dependency:unpack-dependencies",
                "-Dclassifier=sources",
                "-Dmdep.failOnMissingClassifierArtifact=false",
                &format!("-DincludeArtifactIds={}", wanted.join(",")),
                "-Dmdep.unpack.includes=**/*.java",
                &format!("-DoutputDirectory={root}/{}", sources_dir(libraries)),
            ]),
            Some(script) => Command::new(GRADLE).args([
                "-q",
                "--console=plain",
                "-p",
                root,
                "--init-script",
                script,
                "gaugeOpenideaSources",
                &format!("-PgaugeOpenideaOut={root}/{libraries}"),
                &format!("-PgaugeOpenideaSources={}", wanted.join(",")),
            ]),
        }
    }

    /// The class path for the runner once the dependencies are copied: the compiled classes
    /// of the project and every jar of the folder. `None` when it is too long to pass on.
    pub fn classpath(&self, project: &Project, root: &str) -> Option<String> {
        if self.gradle.is_none() {
            return classpath(root, &self.libraries);
        }
        // Gradle says where it compiled to.
        let folders = project.read_file(&format!("{root}/{}.dirs", self.libraries)).ok()?;
        let windows = matches!(root.as_bytes(), [drive, b':', ..] if drive.is_ascii_alphabetic());
        let mut entries: Vec<String> =
            folders.lines().map(|l| l.trim().replace('\\', "/")).filter(|l| !l.is_empty()).collect();
        entries.push(format!("{root}/{}/*", self.libraries));
        let path = entries.join(if windows { ";" } else { ":" });
        (path.len() <= MAX_ENV).then_some(path)
    }
}

/// How asking went.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Still at it.
    Pending,
    /// Gauge answered; the class path the runner had, when the project was built for it.
    Answered(Answer, Option<String>),
    /// Gauge did not answer (not installed, no runner, too slow): why.
    Failed(String),
    /// Gauge was not to be asked (a project too large for its daemon): the libraries were
    /// prepared and read, as far as the build tool went.
    Read,
}

enum Phase {
    Build(Child, Build),
    /// The sources of the jars that have steps are unpacked.
    Sources(Child, Build),
    Ask(Child, Session),
}

/// One round of asking the runner of a Gauge project, a step at a time: nothing here waits.
pub struct Job {
    root: String,
    specs_dir: String,
    phase: Option<Phase>,
    started: Instant,
    classpath: Option<String>,
    /// Why the project could not be built for the runner, when it could not.
    pub build_problem: Option<String>,
    /// The daemon after its answer, told to stop: kept until it did, so that nothing waits
    /// for it (the IDE drops what it asks a plugin that is busy, a run's output included).
    pub leaving: Option<Child>,
    /// The jars of the class path with their steps, once Maven prepared it. Starts as what
    /// was known of them: a jar that did not change is not read again.
    pub jars: Option<Vec<JarFacts>>,
    known: Vec<JarFacts>,
    /// Whether the runner can tell the files it reads.
    tells_files: bool,
    /// What the build tool printed so far: its errors are told when it fails.
    said: String,
    /// Whether Gauge's daemon is asked after the build. Not for a project too large for it:
    /// the steps of the libraries are read from the jars all the same.
    asks: bool,
}

/// Whether the runner of this language answers Gauge through gRPC, as the daemon needs to
/// ask it for its files. The Go runner does not.
pub fn tells_files(runner: &str) -> bool {
    matches!(runner.to_ascii_lowercase().as_str(), "java" | "js" | "ts" | "python" | "ruby" | "dotnet" | "csharp")
}

/// Whether Gauge's daemon can be asked about a project of this runner. With the Go runner it
/// ends at the first question (checked with gauge 1.6 and gauge-go 0.5): the steps of a Go
/// project are read from its sources and the packages they import instead.
pub fn answers(runner: &str) -> bool {
    !runner.eq_ignore_ascii_case("go")
}

/// The jars Maven's `dependency:list` names: (artifact id, file name).
pub fn listed_jars(list: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for line in list.lines() {
        // `   group:artifact:jar:1.0.0:compile`, with a classifier before the version when
        // there is one, and sometimes ` -- module name` after.
        let coordinates = line.trim().split_whitespace().next().unwrap_or_default();
        let parts: Vec<&str> = coordinates.split(':').collect();
        // A `test-jar` (the tests of a module, where shared steps often are), an `ejb` or a
        // `bundle` is a jar file too. (They were left out: no step of a test-jar was read.)
        let jar = |kind: &str| matches!(kind, "jar" | "test-jar" | "ejb" | "bundle" | "maven-plugin" | "ejb-client");
        let name = match parts.as_slice() {
            [_, artifact, kind, version, _scope] if jar(kind) => format!("{artifact}-{version}.jar"),
            [_, artifact, kind, classifier, version, _scope] if jar(kind) => {
                format!("{artifact}-{version}-{classifier}.jar")
            }
            _ => continue,
        };
        out.push((parts[1].to_owned(), name));
    }
    out
}

/// The first errors of what a build tool printed, short enough to be told: `[ERROR] …` of
/// Maven, `* What went wrong:` and the line after it of Gradle.
pub fn first_errors(said: &str) -> String {
    let lines: Vec<&str> = said.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    let mut found: Vec<&str> = Vec::new();
    for (at, line) in lines.iter().enumerate() {
        if let Some(error) = line.strip_prefix("[ERROR]").map(str::trim).filter(|e| !e.is_empty()) {
            found.push(error);
        } else if line.starts_with("* What went wrong") {
            found.extend(lines.get(at + 1));
        }
        if found.len() >= 2 {
            break;
        }
    }
    let mut out = found.join(" ");
    if out.chars().count() > 400 {
        out = out.chars().take(400).collect::<String>() + "…";
    }
    out
}

/// Where Maven's list of the dependencies is written, next to their folder.
fn list_file(libraries: &str) -> String {
    format!("{libraries}.txt")
}

/// Where the sources of the jars with steps are unpacked.
pub fn sources_dir(libraries: &str) -> String {
    format!("{libraries}-sources")
}

/// Reads the steps of the jars in `libraries` (a folder of the Gauge project at `root`).
fn scan(project: &Project, root: &str, libraries: &str, known: &[JarFacts]) -> Vec<JarFacts> {
    let Ok(list) = project.read_file(&format!("{root}/{}", list_file(libraries))) else { return Vec::new() };
    let jars = listed_jars(&list);
    // Reading every class of every jar takes a moment the first time.
    let task = host::begin_task(
        crate::i18n::tr("Reading the steps of the libraries", "Đang đọc step của các thư viện"),
        false,
    );
    let mut out = Vec::new();
    for (at, (artifact, name)) in jars.iter().enumerate() {
        task.report(at as u32, Some(jars.len() as u32), Some(name));
        let path = format!("{root}/{libraries}/{name}");
        let Ok(stat) = project.stat(&path) else { continue };
        let same = |k: &&JarFacts| k.name == *name && k.size == stat.size && k.modified == stat.modified;
        if let Some(known) = known.iter().find(same) {
            out.push(known.clone());
            continue;
        }
        // A jar the IDE does not read (too large) is one without steps here.
        let methods = project.read_bytes(&path).map(|bytes| crate::jar::steps(&bytes)).unwrap_or_default();
        let methods = methods.into_iter().map(|method| LibraryMethod { method, ..Default::default() }).collect();
        out.push(JarFacts {
            name: name.clone(),
            size: stat.size,
            modified: stat.modified,
            artifact: artifact.clone(),
            methods,
            sought: false,
        });
    }
    out
}

/// Finds the source of each method that has none yet: unpacked from the sources jar, or a
/// file of the IDE's project (a module next to this one).
fn locate_sources(project: &Project, root: &str, libraries: &str, jars: &mut [JarFacts]) {
    for found in jars.iter_mut().flat_map(|jar| &mut jar.methods) {
        if !found.file.is_empty() || found.method.source.is_empty() {
            continue;
        }
        let unpacked = format!("{}/{}", sources_dir(libraries), found.method.source);
        let (file, text) = match project.read_file(&format!("{root}/{unpacked}")) {
            Ok(text) => (unpacked, text),
            Err(_) => {
                let glob = format!("**/{}", found.method.source);
                let Some(path) = project.find_files(&glob, 2).ok().and_then(|found| found.into_iter().next()) else {
                    continue;
                };
                let Ok(text) = project.read_file(&path) else { continue };
                (path.replace('\\', "/"), text)
            }
        };
        let line = found.method.line;
        found.lines = found.method.texts.iter().map(|step| crate::jar::annotation_line(&text, step, line)).collect();
        found.file = file;
    }
}

impl Job {
    /// Whether Gauge's daemon is (to be) started in this round.
    pub fn asks(&self) -> bool {
        self.asks
    }

    /// Ends the round where it is: what it started is stopped.
    pub fn stop(mut self) {
        match self.phase.take() {
            Some(Phase::Build(child, _) | Phase::Sources(child, _) | Phase::Ask(child, _)) => drop(child.kill()),
            None => {}
        }
        if let Some(child) = self.leaving.take() {
            let _ = child.kill();
        }
    }

    /// Starts asking about the Gauge project at `root` (absolute, in `project`). `maven` is the
    /// folder for its dependencies when it is a Maven project of the Java runner.
    pub fn start(
        project: &Project,
        root: &str,
        specs_dir: &str,
        build: Option<Build>,
        known: Vec<JarFacts>,
        tells_files: bool,
        asks: bool,
    ) -> Self {
        let mut job = Self {
            root: root.trim_end_matches('/').to_owned(),
            specs_dir: specs_dir.to_owned(),
            phase: None,
            started: Instant::now(),
            classpath: None,
            build_problem: None,
            leaving: None,
            jars: None,
            known,
            tells_files,
            said: String::new(),
            asks,
        };
        if let Some(build) = build {
            let started = build.copy(&job.root).and_then(|command| {
                host::start(&command, Some(project)).map_err(|error| format!("{}: {error:?}", build.program()))
            });
            match started {
                Ok(child) => {
                    job.phase = Some(Phase::Build(child, build));
                    return job;
                }
                // The build tool is not allowed or not installed: the runner is asked as it is.
                Err(problem) => job.build_problem = Some(problem),
            }
        }
        job.ask(project);
        job
    }

    fn ask(&mut self, project: &Project) {
        if !self.asks {
            self.phase = None;
            return;
        }
        let (session, first) = Session::open(&self.root, &self.specs_dir);
        let session = if self.tells_files { session } else { session.without_files() };
        let command = Command::new(crate::run::PROGRAM).args(["daemon", "--lsp", "--dir", &self.root]);
        let with_path = self.classpath.as_ref().map(|path| command.clone().env(CLASSPATH, path));
        // A variable the IDE's environment already has is refused: then that one is used.
        let start = |command: &Command| crate::run::with_home(command, |c| host::start(c, Some(project)));
        let started = match with_path.map(|command| start(&command)) {
            Some(Ok(child)) => Ok(child),
            _ => {
                self.classpath = None;
                start(&command)
            }
        };
        self.started = Instant::now();
        self.phase = match started {
            Ok(child) if child.write(&first).is_ok() => Some(Phase::Ask(child, session)),
            _ => None,
        };
    }

    /// Looks at what the programs did since the last time and goes on.
    /// `wait_ms` is how long to wait for a program that has nothing new (0: not at all).
    pub fn advance(&mut self, project: &Project, wait_ms: u32) -> Outcome {
        let now = Instant::now();
        match self.phase.take() {
            None if !self.asks => Outcome::Read,
            None => Outcome::Failed("gauge daemon --lsp did not start".to_owned()),
            Some(Phase::Build(child, build)) => {
                let libraries = build.libraries.clone();
                let Ok(chunk) = child.wait(wait_ms) else {
                    self.build_problem = Some(format!("{}: lost", build.program()));
                    self.ask(project);
                    return Outcome::Pending;
                };
                // (Maven prints its errors before it ends: they came with an earlier look
                // and were lost, so a failed build said `exit 1` and no more.)
                if self.said.len() < 1 << 16 {
                    self.said.push_str(&chunk.stdout);
                    self.said.push_str(&chunk.stderr);
                }
                match chunk.status {
                    None if now.duration_since(self.started) < BUILD_LIMIT => {
                        self.phase = Some(Phase::Build(child, build));
                        return Outcome::Pending;
                    }
                    None => {
                        let _ = child.kill();
                        self.build_problem = Some(format!("{}: no end after 5 minutes", build.program()));
                    }
                    Some(0) => {
                        self.classpath = build.classpath(project, &self.root);
                        let mut jars = scan(project, &self.root, &libraries, &self.known);
                        locate_sources(project, &self.root, &libraries, &mut jars);
                        // The sources of the jars with steps, where they were not asked for yet.
                        let lacking =
                            |jar: &&mut JarFacts| !jar.sought && jar.methods.iter().any(|m| m.file.is_empty());
                        let mut wanted = Vec::new();
                        for jar in jars.iter_mut().filter(lacking) {
                            jar.sought = true;
                            wanted.push(jar.artifact.clone());
                        }
                        self.jars = Some(jars);
                        if !wanted.is_empty() {
                            let command = build.sources(&self.root, &wanted);
                            if let Ok(child) = host::start(&command, Some(project)) {
                                self.started = now;
                                self.phase = Some(Phase::Sources(child, build));
                                return Outcome::Pending;
                            }
                        }
                    }
                    Some(status) => {
                        self.build_problem =
                            Some(format!("{}: exit {status}. {}", build.program(), first_errors(&self.said)));
                    }
                }
                self.ask(project);
                Outcome::Pending
            }
            Some(Phase::Sources(child, build)) => {
                let libraries = build.libraries.clone();
                // Sources that cannot be had are not a problem: the steps are known without.
                let ended = child.wait(wait_ms).map_or(true, |chunk| chunk.status.is_some());
                if !ended && now.duration_since(self.started) < BUILD_LIMIT {
                    self.phase = Some(Phase::Sources(child, build));
                    return Outcome::Pending;
                }
                if !ended {
                    let _ = child.kill();
                }
                if let Some(jars) = &mut self.jars {
                    locate_sources(project, &self.root, &libraries, jars);
                }
                self.ask(project);
                Outcome::Pending
            }
            Some(Phase::Ask(child, mut session)) => {
                let chunk = match wait_ms {
                    0 => child.poll(1 << 20),
                    // Waits for its end, which does not come: a pause, then what it printed.
                    _ => child.wait(wait_ms),
                }
                .unwrap_or_default();
                for message in session.feed(&chunk.stdout, now) {
                    let _ = child.write(&message);
                }
                let done = match session.is_done(now) {
                    Ok(done) => done,
                    Err(again) => {
                        let _ = child.write(&again);
                        false
                    }
                };
                if done {
                    let _ = child.write(&session.close());
                    // The daemon stops its runner on the way out; dropping the handle ends it
                    // if it lingers.
                    match wait_ms {
                        0 => self.leaving = Some(child),
                        _ => drop(child.wait(1500)),
                    }
                    return match session.answer() {
                        Some(answer) => Outcome::Answered(answer, self.classpath.clone()),
                        None => Outcome::Failed("no answer".to_owned()),
                    };
                }
                if chunk.status.is_some() {
                    let said = chunk.stderr.lines().last().unwrap_or_default().to_owned();
                    return Outcome::Failed(format!("gauge daemon --lsp ended. {said}"));
                }
                if now.duration_since(self.started) >= ASK_LIMIT {
                    let _ = child.kill();
                    return Outcome::Failed("the runner did not answer within a minute".to_owned());
                }
                self.phase = Some(Phase::Ask(child, session));
                Outcome::Pending
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reply(value: Value) -> String {
        frame(&value)
    }

    #[test]
    fn asks_the_runner_for_the_files_it_reads_unless_it_cannot_tell() {
        let ready = reply(json!({ "jsonrpc": "2.0", "id": 1, "result": { "capabilities": {} } }));
        let now = Instant::now();
        let (mut session, _) = Session::open("/work/shop", "specs");
        let sent = session.feed(&ready, now).concat();
        assert!(sent.contains(r#""method":"gauge/getImplFiles""#), "{sent}");
        let files = reply(json!({ "jsonrpc": "2.0", "id": 4, "result": [
            "/work/shop/tests/steps.js", "/work/shop/../shared/closing.js", "file:///work/my%20lib/steps.js",
        ] }));
        let steps = reply(json!({ "jsonrpc": "2.0", "id": 2, "result": { "items": [] } }));
        session.feed(&(files + &steps), now);
        assert_eq!(
            session.answer().unwrap().files.unwrap(),
            ["/work/shop/tests/steps.js", "/work/shop/../shared/closing.js", "/work/my lib/steps.js"]
        );

        // Gauge's daemon ends when it is asked this with the Go runner.
        let (session, _) = Session::open("/work/shop", "specs");
        let mut session = session.without_files();
        let sent = session.feed(&ready, now).concat();
        assert!(sent.contains("textDocument/completion") && !sent.contains("getImplFiles"), "{sent}");
        session.feed(&steps, now);
        assert_eq!(session.answer().unwrap().files, None);
    }

    #[test]
    fn asks_gauge_for_its_steps_and_for_the_steps_without_implementation() {
        let (mut session, first) = Session::open("/work/shop", "specs");
        assert!(first.starts_with("Content-Length: "));
        assert!(first.contains(r#""method":"initialize""#) && first.contains(r#""rootUri":"file:///work/shop""#));
        let start = Instant::now();

        // The daemon asks to watch files, then answers `initialize`: in two pieces.
        let asks = reply(json!({ "jsonrpc": "2.0", "id": 0, "method": "client/registerCapability", "params": {} }));
        let ready = reply(json!({ "jsonrpc": "2.0", "id": 1, "result": { "capabilities": {} } }));
        let (head, tail) = ready.split_at(30);
        let sent = session.feed(&(asks + head), start);
        assert_eq!(sent.len(), 1, "the daemon's request is answered");
        assert!(sent[0].contains(r#""id":0"#) && sent[0].contains(r#""result":null"#));
        let sent = session.feed(tail, start);
        assert_eq!(sent.len(), 3);
        assert!(sent[1].contains("textDocument/didOpen") && sent[1].contains("/work/shop/specs/openidea-probe.spec"));
        assert!(sent[2].contains("textDocument/completion") && sent[2].contains(r#""line":3"#));
        assert_eq!(
            session.is_done(start + Duration::from_secs(30)),
            Ok(false),
            "nothing is known before the steps arrive"
        );

        let steps = reply(json!({ "jsonrpc": "2.0", "id": 2, "result": { "items": [
            { "label": "Open the shop as <An>", "detail": "Step" },
            { "label": "Đóng cửa hàng", "detail": "Step" },
            { "label": "Login as <user>", "detail": "Concept" },
        ] } }));
        let problems = reply(json!({ "jsonrpc": "2.0", "method": "textDocument/publishDiagnostics", "params": {
            "uri": "file:///work/shop/specs/my%20shop.spec",
            "diagnostics": [
                { "range": { "start": { "line": 5, "character": 0 } }, "message": "Step implementation not found" },
                { "range": { "start": { "line": 1, "character": 0 } }, "message": "Duplicate scenario" },
            ],
        } }));
        // A runner that is still reading the class path: one step so far, the other "missing".
        let early = reply(json!({ "jsonrpc": "2.0", "id": 2, "result": { "items": [
            { "label": "Open the shop as <An>", "detail": "Step" },
        ] } }));
        let early_problems = reply(json!({ "jsonrpc": "2.0", "method": "textDocument/publishDiagnostics", "params": {
                "uri": "file:///work/shop/specs/my%20shop.spec",
                "diagnostics": [
                    { "range": { "start": { "line": 5, "character": 0 } }, "message": "Step implementation not found" },
                    { "range": { "start": { "line": 7, "character": 0 } }, "message": "Step implementation not found" },
                ],
            } }));
        assert!(session.feed(&(early + &early_problems), start).is_empty());
        assert_eq!(session.is_done(start + Duration::from_millis(100)), Ok(false), "more diagnostics may follow");
        // It is asked again: what it says must be said twice.
        let again = session.is_done(start + Duration::from_secs(1)).unwrap_err();
        assert!(again.contains("textDocument/didChange") && again.contains("textDocument/completion"));
        let second = start + Duration::from_secs(2);
        assert_eq!(session.is_done(second), Ok(false), "the answer of this round is not in");
        assert!(session.feed(&(steps.clone() + &problems), second).is_empty());
        assert!(session.is_done(second + Duration::from_secs(1)).is_err(), "it said something else: once more");
        let third = start + Duration::from_secs(4);
        assert!(session.feed(&(steps + &problems), third).is_empty());
        assert_eq!(session.is_done(third + Duration::from_secs(1)), Ok(true));
        assert!(session.close().contains("shutdown") && session.close().contains(r#""method":"exit""#));
        let answer = session.answer().unwrap();
        assert_eq!(answer.steps, ["Open the shop as <An>", "Đóng cửa hàng"]);
        assert_eq!(answer.missing, [("/work/shop/specs/my shop.spec".to_owned(), 5)]);
        assert!(answer.diagnosed);
    }

    #[test]
    fn without_diagnostics_the_steps_are_the_answer_after_a_while() {
        let (mut session, _) = Session::open("C:/work/shop/", "");
        let start = Instant::now();
        let sent = session.feed(&reply(json!({ "jsonrpc": "2.0", "id": 1, "result": {} })), start);
        assert!(sent[1].contains("file:///C:/work/shop/openidea-probe.spec"));
        session.feed(&reply(json!({ "jsonrpc": "2.0", "id": 2, "result": { "items": [] } })), start);
        assert_eq!(session.is_done(start + Duration::from_secs(2)), Ok(false));
        assert!(session.is_done(start + Duration::from_secs(9)).is_err(), "asked a second time");
        let second = start + Duration::from_secs(9);
        session.feed(&reply(json!({ "jsonrpc": "2.0", "id": 2, "result": { "items": [] } })), second);
        assert_eq!(session.is_done(second + Duration::from_secs(1)), Ok(true), "no problems are waited for again");
        assert_eq!(session.answer(), Some(Answer::default()));
    }

    /// A build that failed said `mvn: exit 1.` and nothing of why.
    #[test]
    fn the_first_errors_of_a_failed_build_are_told() {
        let maven = "[INFO] Scanning\n[ERROR] Failed to execute goal on project module-tests: Could not resolve dependencies for project test:module-tests:jar:1.0.0\n[ERROR] dependency: test:module-steps:jar:1.0.0 (compile)\n[ERROR] \n[ERROR] -> [Help 1]\n";
        assert_eq!(
            first_errors(maven),
            "Failed to execute goal on project module-tests: Could not resolve dependencies for project test:module-tests:jar:1.0.0 dependency: test:module-steps:jar:1.0.0 (compile)"
        );
        assert_eq!(first_errors("FAILURE: Build failed.\n\n* What went wrong:\nTask 'x' not found.\n"), "Task 'x' not found.");
        assert_eq!(first_errors("nothing of note"), "");
    }

    /// A dependency of the type `test-jar` was not among the jars read for steps.
    #[test]
    fn a_test_jar_is_a_jar_to_read() {
        let list = "\nThe following files have been resolved:\n   com.acme:shared-steps:jar:1.0.0:compile\n   com.acme:shop-steps:test-jar:tests:2.1-SNAPSHOT:test -- module shop.steps (auto)\n   com.acme:bom:pom:1.0:import\n";
        assert_eq!(
            listed_jars(list),
            [
                ("shared-steps".to_owned(), "shared-steps-1.0.0.jar".to_owned()),
                ("shop-steps".to_owned(), "shop-steps-2.1-SNAPSHOT-tests.jar".to_owned()),
            ]
        );
    }

    #[test]
    fn the_class_path_of_a_maven_project_is_short() {
        let dir = libraries_dir("<project/>");
        assert!(dir.starts_with("target/gauge-openidea/") && dir.len() == 30);
        assert_ne!(dir, libraries_dir("<project> </project>"));
        assert_eq!(
            classpath("/work/shop", "target/gauge-openidea/ab").unwrap(),
            "/work/shop/target/test-classes:/work/shop/target/classes:/work/shop/target/gauge-openidea/ab/*"
        );
        assert!(classpath("C:/work/shop", "libs").unwrap().contains("classes;C:/work/shop/libs/*"));
        assert_eq!(classpath(&format!("/{}", "a".repeat(2000)), "libs"), None);
    }

    #[test]
    fn paths_and_uris() {
        assert_eq!(uri_of("/a b/ô.spec"), "file:///a%20b/%C3%B4.spec");
        assert_eq!(path_of("file:///a%20b/%C3%B4.spec"), "/a b/ô.spec");
        assert_eq!(path_of("file:///c:/a/b.spec"), "c:/a/b.spec");
    }
}
