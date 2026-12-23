//! Completion of steps, parameters, tags and data files, and of environment properties.

use super::Ctx;
use crate::gauge::parse::Role;
use crate::gauge::props::{self, Kind};
use crate::gauge::step;
use crate::i18n::tr;
use crate::paths;
use openidea_plugin::providers::{CompletionItem, CompletionKind, CompletionList};
use openidea_plugin::{Position, Range};
use std::collections::BTreeSet;

/// Most steps offered at once: the list is asked again as the user types on.
const MAX_STEPS: usize = 300;
const MAX_FILES: u32 = 200;

/// Where in a step the caret is.
#[derive(Debug, PartialEq, Eq)]
enum Place {
    Text,
    Quoted,
    /// In `<…`: the offset of the `<` in the typed text.
    Angle(usize),
}

fn place(typed: &str) -> Place {
    let mut place = Place::Text;
    let mut escaped = false;
    for (at, ch) in typed.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        match (&place, ch) {
            (_, '\\') => escaped = true,
            (Place::Text, '"') => place = Place::Quoted,
            (Place::Text, '<') => place = Place::Angle(at),
            (Place::Quoted, '"') | (Place::Angle(_), '>') => place = Place::Text,
            _ => {}
        }
    }
    place
}

/// A literal as snippet text.
fn snippet_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        if matches!(ch, '$' | '}' | '\\') {
            out.push('\\');
        }
        out.push(ch);
    }
    out
}

/// The snippet that writes a step given with named parameters (`Say <greeting> to <name>`).
/// Parameters the place already has a value for (`known`) stay dynamic.
pub fn step_snippet(signature: &str, known: &[String]) -> String {
    let parsed = step::parse(signature);
    if parsed.error.is_some() {
        return snippet_text(signature);
    }
    let mut out = String::new();
    let mut number = 0;
    for part in &parsed.parts {
        if !part.is_param() {
            out.push_str(&snippet_text(&part.value));
        } else if known.contains(&part.value) {
            out.push('<');
            out.push_str(&snippet_text(&part.value));
            out.push('>');
        } else {
            number += 1;
            out.push_str(&format!("\"${{{number}:{}}}\"", snippet_text(&part.value)));
        }
    }
    out.trim().to_owned()
}

/// The typed text as words to look for, without the arguments.
fn needles(typed: &str) -> Vec<String> {
    let parsed = step::parse(typed);
    let literal: String = if parsed.error.is_some() {
        typed.to_owned()
    } else {
        parsed.parts.iter().filter(|p| !p.is_param()).map(|p| p.value.as_str()).collect::<Vec<_>>().join(" ")
    };
    literal.split_whitespace().map(str::to_lowercase).collect()
}

/// The word the IDE filters the list by: the identifier characters before the caret.
fn word_before(text: &str) -> &str {
    let start = text
        .char_indices()
        .rev()
        .take_while(|(_, c)| c.is_alphanumeric() || *c == '_')
        .last()
        .map_or(text.len(), |(i, _)| i);
    &text[start..]
}

fn item(label: &str, kind: CompletionKind, replace: Range, order: usize) -> CompletionItem {
    let mut item = CompletionItem::new(label, kind);
    item.replace = Some(replace);
    item.sort_text = Some(format!("{order:05}"));
    item
}

