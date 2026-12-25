//! Problems of a specification or concept file: what `gauge validate` would say.

use super::Ctx;
use crate::gauge::parse::{FileKind, Severity as Level};
use crate::i18n::tr;
use crate::project::GaugeProject;
use openidea_plugin::{Diagnostic, Location, RelatedInformation, Severity};
use std::collections::{BTreeMap, BTreeSet};

pub const UNIMPLEMENTED: &str = "gauge.step.unimplemented";
pub const DUPLICATE_STEP: &str = "gauge.step.duplicate";
pub const DUPLICATE_CONCEPT: &str = "gauge.concept.duplicate";
pub const CIRCULAR: &str = "gauge.concept.circular";
pub const PARSE: &str = "gauge.parse";
pub const DATA: &str = "gauge.data";
pub const DASHES: &str = "gauge.teardown.dashes";

/// A line of dashes where a tear down was meant: `---` for `___`. Gauge reads such a line as
/// a comment, so the steps after it are steps of the scenario above and run once, with it,
/// not after every scenario. It is taken for a mistake when nothing but steps follows it to
/// the end of a specification that has no tear down. The line.
pub fn dashes_for_teardown(ctx: &Ctx) -> Option<usize> {
    use crate::gauge::parse::{Role, TokenKind};
    let doc = &ctx.doc;
    if ctx.kind != FileKind::Spec || doc.spec.teardown_line.is_some() {
        return None;
    }
    let dashes = |text: &str| text.len() >= 3 && text.chars().all(|c| c == '-');
    let at = doc.tokens.iter().zip(&doc.roles).rposition(|(token, role)| {
        *role == Role::Comment
            && token.line == token.end_line
            && dashes(ctx.text[ctx.index.line_span(token.line)].trim())
    })?;
    let line = doc.tokens[at].line;
    let after = &doc.tokens[at + 1..];
    let steps = after.iter().any(|t| t.kind == TokenKind::Step);
    let only_steps = !doc.spec.scenarios.iter().any(|s| s.heading.line > line);
    (steps && only_steps).then_some(line)
}

/// What the file's own text shows to be wrong.
pub fn syntax(ctx: &Ctx) -> Vec<Diagnostic> {
    let mut out = issues(ctx, false);
    out.extend(teardown_dashes(ctx));
    out
}

/// What is wrong with the data files the file names (`<table:users.csv>` that is not there,
/// a CSV file Gauge cannot read). Apart from the rest: it changes when those files do,
/// without a change of this one, and the plugin then says it again.
pub fn data(ctx: &Ctx) -> Vec<Diagnostic> {
    issues(ctx, true)
}

/// The data files the text names, as absolute paths: there or not.
pub fn data_files(ctx: &Ctx) -> std::collections::BTreeSet<String> {
    let mut out = std::collections::BTreeSet::new();
    let Some(gauge) = ctx.gauge else { return out };
    let mut name = |path: &str| {
        if let Some(rel) = gauge.data_path(path) {
            out.insert(gauge.absolute(&rel));
        }
    };
    for line in ctx.text.lines() {
        let trimmed = line.trim_start();
        if trimmed.get(..6).is_some_and(|start| start.eq_ignore_ascii_case("table:")) {
            name(&trimmed[6..]);
        }
        let mut rest = line;
        while let Some(at) = rest.find('<') {
            rest = &rest[at + 1..];
            let Some(end) = rest.find('>') else { break };
            if let Some(path) = rest[..end].strip_prefix("table:").or_else(|| rest[..end].strip_prefix("file:")) {
                name(path);
            }
        }
    }
    out
}

fn issues(ctx: &Ctx, data: bool) -> Vec<Diagnostic> {
    let issues = ctx.doc.issues.iter().filter(|issue| issue.data == data).map(|issue| {
        let range = match &issue.span {
            Some(span) => ctx.range(span.clone()),
            None => ctx.lines(issue.line, issue.end_line),
        };
        let severity = if issue.severity == Level::Error { Severity::Error } else { Severity::Warning };
        Diagnostic::new(range, severity, issue.message.clone()).code(if data { DATA } else { PARSE })
    });
    issues.collect()
}

