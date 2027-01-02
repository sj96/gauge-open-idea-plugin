//! Test results read from what `gauge run --simple-console --verbose` prints: the log a
//! person reads. The IDE shows a run's output as it is, so the plugin does not ask Gauge for
//! its machine-readable events (lines of JSON) and reads the same text the user sees:
//!
//! ```text
//! # Refund                               a specification starts
//!   ## Refund more than was paid         a scenario starts
//!       * Refund "700"                   a step (only with --verbose)
//! cannot refund                          what the runner printed
//!         Failed Step: Refund "700"      the scenario failed
//!         Specification: specs/orders/refund.spec:17
//!         Error Message: java.lang.AssertionError: …
//! ```
//!
//! The text names a specification by its heading only. Headings repeat between files, so the
//! parser is given the specifications of the project ([`Catalog`]) and tells files with the
//! same heading apart by the scenarios that follow. In a parallel run each stream's lines
//! start with `[runner: N]`; each stream is read on its own.

use crate::paths;
use openidea_plugin::{Location, PluginTestEvent, Position, Range, TestFailed, TestOutput, TestPassed, TestStart};
use std::collections::{HashMap, HashSet};

/// A specification Gauge may run: where its heading and its scenarios are.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SpecEntry {
    /// Absolute path.
    pub file: String,
    /// Relative to the Gauge project, as shown to the user.
    pub rel: String,
    pub heading: String,
    /// 0-based.
    pub line: u32,
    /// Heading and 0-based line of each scenario. `None`: not read yet; a large project is
    /// run without reading the scenarios of its hundred thousand specifications first, and
    /// those of a specification are read when the output names it (see `Catalog::read`).
    pub scenarios: Option<Vec<(String, u32)>>,
}

/// The specifications of the Gauge project a run is in.
#[derive(Clone, Debug, Default)]
pub struct Catalog {
    /// The directory `gauge` runs in: paths it prints are relative to it.
    pub root: String,
    pub specs: Vec<SpecEntry>,
    /// Reads the scenarios of the specification in a file.
    pub read: Option<fn(&str) -> Vec<(String, u32)>>,
}

/// The specification a stream is in: named in the output, its file known once it is clear.
#[derive(Default)]
struct Suite {
    heading: String,
    /// Index into the catalog.
    spec: Option<usize>,
    id: String,
    announced: bool,
}

#[derive(Default)]
struct Test {
    id: String,
    failed: bool,
    /// The failure as Gauge printed it, to the end of its block.
    failure: Vec<String>,
    location: Option<Location>,
    in_failure: bool,
}

/// One stream of a run (the only one, unless the run is parallel).
#[derive(Default)]
struct Stream {
    suite: Option<Suite>,
    test: Option<Test>,
    /// The row of the data table printed before a scenario: `|An|gold|1200|`.
    row: Option<String>,
    /// Whether the line before was empty: Gauge leaves one before the table of the next run.
    after_blank: bool,
}

#[derive(Default)]
pub struct Console {
    catalog: Catalog,
    /// Heading → the catalog entries with it.
    headings: HashMap<String, Vec<usize>>,
    /// Whether the catalog was given: a run the IDE started by itself gets it at its first line.
    pub known: bool,
    pending: String,
    streams: HashMap<u32, Stream>,
    /// The stream of the last line that named one: lines without a name belong to it.
    last: u32,
    /// Catalog entries already matched to a specification of this run.
    used: HashSet<usize>,
    /// How often an id was given, to keep ids apart when a scenario runs once per row.
    seen: HashMap<String, u32>,
    /// Suite name → file, and (suite name, test name) → `file:line`: what to run again.
    pub files: HashMap<String, String>,
    pub scenarios: HashMap<(String, String), String>,
}

fn at(file: &str, line: u32) -> Location {
    let position = Position::new(line, 0);
    Location { path: paths::normalize(file), range: Range { start: position, end: position } }
}

/// Without the colours a terminal would show.
fn plain(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' && chars.peek() == Some(&'[') {
            chars.next();
            for c in chars.by_ref() {
                if c.is_ascii_alphabetic() {
                    break;
                }
            }
        } else if c != '\r' {
            out.push(c);
        }
    }
    out
}

/// `[runner:  2] text` → `(Some(2), "text")`.
fn runner(line: &str) -> (Option<u32>, &str) {
    let Some(rest) = line.strip_prefix("[runner:") else { return (None, line) };
    let Some(end) = rest.find(']') else { return (None, line) };
    let Ok(number) = rest[..end].trim().parse() else { return (None, line) };
    let text = &rest[end + 1..];
    (Some(number), text.strip_prefix(' ').unwrap_or(text))
}

