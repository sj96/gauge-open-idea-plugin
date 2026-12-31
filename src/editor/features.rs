//! Navigation, hover, occurrences, links, structure, gutter and lenses.

use super::{Ctx, syntax};
use crate::gauge::parse::{Cell, FileKind, Step, Table};
use crate::gauge::step::{self, Part, PartKind};
use crate::i18n::tr;
use crate::paths;
use crate::project::Definition;
use openidea_plugin::hover::Hover;
use openidea_plugin::language_features::{CodeLens, DocumentLink, DocumentSymbol, GutterAction, Highlight};
use openidea_plugin::providers::LineMarker;
use openidea_plugin::{Location, Position, Range};

pub const RUN_AT: &str = "run-at";
pub const DEBUG_AT: &str = "debug-at";
pub const FIND_USAGES_AT: &str = "usages-at";
pub const EDIT_TABLE: &str = "edit-table";
pub const OPEN_DATA: &str = "open-data";

/// The argument of the commands that act on a place of a file.
pub fn place_argument(path: &str, line: usize) -> String {
    serde_json::json!({ "path": path, "line": line }).to_string()
}

/// The data files a step takes: `("table", "users.csv")` for `<table:users.csv>`.
pub fn data_files(step: &crate::gauge::parse::Step) -> Vec<(&'static str, String)> {
    let known = |part: &Part| match step::special(&part.value)? {
        ("file", path) => Some(("file", path.to_owned())),
        ("table", path) => Some(("table", path.to_owned())),
        _ => None,
    };
    step.text.parts.iter().filter(|p| p.kind == PartKind::Special).filter_map(known).collect()
}

thread_local! {
    /// What was said of a data file, by its path: for as long as its size and time are the same.
    static SUMMARIES: std::cell::RefCell<std::collections::HashMap<String, (u64, Option<u64>, String)>> =
        std::cell::RefCell::default();
}

/// What the line above a step says of the file it names: `Some(Some("3 columns × 12 rows"))`,
/// `Some(None)` when the file is not there, `None` when nothing can be said (no project, a
/// file outside it, one too large to read).
fn data_summary(ctx: &Ctx, table: bool, path: &str) -> Option<Option<String>> {
    let (gauge, host) = (ctx.gauge?, ctx.host.as_ref()?);
    let rel = gauge.data_path(path)?;
    let host_path = gauge.host_path(&rel);
    let stat = match host.stat(&host_path) {
        Ok(stat) => stat,
        Err(openidea_plugin::Error::NotFound(_)) => return Some(None),
        Err(_) => return None,
    };
    let key = format!("{}\n{table}", gauge.absolute(&rel));
    let known = SUMMARIES.with_borrow(|all| {
        all.get(&key)
            .filter(|(size, modified, _)| *size == stat.size && *modified == stat.modified && modified.is_some())
            .map(|k| k.2.clone())
    });
    if let Some(known) = known {
        return Some(Some(known));
    }
    let (_, text) = gauge.read_data(host, path).ok()?;
    let plural = |n: usize, one: &str, many: &str| format!("{n} {}", if n == 1 { one } else { many });
    let said = if table {
        let csv = super::table::csv_read(&text, &gauge.config.csv_delimiter);
        let size = format!(
            "{} × {}",
            plural(csv.header.len(), tr("column", "cột"), tr("columns", "cột")),
            plural(csv.rows.len(), tr("row", "dòng"), tr("rows", "dòng"))
        );
        match csv.refused {
            Some(_) => format!("{size} · {}", tr("Gauge cannot read it", "Gauge không đọc được")),
            None => size,
        }
    } else {
        plural(text.lines().count(), tr("line", "dòng"), tr("lines", "dòng"))
    };
    SUMMARIES.with_borrow_mut(|all| {
        if all.len() > 256 {
            all.clear();
        }
        all.insert(key, (stat.size, stat.modified, said.clone()));
    });
    Some(Some(said))
}

fn point(line: u32, start: u32, end: u32) -> Range {
    Range { start: Position::new(line, start), end: Position::new(line, end) }
}

fn location(ctx: &Ctx, definition: &Definition) -> Option<Location> {
    let gauge = ctx.gauge?;
    // A step of a library without its sources has nowhere to go to.
    if definition.file.is_empty() {
        return None;
    }
    // The source of a library can be outside the Gauge project: a module next to it.
    let elsewhere = definition.file.starts_with('/') || definition.file.as_bytes().get(1) == Some(&b':');
    Some(Location {
        path: if elsewhere { definition.file.clone() } else { gauge.absolute(&definition.file) },
        range: point(definition.line, definition.start, definition.end),
    })
}

/// What is at a place of a step.
pub enum Target<'a> {
    /// The step itself.
    Step(&'a Step),
    /// A `<name>` parameter.
    Dynamic(&'a Step, &'a Part),
    /// A `<file:…>` or `<table:…>` parameter: its prefix and path.
    Special(&'a Part, &'static str, String),
}

