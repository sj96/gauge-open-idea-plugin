//! Highlighting, structure and folding of specification and concept files.

use crate::gauge::parse::{Document, FileKind, NoFiles, Options, Role, Token};
use crate::gauge::step::{PartKind, StepText};
use crate::gauge::text::LineIndex;
use openidea_plugin::syntax::{Fold, FoldKind, Highlight, Symbol, SymbolKind, Token as Colored};
use std::ops::Range;

/// The file kind a language id of the plugin stands for.
pub fn kind_of_language(language: &str) -> FileKind {
    if language == "gauge-concept" { FileKind::Concept } else { FileKind::Spec }
}

pub fn parse(language: &str, text: &str, options: Options) -> Document {
    Document::parse(kind_of_language(language), text, options, &NoFiles)
}

struct Painter<'a> {
    text: &'a str,
    out: Vec<Colored>,
}

impl Painter<'_> {
    fn paint(&mut self, range: Range<usize>, kind: Highlight) {
        if range.start < range.end && range.end <= self.text.len() {
            self.out.push(Colored { range, kind });
        }
    }

    /// The parameters of a step, and nothing for its plain text.
    fn step(&mut self, step: &StepText) {
        for part in &step.parts {
            match part.kind {
                PartKind::Text => {}
                PartKind::Static => self.paint(part.span.clone(), Highlight::String),
                PartKind::Dynamic => self.paint(part.span.clone(), Highlight::Property),
                PartKind::Special => {
                    let source = self.text.get(part.span.clone()).unwrap_or_default();
                    match source.find(':') {
                        Some(colon) if part.span.len() >= 2 => {
                            let split = part.span.start + colon + 1;
                            self.paint(part.span.start..split, Highlight::Builtin);
                            self.paint(split..part.span.end - 1, Highlight::StringSpecial);
                            self.paint(part.span.end - 1..part.span.end, Highlight::Builtin);
                        }
                        _ => self.paint(part.span.clone(), Highlight::Property),
                    }
                }
            }
        }
    }

    fn pipes(&mut self, token: &Token) {
        for cell in &token.cells {
            if cell.raw.start > 0 {
                self.paint(cell.raw.start - 1..cell.raw.start, Highlight::Punctuation);
            }
        }
        if let Some(last) = token.cells.last()
            && self.text.as_bytes().get(last.raw.end) == Some(&b'|')
        {
            self.paint(last.raw.end..last.raw.end + 1, Highlight::Punctuation);
        }
    }
}

/// The colours of a file: sorted, never overlapping.
///
/// The kinds are chosen for the colours of the IDE's own schemes. There `type`, `variable`,
/// `operator` and `punctuation` have the colour of plain text, so nothing that has to stand
/// out is given one of them: headings and bullets are `keyword` and `function`, dynamic
/// parameters `property`, the head of a table `attribute`.
/// The colour of a heading: of a specification, or of a scenario or a concept.
fn heading_colour(role: Role) -> Highlight {
    if role == Role::SpecHeading { Highlight::Macro } else { Highlight::Function }
}