impl Console {
    pub fn new(catalog: Catalog) -> Self {
        let mut console = Console::default();
        console.learn(catalog);
        console
    }

    pub fn learn(&mut self, catalog: Catalog) {
        self.headings.clear();
        for (at, spec) in catalog.specs.iter().enumerate() {
            self.headings.entry(spec.heading.clone()).or_default().push(at);
        }
        self.catalog = catalog;
        self.known = true;
    }

    /// The scenarios of a catalog entry, read from its file where they were not given.
    fn scenarios_of(&mut self, at: usize) -> &[(String, u32)] {
        let read = self.catalog.read;
        let entry = &mut self.catalog.specs[at];
        entry.scenarios.get_or_insert_with(|| read.map(|read| read(&entry.file)).unwrap_or_default())
    }

    pub fn parse(&mut self, chunk: &str) -> Vec<PluginTestEvent> {
        self.pending.push_str(chunk);
        let mut events = Vec::new();
        while let Some(end) = self.pending.find('\n') {
            let line: String = self.pending.drain(..=end).collect();
            self.line(&plain(line.trim_end_matches('\n')), &mut events);
        }
        events
    }

    fn line(&mut self, line: &str, events: &mut Vec<PluginTestEvent>) {
        let (named, text) = runner(line);
        let key = named.unwrap_or(self.last);
        if let Some(named) = named {
            self.last = named;
        }
        let mut stream = self.streams.remove(&key).unwrap_or_default();
        self.read(&mut stream, text, events);
        self.streams.insert(key, stream);
    }

    fn read(&mut self, stream: &mut Stream, text: &str, events: &mut Vec<PluginTestEvent>) {
        let trimmed = text.trim();
        let after_blank = std::mem::replace(&mut stream.after_blank, trimmed.is_empty());
        // The end of the run: what is still open is over.
        if trimmed.starts_with("Specifications:\t") || trimmed.starts_with("Successfully generated ") {
            self.finish(stream, events);
            return;
        }
        if let Some(heading) = text.strip_prefix("# ") {
            self.finish(stream, events);
            stream.row = None;
            stream.suite = Some(Suite { heading: heading.trim().to_owned(), ..Suite::default() });
            return;
        }
        if let Some(heading) = text.strip_prefix("  ## ") {
            // The coloured console puts the first output on the heading's line, after a tab.
            let heading = heading.split('\t').next().unwrap_or(heading).trim();
            self.finish(stream, events);
            self.start(stream, heading, events);
            return;
        }
        // The row of the data table the next scenario runs with: three spaces, then cells.
        // Inside the text of a failure only after an empty line, where that text is over: the
        // rows after a row that failed are tests of their own.
        if stream.test.as_ref().is_none_or(|t| !t.in_failure || after_blank)
            && text.starts_with("   |")
            && !text.starts_with("    ")
            && trimmed.ends_with('|')
        {
            let cells: Vec<&str> = trimmed.trim_matches('|').split('|').map(str::trim).collect();
            let rule = cells.iter().all(|c| !c.is_empty() && c.chars().all(|c| c == '-'));
            if !rule {
                // Header first, then the row: the last one stays.
                stream.row = Some(cells.join(" | "));
            }
            if stream.test.is_some() {
                // A scenario is over when the table of the next one is printed.
                self.finish(stream, events);
            }
            return;
        }
        let Some(test) = stream.test.as_mut() else { return };
        if let Some(step) = trimmed.strip_prefix("Failed Step: ") {
            test.failed = true;
            test.in_failure = true;
            test.failure.push(format!("Failed step: {step}"));
        } else if test.in_failure {
            if let Some(place) = trimmed.strip_prefix("Specification: ") {
                if let Some((file, line)) = place.rsplit_once(':')
                    && let Ok(line) = line.trim().parse::<u32>()
                {
                    let file =
                        if file.starts_with('/') { file.to_owned() } else { paths::join(&self.catalog.root, file) };
                    test.location = Some(at(&file, line.saturating_sub(1)));
                }
                test.failure.push(trimmed.to_owned());
            } else if let Some(message) = trimmed.strip_prefix("Error Message: ") {
                test.failure.insert(0, message.to_owned());
            } else if text.starts_with("      * ") {
                // The next step: only where the run goes on after a failure.
                test.in_failure = false;
            } else if !trimmed.is_empty() && test.failure.len() < 60 {
                test.failure.push(trimmed.to_owned());
            }
        }
        if !trimmed.is_empty() {
            // One event, one line of the console: the IDE ends every event with a new line
            // itself, so none is sent (it would show as an empty line after each one). The
            // text is as the runner printed it, without the indentation and the tabs Gauge
            // lays its own report out with.
            let line = trimmed.split('\t').map(str::trim).filter(|part| !part.is_empty()).collect::<Vec<_>>().join(" ");
            // The report of a failed step is not output: it is the message of the failure,
            // which the IDE shows after the output. (It was there twice, stack trace and all.)
            if test.in_failure {
                return;
            }
            // A step has the colours it has in the whole log.
            let indent = text.len() - text.trim_start_matches(' ').len();
            let line = match indent >= 6 && line.starts_with("* ") {
                true => crate::run::painted_step(&line, (indent - 6) / 4),
                false => line,
            };
            events.push(PluginTestEvent::Output(TestOutput { id: test.id.clone(), text: line }));
        }
    }