fn steps(ctx: &Ctx, line: usize, typed: &str, replace: Range, word: &str) -> Vec<CompletionItem> {
    let Some(gauge) = ctx.gauge else { return Vec::new() };
    let needles = needles(typed);
    let prefix = typed.trim().to_lowercase();
    let known = ctx.doc.dynamic_names(line).unwrap_or_default();
    let matches = |text: &str| {
        let lower = text.to_lowercase();
        needles.iter().all(|needle| lower.contains(needle.as_str()))
    };
    // (rank, text, detail, documentation, kind)
    let mut found: Vec<(u8, String, String, String, CompletionKind)> = Vec::new();
    for (_, definition) in gauge.defined_steps() {
        if !matches(&definition.text) {
            continue;
        }
        let rank = u8::from(!definition.text.to_lowercase().starts_with(&prefix));
        let place = match (definition.library, definition.origin.is_empty()) {
            (true, true) => {
                tr("Implemented in a library the project depends on", "Cài đặt trong thư viện mà dự án phụ thuộc")
                    .to_owned()
            }
            (true, false) => match &definition.name {
                Some(name) => format!("{name} — {}", definition.origin),
                None => definition.origin.clone(),
            },
            (false, _) => format!("{}:{}", definition.file, definition.line + 1),
        };
        let (detail, kind) = if definition.library {
            (tr("Library", "Thư viện").to_owned(), CompletionKind::Method)
        } else if definition.concept {
            (tr("Concept", "Concept").to_owned(), CompletionKind::Function)
        } else {
            (
                definition.name.clone().unwrap_or_else(|| paths::name(&definition.file).to_owned()),
                CompletionKind::Method,
            )
        };
        found.push((rank, definition.text, detail, place, kind));
    }
    // The step being written is in the catalog as a step that is used: not an offer.
    let own = ctx.doc.step_at(line).filter(|s| s.is_valid()).map(|s| s.value());
    for (value, text) in gauge.undefined_steps() {
        if matches(&text) && own.as_deref() != Some(value.as_str()) {
            let detail = tr("Not implemented yet", "Chưa có cài đặt").to_owned();
            found.push((2, text, detail, String::new(), CompletionKind::Text));
        }
    }
    found.sort_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)));
    found.dedup_by(|a, b| a.1 == b.1);
    found.truncate(MAX_STEPS);
    let items = found.into_iter().enumerate().map(|(order, (_, text, detail, place, kind))| {
        let mut item = item(&text, kind, replace, order);
        item.insert_text = step_snippet(&text, &known);
        item.snippet = true;
        item.detail = Some(detail);
        item.documentation = (!place.is_empty()).then_some(place);
        // The IDE keeps the items its filter word is found in; the list was matched against
        // the whole step already.
        item.filter_text = Some(format!("{word} {text}"));
        item
    });
    items.collect()
}

/// Data files of the project as a specification names them.
fn files(ctx: &Ctx, extensions: &str, partial: &str, replace: Range, close: &str) -> Vec<CompletionItem> {
    let (Some(gauge), Some(host)) = (ctx.gauge, ctx.host.as_ref()) else { return Vec::new() };
    let pattern = paths::join(&gauge.prefix, &format!("**/*.{extensions}"));
    let found = host.find_files(&pattern, MAX_FILES).unwrap_or_default();
    let partial = partial.trim().to_lowercase();
    let mut names: Vec<String> = found
        .iter()
        .filter_map(|file| gauge.relative(&paths::normalize(file)).map(str::to_owned))
        .filter_map(|rel| paths::relative(&gauge.config.data_dir, &rel).map(str::to_owned))
        .filter(|name| name.to_lowercase().contains(&partial))
        .collect();
    names.sort();
    let items = names.iter().enumerate().map(|(order, name)| {
        let mut item = item(name, CompletionKind::File, replace, order);
        item.insert_text = format!("{name}{close}");
        item.filter_text = Some(format!("{} {name}", word_before(&partial)));
        item
    });
    items.collect()
}

fn parameters(ctx: &Ctx, line: usize, inner: &str, replace: Range, close: &str) -> Vec<CompletionItem> {
    let mut out = Vec::new();
    let names = ctx.doc.dynamic_names(line).unwrap_or_default();
    let mut seen = BTreeSet::new();
    for name in names.iter().filter(|n| !n.is_empty() && seen.insert(n.as_str())) {
        let mut item = item(name, CompletionKind::Variable, replace, out.len());
        item.insert_text = format!("{name}{close}");
        item.detail = Some(tr("Dynamic parameter", "Tham số động").to_owned());
        out.push(item);
    }
    for (prefix, detail) in [
        ("file:", tr("Text of a file as the argument", "Nội dung một file làm tham số")),
        ("table:", tr("A CSV file as a table argument", "Một file CSV làm tham số bảng")),
    ] {
        if prefix.starts_with(&inner.to_lowercase()) || inner.is_empty() {
            let mut item = item(prefix, CompletionKind::Keyword, replace, out.len());
            item.detail = Some(detail.to_owned());
            out.push(item);
        }
    }
    out
}

fn tags(ctx: &Ctx, typed: &str, replace: Range) -> Vec<CompletionItem> {
    let Some(gauge) = ctx.gauge else { return Vec::new() };
    let present: BTreeSet<&str> = typed.split(',').map(str::trim).collect();
    // Every tag of a project of ordinary size; of one with a tag for each scenario (they
    // are a million then), those that start with what is typed.
    let partial = typed.rsplit(',').next().unwrap_or_default().trim();
    let tags = if gauge.tag_names().nth(TAGS_OFFERED).is_none() {
        gauge.tags()
    } else {
        gauge.tags_starting(partial, TAGS_OFFERED)
    };
    let offered = tags.iter().filter(|tag| !present.contains(tag.as_str()));
    offered.enumerate().map(|(order, tag)| item(tag, CompletionKind::Constant, replace, order)).collect()
}

/// How many tags one list offers.
const TAGS_OFFERED: usize = 500;

