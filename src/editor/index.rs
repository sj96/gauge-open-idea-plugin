//! What the IDE's project-wide index learns from a file: which steps, parameters and tags it
//! defines and refers to. Go to Declaration, Find Usages and Rename work from it, also in the
//! source files of step implementations, where the plugin has no editor providers.
//!
//! A step is known by its value, but the index links ranges of text. So a step is indexed
//! by its pieces of literal text: the n-th piece of a usage refers to the n-th piece of the
//! concept heading or implementation text with the same value. Renaming a piece renames it in
//! every usage and definition at once.

use crate::gauge::impls;
use crate::gauge::parse::{Document, FileKind, NoFiles, Role};
use crate::gauge::step::{self, PartKind, StepText};
use crate::gauge::text::LineIndex;
use crate::project::{Kind, Workspace};
use openidea_plugin::Range;
use openidea_plugin::indexing::{Anchor, Edges};

/// The host takes at most this many definitions and references, and as many markers.
const MAX_ANCHORS: usize = 4000;
const MAX_KEY: usize = 512;

fn hash(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325u64, |hash, byte| (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3))
}

fn key(kind: &str, name: &str) -> String {
    if name.len() > MAX_KEY { format!("{kind}:#{:016x}", hash(name)) } else { format!("{kind}:{name}") }
}

fn piece_key(value: &str, piece: usize) -> String {
    key("step", &format!("{piece}:{value}"))
}

struct Collector<'a> {
    index: LineIndex<'a>,
    edges: Edges,
}

impl Collector<'_> {
    fn anchor(&self, key: String, span: std::ops::Range<usize>) -> Option<Anchor> {
        let range = self.index.range(span);
        (range.start.line == range.end.line && !key.is_empty()).then_some(Anchor { key, range })
    }

    fn define(&mut self, key: String, span: std::ops::Range<usize>) {
        if let Some(anchor) = self.anchor(key, span) {
            self.edges.definitions.push(anchor);
        }
    }

    fn refer(&mut self, key: String, span: std::ops::Range<usize>) {
        if let Some(anchor) = self.anchor(key, span) {
            self.edges.references.push(anchor);
        }
    }

    fn mark(&mut self, key: String, span: std::ops::Range<usize>) {
        if let Some(anchor) = self.anchor(key, span) {
            self.edges.markers.push(anchor);
        }
    }

    /// The pieces of a step text as definitions or references.
    fn pieces(&mut self, text: &StepText, value: &str, source: &str, base: usize, define: bool) {
        for (piece, span) in text.fragments(source).into_iter().enumerate() {
            let span = base + span.start..base + span.end;
            match define {
                true => self.define(piece_key(value, piece), span),
                false => self.refer(piece_key(value, piece), span),
            }
        }
    }

    fn finish(mut self) -> Edges {
        let total = self.edges.definitions.len() + self.edges.references.len();
        if total > MAX_ANCHORS {
            self.edges.references.truncate(MAX_ANCHORS.saturating_sub(self.edges.definitions.len()));
            self.edges.definitions.truncate(MAX_ANCHORS);
        }
        self.edges.markers.truncate(MAX_ANCHORS);
        self.edges
    }
}

fn document(doc: &Document, text: &str, rel: &str, out: &mut Collector) {
    // Tags: every place of a tag leads to the others.
    for (token, role) in doc.tokens.iter().zip(&doc.roles) {
        if *role == Role::Tags {
            for tag in &token.tags {
                out.define(key("tag", &tag.name), tag.span.clone());
            }
        }
    }
    for concept in doc.concepts.iter().filter(|c| c.is_valid()) {
        let value = &concept.text.value;
        out.pieces(&concept.text, value, text, 0, true);
        // The usages of the concept, counted beside its heading.
        out.mark(key("use", value), concept.heading.span.clone());
        for param in concept.text.params() {
            let name = key("param", &format!("{rel}:{}:{}", concept.heading.line, param.value));
            out.define(name, param.inner());
        }
    }
    for step in doc.steps() {
        if !step.is_valid() {
            continue;
        }
        let value = step.value();
        out.pieces(&step.text, &value, text, 0, false);
        out.define(key("use", &value), step.span.start..step.span.start);
        for part in step.text.parts.iter().filter(|p| p.kind == PartKind::Dynamic) {
            let name = match doc.kind {
                FileKind::Concept => {
                    doc.concept_at(step.line).map(|c| format!("param:{rel}:{}:{}", c.heading.line, part.value))
                }
                FileKind::Spec => {
                    let scenario = doc.scenario_at(step.line);
                    let tables = [scenario.and_then(|s| s.table.as_ref()), doc.spec.table.as_ref()];
                    let table = tables.into_iter().flatten().find(|t| t.header_names().any(|h| h == part.value));
                    table.map(|t| format!("column:{rel}:{}:{}", t.line, part.value))
                }
            };
            if let Some(name) = name.filter(|n| n.len() <= MAX_KEY) {
                out.refer(name, part.inner());
            }
        }
    }
    for table in doc.spec.table.iter().chain(doc.spec.scenarios.iter().filter_map(|s| s.table.as_ref())) {
        for cell in table.headers.iter().filter(|c| !c.value.is_empty()) {
            let name = format!("column:{rel}:{}:{}", table.line, cell.value);
            if name.len() <= MAX_KEY {
                out.define(name, cell.span.clone());
            }
        }
    }
}

