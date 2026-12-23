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

/// The colours of the parts of a file, as the user chose them in Gauge Syntax Colours. Every choice is a kind of the IDE's editor scheme, so the colour
/// itself is the scheme's and follows the light or dark theme; Auto is the plugin's choice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Colours {
    spec: Highlight,
    scenario: Highlight,
    mark: Highlight,
    text: Highlight,
    dynamic: Highlight,
    /// The prefix and the path of `<file:…>`: two kinds unless the user chose one.
    file: (Highlight, Highlight),
    tag: Highlight,
    table_header: Highlight,
    table_border: Highlight,
    comment: Highlight,
}

impl Default for Colours {
    /// Chosen for the IDE's own schemes: there `type`, `variable`, `operator` and
    /// `punctuation` have the colour of plain text, so nothing that has to stand out is
    /// given one of them.
    fn default() -> Self {
        Self {
            spec: Highlight::Macro,
            scenario: Highlight::Function,
            mark: Highlight::Keyword,
            text: Highlight::String,
            dynamic: Highlight::Property,
            file: (Highlight::Builtin, Highlight::StringSpecial),
            tag: Highlight::Tag,
            table_header: Highlight::Attribute,
            table_border: Highlight::Punctuation,
            comment: Highlight::Comment,
        }
    }
}

/// The parts of a file a colour is chosen for: the name it is kept under, what the user
/// reads, an example, and the name of the plugin's own choice (Auto).
pub const PARTS: [(&str, &str, &str, &str); 10] = [
    ("specHeading", "Specification heading", "# Checkout", "Annotation"),
    ("scenarioHeading", "Scenario and concept headings", "## Pay with a card", "Function"),
    ("stepMark", "Step bullet and keywords", "*  tags:  table:", "Keyword"),
    ("textParameter", "Text parameter", "\"1200\"", "String"),
    ("dynamicParameter", "Dynamic parameter", "<user>", "Property"),
    ("fileParameter", "File and table parameter", "<file:card.txt>", "Built-in"),
    ("tag", "Tags", "smoke, payment", "Tag"),
    ("tableHeader", "Table header", "| user | total |", "Annotation"),
    ("tableBorder", "Table borders", "|---|", "Plain text"),
    ("comment", "Comments", "free text", "Comment"),
];

/// The colours to choose from, by the names of the IDE's editor scheme, with the kind the
/// editor is given and the name the page of the colours draws it by.
pub const CHOICES: [(&str, Highlight, &str); 11] = [
    ("Keyword", Highlight::Keyword, "keyword"),
    ("Function", Highlight::Function, "function"),
    ("Annotation", Highlight::Macro, "annotation"),
    ("String", Highlight::String, "string"),
    ("Number", Highlight::Number, "number"),
    ("Constant", Highlight::Constant, "constant"),
    ("Property", Highlight::Property, "property"),
    ("Tag", Highlight::Tag, "tag"),
    ("Built-in", Highlight::Builtin, "builtin"),
    ("Comment", Highlight::Comment, "comment"),
    ("Plain text", Highlight::Variable, "plain"),
];

/// Where the choices are kept (the plugin's storage): a JSON object, part to choice.
const STORED: &str = "syntax.colours";

/// The choices as kept: only parts and colours that exist, nothing for Auto.
pub fn choices() -> std::collections::BTreeMap<String, String> {
    let kept = openidea_plugin::host::storage::get(STORED).ok().flatten().unwrap_or_default();
    let kept: std::collections::BTreeMap<String, String> = serde_json::from_str(&kept).unwrap_or_default();
    kept.into_iter()
        .filter(|(part, choice)| PARTS.iter().any(|p| p.0 == part) && CHOICES.iter().any(|c| c.0 == choice))
        .collect()
}

/// Keeps a choice for a part; Auto (or an unknown colour) forgets it. Nothing for all parts.
pub fn choose(part: Option<&str>, choice: &str) -> Result<(), openidea_plugin::Error> {
    let mut kept = choices();
    match part {
        None => kept.clear(),
        Some(part) if !PARTS.iter().any(|p| p.0 == part) => return Ok(()),
        Some(part) if CHOICES.iter().any(|c| c.0 == choice) => drop(kept.insert(part.to_owned(), choice.to_owned())),
        Some(part) => drop(kept.remove(part)),
    }
    forget_colours();
    openidea_plugin::host::storage::set(STORED, &serde_json::to_string(&kept).unwrap_or_default())
}

thread_local! {
    /// Read once: the editor asks for colours with every change, and has 50 ms for it.
    static COLOURS: std::cell::Cell<Option<Colours>> = const { std::cell::Cell::new(None) };
}

