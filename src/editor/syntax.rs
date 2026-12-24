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
    /// A file reads as a document: the heading of the specification is the strongest
    /// colour of the scheme (keyword), a scenario the next (function); what is data has a
    /// colour (text in quotes as a string, `<name>` and the table header that feeds it as a
    /// property, tags as annotations); what only structures the text (bullets, `tags:`,
    /// table borders) has the colour of punctuation, so the words of a step are what is read.
    fn default() -> Self {
        Self {
            spec: Highlight::Keyword,
            scenario: Highlight::Function,
            mark: Highlight::Punctuation,
            text: Highlight::String,
            dynamic: Highlight::Property,
            file: (Highlight::Builtin, Highlight::StringSpecial),
            tag: Highlight::Macro,
            table_header: Highlight::Property,
            table_border: Highlight::Punctuation,
            comment: Highlight::Comment,
        }
    }
}

/// The parts of a file that have a colour of their own: the name it is kept under, what
/// the user reads, the colour of the IDE's editor scheme it has (its name there, and what the
/// default light and dark schemes of the IDE draw it with: the page of the colours shows
/// those, the editor draws the scheme in use).
pub const PARTS: [(&str, &str, &str, &str, &str); 10] = [
    ("specHeading", "Specification heading", "Keyword", "#0033b3", "#cf8e6d"),
    ("scenarioHeading", "Scenario and concept heading", "Function", "#00627a", "#56a8f5"),
    ("stepMark", "Step bullet and keywords", "Punctuation", "#080808", "#bcbec4"),
    ("textParameter", "Text parameter", "String", "#067d17", "#6aab73"),
    ("dynamicParameter", "Dynamic parameter", "Property", "#871094", "#c77dbb"),
    ("fileParameter", "File and table parameter", "Built-in", "#000080", "#8888c6"),
    ("tag", "Tag", "Annotation", "#9e880d", "#b3ae60"),
    ("tableHeader", "Table header", "Property", "#871094", "#c77dbb"),
    ("tableBorder", "Table border", "Punctuation", "#080808", "#bcbec4"),
    ("comment", "Comment", "Comment", "#8c8c8c", "#7a7e85"),
];

/// Where the colours of the user are kept (the plugin's storage): a JSON object, part to
/// `{ "light": "#rrggbb", "dark": "#rrggbb" }`, either one or both.
const STORED: &str = "syntax.colours";

/// The colours of the user for a part: for the light themes, for the dark ones.
pub type Own = (Option<String>, Option<String>);

thread_local! {
    /// Read once: the editor asks with every change.
    static OWN: std::cell::RefCell<Option<std::collections::BTreeMap<String, Own>>> = const { std::cell::RefCell::new(None) };
}

fn is_colour(text: &str) -> bool {
    text.len() == 7 && text.starts_with('#') && text[1..].bytes().all(|b| b.is_ascii_hexdigit())
}

/// The colours the user gave: only parts that exist and colours written `#rrggbb`. A part
/// that is not here inherits the colour of the IDE's scheme.
pub fn own_colours() -> std::collections::BTreeMap<String, Own> {
    if let Some(known) = OWN.with_borrow(Clone::clone) {
        return known;
    }
    let kept = openidea_plugin::host::storage::get(STORED).ok().flatten().unwrap_or_default();
    let kept: std::collections::BTreeMap<String, std::collections::BTreeMap<String, String>> =
        serde_json::from_str(&kept).unwrap_or_default();
    let mut own = std::collections::BTreeMap::new();
    for (part, colours) in kept {
        let of = |scheme: &str| colours.get(scheme).filter(|c| is_colour(c)).map(|c| c.to_lowercase());
        let pair = (of("light"), of("dark"));
        if PARTS.iter().any(|p| p.0 == part) && (pair.0.is_some() || pair.1.is_some()) {
            own.insert(part, pair);
        }
    }
    OWN.set(Some(own.clone()));
    own
}