pub fn target_at<'a>(ctx: &'a Ctx, at: Position) -> Option<Target<'a>> {
    let offset = ctx.offset(at);
    let step = ctx.doc.steps().into_iter().find(|s| s.line <= at.line as usize && at.line as usize <= s.end_line)?;
    let part = step.text.parts.iter().find(|p| p.is_param() && p.span.start <= offset && offset <= p.span.end);
    Some(match part {
        Some(part) if part.kind == PartKind::Dynamic => Target::Dynamic(step, part),
        Some(part) if part.kind == PartKind::Special => match step::special(&part.value) {
            Some((prefix, path)) if step::is_known_special(prefix) => {
                let prefix = if prefix.eq_ignore_ascii_case("table") { "table" } else { "file" };
                Target::Special(part, prefix, path.to_owned())
            }
            _ => Target::Step(step),
        },
        _ => Target::Step(step),
    })
}

/// The table column or concept parameter a dynamic parameter at `line` takes its value from.
fn source_of(ctx: &Ctx, line: usize, name: &str) -> Option<std::ops::Range<usize>> {
    match ctx.kind {
        FileKind::Concept => {
            let concept = ctx.doc.concept_at(line)?;
            concept.text.params().find(|p| p.value == name).map(|p| p.inner())
        }
        FileKind::Spec => {
            let scenario = ctx.doc.scenario_at(line);
            let tables = [scenario.and_then(|s| s.table.as_ref()), ctx.doc.spec.table.as_ref()];
            let cell = |table: &Table| table.headers.iter().find(|c: &&Cell| c.value == name).map(|c| c.span.clone());
            tables.into_iter().flatten().find_map(cell)
        }
    }
}

/// The data file a specification names, as an absolute path.
fn data_file(ctx: &Ctx, path: &str) -> Option<String> {
    let gauge = ctx.gauge?;
    Some(gauge.absolute(&gauge.data_path(path)?))
}

pub fn definition(ctx: &Ctx, at: Position) -> Vec<Location> {
    let line = at.line as usize;
    if let Some((token, crate::gauge::parse::Role::DataTable)) = ctx.doc.token_at(line) {
        let path = ctx.text.get(token.text.clone()).unwrap_or_default();
        return data_file(ctx, path).map(|path| Location { path, range: point(0, 0, 0) }).into_iter().collect();
    }
    match target_at(ctx, at) {
        Some(Target::Dynamic(step, part)) => {
            let found = source_of(ctx, step.line, &part.value);
            found.map(|span| Location { path: ctx.path.clone(), range: ctx.range(span) }).into_iter().collect()
        }
        Some(Target::Special(_, _, path)) => {
            data_file(ctx, &path).map(|path| Location { path, range: point(0, 0, 0) }).into_iter().collect()
        }
        Some(Target::Step(step)) if step.is_valid() => {
            let Some(gauge) = ctx.gauge else { return Vec::new() };
            gauge.definitions(&step.value()).iter().filter_map(|d| location(ctx, d)).collect()
        }
        _ => Vec::new(),
    }
}

fn describe(ctx: &Ctx, step: &Step) -> String {
    let Some(gauge) = ctx.gauge else { return format!("**Step** `{}`", step.text.display()) };
    let value = step.value();
    let definitions = gauge.definitions(&value);
    let mut out = String::new();
    for definition in &definitions {
        if !out.is_empty() {
            out.push_str("\n\n---\n\n");
        }
        // A source outside the Gauge project is named from the root of the IDE's project.
        let shown = paths::relative(&gauge.ide_root, &definition.file).unwrap_or(&definition.file);
        // A link: one click opens the code (Ctrl+click on the step does the same, for
        // those who know it).
        let place = match location(ctx, definition) {
            Some(to) => format!("[{shown}:{}]({})", definition.line + 1, file_link(&to.path, definition.line as usize)),
            None => String::new(),
        };
        if definition.library {
            out.push_str(&format!("**{}** `{}`\n\n", tr("Step of a library", "Step của thư viện"), definition.text));
            if definition.origin.is_empty() {
                out.push_str(tr(
                    "A library the project depends on implements this step; its code is not in this project.",
                    "Một thư viện mà dự án phụ thuộc cài đặt step này; mã của nó không nằm trong dự án.",
                ));
            } else {
                let from = tr("From", "Từ");
                match &definition.name {
                    Some(name) => {
                        out.push_str(&format!("{from} `{}`, {} `{name}`", definition.origin, tr("method", "hàm")))
                    }
                    None => out.push_str(&format!("{from} `{}`", definition.origin)),
                }
                if definition.file.is_empty() {
                    out.push_str(tr(
                        "\n\nThe library comes without its sources: there is no file to open.",
                        "\n\nThư viện không kèm mã nguồn: không có file để mở.",
                    ));
                } else {
                    out.push_str(&format!("\n\n{} {place}", tr("Open", "Mở")));
                }
            }
        } else if definition.concept {
            out.push_str(&format!("**Concept** `{}`\n\n", definition.text));
            for inner in gauge.concept_steps(&value) {
                out.push_str(&format!("* {inner}\n"));
            }
            out.push_str(&format!("\n{} {place}", tr("Defined in", "Định nghĩa trong")));
        } else {
            out.push_str(&format!("**Step** `{}`\n\n", definition.text));
            match &definition.name {
                Some(name) => out.push_str(&format!(
                    "{} `{name}` {} {place}",
                    tr("Implemented by the method", "Cài đặt bởi hàm"),
                    tr("in", "trong")
                )),
                None => out.push_str(&format!("{} {place}", tr("Implemented in", "Cài đặt trong"))),
            }
        }
    }
    if definitions.is_empty() {
        out.push_str(&format!("**Step** `{}`\n\n", crate::project::signature(step)));
        out.push_str(if gauge.is_complete() {
            tr("No implementation found.", "Chưa tìm thấy cài đặt.")
        } else {
            tr("Still reading the project…", "Đang đọc dự án…")
        });
    }
    out
}