fn teardown_dashes(ctx: &Ctx) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    if let Some(line) = dashes_for_teardown(ctx) {
        let message = tr(
            "A tear down starts with three or more underscores (___). This line of dashes is a comment: the steps after it belong to the scenario above.",
            "Tear down bắt đầu bằng ba dấu gạch dưới trở lên (___). Dòng gạch ngang này là chú thích: các step phía sau thuộc về scenario ở trên.",
        );
        let span = ctx.index.line_span(line);
        let text = &ctx.text[span.clone()];
        let start = span.start + (text.len() - text.trim_start().len());
        let range = ctx.range(start..start + text.trim().len());
        out.push(Diagnostic::new(range, Severity::Warning, message.to_owned()).code(DASHES));
    }
    out
}

/// The concepts of a project: the steps of each, and its name. Made once for a file: a file
/// of some hundred concepts asked for it once for each, in a project with thousands.
struct Graph<'a> {
    steps: BTreeMap<&'a str, Vec<&'a str>>,
    names: BTreeMap<&'a str, &'a str>,
}

impl<'a> Graph<'a> {
    fn of(gauge: &'a GaugeProject) -> Self {
        #[cfg(test)]
        GRAPHS.set(GRAPHS.get() + 1);
        let mut graph = Graph { steps: BTreeMap::new(), names: BTreeMap::new() };
        for (_, concept) in gauge.concepts() {
            graph.steps.entry(&concept.value).or_default().extend(concept.steps.iter().map(|s| s.value.as_str()));
            graph.names.insert(&concept.value, &concept.text);
        }
        graph
    }
}

/// The concepts a concept leads back to itself through, if any.
fn cycle(graph: &Graph, value: &str) -> Option<Vec<String>> {
    let (steps, names) = (&graph.steps, &graph.names);
    let mut seen = BTreeSet::new();
    let mut stack: Vec<(&str, Vec<String>)> = vec![(value, Vec::new())];
    while let Some((at, path)) = stack.pop() {
        for next in steps.get(at).into_iter().flatten() {
            let Some(name) = names.get(next) else { continue };
            let mut path = path.clone();
            path.push((*name).to_owned());
            if *next == value {
                return Some(path);
            }
            if seen.insert(*next) {
                stack.push((next, path));
            }
        }
    }
    None
}