/// Gives a part a colour of its own in the light or the dark scheme; no colour (or one that
/// is not `#rrggbb`) makes it inherit the IDE's again. No part: everything inherits.
pub fn set_own_colour(part: Option<&str>, dark: bool, colour: Option<&str>) -> Result<(), openidea_plugin::Error> {
    let mut own = own_colours();
    match part {
        None => own.clear(),
        Some(part) if !PARTS.iter().any(|p| p.0 == part) => return Ok(()),
        Some(part) => {
            let pair = own.entry(part.to_owned()).or_default();
            let colour = colour.filter(|c| is_colour(c)).map(str::to_lowercase);
            if dark {
                pair.1 = colour
            } else {
                pair.0 = colour
            }
            if *pair == (None, None) {
                own.remove(part);
            }
        }
    }
    let kept: std::collections::BTreeMap<&String, std::collections::BTreeMap<&str, &String>> = own
        .iter()
        .map(|(part, (light, dark))| {
            (part, light.iter().map(|c| ("light", c)).chain(dark.iter().map(|c| ("dark", c))).collect())
        })
        .collect();
    OWN.set(Some(own.clone()));
    openidea_plugin::host::storage::set(STORED, &serde_json::to_string(&kept).unwrap_or_default())
}

/// Forgets what was read of the colours (for another host, in tests).
pub fn forget_colours() {
    OWN.set(None);
    DARK.set(None);
    MODE.set(None);
}

/// Where the parts of a file are: found with the highlighter itself, every part given a
/// kind of its own.
pub fn parts(doc: &Document, text: &str) -> Vec<(Range<usize>, &'static str)> {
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
    paint(doc, text, probe)
        .into_iter()
        .filter_map(|t| Some((t.range, PARTS[kinds.iter().position(|k| *k == t.kind)?].0)))
        .collect()
}

/// Where the theme of the IDE is kept: `light` or `dark`. The IDE does not tell a plugin
/// its theme; the pages of the plugin see it and say so.
const THEME: &str = "syntax.theme";

thread_local! {
    /// Read once: the editor asks with every change.
    static DARK: std::cell::Cell<Option<Option<bool>>> = const { std::cell::Cell::new(None) };
}

/// Whether the IDE has a dark theme, as a page of the plugin last saw it; nothing when no
/// page has said yet.
pub fn dark_theme() -> Option<bool> {
    if let Some(known) = DARK.get() {
        return known;
    }
    let dark = match openidea_plugin::host::storage::get(THEME).ok().flatten().as_deref() {
        Some("dark") => Some(true),
        Some("light") => Some(false),
        _ => None,
    };
    DARK.set(Some(dark));
    dark
}

/// Keeps the theme a page saw; says whether it is another one than before.
pub fn set_theme(dark: bool) -> bool {
    if dark_theme() == Some(dark) {
        return false;
    }
    DARK.set(Some(Some(dark)));
    let _ = openidea_plugin::host::storage::set(THEME, if dark { "dark" } else { "light" });
    true
}

/// Where the scheme the editor uses is kept: `auto` (the default: the one of the IDE's
/// theme), `light` or `dark`.
const SCHEME: &str = "syntax.scheme";

thread_local! {
    static MODE: std::cell::Cell<Option<Option<bool>>> = const { std::cell::Cell::new(None) };
}

/// The scheme the user fixed for the editor: light (`Some(false)`), dark (`Some(true)`),
/// or nothing for Auto, which follows the theme of the IDE.
pub fn fixed_scheme() -> Option<bool> {
    if let Some(known) = MODE.get() {
        return known;
    }
    let fixed = match openidea_plugin::host::storage::get(SCHEME).ok().flatten().as_deref() {
        Some("dark") => Some(true),
        Some("light") => Some(false),
        _ => None,
    };
    MODE.set(Some(fixed));
    fixed
}

/// Fixes the scheme of the editor (`light`, `dark`), or lets it follow the IDE (`auto`).
pub fn set_scheme(mode: &str) {
    let fixed = match mode {
        "dark" => Some(true),
        "light" => Some(false),
        _ => None,
    };
    MODE.set(Some(fixed));
    let _ = openidea_plugin::host::storage::set(SCHEME, if fixed.is_some() { mode } else { "auto" });
}

/// Whether the editor uses the colours of the dark scheme: the scheme the user fixed, or
/// with Auto the theme of the IDE; nothing while Auto does not know the theme.
pub fn dark_scheme() -> Option<bool> {
    fixed_scheme().or_else(dark_theme)
}

