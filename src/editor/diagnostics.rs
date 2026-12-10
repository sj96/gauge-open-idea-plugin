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
pub const UNUSED_CONCEPT: &str = "gauge.concept.unused";
pub const PARSE: &str = "gauge.parse";

/// What the file's own text shows to be wrong.
pub fn syntax(ctx: &Ctx) -> Vec<Diagnostic> {
    let issues = ctx.doc.issues.iter().map(|issue| {
        let range = match &issue.span {
            Some(span) => ctx.range(span.clone()),
            None => ctx.lines(issue.line, issue.end_line),
        };
        let severity = if issue.severity == Level::Error { Severity::Error } else { Severity::Warning };
        Diagnostic::new(range, severity, issue.message.clone()).code(PARSE)
    });
    issues.collect()
}

/// The concepts a concept leads back to itself through, if any.
fn cycle(gauge: &GaugeProject, value: &str) -> Option<Vec<String>> {
    let mut steps: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    let mut names: BTreeMap<&str, &str> = BTreeMap::new();
    for (_, concept) in gauge.concepts() {
        steps.entry(&concept.value).or_default().extend(concept.steps.iter().map(|s| s.value.as_str()));
        names.insert(&concept.value, &concept.text);
    }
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
            if let Some(path) = cycle(gauge, value) {
                let message = format!(
                    "{}: {} → {}",
                    tr("Circular reference found in concept", "Concept tham chiếu vòng"),
                    concept.text.signature(),
                    path.join(" → ")
                );
                out.push(Diagnostic::new(range, Severity::Error, message).code(CIRCULAR));
            } else if !gauge.is_used(value) {
                let message = tr("Concept is never used", "Concept chưa được dùng ở đâu");
                // Not faded as unused code is: a heading in another colour than the headings
                // around it reads as a mistake of the colouring. The lens above it says it.
                out.push(Diagnostic::new(range, Severity::Hint, message).code(UNUSED_CONCEPT));
            }
        }
    }
    out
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
        assert_eq!(codes, [CIRCULAR, DUPLICATE_CONCEPT, UNUSED_CONCEPT], "{got:?}");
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