    /// The catalog entry of the specification a stream is in, decided by `scenario`.
    fn resolve(&mut self, suite: &mut Suite, scenario: &str) {
        if suite.announced {
            return;
        }
        let same: Vec<usize> = self.headings.get(&suite.heading).cloned().unwrap_or_default();
        // The scenario tells files with the same heading apart: only then are they read.
        let having: Vec<usize> = match same.len() {
            0 | 1 => same.clone(),
            _ => same
                .iter()
                .copied()
                .filter(|i| self.scenarios_of(*i).iter().any(|(name, _)| name == scenario))
                .collect(),
        };
        let has = |i: &usize| having.contains(i);
        let unused = |i: &usize| !self.used.contains(i);
        let found = same
            .iter()
            .copied()
            .find(|i| unused(i) && has(i))
            .or_else(|| same.iter().copied().find(|i| has(i)))
            .or_else(|| same.iter().copied().find(|i| unused(i)))
            .or_else(|| same.first().copied());
        suite.spec = found;
        if let Some(found) = found {
            self.used.insert(found);
        }
        suite.id = match found {
            Some(found) => self.catalog.specs[found].file.clone(),
            None => format!("spec:{}", suite.heading),
        };
        let count = self.seen.entry(suite.id.clone()).or_insert(0);
        *count += 1;
        if *count > 1 {
            suite.id = format!("{}#{}", suite.id, count);
        }
    }

    fn start(&mut self, stream: &mut Stream, scenario: &str, events: &mut Vec<PluginTestEvent>) {
        let mut suite = stream.suite.take().unwrap_or_default();
        self.resolve(&mut suite, scenario);
        let line =
            suite.spec.and_then(|i| self.scenarios_of(i).iter().find(|(name, _)| name == scenario).map(|(_, l)| *l));
        let entry = suite.spec.map(|i| &self.catalog.specs[i]).map(|e| SpecEntry { scenarios: None, ..e.clone() });
        // Files with the same heading are told apart by their path.
        let repeated = self.headings.get(&suite.heading).is_some_and(|same| same.len() > 1);
        let suite_name = match &entry {
            Some(entry) if repeated => format!("{} ({})", suite.heading, entry.rel),
            _ => suite.heading.clone(),
        };
        if !suite.announced {
            suite.announced = true;
            if let Some(entry) = &entry {
                self.files.insert(suite_name.clone(), entry.file.clone());
            }
            events.push(PluginTestEvent::SuiteStarted(TestStart {
                id: suite.id.clone(),
                parent: None,
                name: suite_name.clone(),
                location: entry.as_ref().map(|e| at(&e.file, e.line)),
            }));
        }
        let name = match stream.row.take() {
            Some(row) => {
                let row: String = row.chars().take(80).collect();
                format!("{scenario} [{row}]")
            }
            None => scenario.to_owned(),
        };
        let mut id = format!("{}::{}", suite.id, name);
        let count = self.seen.entry(id.clone()).or_insert(0);
        *count += 1;
        if *count > 1 {
            id = format!("{id}#{count}");
        }
        if let (Some(entry), Some(line)) = (&entry, line) {
            self.scenarios.insert((suite_name, name.clone()), format!("{}:{}", entry.file, line + 1));
        }
        events.push(PluginTestEvent::TestStarted(TestStart {
            id: id.clone(),
            parent: Some(suite.id.clone()),
            name,
            location: entry.as_ref().zip(line).map(|(e, line)| at(&e.file, line)),
        }));
        stream.suite = Some(suite);
        stream.test = Some(Test { id, ..Test::default() });
    }