/// The address of a line of a file, as a link of a hover (the IDE opens it in an editor).
pub fn file_link(file: &str, line: usize) -> String {
    let mut path = String::new();
    for byte in file.replace('\\', "/").bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'/' | b'-' | b'_' | b'.' | b'~' | b':' => path.push(byte as char),
            other => path.push_str(&format!("%{other:02X}")),
        }
    }
    let slash = if path.starts_with('/') { "" } else { "/" };
    format!("file://{slash}{path}#L{}", line + 1)
}

/// Rows, columns and lines of a data file a hover shows.
const HOVER_ROWS: usize = 8;
const HOVER_COLUMNS: usize = 8;
const HOVER_LINES: usize = 12;
const HOVER_CELL: usize = 40;

fn short(text: &str, limit: usize) -> String {
    let text = text.replace(['\n', '\r'], " ").replace('|', "\\|");
    match text.char_indices().nth(limit) {
        Some((cut, _)) => format!("{}…", &text[..cut]),
        None => text,
    }
}

/// The content of a data file, for a hover: the first rows of a CSV file as a table, or the
/// first lines of a text file.
fn data_preview(ctx: &Ctx, table: bool, path: &str) -> String {
    let (Some(gauge), Some(host)) = (ctx.gauge, ctx.host.as_ref()) else { return String::new() };
    let (rel, text) = match gauge.read_data(host, path) {
        Ok(read) => read,
        // A file that is not there is the problem of the step, said once by the problem
        // (the popup had the same sentence twice, one above the other).
        Err(why) if why.ends_with("doesn't exist.") => return String::new(),
        Err(why) => return format!("\n\n⚠ {why}"),
    };
    // As the specification names it from the project: not the path on this machine.
    let mut out = format!("\n\n`{rel}`");
    if !table {
        let lines: Vec<&str> = text.lines().collect();
        let shown: Vec<String> = lines.iter().take(HOVER_LINES).map(|l| short(l, 120).replace("\\|", "|")).collect();
        out.push_str(&format!(" — {} {}\n\n```text\n{}\n```", lines.len(), tr("lines", "dòng"), shown.join("\n")));
        if lines.len() > HOVER_LINES {
            out.push_str(&format!("\n\n… {} {}", lines.len() - HOVER_LINES, tr("more lines", "dòng nữa")));
        }
        return out;
    }
    let mut records = crate::preview::csv_records(&text, &gauge.config.csv_delimiter).into_iter();
    let headers = records.next().unwrap_or_default();
    let rows: Vec<Vec<String>> = records.collect();
    out.push_str(&format!(" — {} {} × {} {}\n\n", rows.len(), tr("rows", "dòng"), headers.len(), tr("columns", "cột")));
    let line = |cells: &[String]| -> String {
        let mut cells: Vec<String> = (0..headers.len().min(HOVER_COLUMNS))
            .map(|i| short(cells.get(i).map_or("", String::as_str), HOVER_CELL))
            .collect();
        if headers.len() > HOVER_COLUMNS {
            cells.push("…".to_owned());
        }
        format!("| {} |\n", cells.join(" | "))
    };
    out.push_str(&line(&headers));
    let columns = headers.len().min(HOVER_COLUMNS) + usize::from(headers.len() > HOVER_COLUMNS);
    out.push_str(&format!("|{}\n", " --- |".repeat(columns.max(1))));
    for row in rows.iter().take(HOVER_ROWS) {
        out.push_str(&line(row));
    }
    if rows.len() > HOVER_ROWS {
        out.push_str(&format!("\n… {} {}", rows.len() - HOVER_ROWS, tr("more rows", "dòng nữa")));
    }
    out
}