/// The choices changed: the colours are read again.
pub fn forget_colours() {
    COLOURS.set(None);
}

fn colours() -> Colours {
    if let Some(known) = COLOURS.get() {
        return known;
    }
    let kept = choices();
    let chosen = |part: &str| CHOICES.iter().find(|c| Some(c.0) == kept.get(part).map(String::as_str)).map(|c| c.1);
    let auto = Colours::default();
    let read = Colours {
        spec: chosen("specHeading").unwrap_or(auto.spec),
        scenario: chosen("scenarioHeading").unwrap_or(auto.scenario),
        mark: chosen("stepMark").unwrap_or(auto.mark),
        text: chosen("textParameter").unwrap_or(auto.text),
        dynamic: chosen("dynamicParameter").unwrap_or(auto.dynamic),
        file: chosen("fileParameter").map_or(auto.file, |one| (one, one)),
        tag: chosen("tag").unwrap_or(auto.tag),
        table_header: chosen("tableHeader").unwrap_or(auto.table_header),
        table_border: chosen("tableBorder").unwrap_or(auto.table_border),
        comment: chosen("comment").unwrap_or(auto.comment),
    };
    COLOURS.set(Some(read));
    read
}

/// The specification the page of the colours draws.
pub const SAMPLE: &str = "# Checkout\ntags: smoke, payment\n\nA customer pays for what is in the cart.\n\n   | user | total |\n   |------|-------|\n   | An   | 1200  |\n\n## Pay with a card\n\n* Sign in as <user>\n* Pay \"1200\" with the card in <file:card.txt>\n";

/// [`SAMPLE`] line by line, in pieces: the text, and the part it is coloured as (nothing
/// for plain text). Found with the highlighter itself, every part given a kind of its own.
pub fn sample() -> Vec<Vec<(String, Option<&'static str>)>> {
    use Highlight as H;
    let probe = Colours {
        spec: H::Macro,
        scenario: H::Function,
        mark: H::Keyword,
        text: H::String,
        dynamic: H::Property,
        file: (H::Builtin, H::Builtin),
        tag: H::Tag,
        table_header: H::Attribute,
        table_border: H::Punctuation,
        comment: H::Comment,
    };
    let kinds = [
        H::Macro,
        H::Function,
        H::Keyword,
        H::String,
        H::Property,
        H::Builtin,
        H::Tag,
        H::Attribute,
        H::Punctuation,
        H::Comment,
    ];
    let doc = parse("gauge", SAMPLE, Options::default());
    let tokens = paint(&doc, SAMPLE, probe);
    let index = LineIndex::new(SAMPLE);
    let mut lines = Vec::new();
    for line in 0..SAMPLE.lines().count() {
        let span = index.line_span(line);
        let (mut at, mut pieces) = (span.start, Vec::new());
        for token in tokens.iter().filter(|t| t.range.start >= span.start && t.range.end <= span.end) {
            if token.range.start > at {
                pieces.push((SAMPLE[at..token.range.start].to_owned(), None));
            }
            let part = kinds.iter().position(|k| *k == token.kind).map(|i| PARTS[i].0);
            pieces.push((SAMPLE[token.range.clone()].to_owned(), part));
            at = token.range.end;
        }
        let rest = SAMPLE[at..span.end].trim_end_matches(['\n', '\r']);
        if !rest.is_empty() {
            pieces.push((rest.to_owned(), None));
        }
        lines.push(pieces);
    }
    lines
}