/// The colour of every part of a file in the scheme in use, for the decorations the plugin
/// paints under the colours of the IDE: the colour of the user where there is one, else what
/// the IDE's default scheme has for the part.
///
/// Two things rest on it. A part with a colour of the user gets no kind of the scheme (see
/// [`highlights`]), so this is all that colours it, in both themes. And the IDE waits 50 ms
/// for the kinds of a file, once: while the plugin reads a large project the answer comes
/// too late and is dropped, and the file would stay without colours until the next edit.
/// The IDE draws its own colours inside a decoration, so where it has them these do not show.
/// (Parts that have the colour of plain text in the default schemes are left out.)
///
/// `all` is false where the IDE is known to have its colours (no project is being read):
/// then only the parts with a colour of the user are given, and the editor is not handed
/// thousands of decorations with every key.
pub fn own_marks(doc: &Document, text: &str, dark: bool, all: bool) -> Vec<(Range<usize>, String)> {
    let own = own_colours();
    let plain = if dark { "#bcbec4" } else { "#080808" };
    parts(doc, text)
        .into_iter()
        .filter_map(|(range, part)| {
            if !all && !own.contains_key(part) {
                return None;
            }
            let auto = PARTS.iter().find(|p| p.0 == part)?;
            let default = if dark { auto.4 } else { auto.3 };
            let given = own.get(part).and_then(|(light, in_dark)| if dark { in_dark.clone() } else { light.clone() });
            match given {
                Some(colour) => Some((range, colour)),
                None if default == plain && !own.contains_key(part) => None,
                None => Some((range, default.to_owned())),
            }
        })
        .collect()
}

/// The specification the page of the colours draws.
pub const SAMPLE: &str = "# Checkout\ntags: smoke, payment\n\nA customer pays for what is in the cart.\n\n   | user | total |\n   |------|-------|\n   | An   | 1200  |\n\n## Pay with a card\n\n* Sign in as <user>\n* Pay \"1200\" with the card in <file:card.txt>\n";