/// What can be written at `at`.
pub fn complete(ctx: &Ctx, at: Position) -> CompletionList {
    let line = at.line as usize;
    let span = ctx.index.line_span(line);
    let caret = ctx.offset(at).clamp(span.start, span.end);
    let before = &ctx.text[span.start..caret];
    let lead = span.start + (before.len() - before.trim_start().len());
    let trimmed = before.trim_start();
    let to = |offset: usize| ctx.range(offset..caret);
    let role = ctx.doc.token_at(line).map(|(token, role)| (token.line, role));
    let next_is = |ch: char| ctx.text[caret..span.end].starts_with(ch);

    let lower = trimmed.to_lowercase();
    if let Some(rest) = lower.strip_prefix("tags:").map(|_| &trimmed[5..]) {
        let partial = rest.rsplit(',').next().unwrap_or_default().trim_start();
        let items = tags(ctx, rest, to(caret - partial.len()));
        return CompletionList { incomplete: items.len() >= TAGS_OFFERED, items };
    }
    if matches!(role, Some((first, Role::Tags)) if first < line) {
        let partial = trimmed.rsplit(',').next().unwrap_or_default().trim_start();
        let items = tags(ctx, trimmed, to(caret - partial.len()));
        return CompletionList { incomplete: items.len() >= TAGS_OFFERED, items };
    }
    if lower.starts_with("table:") {
        let partial = trimmed[6..].trim_start();
        return CompletionList { items: files(ctx, "csv", partial, to(caret - partial.len()), ""), incomplete: false };
    }

    let continued = matches!(role, Some((first, Role::Step)) if first < line);
    let (typed, start) = if let Some(rest) = trimmed.strip_prefix('*') {
        (rest.trim_start(), lead + 1 + (rest.len() - rest.trim_start().len()))
    } else if continued {
        (trimmed, lead)
    } else {
        return CompletionList::default();
    };
    match place(typed) {
        Place::Quoted => CompletionList::default(),
        Place::Angle(open) => {
            let inner = &typed[open + 1..];
            let close = if next_is('>') { "" } else { ">" };
            let inner_start = start + open + 1;
            let lower = inner.to_lowercase();
            let items = if lower.starts_with("file:") {
                let partial = &inner[5..];
                files(ctx, "{txt,json,xml,yaml,yml,html,sql,csv,md}", partial, to(caret - partial.len()), close)
            } else if lower.starts_with("table:") {
                let partial = &inner[6..];
                files(ctx, "csv", partial, to(caret - partial.len()), close)
            } else {
                parameters(ctx, line, inner, to(inner_start), close)
            };
            CompletionList { items, incomplete: false }
        }
        Place::Text if continued && !trimmed.starts_with('*') => CompletionList::default(),
        Place::Text => {
            // The whole step is replaced, to the end of its line.
            let end = span.start + ctx.text[span.clone()].trim_end().len();
            let replace = ctx.range(start..end.max(caret));
            CompletionList { items: steps(ctx, line, typed, replace, word_before(typed)), incomplete: true }
        }
    }
}