pub fn highlights(doc: &Document, text: &str) -> Vec<Colored> {
    let index = LineIndex::new(text);
    let mut painter = Painter { text, out: Vec::new() };
    let trimmed_line = |line: usize| {
        let span = index.line_span(line);
        let raw = &text[span.clone()];
        let start = span.start + (raw.len() - raw.trim_start().len());
        start..start + raw.trim().len()
    };
    for (at, (token, role)) in doc.tokens.iter().zip(&doc.roles).enumerate() {
        match role {
            Role::SpecHeading | Role::ScenarioHeading | Role::ConceptHeading => {
                // A heading is one colour, its mark or its rule included, and the name of the
                // specification is another colour than the names of its scenarios: in the light
                // scheme of the IDE a keyword and a function are two dark blues.
                let name = heading_colour(*role);
                match token.underline {
                    Some(line) => painter.paint(trimmed_line(line), name),
                    None => painter.paint(token.start..token.text.start.max(token.start), name),
                }
                let concept = doc.concepts.iter().find(|c| c.heading.line == token.line);
                match concept.filter(|c| *role == Role::ConceptHeading && c.text.error.is_none()) {
                    Some(concept) => {
                        // The name in pieces, around the parameters.
                        let mut at = token.text.start;
                        for part in concept.text.params() {
                            painter.paint(at..part.span.start, name);
                            at = part.span.end;
                        }
                        painter.paint(at..token.text.end, name);
                        painter.step(&concept.text);
                    }
                    None => painter.paint(token.text.clone(), name),
                }
            }
            Role::Step => {
                painter.paint(token.start..token.start + 1, Highlight::Keyword);
                if let Some(step) = &token.step {
                    painter.step(step);
                }
                if let Some(block) = &token.block {
                    let from = index.line_span(block.open_line).start;
                    let to = index.line_span(block.close_line).end;
                    painter.paint(from..to, Highlight::String);
                }
            }
            Role::Tags => {
                painter.paint(token.start..token.text.start.max(token.start), Highlight::Keyword);
                for tag in &token.tags {
                    painter.paint(tag.span.clone(), Highlight::Tag);
                }
            }
            Role::TableHeader(_) => {
                painter.pipes(token);
                for cell in &token.cells {
                    painter.paint(cell.span.clone(), Highlight::Attribute);
                }
            }
            Role::TableSeparator(_) => painter.paint(trimmed_line(token.line), Highlight::Punctuation),
            Role::TableRow(_) => {
                painter.pipes(token);
                for cell in &token.cells {
                    let source = text.get(cell.span.clone()).unwrap_or_default();
                    if source.len() > 2 && source.starts_with('<') && source.ends_with('>') {
                        painter.paint(cell.span.clone(), Highlight::Property);
                    }
                }
            }
            Role::DataTable => {
                painter.paint(token.start..token.text.start.max(token.start), Highlight::Keyword);
                painter.paint(token.text.clone(), Highlight::StringSpecial);
            }
            Role::TearDown => painter.paint(trimmed_line(token.line), Highlight::Keyword),
            Role::Comment => {
                // `====` under a `# heading` is a comment to Gauge, and part of the heading to
                // who wrote it: it has the colour it has under a heading without `#`.
                let above = if at > 0 { doc.roles[at - 1] } else { Role::Blank };
                let ruled = at > 0
                    && token.line == token.end_line
                    && matches!(above, Role::SpecHeading | Role::ScenarioHeading | Role::ConceptHeading)
                    && doc.tokens[at - 1].line + 1 == token.line
                    && {
                        let line = &text[trimmed_line(token.line)];
                        line.len() >= 3 && (line.bytes().all(|b| b == b'=') || line.bytes().all(|b| b == b'-'))
                    };
                for line in token.line..=token.end_line {
                    painter.paint(trimmed_line(line), if ruled { heading_colour(above) } else { Highlight::Comment });
                }
            }
            Role::Blank => {}
        }
    }
    let mut out = painter.out;
    out.sort_by_key(|t| (t.range.start, t.range.end));
    let mut end = 0;
    out.retain(|t| {
        let keep = t.range.start >= end;
        if keep {
            end = t.range.end;
        }
        keep
    });
    out
}

/// The last line from `from` to `to` that is not blank.
pub fn last_content_line(doc: &Document, from: usize, to: usize) -> usize {
    let tokens = doc.tokens.iter().rev().zip(doc.roles.iter().rev());
    let mut inside = tokens.filter(|(t, role)| t.line >= from && t.end_line <= to && **role != Role::Blank);
    inside.next().map_or(from, |(t, _)| t.end_line.max(t.underline.unwrap_or(0)).min(to.max(from)))
}

/// The specification with its scenarios, or the concepts of a concept file.
pub fn outline(doc: &Document, text: &str) -> Vec<Symbol> {
    let index = LineIndex::new(text);
    let lines = |from: usize, to: usize| index.line_span(from).start..index.line_span(to).end;
    let mut out = Vec::new();
    if let Some(heading) = &doc.spec.heading {
        out.push(Symbol {
            name: crate::shown::shown(&heading.text).into_owned(),
            detail: Some(format!("{} scenarios", doc.spec.scenarios.len())),
            kind: SymbolKind::Class,
            range: index.line_span(heading.line).start..text.len(),
            name_range: heading.span.clone(),
            parent: None,
        });
    }
    let parent = (!out.is_empty()).then_some(0);
    for scenario in &doc.spec.scenarios {
        let tags: Vec<&str> = scenario.tags.iter().map(|t| t.name.as_str()).collect();
        out.push(Symbol {
            name: crate::shown::shown(&scenario.heading.text).into_owned(),
            detail: (!tags.is_empty()).then(|| crate::shown::shown(&tags.join(", ")).into_owned()),
            kind: SymbolKind::Method,
            range: lines(scenario.heading.line, last_content_line(doc, scenario.heading.line, scenario.end_line)),
            name_range: scenario.heading.span.clone(),
            parent,
        });
    }
    for concept in &doc.concepts {
        out.push(Symbol {
            name: crate::shown::shown(&concept.heading.text).into_owned(),
            detail: Some(format!("{} steps", concept.steps.len())),
            kind: SymbolKind::Function,
            range: lines(concept.heading.line, last_content_line(doc, concept.heading.line, concept.end_line)),
            // From the `#`, not from the name: the IDE counts "usages" where a symbol's name
            // starts, and its count of an indexed name includes the definition ("1 usage"
            // above a concept nothing uses, beside the plugin's own "No usages").
            name_range: index.line_span(concept.heading.line).start..concept.heading.span.end,
            parent: None,
        });
    }
    out
}