pub fn hover(ctx: &Ctx, at: Position) -> Option<Hover> {
    // `table: users.csv`: the rows the specification or the scenario runs on.
    if let Some((token, crate::gauge::parse::Role::DataTable)) = ctx.doc.token_at(at.line as usize) {
        let path = ctx.text.get(token.text.clone()).unwrap_or_default().trim();
        let about = tr(
            "data table: the scenarios run once for each row",
            "bảng dữ liệu: các scenario chạy một lần cho mỗi dòng",
        );
        let text = format!("**table** — {about}{}", data_preview(ctx, true, path));
        return Some(Hover::new(text).range(ctx.range(token.text.clone())));
    }
    match target_at(ctx, at)? {
        Target::Dynamic(step, part) => {
            let text = match (source_of(ctx, step.line, &part.value), ctx.kind) {
                (Some(_), FileKind::Concept) => tr("Parameter of the concept", "Tham số của concept"),
                (Some(_), FileKind::Spec) => tr("Column of the data table", "Cột của bảng dữ liệu"),
                (None, _) => tr("Dynamic parameter", "Tham số động"),
            };
            Some(Hover::new(format!("**<{}>** — {text}", part.value)).range(ctx.range(part.span.clone())))
        }
        Target::Special(part, prefix, path) => {
            let mut text = match prefix {
                "table" => format!("**table** — {}", tr("the rows of a CSV file", "các dòng của một file CSV")),
                _ => format!("**file** — {}", tr("the text of a file", "nội dung của một file")),
            };
            text.push_str(&data_preview(ctx, prefix == "table", &path));
            Some(Hover::new(text).range(ctx.range(part.span.clone())))
        }
        // Under the text of a step, in its table or its block: what is said is about the cell
        // under the pointer and is shown at that cell. The description of the step, shown at
        // the text of the step lines above, would be out of reach of the pointer.
        Target::Step(step) if at.line as usize != step.line => {
            let offset = ctx.offset(at);
            let table = step.table.as_ref()?;
            let cell =
                table.rows.iter().flat_map(|r| &r.cells).find(|c| c.span.start <= offset && offset <= c.span.end)?;
            let name = cell.value.strip_prefix('<')?.strip_suffix('>')?;
            let text = match (source_of(ctx, step.line, name), ctx.kind) {
                (Some(_), FileKind::Concept) => tr("Parameter of the concept", "Tham số của concept"),
                (Some(_), FileKind::Spec) => tr("Column of the data table", "Cột của bảng dữ liệu"),
                (None, _) => tr("Dynamic parameter", "Tham số động"),
            };
            Some(Hover::new(format!("**<{name}>** — {text}")).range(ctx.range(cell.span.clone())))
        }
        Target::Step(step) if step.is_valid() => {
            Some(Hover::new(describe(ctx, step)).range(ctx.range(step.span.clone())))
        }
        Target::Step(_) => None,
    }
}

/// The other places of what is at `at`: the same step, or the same parameter.
pub fn occurrences(ctx: &Ctx, at: Position) -> Vec<Highlight> {
    let mark = |span: std::ops::Range<usize>, kind: &str| Highlight { range: ctx.range(span), kind: kind.to_owned() };
    match target_at(ctx, at) {
        Some(Target::Dynamic(step, part)) => {
            let scope = |line: usize| match ctx.kind {
                FileKind::Concept => ctx.doc.concept_at(line).map(|c| c.heading.line),
                FileKind::Spec => Some(ctx.doc.scenario_at(line).map_or(usize::MAX, |s| s.heading.line)),
            };
            let source = source_of(ctx, step.line, &part.value);
            let mut out: Vec<Highlight> = source.clone().map(|span| mark(span, "write")).into_iter().collect();
            for other in ctx.doc.steps() {
                let same = scope(other.line) == scope(step.line) || source_of(ctx, other.line, &part.value) == source;
                if same {
                    let uses = other.text.parts.iter().filter(|p| p.kind == PartKind::Dynamic && p.value == part.value);
                    out.extend(uses.map(|p| mark(p.span.clone(), "read")));
                }
            }
            out
        }
        Some(Target::Step(step)) if step.is_valid() => {
            let value = step.value();
            let mut out: Vec<Highlight> = ctx
                .doc
                .concepts
                .iter()
                .filter(|c| c.is_valid() && c.text.value == value)
                .map(|c| mark(c.heading.span.clone(), "write"))
                .collect();
            let same = ctx.doc.steps().into_iter().filter(|s| s.is_valid() && s.value() == value);
            out.extend(same.map(|s| mark(s.span.clone(), "text")));
            out
        }
        _ => Vec::new(),
    }
}

/// Data files as links.
pub fn links(ctx: &Ctx) -> Vec<DocumentLink> {
    let mut out = Vec::new();
    let mut link = |span: std::ops::Range<usize>, path: &str| {
        if let Some(target) = data_file(ctx, path)
            && !span.is_empty()
        {
            out.push(DocumentLink { range: ctx.range(span), target });
        }
    };
    let scenarios = ctx.doc.spec.scenarios.iter().filter_map(|s| s.data_file.as_ref());
    for file in ctx.doc.spec.data_file.iter().chain(scenarios) {
        link(file.span.clone(), &file.path);
    }
    for step in ctx.doc.steps() {
        for part in step.text.parts.iter().filter(|p| p.kind == PartKind::Special) {
            if let Some((prefix, path)) = step::special(&part.value)
                && step::is_known_special(prefix)
            {
                let source = ctx.text.get(part.span.clone()).unwrap_or_default();
                let start = part.span.start + source.find(':').map_or(1, |colon| colon + 1);
                let lead = ctx.text.get(start..part.span.end).map_or(0, |rest| rest.len() - rest.trim_start().len());
                link(start + lead..part.span.end.saturating_sub(1), path);
            }
        }
    }
    out.extend(step_links(ctx));
    out
}

