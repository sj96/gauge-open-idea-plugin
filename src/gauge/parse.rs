//! Lexer and converters for specification (`.spec`, `.md`) and concept (`.cpt`) files.
//!
//! This follows Gauge's own parser (`parser/lex.go`, `convert.go`, `conceptParser.go`) state for
//! state, quirks included, so that the editor reports what `gauge validate` would. Unlike
//! Gauge it keeps byte spans for everything and never stops at the first problem.

use super::step::{self, PartKind, StepText};
use super::text::LineIndex;
use std::ops::Range;

pub type Span = Range<usize>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileKind {
    Spec,
    Concept,
}

impl FileKind {
    /// The kind of a file by its name: `.cpt` is a concept file, anything else a specification.
    pub fn of_path(path: &str) -> Self {
        if path.rsplit('.').next().is_some_and(|e| e.eq_ignore_ascii_case("cpt")) { Self::Concept } else { Self::Spec }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Options {
    /// The experimental `allow_multiline_step` property: a step continues on the lines after it.
    pub multiline_steps: bool,
}

/// What looking up a data file gave.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Resolved<T> {
    Known(T),
    /// The file cannot be used; the text says why.
    Missing(String),
    /// Nobody looked (no project access): nothing is reported and parameters are not checked.
    Unknown,
}

/// Access to the data files a specification refers to.
pub trait Resolver {
    /// Column names of the CSV file of a `table: path` data table or a `<table:path>` parameter.
    fn csv_headers(&self, _path: &str) -> Resolved<Vec<String>> {
        Resolved::Unknown
    }
    /// Whether the file of a `<file:path>` parameter can be read.
    fn file(&self, _path: &str) -> Resolved<()> {
        Resolved::Unknown
    }
}

/// A resolver that knows nothing.
pub struct NoFiles;
impl Resolver for NoFiles {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TokenKind {
    Spec,
    Scenario,
    Step,
    Comment,
    TableHeader,
    TableRow,
    Tags,
    DataTable,
    TearDown,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cell {
    /// Unescaped, trimmed text.
    pub value: String,
    /// The trimmed text in the document (empty for a blank cell).
    pub span: Span,
    /// Everything between the two pipes.
    pub raw: Span,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tag {
    pub name: String,
    pub span: Span,
}

/// The `"""` block after a step: one multiline string argument.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Block {
    pub open_line: usize,
    pub close_line: usize,
    pub content: String,
}

#[derive(Clone, Debug)]
pub struct Token {
    pub kind: TokenKind,
    /// First and last line, 0-based.
    pub line: usize,
    pub end_line: usize,
    /// Gauge's token value: heading text, step text, tag list, `table: path`…
    pub value: String,
    /// The meaningful text of the first line: without `#`, `*`, `tags:` or `table:`.
    pub text: Span,
    /// The first non-blank character of the line.
    pub start: usize,
    /// A blank line.
    pub blank: bool,
    pub cells: Vec<Cell>,
    pub tags: Vec<Tag>,
    /// A step's text with document spans.
    pub step: Option<StepText>,
    pub block: Option<Block>,
    /// The line of the `===` / `---` under a heading written that way.
    pub underline: Option<usize>,
    /// Document spans of the lines a step's text was joined from.
    pub pieces: Vec<Span>,
    errors: Vec<(String, Option<Span>)>,
}

impl Token {
    fn new(kind: TokenKind, line: usize, value: String, text: Span, start: usize) -> Self {
        Self {
            kind,
            line,
            end_line: line,
            value,
            text,
            start,
            blank: false,
            cells: Vec::new(),
            tags: Vec::new(),
            step: None,
            block: None,
            underline: None,
            pieces: Vec::new(),
            errors: Vec::new(),
        }
    }
}

/// What a token turned out to be once the file's structure is known.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    SpecHeading,
    ScenarioHeading,
    ConceptHeading,
    Step,
    Tags,
    /// Tables are numbered in document order.
    TableHeader(usize),
    TableSeparator(usize),
    TableRow(usize),
    DataTable,
    TearDown,
    Comment,
    Blank,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Issue {
    pub severity: Severity,
    pub message: String,
    pub line: usize,
    pub end_line: usize,
    /// The exact text at fault, when it is narrower than the lines.
    pub span: Option<Span>,
    /// About a data file (it is not there, Gauge cannot read it): true again or not when
    /// that file changes, without a change of this one.
    pub data: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Heading {
    pub line: usize,
    pub end_line: usize,
    pub text: String,
    pub span: Span,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub line: usize,
    pub cells: Vec<Cell>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Table {
    pub id: usize,
    pub line: usize,
    pub headers: Vec<Cell>,
    pub separator: Option<usize>,
    pub rows: Vec<Row>,
}

impl Table {
    pub fn end_line(&self) -> usize {
        self.rows.last().map(|r| r.line).into_iter().chain(self.separator).max().unwrap_or(self.line)
    }

    pub fn header_names(&self) -> impl Iterator<Item = &str> {
        self.headers.iter().map(|c| c.value.as_str())
    }
}

/// An external data table: `table: path.csv`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DataFile {
    pub line: usize,
    pub path: String,
    pub span: Span,
    /// Its columns, when the file was read.
    pub headers: Option<Vec<String>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepRole {
    Context,
    Scenario,
    TearDown,
    Concept,
}

#[derive(Clone, Debug)]
pub struct Step {
    pub role: StepRole,
    pub line: usize,
    /// Last line of the step: of its text, its `"""` block or its inline table.
    pub end_line: usize,
    /// The `*`.
    pub marker: usize,
    /// The step text on its first line.
    pub span: Span,
    pub text: StepText,
    pub table: Option<Table>,
    /// How many table headers were attached (Gauge adds a parameter for each).
    pub tables: usize,
    pub block: Option<Block>,
}

impl Step {
    /// The step value Gauge matches implementations and concepts with.
    pub fn value(&self) -> String {
        let mut value = self.text.value.clone();
        for _ in 0..self.tables {
            value.push(' ');
            value.push_str(step::PLACEHOLDER);
        }
        value
    }

    /// Whether the step can be looked up: its text parsed.
    pub fn is_valid(&self) -> bool {
        self.text.error.is_none() && !self.text.value.is_empty()
    }

    /// Number of arguments the step passes, the inline table and `"""` block included.
    pub fn arity(&self) -> usize {
        self.text.param_count() + self.tables + usize::from(self.block.is_some())
    }
}

#[derive(Clone, Debug)]
pub struct Scenario {
    pub heading: Heading,
    pub tags: Vec<Tag>,
    pub steps: Vec<Step>,
    pub table: Option<Table>,
    pub data_file: Option<DataFile>,
    /// Last line of the scenario: the one before the next scenario heading.
    pub end_line: usize,
}

#[derive(Clone, Debug, Default)]
pub struct Spec {
    pub heading: Option<Heading>,
    pub tags: Vec<Tag>,
    pub table: Option<Table>,
    pub data_file: Option<DataFile>,
    pub contexts: Vec<Step>,
    pub scenarios: Vec<Scenario>,
    pub teardown_line: Option<usize>,
    pub teardown: Vec<Step>,
}

#[derive(Clone, Debug)]
pub struct Concept {
    pub heading: Heading,
    /// The heading as a step: its parameters are the concept's.
    pub text: StepText,
    pub steps: Vec<Step>,
    pub end_line: usize,
}

impl Concept {
    pub fn params(&self) -> impl Iterator<Item = &str> {
        self.text.params().map(|p| p.value.as_str())
    }

    /// Whether the concept can be used: Gauge accepted its heading.
    pub fn is_valid(&self) -> bool {
        self.text.error.is_none() && !self.text.value.is_empty()
    }
}

/// A parsed specification or concept file.
#[derive(Clone, Debug)]
pub struct Document {
    pub kind: FileKind,
    pub tokens: Vec<Token>,
    /// One per token.
    pub roles: Vec<Role>,
    /// Empty for a concept file.
    pub spec: Spec,
    /// Empty for a specification.
    pub concepts: Vec<Concept>,
    pub issues: Vec<Issue>,
}

impl Document {
    pub fn parse(kind: FileKind, text: &str, options: Options, files: &dyn Resolver) -> Self {
        let index = LineIndex::new(text);
        let tokens = lex(&index, options);
        let mut issues = Vec::new();
        for token in &tokens {
            for (message, span) in &token.errors {
                issues.push(Issue {
                    severity: Severity::Error,
                    message: message.clone(),
                    line: token.line,
                    end_line: token.end_line,
                    span: span.clone(),
                    data: false,
                });
            }
        }
        let mut doc = Self { kind, tokens, roles: Vec::new(), spec: Spec::default(), concepts: Vec::new(), issues };
        match kind {
            FileKind::Spec => SpecBuilder::new(files).run(&mut doc),
            FileKind::Concept => ConceptBuilder::new(files).run(&mut doc),
        }
        doc.issues.sort_by_key(|i| (i.line, i.span.as_ref().map_or(0, |s| s.start)));
        doc
    }

    /// Every step of the file in document order.
    pub fn steps(&self) -> Vec<&Step> {
        let mut steps: Vec<&Step> = Vec::new();
        steps.extend(&self.spec.contexts);
        for scenario in &self.spec.scenarios {
            steps.extend(&scenario.steps);
        }
        steps.extend(&self.spec.teardown);
        for concept in &self.concepts {
            steps.extend(&concept.steps);
        }
        steps.sort_by_key(|s| s.line);
        steps
    }

    /// The step whose text, block or table covers `line`.
    pub fn step_at(&self, line: usize) -> Option<&Step> {
        self.steps().into_iter().find(|s| s.line <= line && line <= s.end_line)
    }

    pub fn scenario_at(&self, line: usize) -> Option<&Scenario> {
        self.spec.scenarios.iter().find(|s| s.heading.line <= line && line <= s.end_line)
    }

    pub fn concept_at(&self, line: usize) -> Option<&Concept> {
        self.concepts.iter().find(|c| c.heading.line <= line && line <= c.end_line)
    }

    /// The token covering `line` and its role.
    pub fn token_at(&self, line: usize) -> Option<(&Token, Role)> {
        let at = self.tokens.partition_point(|t| t.end_line < line);
        let token = self.tokens.get(at).filter(|t| t.line <= line)?;
        Some((token, self.roles.get(at).copied().unwrap_or(Role::Comment)))
    }

    /// Every table of the file with the tokens it was read from.
    pub fn tables(&self) -> Vec<&Table> {
        let mut tables: Vec<&Table> = Vec::new();
        tables.extend(&self.spec.table);
        for scenario in &self.spec.scenarios {
            tables.extend(&scenario.table);
        }
        tables.extend(self.steps().into_iter().filter_map(|s| s.table.as_ref()));
        tables.sort_by_key(|t| t.line);
        tables
    }

    /// Names a dynamic parameter may take at `line`: the columns of the data tables in scope, or
    /// the parameters of the enclosing concept. `None` when they cannot be known.
    pub fn dynamic_names(&self, line: usize) -> Option<Vec<String>> {
        match self.kind {
            FileKind::Concept => Some(self.concept_at(line)?.params().map(str::to_owned).collect()),
            FileKind::Spec => {
                let mut names = Vec::new();
                let scenario = self.scenario_at(line);
                let tables = [self.spec.table.as_ref(), scenario.and_then(|s| s.table.as_ref())];
                let files = [self.spec.data_file.as_ref(), scenario.and_then(|s| s.data_file.as_ref())];
                for table in tables.into_iter().flatten().filter(|t| t.line < line) {
                    names.extend(table.header_names().map(str::to_owned));
                }
                for file in files.into_iter().flatten().filter(|f| f.line < line) {
                    names.extend(file.headers.clone()?);
                }
                Some(names)
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Lexer

const COMMENT: u32 = 1 << 0;
const TABLE: u32 = 1 << 1;
const TAGS: u32 = 1 << 2;
const NEWLINE: u32 = 1 << 3;

fn is_underline(text: &str, ch: char) -> bool {
    !text.is_empty() && text.chars().all(|c| c == ch)
}

fn is_scenario_heading(text: &str) -> bool {
    let b = text.as_bytes();
    b.len() >= 2 && b[0] == b'#' && b[1] == b'#' && b.get(2) != Some(&b'#')
}

fn is_spec_heading(text: &str) -> bool {
    let b = text.as_bytes();
    b[0] == b'#' && b.get(1) != Some(&b'#')
}

fn is_step(text: &str) -> bool {
    let b = text.as_bytes();
    b[0] == b'*' && b.get(1) != Some(&b'*')
}

fn is_table_row(text: &str) -> bool {
    text.starts_with('|') && text.ends_with('|')
}

/// Length of a `tags:` / `tags :` prefix.
fn tag_prefix(text: &str) -> Option<usize> {
    ["tags:", "tags :"]
        .into_iter()
        .find(|p| text.get(..p.len()).is_some_and(|head| head.eq_ignore_ascii_case(p)))
        .map(str::len)
}

/// The index of the colon of a `table:` line.
fn data_table_colon(text: &str) -> Option<usize> {
    if !text.get(..5)?.eq_ignore_ascii_case("table") {
        return None;
    }
    let rest = text[5..].trim_start_matches([' ', '\t', '\x0c']);
    rest.starts_with(':').then(|| text.len() - rest.len())
}

/// The span of `inner` once trimmed, given that `inner` starts at `base` in the document.
fn trimmed_span(inner: &str, base: usize) -> Span {
    let lead = inner.len() - inner.trim_start().len();
    let len = inner.trim().len();
    base + lead..base + lead + len
}

fn lex(index: &LineIndex<'_>, options: Options) -> Vec<Token> {
    let text = index.text();
    let count = index.content_lines();
    let mut tokens: Vec<Token> = Vec::new();
    let mut state = 0u32;
    let mut line_no = 0usize;
    while line_no < count {
        let span = index.line_span(line_no);
        let line = &text[span.clone()];
        let trimmed = line.trim();
        let start = span.start + (line.len() - line.trim_start().len());
        let whole = start..start + trimmed.len();
        let last_is_step = tokens.last().is_some_and(|t| t.kind == TokenKind::Step);
        let mut next_line = line_no + 1;

        let token = if trimmed.is_empty() {
            state |= NEWLINE;
            if last_is_step {
                line_no += 1;
                continue;
            }
            let mut token = Token::new(TokenKind::Comment, line_no, "\n".into(), span.start..span.start, span.start);
            token.blank = true;
            token
        } else if is_scenario_heading(trimmed) {
            let value = trimmed[2..].trim();
            Token::new(TokenKind::Scenario, line_no, value.into(), trimmed_span(&trimmed[2..], start + 2), start)
        } else if is_spec_heading(trimmed) {
            let value = trimmed[1..].trim();
            Token::new(TokenKind::Spec, line_no, value.into(), trimmed_span(&trimmed[1..], start + 1), start)
        } else if is_underline(trimmed, '=') || is_underline(trimmed, '-') {
            let kind = if trimmed.starts_with('=') { TokenKind::Spec } else { TokenKind::Scenario };
            match if state & COMMENT != 0 { tokens.pop() } else { None } {
                // The line above becomes the heading, whatever it was.
                Some(mut heading) => {
                    heading.kind = kind;
                    heading.end_line = line_no;
                    heading.underline = Some(line_no);
                    heading.blank = false;
                    heading.cells.clear();
                    heading.tags.clear();
                    heading.step = None;
                    heading.block = None;
                    heading.pieces.clear();
                    heading.errors.clear();
                    heading
                }
                None => Token::new(TokenKind::Comment, line_no, line.trim_end().into(), whole, start),
            }
        } else if is_step(trimmed) {
            let step_text = trimmed[1..].trim();
            let text_span = trimmed_span(&trimmed[1..], start + 1);
            let mut token = Token::new(TokenKind::Step, line_no, step_text.into(), text_span.clone(), start);
            token.pieces.push(text_span);
            // A `"""` on the very next line opens a multiline string that ends at the next `"""`.
            if line_no + 1 < count && index.line_text(line_no + 1).trim() == "\"\"\"" {
                let close = (line_no + 2..count).find(|&l| index.line_text(l).trim() == "\"\"\"");
                if let Some(close) = close {
                    let content: Vec<&str> = (line_no + 2..close).map(|l| index.line_text(l)).collect();
                    token.block =
                        Some(Block { open_line: line_no + 1, close_line: close, content: content.join("\n") });
                    token.end_line = close;
                    next_line = close + 1;
                }
            }
            token
        } else if let Some(prefix) = tag_prefix(trimmed).or((state & TAGS != 0).then_some(0)) {
            let prefix = if state & TAGS != 0 { 0 } else { prefix };
            if trimmed.ends_with(',') {
                state |= TAGS;
            } else {
                state = 0;
            }
            let value = trimmed[prefix..].trim();
            Token::new(TokenKind::Tags, line_no, value.into(), trimmed_span(&trimmed[prefix..], start + prefix), start)
        } else if is_table_row(trimmed) {
            let kind = if state & TABLE != 0 { TokenKind::TableRow } else { TokenKind::TableHeader };
            Token::new(kind, line_no, trimmed.into(), whole, start)
        } else if let Some(colon) = data_table_colon(trimmed) {
            let path = trimmed[colon + 1..].trim();
            let path_span = trimmed_span(&trimmed[colon + 1..], start + colon + 1);
            Token::new(TokenKind::DataTable, line_no, format!("table: {path}"), path_span, start)
        } else if is_underline(trimmed, '_') {
            Token::new(TokenKind::TearDown, line_no, trimmed.into(), whole, start)
        } else if options.multiline_steps && last_is_step && state & NEWLINE == 0 {
            // The experimental multiline step: the line continues the step above it.
            let mut token = tokens.pop().expect("a step token");
            token.pieces.push(span.clone());
            token.end_line = line_no;
            token.block = None;
            token.errors.clear();
            token
        } else {
            Token::new(TokenKind::Comment, line_no, line.trim_end().into(), whole, start)
        };
        tokens.push(accept(token, text, &mut state));
        line_no = next_line;
    }
    tokens
}

/// Gauge's per-kind processors: they fill in the token and move the lexer state.
fn accept(mut token: Token, text: &str, state: &mut u32) -> Token {
    match token.kind {
        TokenKind::Spec => {}
        TokenKind::TearDown => {
            if token.value.len() < 3 {
                token.errors.push(("Teardown should have at least three underscore characters".into(), None));
            }
        }
        TokenKind::DataTable => {
            if token.text.is_empty() {
                token.errors.push(("Table location not specified".into(), None));
            }
        }
        TokenKind::Scenario => {
            if token.value.trim().is_empty() {
                token.errors.push(("Scenario heading should have at least one character".into(), None));
            } else {
                *state = 0;
            }
        }
        TokenKind::Comment => *state = COMMENT,
        TokenKind::Tags => {
            *state &= TAGS;
            let source = &text[token.text.clone()];
            let mut at = token.text.start;
            for piece in source.split(',') {
                let span = trimmed_span(piece, at);
                if !span.is_empty() {
                    token.tags.push(Tag { name: piece.trim().to_owned(), span });
                }
                at += piece.len() + 1;
            }
        }
        TokenKind::TableHeader | TokenKind::TableRow => {
            let source = &text[token.text.clone()];
            let base = token.text.start;
            let mut buffer = String::new();
            let mut escaped = false;
            let mut cell_start = 1usize;
            for (at, ch) in source.char_indices().skip(1) {
                if escaped {
                    buffer.push(ch);
                    escaped = false;
                } else if ch == '\\' {
                    escaped = true;
                } else if ch == '|' {
                    let value = buffer.trim().to_owned();
                    let raw = base + cell_start..base + at;
                    let span = trimmed_span(&source[cell_start..at], base + cell_start);
                    if token.kind == TokenKind::TableHeader {
                        if value.is_empty() {
                            token.errors.push(("Table header should not be blank".into(), Some(raw.clone())));
                        } else if token.cells.iter().any(|c| c.value == value) {
                            token
                                .errors
                                .push(("Table header cannot have repeated column values".into(), Some(span.clone())));
                        }
                    }
                    token.cells.push(Cell { value, span, raw });
                    buffer.clear();
                    cell_start = at + 1;
                } else {
                    buffer.push(ch);
                }
            }
            *state |= TABLE;
        }
        TokenKind::Step => {
            // The text is the step's lines joined by a space, as Gauge joins a multiline step.
            let mut joined = String::new();
            let mut segments: Vec<(usize, usize, usize)> = Vec::new();
            for (i, piece) in token.pieces.iter().enumerate() {
                if i > 0 {
                    joined.push(' ');
                }
                segments.push((joined.len(), piece.start, piece.len()));
                joined.push_str(&text[piece.clone()]);
            }
            let lead = joined.len() - joined.trim_start().len();
            let merged = joined.trim();
            token.value = merged.to_owned();
            let to_document = |local: usize| {
                let at = local + lead;
                let (from, start, len) =
                    segments.iter().rev().find(|(from, _, _)| *from <= at).copied().unwrap_or((0, 0, 0));
                start + (at - from).min(len)
            };
            if merged.is_empty() {
                token.step = Some(StepText::default());
                token.errors.push(("Step should not be blank".into(), None));
            } else {
                let mut parsed = if token.block.is_some() { StepText::literal(merged) } else { step::parse(merged) };
                for part in &mut parsed.parts {
                    part.span = to_document(part.span.start)..to_document(part.span.end);
                }
                match &mut parsed.error {
                    Some(error) => {
                        error.span = to_document(error.span.start)..to_document(error.span.end);
                        token.errors.push((error.message.clone(), Some(error.span.clone())));
                    }
                    None => *state = 0,
                }
                token.step = Some(parsed);
            }
        }
    }
    token
}

// ---------------------------------------------------------------------------------------------
// Converters

const SPEC: u32 = 1 << 0;
const SCENARIO: u32 = 1 << 1;
const IN_COMMENT: u32 = 1 << 2;
const IN_TABLE: u32 = 1 << 3;
const SEPARATOR: u32 = 1 << 4;
const STEP: u32 = 1 << 5;
const CONTEXT: u32 = 1 << 6;
const TEARDOWN: u32 = 1 << 7;
const KEYWORD: u32 = 1 << 8;
const IN_TAGS: u32 = 1 << 9;
const CONCEPT: u32 = 1 << 10;

/// The names a dynamic parameter may use.
struct Lookup {
    names: Vec<String>,
    /// Some table's columns are unknown: any name may be one of them.
    open: bool,
}

impl Lookup {
    fn contains(&self, name: &str) -> bool {
        self.open || self.names.iter().any(|n| n == name)
    }

    fn of_tables(tables: &[Option<&Table>], files: &[Option<&DataFile>]) -> Self {
        let mut lookup = Self { names: Vec::new(), open: false };
        for table in tables.iter().flatten() {
            lookup.names.extend(table.header_names().map(str::to_owned));
        }
        for file in files.iter().flatten() {
            match &file.headers {
                Some(headers) => lookup.names.extend(headers.iter().cloned()),
                None => lookup.open = true,
            }
        }
        lookup
    }
}

fn are_underlined(cells: &[Cell]) -> bool {
    let mut any = false;
    for cell in cells.iter().filter(|c| !c.value.is_empty()) {
        if !is_underline(&cell.value, '-') {
            return false;
        }
        any = true;
    }
    any
}

fn issue(severity: Severity, message: impl Into<String>, token: &Token, span: Option<Span>) -> Issue {
    Issue { severity, message: message.into(), line: token.line, end_line: token.end_line, span, data: false }
}

fn heading_of(token: &Token) -> Heading {
    Heading {
        line: token.line,
        end_line: token.end_line,
        text: token.value.trim().to_owned(),
        span: token.text.clone(),
    }
}

/// Checks the parameters of a step against what is in scope; `lookup` is `None` for a concept
/// heading, whose dynamic parameters declare names instead of using them.
fn check_params(text: &StepText, lookup: Option<&Lookup>, files: &dyn Resolver, token: &Token, out: &mut Vec<Issue>) {
    if text.error.is_some() {
        return;
    }
    let unresolved = |name: &str, span: &Span| {
        issue(Severity::Error, format!("Dynamic parameter <{name}> could not be resolved"), token, Some(span.clone()))
    };
    for part in text.params() {
        match part.kind {
            PartKind::Dynamic => {
                if lookup.is_some_and(|l| !l.contains(&part.value)) {
                    out.push(unresolved(&part.value, &part.span));
                }
            }
            PartKind::Special => {
                let (kind, path) = step::special(&part.value).unwrap_or(("", ""));
                // Gauge's sentence, then what it does not say: where the file was looked
                // for, or what is wrong in it.
                let why = match kind {
                    "file" => match files.file(path) {
                        Resolved::Missing(why) => Some(why),
                        _ => None,
                    },
                    "table" => match files.csv_headers(path) {
                        Resolved::Missing(why) => Some(why),
                        _ => None,
                    },
                    _ => {
                        out.push(issue(
                            Severity::Warning,
                            format!(
                                "Could not resolve special param type <{}>. Treating it as dynamic param.",
                                part.value
                            ),
                            token,
                            Some(part.span.clone()),
                        ));
                        lookup.is_some_and(|l| !l.contains(&part.value)).then(String::new)
                    }
                };
                match why {
                    Some(why) if why.is_empty() => out.push(unresolved(&part.value, &part.span)),
                    Some(why) => {
                        let mut said = unresolved(&part.value, &part.span);
                        said.message = format!("{}: {}", said.message, why.trim_end_matches('.'));
                        said.data = true;
                        out.push(said);
                    }
                    None => {}
                }
            }
            PartKind::Static | PartKind::Text => {}
        }
    }
}

/// Checks the cells of a table row as Gauge's `validateTableRows` does.
fn check_cells(token: &Token, lookup: &Lookup, files: &dyn Resolver, out: &mut Vec<Issue>) {
    for cell in &token.cells {
        let Some(inner) = cell.value.strip_prefix('<').and_then(|v| v.strip_suffix('>')) else { continue };
        if let Some(path) = inner.strip_prefix("file:") {
            let path = path.trim();
            if matches!(files.file(path), Resolved::Missing(_)) {
                out.push(issue(
                    Severity::Error,
                    format!("Dynamic param <{inner}> could not be resolved, Missing file: {path}"),
                    token,
                    Some(cell.span.clone()),
                ));
            }
        } else if !lookup.contains(inner) {
            out.push(issue(
                Severity::Warning,
                format!("Dynamic param <{inner}> could not be resolved, Treating it as static param"),
                token,
                Some(cell.span.clone()),
            ));
        }
    }
}

fn new_step(role: StepRole, token: &Token) -> Step {
    Step {
        role,
        line: token.line,
        end_line: token.end_line,
        marker: token.start,
        span: token.text.clone(),
        text: token.step.clone().unwrap_or_default(),
        table: None,
        tables: 0,
        block: token.block.clone(),
    }
}

fn add_table_header(step: &mut Step, token: &Token, id: usize) -> usize {
    step.tables += 1;
    step.end_line = token.line;
    match &mut step.table {
        // Gauge appends the columns of a second table to the first one.
        Some(table) => {
            table.headers.extend(token.cells.iter().cloned());
            table.id
        }
        None => {
            step.table =
                Some(Table { id, line: token.line, headers: token.cells.clone(), separator: None, rows: Vec::new() });
            id
        }
    }
}

fn add_table_row(step: &mut Step, token: &Token) -> Option<usize> {
    let table = step.table.as_mut()?;
    table.rows.push(Row { line: token.line, cells: token.cells.clone() });
    step.end_line = token.line;
    Some(table.id)
}

struct SpecBuilder<'a> {
    files: &'a dyn Resolver,
    state: u32,
    tables: usize,
    /// Whether Gauge would have recorded anything for the file.
    items: usize,
}

impl<'a> SpecBuilder<'a> {
    fn new(files: &'a dyn Resolver) -> Self {
        Self { files, state: 0, tables: 0, items: 0 }
    }

    fn lookup(spec: &Spec, in_scenario: bool) -> Lookup {
        let scenario = spec.scenarios.last().filter(|_| in_scenario);
        Lookup::of_tables(
            &[spec.table.as_ref(), scenario.and_then(|s| s.table.as_ref())],
            &[spec.data_file.as_ref(), scenario.and_then(|s| s.data_file.as_ref())],
        )
    }

    fn run(mut self, doc: &mut Document) {
        let tokens = std::mem::take(&mut doc.tokens);
        let mut spec = Spec::default();
        let mut issues = std::mem::take(&mut doc.issues);
        let mut roles = Vec::with_capacity(tokens.len());
        for token in &tokens {
            roles.push(self.convert(token, &mut spec, &mut issues));
        }
        if let Some(last) = tokens.last() {
            if let Some(scenario) = spec.scenarios.last_mut() {
                scenario.end_line = last.end_line;
            }
        }
        if let Some(problem) = self.validate(&spec) {
            issues.push(problem);
        }
        doc.tokens = tokens;
        doc.roles = roles;
        doc.spec = spec;
        doc.issues = issues;
    }

    /// Gauge runs every converter over each token in this order; a converter sees the state the
    /// ones before it left.
    fn convert(&mut self, token: &Token, spec: &mut Spec, issues: &mut Vec<Issue>) -> Role {
        let mut role = if token.blank { Role::Blank } else { Role::Comment };
        let error = |message: &str| issue(Severity::Error, message, token, None);
        let warning = |message: &str| issue(Severity::Warning, message, token, None);

        if token.kind == TokenKind::Spec {
            role = Role::SpecHeading;
            if spec.heading.is_some() {
                issues.push(error("Multiple spec headings found in same file"));
            } else {
                spec.heading = Some(heading_of(token));
                self.items += 1;
                self.state |= SPEC;
            }
        }

        if token.kind == TokenKind::Scenario {
            role = Role::ScenarioHeading;
            let heading = heading_of(token);
            let duplicate =
                spec.scenarios.iter().find(|s| s.heading.text.to_lowercase() == heading.text.to_lowercase());
            if spec.heading.is_none() {
                issues.push(error("Scenario should be defined after the spec heading"));
            } else if let Some(first) = duplicate {
                issues.push(error(&format!(
                    "Duplicate scenario definition '{}' found in the same specification",
                    first.heading.text
                )));
            } else {
                if let Some(previous) = spec.scenarios.last_mut() {
                    previous.end_line = token.line.saturating_sub(1);
                }
                spec.scenarios.push(Scenario {
                    heading,
                    tags: Vec::new(),
                    steps: Vec::new(),
                    table: None,
                    data_file: None,
                    end_line: token.end_line,
                });
                self.items += 1;
                self.state = (self.state & SPEC) | SCENARIO;
            }
        }

        if token.kind == TokenKind::Step && self.state & SCENARIO != 0 {
            role = Role::Step;
            let lookup = Self::lookup(spec, true);
            let step = new_step(StepRole::Scenario, token);
            check_params(&step.text, Some(&lookup), self.files, token, issues);
            spec.scenarios.last_mut().expect("a scenario in scenario scope").steps.push(step);
            self.state = (self.state & (SPEC | SCENARIO)) | STEP;
        }

        if token.kind == TokenKind::Step
            && self.state & SCENARIO == 0
            && self.state & SPEC != 0
            && self.state & TEARDOWN == 0
        {
            role = Role::Step;
            let lookup = Self::lookup(spec, false);
            let step = new_step(StepRole::Context, token);
            check_params(&step.text, Some(&lookup), self.files, token, issues);
            spec.contexts.push(step);
            self.items += 1;
            self.state = (self.state & SPEC) | CONTEXT;
        }

        if token.kind == TokenKind::Comment {
            self.items += 1;
            self.state = (self.state & (SPEC | SCENARIO | TEARDOWN)) | IN_COMMENT;
        }

        if token.kind == TokenKind::TableHeader && self.state & SPEC != 0 {
            let id = self.tables;
            let table =
                || Table { id, line: token.line, headers: token.cells.clone(), separator: None, rows: Vec::new() };
            let attached;
            if self.state & STEP != 0 {
                let step = spec.scenarios.last_mut().and_then(|s| s.steps.last_mut());
                attached = step.map(|s| add_table_header(s, token, id));
            } else if self.state & CONTEXT != 0 {
                attached = spec.contexts.last_mut().map(|s| add_table_header(s, token, id));
            } else if self.state & TEARDOWN != 0 {
                attached = spec.teardown.last_mut().map(|s| add_table_header(s, token, id));
                if attached.is_none() {
                    self.items += 1;
                }
            } else if self.state & SCENARIO != 0 {
                let scenario = spec.scenarios.last_mut().expect("a scenario in scenario scope");
                if scenario.table.is_none() && scenario.data_file.is_none() {
                    scenario.table = Some(table());
                    attached = Some(id);
                } else {
                    self.items += 1;
                    issues.push(warning("Multiple data table present, ignoring table"));
                    return Role::Comment;
                }
            } else if spec.table.is_none() && spec.data_file.is_none() {
                spec.table = Some(table());
                self.items += 1;
                attached = Some(id);
            } else {
                self.items += 1;
                issues.push(warning("Multiple data table present, ignoring table"));
                return Role::Comment;
            }
            if let Some(used) = attached {
                role = Role::TableHeader(used);
                if used == id {
                    self.tables += 1;
                }
            }
            self.state = (self.state & (SPEC | SCENARIO | STEP | CONTEXT | TEARDOWN)) | IN_TABLE;
        }

        if token.kind == TokenKind::TableRow {
            let in_scenario = self.state & SCENARIO != 0;
            if self.state & IN_TABLE == 0 {
                self.items += 1;
            } else if are_underlined(&token.cells) && self.state & SEPARATOR == 0 {
                self.state = (self.state & (SPEC | SCENARIO | STEP | CONTEXT | TEARDOWN | IN_TABLE)) | SEPARATOR;
                let table = if self.state & STEP != 0 {
                    spec.scenarios.last_mut().and_then(|s| s.steps.last_mut()).and_then(|s| s.table.as_mut())
                } else if self.state & CONTEXT != 0 {
                    spec.contexts.last_mut().and_then(|s| s.table.as_mut())
                } else if self.state & TEARDOWN != 0 {
                    spec.teardown.last_mut().and_then(|s| s.table.as_mut())
                } else if in_scenario {
                    spec.scenarios.last_mut().and_then(|s| s.table.as_mut())
                } else {
                    spec.table.as_mut()
                };
                if let Some(table) = table {
                    table.separator = Some(token.line);
                    role = Role::TableSeparator(table.id);
                }
            } else if self.state & (STEP | CONTEXT | TEARDOWN) != 0 {
                let lookup = Self::lookup(spec, self.state & STEP != 0);
                let step = if self.state & STEP != 0 {
                    spec.scenarios.last_mut().and_then(|s| s.steps.last_mut())
                } else if self.state & CONTEXT != 0 {
                    spec.contexts.last_mut()
                } else {
                    spec.teardown.last_mut()
                };
                match step.and_then(|s| add_table_row(s, token)) {
                    Some(id) => {
                        check_cells(token, &lookup, self.files, issues);
                        role = Role::TableRow(id);
                    }
                    None => self.items += 1,
                }
            } else {
                // A row of a data table; its dynamic cells may only name the table's own columns.
                let table = if in_scenario {
                    spec.scenarios.last_mut().and_then(|s| s.table.as_mut())
                } else {
                    spec.table.as_mut()
                };
                if let Some(table) = table {
                    let lookup = Lookup { names: table.header_names().map(str::to_owned).collect(), open: false };
                    check_cells(token, &lookup, self.files, issues);
                    table.rows.push(Row { line: token.line, cells: token.cells.clone() });
                    role = Role::TableRow(table.id);
                }
            }
            self.state &= SPEC | SCENARIO | STEP | CONTEXT | TEARDOWN | IN_TABLE | SEPARATOR;
        }

        if token.kind == TokenKind::Tags {
            role = Role::Tags;
            let (tags, what) = match spec.scenarios.last_mut().filter(|_| self.state & SCENARIO != 0) {
                Some(scenario) => (&mut scenario.tags, "scenario"),
                None => (&mut spec.tags, "specification"),
            };
            if self.state & IN_TAGS == 0 && !tags.is_empty() {
                issues.push(error(&format!("Tags can be defined only once per {what}")));
                return role;
            }
            tags.extend(token.tags.iter().cloned());
            self.items += 1;
            self.state |= IN_TAGS;
        }

        if token.kind == TokenKind::DataTable {
            role = Role::DataTable;
            let path = token.value["table:".len()..].trim();
            if path.is_empty() {
                return role;
            }
            let headers = match self.files.csv_headers(path) {
                Resolved::Known(headers) => Some(headers),
                Resolved::Unknown => None,
                Resolved::Missing(why) => {
                    let mut said = issue(
                        Severity::Error,
                        format!("Could not resolve table. {why}"),
                        token,
                        Some(token.text.clone()),
                    );
                    said.data = true;
                    issues.push(said);
                    return role;
                }
            };
            let file = DataFile { line: token.line, path: path.to_owned(), span: token.text.clone(), headers };
            if self.state & SCENARIO != 0 {
                let scenario = spec.scenarios.last_mut().expect("a scenario in scenario scope");
                if scenario.table.is_none() && scenario.data_file.is_none() {
                    scenario.data_file = Some(file);
                } else {
                    issues.push(warning("Multiple data table present, ignoring table"));
                    return Role::Comment;
                }
            } else if self.state & SPEC != 0 && spec.table.is_none() && spec.data_file.is_none() {
                spec.data_file = Some(file);
                self.items += 1;
            } else if self.state & SPEC != 0 {
                self.items += 1;
                issues.push(warning("Multiple data table present, ignoring table"));
                return Role::Comment;
            } else {
                self.items += 1;
                issues.push(warning("Data table not associated with spec or scenario"));
                return Role::Comment;
            }
            self.state = (self.state & (SPEC | SCENARIO)) | KEYWORD;
        }

        if token.kind == TokenKind::TearDown {
            role = Role::TearDown;
            spec.teardown_line.get_or_insert(token.line);
            self.items += 1;
            self.state = (self.state & SPEC) | TEARDOWN;
        }

        if token.kind == TokenKind::Step && self.state & TEARDOWN != 0 {
            role = Role::Step;
            let lookup = Self::lookup(spec, false);
            let step = new_step(StepRole::TearDown, token);
            check_params(&step.text, Some(&lookup), self.files, token, issues);
            spec.teardown.push(step);
            self.items += 1;
            self.state &= SPEC | TEARDOWN;
        }

        role
    }

    /// Gauge's `validateSpec`: only the first problem is reported.
    fn validate(&self, spec: &Spec) -> Option<Issue> {
        let at = |line: usize, end_line: usize, message: &str| Issue {
            severity: Severity::Error,
            message: message.into(),
            line,
            end_line,
            span: None,
            data: false,
        };
        if self.items == 0 {
            return Some(at(0, 0, "Spec does not have any elements"));
        }
        let Some(heading) = &spec.heading else { return Some(at(0, 0, "Spec heading not found")) };
        if heading.text.is_empty() {
            return Some(at(heading.line, heading.line, "Spec heading should have at least one character"));
        }
        if let Some(table) = spec.table.as_ref().filter(|t| t.rows.is_empty()) {
            return Some(at(table.line, table.line, "Data table should have at least 1 data row"));
        }
        if spec.scenarios.is_empty() {
            return Some(at(heading.line, heading.end_line, "Spec should have at least one scenario"));
        }
        let empty = spec.scenarios.iter().find(|s| s.steps.is_empty())?;
        Some(at(empty.heading.line, empty.heading.end_line, "Scenario should have at least one step"))
    }
}

struct ConceptBuilder<'a> {
    files: &'a dyn Resolver,
    state: u32,
    tables: usize,
}

impl<'a> ConceptBuilder<'a> {
    fn new(files: &'a dyn Resolver) -> Self {
        Self { files, state: 0, tables: 0 }
    }

    fn run(mut self, doc: &mut Document) {
        let tokens = std::mem::take(&mut doc.tokens);
        let mut issues = std::mem::take(&mut doc.issues);
        let mut concepts: Vec<Concept> = Vec::new();
        let mut roles = Vec::with_capacity(tokens.len());
        // Whether steps currently belong to the last concept (Gauge's `currentConcept`).
        let mut open = false;
        for token in &tokens {
            let error = |message: &str| issue(Severity::Error, message, token, None);
            let mut role = if token.blank { Role::Blank } else { Role::Comment };
            match token.kind {
                TokenKind::Spec => {
                    role = Role::ConceptHeading;
                    self.state = 0;
                    // The heading is read as a step whose dynamic parameters name the concept's.
                    let text = &token.value;
                    let mut parsed = step::parse(text.trim());
                    if parsed.error.is_some() {
                        // Gauge ignores a heading it cannot read as a step and uses the text as is.
                        parsed = StepText::literal(text.trim());
                    }
                    let base = token.text.start;
                    for part in &mut parsed.parts {
                        part.span = base + part.span.start..base + part.span.end;
                    }
                    let mut heading_issues = Vec::new();
                    check_params(&parsed, None, self.files, token, &mut heading_issues);
                    let unresolved = heading_issues.iter().any(|i| i.severity == Severity::Error);
                    let only_dynamic = parsed.params().all(|p| {
                        p.kind == PartKind::Dynamic
                            || (p.kind == PartKind::Special
                                && !step::special(&p.value).is_some_and(|(kind, _)| step::is_known_special(kind)))
                    });
                    issues.extend(heading_issues);
                    if !unresolved && !only_dynamic {
                        issues.push(error("Concept heading can have only Dynamic Parameters"));
                    }
                    open = !unresolved && only_dynamic;
                    let mut text = parsed;
                    if !open {
                        // Recorded for the outline, but not a concept anyone can use.
                        text.error.get_or_insert(step::StepError { message: String::new(), span: token.text.clone() });
                    }
                    concepts.push(Concept {
                        heading: heading_of(token),
                        text,
                        steps: Vec::new(),
                        end_line: token.end_line,
                    });
                    if open {
                        self.state = CONCEPT;
                    }
                }
                TokenKind::Step => {
                    role = Role::Step;
                    if self.state & CONCEPT == 0 {
                        issues.push(error("Step is not defined inside a concept heading"));
                    } else {
                        let concept = concepts.last_mut().expect("a concept in concept scope");
                        let lookup = Lookup { names: concept.params().map(str::to_owned).collect(), open: false };
                        let step = new_step(StepRole::Concept, token);
                        check_params(&step.text, Some(&lookup), self.files, token, &mut issues);
                        concept.steps.push(step);
                        concept.end_line = token.end_line;
                        self.state = (self.state & CONCEPT) | STEP;
                    }
                }
                TokenKind::TableHeader => {
                    if self.state & STEP == 0 {
                        issues.push(error("Table doesn't belong to any step"));
                    } else if let Some(step) = concepts.last_mut().and_then(|c| c.steps.last_mut()) {
                        let id = add_table_header(step, token, self.tables);
                        if id == self.tables {
                            self.tables += 1;
                        }
                        role = Role::TableHeader(id);
                        self.state |= IN_TABLE;
                    }
                }
                TokenKind::Scenario => {
                    role = Role::ScenarioHeading;
                    issues.push(error("Scenario Heading is not allowed in concept file"));
                }
                TokenKind::TableRow => {
                    let concept = concepts.last_mut().filter(|_| self.state & STEP != 0);
                    if are_underlined(&token.cells) && self.state & SEPARATOR == 0 {
                        self.state |= SEPARATOR;
                        if let Some(table) = concept.and_then(|c| c.steps.last_mut()).and_then(|s| s.table.as_mut()) {
                            table.separator = Some(token.line);
                            role = Role::TableSeparator(table.id);
                        }
                    } else if let Some(concept) = concept {
                        let lookup = Lookup { names: concept.params().map(str::to_owned).collect(), open: false };
                        if let Some(id) = concept.steps.last_mut().and_then(|s| add_table_row(s, token)) {
                            check_cells(token, &lookup, self.files, &mut issues);
                            role = Role::TableRow(id);
                        }
                    }
                }
                TokenKind::Comment | TokenKind::Tags | TokenKind::DataTable | TokenKind::TearDown => {
                    self.state = (self.state & CONCEPT) | IN_COMMENT;
                }
            }
            if let Some(concept) = concepts.last_mut().filter(|_| open) {
                if !token.blank {
                    concept.end_line = concept.end_line.max(token.end_line);
                }
            }
            roles.push(role);
        }
        for concept in concepts.iter().filter(|c| c.is_valid() && c.steps.is_empty()) {
            issues.push(Issue {
                severity: Severity::Error,
                message: "Concept should have at least one step".into(),
                line: concept.heading.line,
                end_line: concept.heading.end_line,
                span: None,
                data: false,
            });
        }
        doc.tokens = tokens;
        doc.roles = roles;
        doc.concepts = concepts;
        doc.issues = issues;
    }
}

#[cfg(test)]
#[path = "parse_tests.rs"]
mod tests;