struct Painter<'a> {
    text: &'a str,
    out: Vec<Colored>,
    colours: Colours,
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
                PartKind::Static => self.paint(part.span.clone(), self.colours.text),
                PartKind::Dynamic => self.paint(part.span.clone(), self.colours.dynamic),
                PartKind::Special => {
                    let source = self.text.get(part.span.clone()).unwrap_or_default();
                    match source.find(':') {
                        Some(colon) if part.span.len() >= 2 => {
                            let split = part.span.start + colon + 1;
                            self.paint(part.span.start..split, self.colours.file.0);
                            self.paint(split..part.span.end - 1, self.colours.file.1);
                            self.paint(part.span.end - 1..part.span.end, self.colours.file.0);
                        }
                        _ => self.paint(part.span.clone(), self.colours.dynamic),
                    }
                }
            }
        }
    }

    fn pipes(&mut self, token: &Token) {
        for cell in &token.cells {
            if cell.raw.start > 0 {
                self.paint(cell.raw.start - 1..cell.raw.start, self.colours.table_border);
            }
        }
        if let Some(last) = token.cells.last()
            && self.text.as_bytes().get(last.raw.end) == Some(&b'|')
        {
            self.paint(last.raw.end..last.raw.end + 1, self.colours.table_border);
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
fn heading_colour(colours: &Colours, role: Role) -> Highlight {
    if role == Role::SpecHeading { colours.spec } else { colours.scenario }
}

pub fn highlights(doc: &Document, text: &str) -> Vec<Colored> {
    paint(doc, text, colours())
}

fn paint(doc: &Document, text: &str, colours: Colours) -> Vec<Colored> {
    let index = LineIndex::new(text);
    let mut painter = Painter { text, out: Vec::new(), colours };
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
                let name = heading_colour(&colours, *role);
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
                painter.paint(token.start..token.start + 1, colours.mark);
                if let Some(step) = &token.step {
                    painter.step(step);
                }
                if let Some(block) = &token.block {
                    let from = index.line_span(block.open_line).start;
                    let to = index.line_span(block.close_line).end;
                    painter.paint(from..to, colours.text);
                }
            }
            Role::Tags => {
                painter.paint(token.start..token.text.start.max(token.start), colours.mark);
                for tag in &token.tags {
                    painter.paint(tag.span.clone(), colours.tag);
                }
            }
            Role::TableHeader(_) => {
                painter.pipes(token);
                for cell in &token.cells {
                    painter.paint(cell.span.clone(), colours.table_header);
                }
            }
            Role::TableSeparator(_) => painter.paint(trimmed_line(token.line), colours.table_border),
            Role::TableRow(_) => {
                painter.pipes(token);
                for cell in &token.cells {
                    let source = text.get(cell.span.clone()).unwrap_or_default();
                    if source.len() > 2 && source.starts_with('<') && source.ends_with('>') {
                        painter.paint(cell.span.clone(), colours.dynamic);
                    }
                }
            }
            Role::DataTable => {
                painter.paint(token.start..token.text.start.max(token.start), colours.mark);
                painter.paint(token.text.clone(), colours.file.1);
            }
            Role::TearDown => painter.paint(trimmed_line(token.line), colours.mark),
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
                    painter.paint(
                        trimmed_line(line),
                        if ruled { heading_colour(&colours, above) } else { colours.comment },
                    );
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
        let _host = openidea_plugin::mock::MockHost::install();
        forget_colours();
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

    /// Gauge Syntax Colours: a part of a file gets the kind of the editor scheme the user
    /// chose for it; Auto and what is not chosen keep the plugin's. The choices are kept.
    #[test]
    fn the_chosen_colours_are_used() {
        let _host = openidea_plugin::mock::MockHost::install();
        forget_colours();
        let auto = coloured("gauge", SPEC);
        choose(Some("specHeading"), "Number").unwrap();
        choose(Some("textParameter"), "Comment").unwrap();
        choose(Some("fileParameter"), "Tag").unwrap();
        choose(Some("nothing"), "Number").unwrap();
        choose(Some("tag"), "No such colour").unwrap();
        assert_eq!(choices().len(), 3);
        let got = coloured("gauge", SPEC);
        let has = |text: &str, kind: Highlight| got.iter().any(|(t, k)| t == text && *k == kind);
        assert!(has("Login", Highlight::Number) && has("\"home\"", Highlight::Comment), "{got:?}");
        assert!(has("<file:", Highlight::Tag) && has("a.txt", Highlight::Tag), "{got:?}");
        assert!(has("smoke", Highlight::Tag) && has("Signs in", Highlight::Function), "{got:?}");
        choose(Some("specHeading"), "Auto").unwrap();
        assert_eq!(choices().len(), 2);
        choose(None, "").unwrap();
        assert!(choices().is_empty());
        assert_eq!(coloured("gauge", SPEC), auto);
    }

    /// The example of the page: every part is in it, and its pieces make the text again.
    #[test]
    fn the_example_has_every_part() {
        let lines = sample();
        let text: Vec<String> = lines.iter().map(|l| l.iter().map(|p| p.0.as_str()).collect()).collect();
        assert_eq!(text.join("\n") + "\n", SAMPLE);
        for part in PARTS {
            assert!(lines.iter().flatten().any(|p| p.1 == Some(part.0)), "{}", part.0);
        }
        let of = |text: &str| lines.iter().flatten().find(|p| p.0 == text).and_then(|p| p.1);
        assert_eq!(
            (of("Checkout"), of("<user>"), of("\"1200\"")),
            (Some("specHeading"), Some("dynamicParameter"), Some("textParameter"))
        );
    }

    #[test]
    fn colours_a_specification() {
        let _host = openidea_plugin::mock::MockHost::install();
        forget_colours();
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
        let _host = openidea_plugin::mock::MockHost::install();
        forget_colours();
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