/// What Ctrl/Cmd shows as one link: the whole step, with its parameters, when the step has a
/// concept or an implementation to open. Without it the IDE underlines the word under the
/// pointer, or the piece of text between two parameters. A `<name>` parameter that takes its
/// value from a table column or a concept parameter is a link of its own, as that is where
/// it leads. The click itself is answered by `definition`, which knows the line.
fn step_links(ctx: &Ctx) -> Vec<DocumentLink> {
    let Some(gauge) = ctx.gauge else { return Vec::new() };
    let mut out = Vec::new();
    for step in ctx.doc.steps().into_iter().filter(|s| s.is_valid()) {
        let dynamic = step.text.parts.iter().filter(|p| p.kind == PartKind::Dynamic);
        for part in dynamic.filter(|p| source_of(ctx, step.line, &p.value).is_some()) {
            out.push(DocumentLink { range: ctx.range(part.span.clone()), target: ctx.path.clone() });
        }
        let definitions = gauge.definitions(&step.value());
        let Some(target) = definitions.iter().find_map(|d| location(ctx, d)) else { continue };
        // A link is on one line: of a step with a table or a text block, its first.
        let text = ctx.text.get(step.span.clone()).unwrap_or_default();
        let first = text.lines().next().unwrap_or_default().trim_end();
        if !first.is_empty() {
            let range = ctx.range(step.span.start..step.span.start + first.len());
            out.push(DocumentLink { range, target: target.path });
        }
    }
    out
}

pub fn symbols(ctx: &Ctx) -> Vec<DocumentSymbol> {
    let symbols = syntax::outline(&ctx.doc, ctx.text);
    let symbols = symbols.into_iter().map(|symbol| DocumentSymbol {
        name: symbol.name,
        detail: symbol.detail.unwrap_or_default(),
        kind: symbol.kind.name().to_owned(),
        range: ctx.range(symbol.range),
        selection_range: ctx.range(symbol.name_range),
        parent: symbol.parent.map(|p| p as u32),
    });
    symbols.collect()
}

/// Run buttons beside the specification and its scenarios.
/// A file a step takes, and what is known of it.
pub struct DataMark {
    pub line: usize,
    pub table: bool,
    /// As written in the step.
    pub path: String,
    pub name: String,
    /// `None` when the file is not there.
    pub about: Option<String>,
}

/// The files the steps of the file take (`<table:users.csv>`, `<file:mail.txt>`), in the
/// order of the text. Without those nothing can be said of (outside the project, too large).
pub fn data_marks(ctx: &Ctx) -> Vec<DataMark> {
    let mut out = Vec::new();
    for step in ctx.doc.steps() {
        for (kind, path) in data_files(step) {
            let Some(about) = data_summary(ctx, kind == "table", &path) else { continue };
            let name = paths::name(&path).to_owned();
            out.push(DataMark { line: step.line, table: kind == "table", path, name, about });
        }
    }
    out
}

/// What is written after the line of a step that takes a file: the file and its size, seen
/// without the pointer and without opening it.
pub fn not_found() -> &'static str {
    tr("file not found", "không tìm thấy file")
}

pub fn data_notes(ctx: &Ctx) -> Vec<(usize, String)> {
    let mut out: Vec<(usize, String)> = Vec::new();
    let marks = data_marks(ctx);
    for mark in &marks {
        let about = match &mark.about {
            Some(size) => size.clone(),
            None => not_found().to_owned(),
        };
        // The name is in the step, just before: said again only to tell two files apart.
        let said = match marks.iter().filter(|m| m.line == mark.line).count() {
            1 => about,
            _ => format!("{}: {about}", mark.name),
        };
        match out.last_mut().filter(|(line, _)| *line == mark.line) {
            Some((_, text)) => *text = format!("{text}   {said}"),
            None => out.push((mark.line, said)),
        }
    }
    out
}

/// Whether a lens on `line` is drawn above that line. The IDE takes the lines above that
/// look like the comment or the annotations of a declaration (`* …`, `@…`, `///`) for a part
/// of it, and draws the lens above the first of them: above the first step of a scenario.
fn lens_stays(ctx: &Ctx, line: usize) -> bool {
    let Some(above) = line.checked_sub(1) else { return true };
    let text = ctx.text[ctx.index.line_span(above)].trim_start();
    let star = text.strip_prefix('*').is_some_and(|rest| !rest.starts_with(|c: char| c.is_alphanumeric() || c == '_'));
    let word =
        text.strip_prefix('@').is_some_and(|rest| rest.starts_with(|c: char| c.is_alphanumeric() || "_.".contains(c)));
    !(star || word || ["#[", "#![", "///", "//!", "/**", "*/"].iter().any(|start| text.starts_with(start)))
}