/// What the rest of the project shows to be wrong. Only meaningful once the catalog of the
/// project is complete.
pub fn semantic(ctx: &Ctx) -> Vec<Diagnostic> {
    let Some(gauge) = ctx.gauge else { return Vec::new() };
    let mut out = Vec::new();
    let location = |file: &str, line: u32, start: u32, end: u32| Location {
        path: gauge.absolute(file),
        range: openidea_plugin::Range {
            start: openidea_plugin::Position::new(line, start),
            end: openidea_plugin::Position::new(line, end),
        },
    };
    for step in ctx.doc.steps() {
        if !step.is_valid() {
            continue;
        }
        let value = step.value();
        let definitions = gauge.definitions(&value);
        let range = ctx.range(step.span.clone());
        if definitions.is_empty() {
            let message = tr("Step implementation not found", "Chưa có cài đặt cho step này");
            out.push(Diagnostic::new(range, Severity::Warning, message).code(UNIMPLEMENTED));
        } else if definitions.iter().filter(|d| !d.concept).count() > 1 && !definitions[0].concept {
            let message = tr("Duplicate step implementation", "Step có nhiều hơn một cài đặt");
            let mut diagnostic = Diagnostic::new(range, Severity::Error, message).code(DUPLICATE_STEP);
            diagnostic.related = definitions
                .iter()
                .map(|d| RelatedInformation {
                    location: location(&d.file, d.line, d.start, d.end),
                    message: d.name.clone().unwrap_or_else(|| d.text.clone()),
                })
                .collect();
            out.push(diagnostic);
        }
    }
    if ctx.kind == FileKind::Concept {
        let graph = Graph::of(gauge);
        for concept in ctx.doc.concepts.iter().filter(|c| c.is_valid()) {
            let value = &concept.text.value;
            let range = ctx.range(concept.heading.span.clone());
            let definitions = gauge.definitions(value);
            let others: Vec<_> = definitions
                .iter()
                .filter(|d| !(d.concept && d.file == ctx.rel && d.line as usize == concept.heading.line))
                .collect();
            if let Some(first) = others.iter().find(|d| d.concept) {
                let message = tr("Duplicate concept definition found", "Concept được định nghĩa nhiều lần");
                let mut diagnostic = Diagnostic::new(range, Severity::Error, message).code(DUPLICATE_CONCEPT);
                diagnostic.related = vec![RelatedInformation {
                    location: location(&first.file, first.line, first.start, first.end),
                    message: first.text.clone(),
                }];
                out.push(diagnostic);
            } else if let Some(first) = others.first() {
                let message = tr(
                    "A step implementation with the same text exists: the concept hides it",
                    "Đã có cài đặt step trùng nội dung: concept sẽ che cài đặt đó",
                );
                let mut diagnostic = Diagnostic::new(range, Severity::Warning, message).code(DUPLICATE_CONCEPT);
                diagnostic.related = vec![RelatedInformation {
                    location: location(&first.file, first.line, first.start, first.end),
                    message: first.name.clone().unwrap_or_else(|| first.text.clone()),
                }];
                out.push(diagnostic);
            }
            if let Some(path) = cycle(&graph, value) {
                let message = format!(
                    "{}: {} → {}",
                    tr("Circular reference found in concept", "Concept tham chiếu vòng"),
                    concept.text.signature(),
                    path.join(" → ")
                );
                out.push(Diagnostic::new(range, Severity::Error, message).code(CIRCULAR));
            }
            // (No "Concept is never used": the steps of the specifications are not read when
            // a project is opened, so nothing knows that here. Find usages says it.)
        }
    }
    out
}