/// [`SAMPLE`] line by line, in pieces: the text, and the part it is (nothing for plain text).
pub fn sample() -> Vec<Vec<(String, Option<&'static str>)>> {
    let doc = parse("gauge", SAMPLE, Options::default());
    let tokens = parts(&doc, SAMPLE);
    let index = LineIndex::new(SAMPLE);
    let mut lines = Vec::new();
    for line in 0..SAMPLE.lines().count() {
        let span = index.line_span(line);
        let (mut at, mut pieces) = (span.start, Vec::new());
        for (range, part) in tokens.iter().filter(|t| t.0.start >= span.start && t.0.end <= span.end) {
            if range.start > at {
                pieces.push((SAMPLE[at..range.start].to_owned(), None));
            }
            pieces.push((SAMPLE[range.clone()].to_owned(), Some(*part)));
            at = range.end;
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
    let tokens = paint(doc, text, Colours::default());
    // A part with a colour of the user gets no kind of the scheme: the IDE draws the
    // colour of the scheme inside a decoration, so it would hide the user's (see
    // `own_marks`). Not while the theme is unknown: nothing is painted then.
    let own = own_colours();
    if own.is_empty() || dark_scheme().is_none() {
        return tokens;
    }
    let taken: std::collections::HashSet<(usize, usize)> = parts(doc, text)
        .into_iter()
        .filter(|(_, part)| own.contains_key(*part))
        .map(|(range, _)| (range.start, range.end))
        .collect();
    tokens.into_iter().filter(|t| !taken.contains(&(t.range.start, t.range.end))).collect()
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
            spec.contains(&("=====".to_owned(), Highlight::Keyword))
                && spec.contains(&("--------".to_owned(), Highlight::Function)),
            "{spec:?}"
        );
        // A rule elsewhere is a comment.
        let lone = coloured("gauge", "# S\n## A\n* step\n=====\n");
        assert!(lone.contains(&("=====".to_owned(), Highlight::Comment)), "{lone:?}");
        let doc = parse("gauge-concept", text, Options::default());
        assert_eq!(outline(&doc, text)[0].name_range, 0..9);
    }

    /// Gauge Syntax Colours: a part inherits the IDE's colour until the user gives it one,
    /// for the light or the dark scheme; then its ranges are marked with that colour in
    /// that theme only. The kinds given to the editor stay as they are.
    #[test]
    fn a_colour_of_the_user_marks_the_part() {
        let _host = openidea_plugin::mock::MockHost::install();
        forget_colours();
        let doc = parse("gauge", SPEC, Options::default());
        let auto = coloured("gauge", SPEC);
        // Nothing given yet: every part as the IDE's default scheme has it (shown only where
        // the IDE itself has no colours for the file); what is plain text there is left out.
        let plain: Vec<(&str, String)> =
            own_marks(&doc, SPEC, false, true).into_iter().map(|(r, c)| (&SPEC[r], c)).collect();
        assert!(
            plain.contains(&("Login", "#0033b3".to_owned())) && plain.contains(&("\"home\"", "#067d17".to_owned())),
            "{plain:?}"
        );
        assert!(plain.iter().all(|m| m.0 != "*" && m.0 != "|"), "{plain:?}");
        set_own_colour(Some("specHeading"), false, Some("#AA0000")).unwrap();
        set_own_colour(Some("tag"), true, Some("#00bb00")).unwrap();
        set_own_colour(Some("tag"), false, Some("#0000cc")).unwrap();
        set_own_colour(Some("nothing"), false, Some("#111111")).unwrap();
        set_own_colour(Some("comment"), false, Some("red")).unwrap();
        assert_eq!(own_colours().len(), 2);
        let marks = |dark: bool| -> Vec<(&str, String)> {
            own_marks(&doc, SPEC, dark, true).into_iter().map(|(r, c)| (&SPEC[r], c)).collect()
        };
        let has =
            |marks: &[(&str, String)], text: &str, colour: &str| marks.iter().any(|m| *m == (text, colour.to_owned()));
        let (light, dark) = (marks(false), marks(true));
        assert!(has(&light, "Login", "#aa0000") && has(&light, "smoke", "#0000cc"), "{light:?}");
        // (Login has a colour for light only: in dark, the IDE's default dark colour.)
        assert!(has(&dark, "smoke", "#00bb00") && has(&dark, "Login", "#cf8e6d"), "{dark:?}");
        assert!(has(&light, "Signs in", "#00627a") && has(&dark, "Signs in", "#56a8f5"), "{light:?}");
        // No theme known yet: the kinds given to the editor are as before. With the theme,
        // the parts that have a colour in it are left to the decoration.
        assert_eq!(coloured("gauge", SPEC), auto);
        assert!(set_theme(false));
        let left = coloured("gauge", SPEC);
        assert!(left.len() < auto.len() && left.iter().all(|t| t.0 != "Login" && t.0 != "smoke"), "{left:?}");
        assert!(left.iter().any(|t| t.0 == "\"home\""), "{left:?}");
        // Kept: read again from the storage.
        forget_colours();
        assert_eq!(own_colours().get("tag"), Some(&(Some("#0000cc".to_owned()), Some("#00bb00".to_owned()))));
        set_own_colour(Some("tag"), true, None).unwrap();
        set_own_colour(Some("tag"), false, None).unwrap();
        assert_eq!(own_colours().len(), 1);
        set_own_colour(None, false, None).unwrap();
        assert!(own_marks(&doc, SPEC, false, true).iter().all(|m| m.1 != "#aa0000"));
        // No project being read: nothing but the colours of the user is painted.
        assert!(own_marks(&doc, SPEC, false, false).is_empty());
        set_own_colour(Some("tag"), false, Some("#0000cc")).unwrap();
        let only: Vec<&str> = own_marks(&doc, SPEC, false, false).into_iter().map(|(r, _)| &SPEC[r]).collect();
        assert_eq!(only, ["smoke", "auth"]);
        set_own_colour(None, false, None).unwrap();
        // The theme, as a page saw it: kept.
        assert!(set_theme(true) && !set_theme(true));
        forget_colours();
        assert_eq!(dark_theme(), Some(true));
        // The scheme of the editor: Auto follows the theme, Light and Dark are fixed; kept.
        assert_eq!((fixed_scheme(), dark_scheme()), (None, Some(true)));
        set_scheme("light");
        forget_colours();
        assert_eq!((fixed_scheme(), dark_scheme()), (Some(false), Some(false)));
        set_scheme("auto");
        assert_eq!((fixed_scheme(), dark_scheme()), (None, Some(true)));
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
        assert!(has("# ", Highlight::Keyword) || has("#", Highlight::Keyword), "{got:?}");
        assert!(has("Login", Highlight::Keyword));
        assert!(has("## ", Highlight::Function) || has("##", Highlight::Function), "{got:?}");
        assert!(has("Signs in", Highlight::Function));
        // Tags read as annotations; the header of a table has the colour of the `<name>` it feeds.
        assert!(has("smoke", Highlight::Macro) && has("auth", Highlight::Macro));
        assert!(has("user", Highlight::Property));
        assert!(has("<p>", Highlight::Property));
        // What only structures the text is quiet.
        assert!(has("*", Highlight::Punctuation) && has("tags: ", Highlight::Punctuation));
        assert!(has("\"home\"", Highlight::String));
        assert!(has("<user>", Highlight::Property));
        assert!(has("<file:", Highlight::Builtin) && has("a.txt", Highlight::StringSpecial));
        assert!(has("prose", Highlight::Comment));
        assert!(has("___", Highlight::Punctuation));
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