pub fn gutter(ctx: &Ctx) -> Vec<GutterAction> {
    let mut out = Vec::new();
    // A table: the button to edit it as a grid, on its first line.
    for grid in super::table::all(&ctx.doc) {
        out.push(GutterAction {
            line: grid.start as u32,
            icon: Some("db-table".to_owned()),
            tooltip: tr("Edit Table", "Sửa bảng").to_owned(),
            command: EDIT_TABLE.to_owned(),
            argument: Some(place_argument(&ctx.path, grid.start)),
        });
    }
    // A step that takes a file: the button to edit the CSV file as a grid, to open the
    // text file, or to make the file that is not there. One a line: the first file.
    let mut last = None;
    for mark in data_marks(ctx) {
        if last.replace(mark.line) == Some(mark.line) {
            continue;
        }
        let (tooltip, command) = match (mark.table, &mark.about) {
            (true, Some(_)) => (format!("{}: {}", tr("Edit Table", "Sửa bảng"), mark.name), EDIT_TABLE),
            (false, Some(_)) => (format!("{} {}", tr("Open", "Mở"), mark.name), OPEN_DATA),
            (table, None) => {
                (format!("{} {}", tr("Create", "Tạo"), mark.name), if table { EDIT_TABLE } else { OPEN_DATA })
            }
        };
        out.push(GutterAction {
            line: mark.line as u32,
            icon: Some(if mark.table { "db-table" } else { "file-text" }.to_owned()),
            tooltip,
            command: command.to_owned(),
            argument: Some(serde_json::json!({ "path": ctx.path, "line": mark.line, "data": mark.path }).to_string()),
        });
    }
    if ctx.kind != FileKind::Spec || ctx.gauge.is_none() {
        return out;
    }
    let mut run = |line: usize, tooltip: String| {
        out.push(GutterAction {
            line: line as u32,
            icon: Some("run".to_owned()),
            tooltip,
            command: RUN_AT.to_owned(),
            argument: Some(place_argument(&ctx.path, line)),
        });
    };
    if let Some(heading) = &ctx.doc.spec.heading {
        run(heading.line, format!("{} '{}'", tr("Run specification", "Chạy specification"), heading.text));
    }
    for scenario in &ctx.doc.spec.scenarios {
        run(scenario.heading.line, format!("{} '{}'", tr("Run scenario", "Chạy scenario"), scenario.heading.text));
    }
    out
}

pub fn lenses(ctx: &Ctx) -> Vec<CodeLens> {
    let mut out = Vec::new();
    // The way to a table or to the file of a step, as words to click: seen without the
    // pointer, one click. The IDE draws a lens above the lines of a `*` list that end just
    // above its line (as above the comment of a declaration), so what belongs to a step is
    // drawn above the first step of the scenario: each then says what it is about, the
    // file by its name and the table by its step. (The button in the gutter marks the line.)
    let steps = ctx.doc.steps();
    for grid in super::table::all(&ctx.doc) {
        let title = match steps.iter().find(|s| s.line < grid.start && s.end_line >= grid.start) {
            Some(step) if !lens_stays(ctx, grid.start) => {
                let said = step.text.display();
                let said = said.trim_end_matches("<table>").trim();
                let short: String = said.chars().take(32).collect();
                let more = if short.len() < said.len() { "…" } else { "" };
                format!("{} “{short}{more}”", tr("Edit table of", "Sửa bảng của"))
            }
            _ => tr("Edit Table", "Sửa bảng").to_owned(),
        };
        out.push(CodeLens {
            range: ctx.lines(grid.start, grid.start),
            title,
            command: EDIT_TABLE.to_owned(),
            argument: Some(place_argument(&ctx.path, grid.start)),
        });
    }
    // The words of a data file are drawn only where they stand above their own step. Above
    // the first step of a scenario the IDE put those of every step in one line, in the
    // order of the alphabet ("Create members.csv  Edit uneven.csv  Edit users.csv  Open
    // mail.txt"): which word belonged to which step was a guess. A step further down has
    // its button in the gutter of its own line, and what the file is after the line.
    for mark in data_marks(ctx).into_iter().filter(|mark| lens_stays(ctx, mark.line)) {
        let (verb, command) = match (mark.table, mark.about.is_some()) {
            (true, true) => (tr("Edit", "Sửa"), EDIT_TABLE),
            (false, true) => (tr("Open", "Mở"), OPEN_DATA),
            (table, false) => (tr("Create", "Tạo"), if table { EDIT_TABLE } else { OPEN_DATA }),
        };
        out.push(CodeLens {
            range: ctx.lines(mark.line, mark.line),
            title: format!("{verb} {}", mark.name),
            command: command.to_owned(),
            argument: Some(serde_json::json!({ "path": ctx.path, "line": mark.line, "data": mark.path }).to_string()),
        });
    }
    if ctx.gauge.is_none() {
        return out;
    }
    let mut lens = |line: usize, title: String, command: &str| {
        out.push(CodeLens {
            range: ctx.lines(line, line),
            title,
            command: command.to_owned(),
            argument: Some(place_argument(&ctx.path, line)),
        });
    };
    if ctx.kind == FileKind::Spec {
        let headings = ctx.doc.spec.heading.iter().chain(ctx.doc.spec.scenarios.iter().map(|s| &s.heading));
        for heading in headings {
            // The IDE puts the words of a line in the order of the alphabet: "Debug" came
            // before "Run", the less used before the one nearly every click is for. The
            // mark of running puts Run first (a mark sorts before a letter).
            lens(heading.line, format!("▶ {}", tr("Run", "Chạy")), RUN_AT);
            lens(heading.line, tr("Debug", "Gỡ lỗi").to_owned(), DEBUG_AT);
        }
    }
    for concept in ctx.doc.concepts.iter().filter(|c| c.is_valid()) {
        // Without a number: who uses a concept is not known until it is asked (the steps
        // of the specifications are not read when a project is opened).
        lens(concept.heading.line, tr("Find usages", "Tìm chỗ dùng").to_owned(), FIND_USAGES_AT);
    }
    out
}