#[cfg(test)]
thread_local! {
    /// In a test: how often the graph of the concepts was made.
    static GRAPHS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::Workspace;
    use openidea_plugin::mock::MockHost;
    use std::time::Duration;

    fn check(host_files: &[(&str, &str)], path: &str) -> Vec<(String, String)> {
        let host = MockHost::install();
        host.add_file("manifest.json", "{\"Language\": \"java\", \"Plugins\": []}");
        for (file, text) in host_files {
            host.add_file(file, text);
        }
        let text = host_files.iter().find(|(f, _)| *f == path).unwrap().1;
        let mut workspace = Workspace::default();
        let mut cache = None;
        let path = format!("/project/{path}");
        let ctx = Ctx::open(&mut workspace, &mut cache, &path, Some(1), text, Duration::from_secs(5)).unwrap();
        assert!(ctx.gauge.unwrap().is_complete());
        let all = syntax(&ctx).into_iter().chain(semantic(&ctx));
        all.map(|d| {
            (d.code.unwrap_or_default(), ctx.text[ctx.offset(d.range.start)..ctx.offset(d.range.end)].to_owned())
        })
        .collect()
    }

    #[test]
    fn takes_dashes_before_the_last_steps_for_a_tear_down() {
        let steps = "public class S { @Step(\"Open\") public void a() {} @Step(\"Close\") public void b() {} }";
        let java = ("src/test/java/S.java", steps);
        let dashes = |spec: &'static str| {
            check(&[java, ("specs/a.spec", spec)], "specs/a.spec")
                .into_iter()
                .filter(|(code, _)| code == DASHES)
                .map(|(_, text)| text)
                .collect::<Vec<_>>()
        };
        // As a user writes it: right under the last step, or after an empty line, indented or long.
        assert_eq!(dashes("# S\n\n## A\n* Open\n---\n* Close\n"), ["---"]);
        assert_eq!(dashes("# S\n\n## A\n* Open\n\n   -----\n\n* Close\n"), ["-----"]);
        // Not a mistake: a real tear down, a rule between scenarios, a rule with nothing after it,
        // the underline of a heading, the rule of a table.
        assert!(dashes("# S\n\n## A\n* Open\n___\n* Close\n").is_empty());
        assert!(dashes("# S\n\n## A\n* Open\n---\n\n## B\n* Close\n").is_empty());
        assert!(dashes("# S\n\n## A\n* Open\n---\n").is_empty());
        assert!(dashes("# S\n\nA\n---\n* Open\n* Close\n").is_empty());
        assert!(dashes("# S\n\n## A\n* Open\n   |a|\n   |-|\n   |1|\n* Close\n").is_empty());
    }

    #[test]
    fn reports_steps_without_an_implementation() {
        let java = "class A { @Step(\"Open <page>\") public void open(String p) {} }";
        let spec = "# S\n## A\n* Open \"home\"\n* Close it\n* Sign in as \"amy\"\n";
        let cpt = "# Sign in as <user>\n* Open <user>\n";
        let got = check(&[("src/A.java", java), ("specs/a.spec", spec), ("specs/c.cpt", cpt)], "specs/a.spec");
        assert_eq!(got, [(UNIMPLEMENTED.to_owned(), "Close it".to_owned())]);
    }

    #[test]
    fn reports_concept_problems() {
        let a = "# First <x>\n* Second\n\n# Unused one\n* First \"1\"\n";
        let b = "# Second\n* First \"a\"\n\n# Unused one\n* Second\n";
        let got = check(&[("specs/a.cpt", a), ("specs/b.cpt", b)], "specs/a.cpt");
        let codes: Vec<&str> = got.iter().map(|(code, _)| code.as_str()).collect();
        assert_eq!(codes, [CIRCULAR, DUPLICATE_CONCEPT], "{got:?}");
    }

    /// The check for concepts that lead back to themselves made the graph of all concepts
    /// again for every concept of the file: 107 to 124 ms for 300 of them, more than the
    /// IDE waits for an answer. It is made once for a file.
    #[test]
    fn makes_the_graph_of_the_concepts_once_for_a_file() {
        let mut text = String::new();
        for n in 0..300 {
            text.push_str(&format!("# Concept {n}\n* Concept {}\n\n", n + 1));
        }
        text.push_str("# Concept 300\n* Concept 0\n");
        GRAPHS.set(0);
        let got = check(&[("specs/a.cpt", &text)], "specs/a.cpt");
        assert_eq!(got.iter().filter(|(code, _)| code == CIRCULAR).count(), 301, "all of them lead back");
        assert_eq!(GRAPHS.get(), 1);
    }

    /// A concept nothing uses was faded as unused code is, then marked with a hint. Which
    /// specifications use a concept is no longer read when a project is opened: nothing is
    /// said of a concept that only they may use.
    #[test]
    fn a_concept_no_concept_uses_has_no_problem() {
        let got = check(
            &[
                ("specs/a.cpt", "# Nobody calls this\n* Do it\n"),
                ("src/A.java", "class A { @Step(\"Do it\") public void d() {} }"),
            ],
            "specs/a.cpt",
        );
        assert!(got.is_empty(), "{got:?}");
    }

    #[test]
    fn reports_parse_errors_without_a_project() {
        let _host = MockHost::install();
        let mut workspace = Workspace::default();
        let mut cache = None;
        let text = "## Scenario first\n* step\n";
        let ctx = Ctx::open(&mut workspace, &mut cache, "/elsewhere/a.spec", Some(1), text, Duration::ZERO).unwrap();
        assert!(!syntax(&ctx).is_empty());
        assert!(semantic(&ctx).is_empty());
    }
}