/// Scenarios, concepts, tables and `"""` blocks.
pub fn folds(doc: &Document) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    for scenario in &doc.spec.scenarios {
        out.push((scenario.heading.line, last_content_line(doc, scenario.heading.line, scenario.end_line)));
    }
    for concept in &doc.concepts {
        out.push((concept.heading.line, last_content_line(doc, concept.heading.line, concept.end_line)));
    }
    for table in doc.tables() {
        out.push((table.line, table.end_line()));
    }
    for step in doc.steps() {
        if let Some(block) = &step.block {
            out.push((block.open_line, block.close_line));
        }
    }
    if let Some(line) = doc.spec.teardown_line
        && let Some(last) = doc.spec.teardown.last()
    {
        out.push((line, last.end_line));
    }
    out.retain(|(from, to)| to > from);
    out.sort();
    out.dedup();
    out
}

pub fn folding(doc: &Document) -> Vec<Fold> {
    folds(doc)
        .into_iter()
        .map(|(from, to)| Fold { start_line: from as u32, end_line: to as u32, kind: FoldKind::Region })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SPEC: &str = "# Login\n\ntags: smoke, auth\n\n   |user|pass|\n   |----|----|\n   |amy |<p>|\n\n## Signs in\n\n* Open \"home\" as <user> with <file:a.txt>\n* Done\n\nprose\n\n## Other\n* Step\n___\n* Close\n";

    fn coloured(language: &str, text: &str) -> Vec<(String, Highlight)> {
        let doc = parse(language, text, Options::default());
        let tokens = highlights(&doc, text);
        let mut end = 0;
        for token in &tokens {
            assert!(token.range.start >= end, "overlap at {:?}", token.range);
            end = token.range.end;
        }
        tokens.into_iter().map(|t| (text[t.range].to_owned(), t.kind)).collect()
    }

    #[test]
    fn a_rule_under_a_heading_has_the_colour_of_the_heading_and_a_concept_is_named_from_its_mark() {
        let text = "# Go home\n=======\n* Tap \"x\"\n\nprose\n-----\n";
        let got = coloured("gauge-concept", text);
        assert!(got.contains(&("=======".to_owned(), Highlight::Function)), "{got:?}");
        // Under the name of a specification, the colour of that name.
        let spec = coloured("gauge", "Login\n=====\n\nSigns in\n--------\n* step\n");
        assert!(
            spec.contains(&("=====".to_owned(), Highlight::Macro))
                && spec.contains(&("--------".to_owned(), Highlight::Function)),
            "{spec:?}"
        );
        // A rule elsewhere is a comment.
        let lone = coloured("gauge", "# S\n## A\n* step\n=====\n");
        assert!(lone.contains(&("=====".to_owned(), Highlight::Comment)), "{lone:?}");
        let doc = parse("gauge-concept", text, Options::default());
        assert_eq!(outline(&doc, text)[0].name_range, 0..9);
    }

    #[test]
    fn colours_a_specification() {
        let got = coloured("gauge", SPEC);
        let has = |text: &str, kind: Highlight| got.iter().any(|(t, k)| t == text && *k == kind);
        // The name of the specification and its mark are one colour, those of a scenario another.
        assert!(has("# ", Highlight::Macro) || has("#", Highlight::Macro), "{got:?}");
        assert!(has("Login", Highlight::Macro));
        assert!(has("## ", Highlight::Function) || has("##", Highlight::Function), "{got:?}");
        assert!(has("Signs in", Highlight::Function));
        assert!(has("smoke", Highlight::Tag) && has("auth", Highlight::Tag));
        assert!(has("user", Highlight::Attribute));
        assert!(has("<p>", Highlight::Property));
        assert!(has("*", Highlight::Keyword));
        assert!(has("\"home\"", Highlight::String));
        assert!(has("<user>", Highlight::Property));
        assert!(has("<file:", Highlight::Builtin) && has("a.txt", Highlight::StringSpecial));
        assert!(has("prose", Highlight::Comment));
        assert!(has("___", Highlight::Keyword));
    }

    #[test]
    fn colours_a_concept_heading_around_its_parameters() {
        let got = coloured("gauge-concept", "# Sign in as <user> now\n* Open \"x\"\n");
        assert!(got.contains(&("Sign in as ".to_owned(), Highlight::Function)), "{got:?}");
        assert!(got.contains(&("<user>".to_owned(), Highlight::Property)));
        assert!(got.contains(&(" now".to_owned(), Highlight::Function)));
    }

    #[test]
    fn outlines_and_folds() {
        let doc = parse("gauge", SPEC, Options::default());
        let symbols = outline(&doc, SPEC);
        let names: Vec<&str> = symbols.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["Login", "Signs in", "Other"]);
        assert_eq!(symbols[1].parent, Some(0));
        assert!(SPEC[symbols[1].range.clone()].ends_with("prose"));
        let folds = folds(&doc);
        assert!(folds.contains(&(4, 6)), "{folds:?}");
        assert!(folds.contains(&(8, 13)));
    }
}