/// A marker on each step that leads to its concept or implementation.
pub fn markers(ctx: &Ctx) -> Vec<LineMarker> {
    let Some(gauge) = ctx.gauge else { return Vec::new() };
    let mut out = Vec::new();
    for step in ctx.doc.steps().into_iter().filter(|s| s.is_valid()) {
        let definitions = gauge.definitions(&step.value());
        let Some(first) = definitions.first() else { continue };
        // A step of this project's own code has no marker: one on every line of a
        // scenario said nothing (and stood beside the button of a data file). The marker
        // is for what the line does not show: a step that is a concept, a step that
        // comes from a library. (The hover of any step has the link to its code.)
        if !first.library && !first.concept {
            continue;
        }
        let tooltip = if first.library {
            match (&first.name, first.origin.is_empty()) {
                (Some(name), false) => {
                    format!("{}: {name} ({})", tr("Implemented in a library", "Cài đặt trong thư viện"), first.origin)
                }
                (None, false) => {
                    let label = tr("Implemented in a library", "Cài đặt trong thư viện");
                    format!("{label}: {} ({})", first.text, first.origin)
                }
                _ => format!("{}: {}", tr("Implemented in a library", "Cài đặt trong thư viện"), first.text),
            }
        } else if first.concept {
            format!("{}: {}", tr("Concept", "Concept"), first.text)
        } else {
            let name = first.name.clone().unwrap_or_else(|| first.text.clone());
            format!("{}: {name} ({})", tr("Implementation", "Cài đặt"), first.file)
        };
        let icon = if first.concept { "navigate" } else { "implemented" };
        out.push(LineMarker {
            line: step.line as u32,
            icon: Some(icon.to_owned()),
            tooltip,
            target: location(ctx, first),
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::Workspace;
    use openidea_plugin::mock::MockHost;
    use std::time::Duration;

    const JAVA: &str = "class A {\n @Step(\"Open <page> page\")\n void open(String p) {}\n}";
    const CPT: &str = "# Greet <who>\n* Open <who> page\n";
    const SPEC: &str = "# S\n\n   |name|\n   |----|\n   |amy |\n\n## A\n* Open \"home\" page\n* Greet <name>\n* Read <file:data/a.txt>\n* Open \"x\" page\n";

    fn with<R>(path: &str, text: &str, check: impl FnOnce(&Ctx) -> R) -> R {
        let host = MockHost::install();
        host.add_file("manifest.json", "{\"Language\": \"java\"}");
        host.add_file("src/A.java", JAVA);
        host.add_file("specs/c.cpt", CPT);
        host.add_file("specs/a.spec", SPEC);
        host.add_file("data/a.txt", "one\ntwo\n");
        host.add_file("users.csv", "name,note\namy,\"a|b\"\nbob,x\n");
        let mut workspace = Workspace::default();
        let mut cache = None;
        let ctx =
            Ctx::open(&mut workspace, &mut cache, &format!("/project/{path}"), Some(1), text, Duration::from_secs(5));
        check(&ctx.unwrap())
    }

    /// A concept had two lenses that disagreed (`1 usage` and `No usages`), and one that
    /// nothing uses had none of its own: every concept has one. It has no number: who uses
    /// a concept is found when the lens is pressed.
    #[test]
    fn every_concept_has_one_lens_also_one_nothing_uses() {
        let text = format!("{CPT}\n# Nobody calls this\n* Open \"x\" page\n");
        with("specs/c.cpt", &text, |ctx| {
            let got: Vec<(u32, String)> = lenses(ctx).into_iter().map(|l| (l.range.start.line, l.title)).collect();
            assert_eq!(got, [(0, "Find usages".to_owned()), (3, "Find usages".to_owned())]);
        });
    }

    #[test]
    fn goes_to_implementations_concepts_columns_and_files() {
        with("specs/a.spec", SPEC, |ctx| {
            let at = |line, character| definition(ctx, Position::new(line, character));
            let step = at(7, 3);
            assert_eq!(step[0].path, "/project/src/A.java");
            assert_eq!(step[0].range.start.line, 1);
            assert_eq!(at(8, 3)[0].path, "/project/specs/c.cpt");
            let column = at(8, 10);
            assert_eq!((column[0].path.as_str(), column[0].range.start.line), ("/project/specs/a.spec", 2));
            assert_eq!(at(9, 12)[0].path, "/project/data/a.txt");
        });
    }

    #[test]
    fn a_hover_in_the_table_of_a_step_is_at_the_cell() {
        let spec = "# S\n\n   |name|\n   |----|\n   |amy |\n\n## A\n* Open \"home\" page\n   |who   |what |\n   |------|-----|\n   |<name>|<col>|\n   |plain |x    |\n";
        with("specs/a.spec", spec, |ctx| {
            // On the text of the step: the step, at its text.
            assert_eq!(hover(ctx, Position::new(7, 4)).unwrap().range.unwrap().start.line, 7);
            // In a cell that names a column: that cell, on its own line.
            let known = hover(ctx, Position::new(10, 6)).unwrap();
            let range = known.range.unwrap();
            assert_eq!((range.start, range.end), (Position::new(10, 4), Position::new(10, 10)));
            assert!(
                known.markdown.contains("<name>") && known.markdown.contains("Column of the data table"),
                "{}",
                known.markdown
            );
            let unknown = hover(ctx, Position::new(10, 13)).unwrap();
            assert_eq!(unknown.range.unwrap().start, Position::new(10, 11));
            assert!(unknown.markdown.contains("Dynamic parameter"));
            // Elsewhere in the table there is nothing to say: no popup lines above the pointer.
            assert!(hover(ctx, Position::new(11, 6)).is_none());
            assert!(hover(ctx, Position::new(8, 6)).is_none());
            assert!(hover(ctx, Position::new(9, 6)).is_none());
        });
    }

    #[test]
    fn shows_the_content_of_data_files() {
        with("specs/a.spec", SPEC, |ctx| {
            let file = hover(ctx, Position::new(9, 12)).unwrap().markdown;
            assert!(file.contains("`data/a.txt` — 2 lines\n\n```text\none\ntwo\n```"), "{file}");
        });
        let spec = "# S\ntable: users.csv\n\n## A\n* Load <table:users.csv> and <table:none.csv>\n";
        with("specs/b.spec", spec, |ctx| {
            let rows = "| name | note |\n| --- | --- |\n| amy | a\\|b |\n| bob | x |\n";
            let data = hover(ctx, Position::new(1, 9)).unwrap().markdown;
            assert!(data.contains("2 rows × 2 columns") && data.contains(rows), "{data}");
            let table = hover(ctx, Position::new(4, 12)).unwrap().markdown;
            assert!(table.starts_with("**table**") && table.contains(rows), "{table}");
            // A file that is not there: the problem of the step says so, once. (The popup
            // had the sentence twice: in the problem and in the hover below it.)
            let missing = hover(ctx, Position::new(4, 34)).unwrap().markdown;
            assert!(!missing.contains("doesn't exist"), "{missing}");
        });
    }

    #[test]
    fn describes_and_marks() {
        with("specs/a.spec", SPEC, |ctx| {
            let concept = hover(ctx, Position::new(8, 3)).unwrap();
            assert!(concept.markdown.contains("**Concept** `Greet <who>`"), "{}", concept.markdown);
            assert!(concept.markdown.contains("* Open <who> page"));
            // The step, what implements it, and a link that opens the code: the name of
            // the method stood there bare ("open — src/A.java:3"), with nothing to click.
            let step = hover(ctx, Position::new(7, 3)).unwrap().markdown;
            assert!(step.contains("Implemented by the method `open` in [src/A.java:"), "{step}");
            assert!(step.contains("](file:///project/src/A.java#L"), "{step}");
            assert!(concept.markdown.contains("Defined in [specs/c.cpt:"), "{}", concept.markdown);
            let same = occurrences(ctx, Position::new(7, 3));
            assert_eq!(same.iter().map(|h| h.range.start.line).collect::<Vec<_>>(), [7, 10]);
            let params = occurrences(ctx, Position::new(8, 10));
            assert_eq!(params.iter().map(|h| h.range.start.line).collect::<Vec<_>>(), [2, 8]);
            let links = links(ctx);
            let text = |link: &DocumentLink| &ctx.text[ctx.offset(link.range.start)..ctx.offset(link.range.end)];
            let got: Vec<(&str, &str)> = links.iter().map(|l| (text(l), l.target.as_str())).collect();
            // The data file; then each step that leads somewhere, whole, with its parameters, and
            // before it the parameter that leads to a column of the table.
            let expected = [
                ("data/a.txt", "/project/data/a.txt"),
                ("Open \"home\" page", "/project/src/A.java"),
                ("<name>", "/project/specs/a.spec"),
                ("Greet <name>", "/project/specs/c.cpt"),
                ("Open \"x\" page", "/project/src/A.java"),
            ];
            assert_eq!(got, expected);
            let buttons = |icon: &str| -> Vec<u32> {
                gutter(ctx).iter().filter(|g| g.icon.as_deref() == Some(icon)).map(|g| g.line).collect()
            };
            assert_eq!(buttons("run"), [0, 6]);
            // The tables: the button to edit them as a grid.
            assert_eq!((buttons("db-table"), buttons("file-text")), (vec![2], vec![9]));
            // A marker only where the line does not tell: the step that is a concept. One
            // on every step of the project's own code said nothing.
            assert_eq!(markers(ctx).iter().map(|m| m.line).collect::<Vec<_>>(), [8]);
            assert_eq!(symbols(ctx).len(), 2);
        });
        with("specs/c.cpt", CPT, |ctx| {
            let lenses = lenses(ctx);
            assert_eq!(lenses.len(), 1);
            assert_eq!(lenses[0].title, "Find usages");
        });
    }
}