    /// The scenario a stream is in is over: failed if Gauge said so, passed otherwise.
    fn finish(&mut self, stream: &mut Stream, events: &mut Vec<PluginTestEvent>) {
        let Some(test) = stream.test.take() else { return };
        events.push(if test.failed {
            PluginTestEvent::Failed(TestFailed {
                id: test.id,
                duration_ms: None,
                message: test.failure.join("\n"),
                expected: None,
                actual: None,
                location: test.location,
            })
        } else {
            PluginTestEvent::Passed(TestPassed { id: test.id, duration_ms: None })
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn catalog() -> Catalog {
        let spec = |rel: &str, heading: &str, scenarios: &[(&str, u32)]| SpecEntry {
            file: format!("/p/{rel}"),
            rel: rel.to_owned(),
            heading: heading.to_owned(),
            line: 0,
            scenarios: Some(scenarios.iter().map(|(n, l)| ((*n).to_owned(), *l)).collect()),
        };
        Catalog {
            root: "/p".to_owned(),
            read: None,
            specs: vec![
                spec("specs/account/login.spec", "Login", &[("A customer signs in", 3), ("A customer signs out", 9)]),
                spec("specs/admin/login.spec", "Login", &[("An administrator signs in", 3)]),
                spec("specs/orders/checkout.spec", "Checkout", &[("Member discount", 7), ("Shipping fee", 14)]),
                spec("specs/orders/refund.spec", "Refund", &[("Full refund", 3), ("Refund more than was paid", 11)]),
            ],
        }
    }

    fn told(events: &[PluginTestEvent]) -> Vec<String> {
        events
            .iter()
            .filter_map(|e| match e {
                PluginTestEvent::SuiteStarted(s) => Some(format!("suite {}", s.name)),
                PluginTestEvent::TestStarted(t) => Some(format!("test {}", t.name)),
                PluginTestEvent::Passed(_) => Some("pass".to_owned()),
                PluginTestEvent::Failed(_) => Some("fail".to_owned()),
                _ => None,
            })
            .collect()
    }

    /// What gauge 1.6.44 printed for the project in integration/gauge/project.
    const REAL: &str = include_str!("../integration/gauge/console-verbose.txt");
    const PARALLEL: &str = include_str!("../integration/gauge/console-parallel.txt");

    #[test]
    fn reads_the_log_gauge_prints() {
        let mut console = Console::new(catalog());
        // In pieces that cut lines, as the IDE hands the output over.
        let mut events = Vec::new();
        let bytes = REAL.as_bytes();
        for piece in bytes.chunks(97) {
            events.extend(console.parse(&String::from_utf8_lossy(piece)));
        }
        assert_eq!(
            told(&events),
            [
                "suite Refund",
                "test Full refund",
                "pass",
                "test Refund more than was paid",
                "fail",
                "suite Login (specs/admin/login.spec)",
                "test An administrator signs in",
                "pass",
            ]
        );
        let failed =
            events.iter().find_map(|e| if let PluginTestEvent::Failed(f) = e { Some(f) } else { None }).unwrap();
        assert!(failed.message.starts_with("java.lang.AssertionError: cannot refund 700: only 500 was paid\n"));
        assert!(failed.message.contains("Failed step: Refund \"700\""));
        let place = failed.location.as_ref().unwrap();
        assert_eq!((place.path.as_str(), place.range.start.line), ("/p/specs/orders/refund.spec", 16));
        // The steps and what the runner printed are the output of the scenario.
        let sent: Vec<&str> = events
            .iter()
            .filter_map(|e| if let PluginTestEvent::Output(o) = e { Some(o.text.as_str()) } else { None })
            .collect();
        // A step has the colours it has in the whole log (its bullet, its values; dimmed
        // in a concept); what the runner printed is as printed. (All was one colour.)
        assert!(sent.contains(&crate::run::painted_step("* Sign in as \"An\"", 0).as_str()), "{sent:?}");
        assert!(sent.contains(&crate::run::painted_step("* Pay the cart", 1).as_str()), "{sent:?}");
        assert!(sent.contains(&"signed in as An"), "{sent:?}");
        // (The text, without the colour codes.)
        let plain = |text: &str| {
            let (mut out, mut rest) = (String::new(), text);
            while let Some(at) = rest.find('\u{1b}') {
                out.push_str(&rest[..at]);
                rest = &rest[at + rest[at..].find('m').unwrap() + 1..];
            }
            out + rest
        };
        let texts: Vec<String> = sent.iter().map(|line| plain(line)).collect();
        let output: Vec<&str> = texts.iter().map(String::as_str).collect();
        // A line each, as printed: no indentation in front, no line break of its own (the
        // IDE ends each with one; a second would show as an empty line).
        assert!(output.windows(2).any(|w| w == ["* Sign in as \"An\"", "signed in as An"]), "{output:?}");
        // The report of the failed step is the message of the failure, not output as well:
        // the IDE shows the message after the output, and showed the report twice.
        assert!(output.contains(&"* Refund \"700\""), "{output:?}");
        assert!(!output.iter().any(|line| line.contains("Failed Step") || line.contains("at shop.Steps")), "{output:?}");
        assert!(
            output.iter().all(|line| !line.is_empty() && *line == line.trim() && !line.contains(['\n', '\t'])),
            "{output:?}"
        );
        // What to run again.
        assert_eq!(console.files["Login (specs/admin/login.spec)"], "/p/specs/admin/login.spec");
        let again = &console.scenarios[&("Refund".to_owned(), "Refund more than was paid".to_owned())];
        assert_eq!(again, "/p/specs/orders/refund.spec:12");
    }

    #[test]
    fn tells_files_with_the_same_heading_apart() {
        let mut console = Console::new(catalog());
        let text = "# Login\n  ## An administrator signs in\n# Login\n  ## A customer signs in\n  ## A customer signs out\nSpecifications:\t2 executed\n";
        let events = console.parse(text);
        let suites: Vec<(String, String)> = events
            .iter()
            .filter_map(|e| {
                if let PluginTestEvent::SuiteStarted(s) = e { Some((s.name.clone(), s.id.clone())) } else { None }
            })
            .collect();
        assert_eq!(
            suites,
            [
                ("Login (specs/admin/login.spec)".to_owned(), "/p/specs/admin/login.spec".to_owned()),
                ("Login (specs/account/login.spec)".to_owned(), "/p/specs/account/login.spec".to_owned()),
            ]
        );
    }

    #[test]
    fn a_scenario_run_for_each_row_is_a_test_for_each_row() {
        let mut console = Console::new(catalog());
        let text = "# Checkout\n\n   |name|tier|total|\n   |----|----|-----|\n   |An  |gold|1200 |\n  ## Member discount\n      * Sign in as \"An\"\n\n   |name|tier  |total|\n   |----|------|-----|\n   |Binh|silver|480  |\n  ## Member discount\nSpecifications:\t1 executed\n";
        let events = console.parse(text);
        assert_eq!(
            told(&events),
            [
                "suite Checkout",
                "test Member discount [An | gold | 1200]",
                "pass",
                "test Member discount [Binh | silver | 480]",
                "pass"
            ]
        );
    }

    #[test]
    fn the_rows_after_a_row_that_failed_are_tests_too() {
        let mut console = Console::new(catalog());
        let failure = "        \n        Failed Step: Sign in as <name>\n        Specification: specs/orders/checkout.spec:9\n        Error Message: no such user\n        Stacktrace: \n        at shop.Steps.signIn(Steps.java:14)\n        \n\n";
        let row = |name: &str| {
            format!("   |name|\n   |----|\n   |{name}|\n  ## Member discount\n      * Sign in as \"{name}\"\n")
        };
        let text =
            format!("# Checkout\n{}{failure}{}\n{}Specifications:\t1 executed\n", row("An"), row("Binh"), row("Chi"));
        let told = told(&console.parse(&text));
        let tests: Vec<&String> = told.iter().filter(|t| !t.starts_with("suite")).collect();
        assert_eq!(
            tests,
            [
                "test Member discount [An]",
                "fail",
                "test Member discount [Binh]",
                "pass",
                "test Member discount [Chi]",
                "pass"
            ]
        );
    }

    #[test]
    fn reads_each_stream_of_a_parallel_run() {
        let mut console = Console::new(catalog());
        let events = console.parse(PARALLEL);
        let told = told(&events);
        assert_eq!(told.iter().filter(|t| t.starts_with("test ")).count(), 4);
        assert_eq!(told.iter().filter(|t| *t == "pass").count(), 3);
        assert_eq!(told.iter().filter(|t| *t == "fail").count(), 1);
        assert!(told.contains(&"suite Login (specs/account/login.spec)".to_owned()));
    }

    #[test]
    fn reads_the_coloured_console_too() {
        let mut console = Console::new(catalog());
        let text = "\u{1b}[0;36m# Refund\n\u{1b}[0m\u{1b}[0;33m  ## Full refund\t\u{1b}[0msigned in as An\n\u{1b}[0;32m ✔\u{1b}[0m\nSpecifications:\t1 executed\n";
        assert_eq!(told(&console.parse(text)), ["suite Refund", "test Full refund", "pass"]);
    }
}