fn implementations(lang: impls::Lang, text: &str, out: &mut Collector) {
    for binding in impls::scan(lang, text) {
        for literal in &binding.texts {
            let parsed = step::parse(&literal.text);
            if parsed.error.is_some() || parsed.value.is_empty() {
                continue;
            }
            if literal.exact {
                out.pieces(&parsed, &parsed.value, &literal.text, literal.span.start, true);
            } else {
                // The text is not written as it reads: a target to go to, nothing to rename.
                for piece in 0..parsed.fragments(&literal.text).len() {
                    out.define(piece_key(&parsed.value, piece), literal.span.start..literal.span.start);
                }
            }
            let first_line = text[literal.span.clone()].find('\n').map_or(literal.span.end, |n| literal.span.start + n);
            out.mark(key("use", &parsed.value), literal.span.start..first_line);
        }
    }
}

/// The index entries of the file at `path`; nothing for a file that is not Gauge's.
pub fn index(workspace: &mut Workspace, path: &str, text: &str) -> Edges {
    if workspace.knows(path) == Some(false) {
        return Edges::default();
    }
    let Some(located) = workspace.locate(path) else { return Edges::default() };
    let Some(kind) = located.gauge.config.kind_of(&located.rel) else { return Edges::default() };
    let mut out = Collector { index: LineIndex::new(text), edges: Edges::default() };
    match kind {
        Kind::Impl(lang) => implementations(lang, text, &mut out),
        Kind::Spec | Kind::Concept => {
            let file = if kind == Kind::Spec { FileKind::Spec } else { FileKind::Concept };
            let doc = Document::parse(file, text, located.gauge.config.options(), &NoFiles);
            document(&doc, text, &located.rel, &mut out);
        }
    }
    out.finish()
}

/// A range the host accepts: on one line.
pub fn is_valid(range: &Range) -> bool {
    range.start.line == range.end.line && range.start.character <= range.end.character
}

#[cfg(test)]
mod tests {
    use super::*;
    use openidea_plugin::mock::MockHost;

    fn edges(path: &str, text: &str) -> (Vec<(String, String)>, Vec<(String, String)>, Vec<String>) {
        let host = MockHost::install();
        host.add_file("manifest.json", "{\"Language\": \"java\"}");
        host.add_file(path, text);
        let mut workspace = Workspace::default();
        let edges = index(&mut workspace, &format!("/project/{path}"), text);
        let lines = LineIndex::new(text);
        let show = |anchors: &[Anchor]| -> Vec<(String, String)> {
            let texts = anchors.iter().map(|a| {
                assert!(is_valid(&a.range));
                (a.key.clone(), text[lines.offset(a.range.start)..lines.offset(a.range.end)].to_owned())
            });
            texts.collect()
        };
        (show(&edges.definitions), show(&edges.references), edges.markers.iter().map(|m| m.key.clone()).collect())
    }

    #[test]
    fn links_usages_to_implementations_piece_by_piece() {
        let spec = "# S\ntags: fast\n\n   |who|\n   |---|\n   |amy|\n\n## A\n* Say \"hi\" to <who> now\n";
        let (definitions, references, _) = edges("specs/a.spec", spec);
        let piece = |n: usize, text: &str| (format!("step:{n}:Say {{}} to {{}} now"), text.to_owned());
        assert!(references.contains(&piece(0, "Say")) && references.contains(&piece(1, "to")), "{references:?}");
        assert!(references.contains(&piece(2, "now")));
        assert!(references.contains(&("column:specs/a.spec:3:who".to_owned(), "who".to_owned())));
        assert!(definitions.contains(&("column:specs/a.spec:3:who".to_owned(), "who".to_owned())));
        assert!(definitions.contains(&("tag:fast".to_owned(), "fast".to_owned())));
        assert!(definitions.contains(&("use:Say {} to {} now".to_owned(), String::new())));

        let java = "class A {\n @Step(\"Say <greeting> to <name> now\")\n void say() {}\n @Step(\"A\" + \"b\")\n void ab() {}\n}";
        let (definitions, _, markers) = edges("src/A.java", java);
        assert!(definitions.contains(&piece(0, "Say")) && definitions.contains(&piece(2, "now")), "{definitions:?}");
        assert!(definitions.contains(&("step:0:Ab".to_owned(), String::new())));
        assert_eq!(markers, ["use:Say {} to {} now", "use:Ab"]);
    }

    #[test]
    fn links_concepts_and_their_parameters() {
        let (definitions, references, markers) =
            edges("specs/c.cpt", "# Greet <who> twice\n* Say \"hi\" to <who> now\n");
        assert!(definitions.contains(&("step:0:Greet {} twice".to_owned(), "Greet".to_owned())));
        assert!(definitions.contains(&("param:specs/c.cpt:0:who".to_owned(), "who".to_owned())));
        assert!(references.contains(&("param:specs/c.cpt:0:who".to_owned(), "who".to_owned())));
        assert_eq!(markers, ["use:Greet {} twice"]);
    }

    #[test]
    fn ignores_files_outside_gauge() {
        let host = MockHost::install();
        host.add_file("src/A.java", "class A { @Step(\"x\") void x() {} }");
        let mut workspace = Workspace::default();
        assert!(index(&mut workspace, "/project/src/A.java", "@Step(\"x\")").definitions.is_empty());
        assert_eq!(workspace.knows("/project/src/B.java"), Some(false));
    }
}