/// Keys and values of an environment's `.properties` file.
pub fn properties(text: &str, at: Position) -> Vec<CompletionItem> {
    let index = crate::gauge::text::LineIndex::new(text);
    let line = at.line as usize;
    let span = index.line_span(line);
    let caret = index.offset(at).clamp(span.start, span.end);
    let before = &text[span.start..caret];
    if before.trim_start().starts_with(['#', '!']) {
        return Vec::new();
    }
    let vietnamese = tr("", "vi") == "vi";
    let doc = |known: &props::Known| {
        let text = if vietnamese { known.doc_vi } else { known.doc };
        let note = if known.experimental { tr("Experimental. ", "Thử nghiệm. ") } else { "" };
        match known.default {
            "" => format!("{note}{text}"),
            default => format!("{note}{text}\n\n{}: `{default}`", tr("Default", "Mặc định")),
        }
    };
    match before.split_once('=') {
        Some((key, value)) => {
            let Some(known) = props::known_property(key.trim()) else { return Vec::new() };
            let choices: &[&str] = match known.kind {
                Kind::Boolean => &["true", "false"],
                Kind::Choice(choices) => choices,
                _ => return Vec::new(),
            };
            let partial = value.trim_start();
            let replace = index.range(caret - partial.len()..span.end);
            choices
                .iter()
                .enumerate()
                .map(|(order, choice)| item(choice, CompletionKind::Value, replace, order))
                .collect()
        }
        None => {
            let present: BTreeSet<String> = props::parse(text).into_iter().map(|p| p.key).collect();
            let partial = before.trim_start();
            let replace = index.range(caret - partial.len()..span.end);
            let offered = props::KNOWN.iter().filter(|k| !present.contains(k.key) || k.key.starts_with(partial));
            let items = offered.enumerate().map(|(order, known)| {
                let mut item = item(known.key, CompletionKind::Property, replace, order);
                item.insert_text = format!("{} = {}", known.key, known.default);
                item.detail =
                    Some(if known.experimental { tr("experimental", "thử nghiệm") } else { "Gauge" }.to_owned());
                item.documentation = Some(doc(known));
                item
            });
            items.collect()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::Workspace;
    use openidea_plugin::mock::MockHost;
    use std::time::Duration;

    fn complete_at(files: &[(&str, &str)], path: &str, text: &str) -> CompletionList {
        let host = MockHost::install();
        host.add_file("manifest.json", "{\"Language\": \"java\"}");
        for (file, content) in files {
            host.add_file(file, content);
        }
        let caret = text.find('^').unwrap();
        let text = text.replacen('^', "", 1);
        let mut workspace = Workspace::default();
        let mut cache = None;
        let path = format!("/project/{path}");
        let ctx = Ctx::open(&mut workspace, &mut cache, &path, Some(1), &text, Duration::from_secs(5)).unwrap();
        complete(&ctx, ctx.index.position(caret))
    }

    const JAVA: &str = "class A {\n @Step(\"Open <page> page\") void open(String p) {}\n @Step(\"Close the browser\") void close() {}\n}";

    #[test]
    fn offers_steps_matching_what_was_typed() {
        let files = [("src/A.java", JAVA), ("specs/b.spec", "# B\n## b\n* Wait a bit\n")];
        let list = complete_at(&files, "specs/a.spec", "# S\n## A\n* open pa^\n");
        assert!(list.incomplete);
        assert_eq!(list.items.len(), 1);
        let item = &list.items[0];
        assert_eq!(item.label, "Open <page> page");
        assert_eq!(item.insert_text, "Open \"${1:page}\" page");
        assert!(item.snippet);
        assert_eq!(item.filter_text.as_deref(), Some("pa Open <page> page"));
        let replace = item.replace.unwrap();
        assert_eq!((replace.start.line, replace.start.character, replace.end.character), (2, 2, 9));

        let all = complete_at(&files, "specs/a.spec", "# S\n## A\n* ^\n");
        let labels: Vec<&str> = all.items.iter().map(|i| i.label.as_str()).collect();
        // (A step another specification uses and nobody implements is not offered: the
        // steps of the specifications are not read when a project is opened.)
        assert_eq!(labels, ["Close the browser", "Open <page> page"]);
    }

    #[test]
    fn offers_parameters_tags_and_files() {
        let files = [("specs/b.spec", "# B\ntags: smoke, slow\n## b\n* x\n"), ("data/users.csv", "a,b\n")];
        let spec = "# S\n\n   |name|age|\n   |----|---|\n   |a   |1  |\n\n## A\n* Greet <^\n";
        let list = complete_at(&files, "specs/a.spec", spec);
        let labels: Vec<&str> = list.items.iter().map(|i| i.label.as_str()).collect();
        assert_eq!(labels, ["name", "age", "file:", "table:"]);
        assert_eq!(list.items[0].insert_text, "name>");

        let list = complete_at(&files, "specs/a.spec", "# S\ntags: smoke, s^\n");
        let labels: Vec<&str> = list.items.iter().map(|i| i.label.as_str()).collect();
        assert_eq!(labels, ["slow"]);

        let list = complete_at(&files, "specs/a.spec", "# S\ntable: ^\n");
        let labels: Vec<&str> = list.items.iter().map(|i| i.label.as_str()).collect();
        assert_eq!(labels, ["data/users.csv"]);

        assert!(complete_at(&files, "specs/a.spec", "# S\n## A\n* Say \"he^\n").items.is_empty());
    }

    #[test]
    fn keeps_concept_parameters_dynamic() {
        assert_eq!(step_snippet("Say <greeting> to <name>", &["name".to_owned()]), "Say \"${1:greeting}\" to <name>");
        assert_eq!(step_snippet("Cost $5 {x}", &[]), "Cost \\$5 {x\\}");
    }

    #[test]
    fn completes_properties() {
        let _host = MockHost::install();
        let keys = properties("gauge_sp", Position::new(0, 8));
        assert!(keys.iter().any(|i| i.label == "gauge_specs_dir" && i.insert_text == "gauge_specs_dir = specs"));
        let values = properties("allow_multiline_step = ", Position::new(0, 23));
        let labels: Vec<&str> = values.iter().map(|i| i.label.as_str()).collect();
        assert_eq!(labels, ["true", "false"]);
    }
}
