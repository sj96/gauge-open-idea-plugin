//! Formatting of specification and concept files, compatible with `gauge format`.
//!
//! The output matches Gauge's formatter for everything Gauge formats well. Where Gauge's own
//! output would lose text (a `"""` block, an escaped `|` in a cell, lines it ignores) the source
//! is kept as written instead.

use super::parse::{Document, Role, Severity, Token};
use super::text::LineIndex;
use std::collections::HashSet;
use std::ops::Range;

/// Spaces Gauge puts in front of every table row.
const TABLE_INDENT: &str = "   ";

#[derive(Clone, Copy, Debug, Default)]
pub struct FormatOptions {
    /// Gauge's `format.skipEmptyLineInsertions` setting: no blank line around tags and before
    /// the table of a step.
    pub skip_empty_line_insertions: bool,
}

/// The formatted text, or `None` when the file has errors: like Gauge, such a file is left alone.
pub fn format(doc: &Document, text: &str, options: FormatOptions) -> Option<String> {
    if doc.issues.iter().any(|i| i.severity == Severity::Error) {
        return None;
    }
    let index = LineIndex::new(text);
    let source_line = |line: usize| index.line_text(line).trim_end();
    let insert_blank = !options.skip_empty_line_insertions;
    let inline_tables: HashSet<usize> = doc.steps().iter().filter_map(|s| s.table.as_ref().map(|t| t.id)).collect();
    let mut out = String::new();
    let mut at = 0;
    while at < doc.tokens.len() {
        let token = &doc.tokens[at];
        let mut next = at + 1;
        match doc.roles[at] {
            Role::SpecHeading | Role::ConceptHeading => {
                out.push_str("# ");
                out.push_str(text[token.text.clone()].trim());
                out.push('\n');
            }
            Role::ScenarioHeading => {
                out.push_str("## ");
                out.push_str(text[token.text.clone()].trim());
                out.push('\n');
            }
            Role::Tags => {
                while doc.roles.get(next) == Some(&Role::Tags) {
                    next += 1;
                }
                if insert_blank && !out.ends_with("\n\n") {
                    out.push('\n');
                }
                out.push_str("tags: ");
                let lines = &doc.tokens[at..next];
                for (i, line) in lines.iter().enumerate() {
                    let last_line = i + 1 == lines.len();
                    for (j, tag) in line.tags.iter().enumerate() {
                        out.push_str(&tag.name);
                        if !last_line || j + 1 != line.tags.len() {
                            out.push_str(", ");
                        }
                    }
                    out.push('\n');
                    if !last_line {
                        out.push_str("      ");
                    }
                }
                if insert_blank && doc.tokens.get(next).is_some_and(|t| !t.blank) {
                    out.push('\n');
                }
            }
            Role::TableHeader(id) => {
                while matches!(doc.roles.get(next), Some(Role::TableSeparator(t) | Role::TableRow(t)) if *t == id) {
                    next += 1;
                }
                if inline_tables.contains(&id) && insert_blank {
                    out.push('\n');
                }
                let rows: Vec<&Token> = (at + 1..next)
                    .filter(|&i| matches!(doc.roles[i], Role::TableRow(_)))
                    .map(|i| &doc.tokens[i])
                    .collect();
                table(token, &rows, text, &mut out);
            }
            Role::DataTable => {
                out.push_str(&token.value);
                out.push('\n');
            }
            Role::TearDown => {
                out.push_str(&token.value);
                out.push('\n');
            }
            Role::Blank => out.push('\n'),
            Role::Step => {
                out.push_str("* ");
                out.push_str(text[token.text.clone()].trim());
                out.push('\n');
                // What follows the first line belongs to the step as written: the lines of a
                // multiline step and the `"""` block.
                for line in token.line + 1..=token.end_line {
                    out.push_str(source_line(line));
                    out.push('\n');
                }
                // Blank lines after a step collapse into one, unless its table follows.
                let gap_end = doc.tokens.get(next).map_or(index.content_lines(), |t| t.line);
                let table_follows =
                    matches!(doc.roles.get(next), Some(Role::TableHeader(id)) if inline_tables.contains(id));
                if gap_end > token.end_line + 1 && !table_follows {
                    out.push('\n');
                }
            }
            // A separator or a row only gets here detached from its header; keep it as written.
            Role::Comment | Role::TableSeparator(_) | Role::TableRow(_) => {
                for line in token.line..=token.end_line {
                    out.push_str(source_line(line));
                    out.push('\n');
                }
            }
        }
        at = next;
    }
    if text.contains("\r\n") {
        out = out.replace('\n', "\r\n");
    }
    Some(out)
}

/// One table the way Gauge lays it out: every column as wide as its widest cell.
fn table(header: &Token, rows: &[&Token], text: &str, out: &mut String) {
    let cell = |token: &Token, column: usize| token.cells.get(column).map_or("", |c| &text[c.span.clone()]);
    let columns = rows.iter().map(|r| r.cells.len()).chain([header.cells.len()]).max().unwrap_or(0);
    let widths: Vec<usize> = (0..columns)
        .map(|column| {
            // Gauge measures a header in bytes and the cells below it in characters.
            let cells = rows.iter().map(|row| cell(row, column).chars().count());
            cells.chain([cell(header, column).len()]).max().unwrap_or(0)
        })
        .collect();
    let mut row = |cells: &mut dyn FnMut(usize) -> String| {
        out.push_str(TABLE_INDENT);
        out.push('|');
        for (column, width) in widths.iter().enumerate() {
            let value = cells(column);
            out.push_str(&value);
            out.extend(std::iter::repeat_n(' ', width.saturating_sub(value.chars().count())));
            out.push('|');
        }
        out.push('\n');
    };
    row(&mut |column| cell(header, column).to_owned());
    row(&mut |column| "-".repeat(widths[column]));
    for line in rows {
        row(&mut |column| cell(line, column).to_owned());
    }
}

/// The smallest replacement of whole lines that turns `old` into `new`: the byte range of `old`
/// to replace and its new text. `None` when the texts are equal.
pub fn difference(old: &str, new: &str) -> Option<(Range<usize>, String)> {
    if old == new {
        return None;
    }
    let old_lines: Vec<&str> = old.split_inclusive('\n').collect();
    let new_lines: Vec<&str> = new.split_inclusive('\n').collect();
    let prefix = old_lines.iter().zip(&new_lines).take_while(|(a, b)| a == b).count();
    let limit = old_lines.len().min(new_lines.len()) - prefix;
    let suffix = old_lines.iter().rev().zip(new_lines.iter().rev()).take(limit).take_while(|(a, b)| a == b).count();
    let start: usize = old_lines[..prefix].iter().map(|l| l.len()).sum();
    let end: usize = old.len() - old_lines[old_lines.len() - suffix..].iter().map(|l| l.len()).sum::<usize>();
    let replacement: String = new_lines[prefix..new_lines.len() - suffix].concat();
    Some((start..end, replacement))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gauge::parse::{FileKind, NoFiles, Options};

    fn spec(text: &str) -> Option<String> {
        let doc = Document::parse(FileKind::Spec, text, Options::default(), &NoFiles);
        format(&doc, text, FormatOptions::default())
    }

    fn compact(text: &str) -> Option<String> {
        let doc = Document::parse(FileKind::Spec, text, Options::default(), &NoFiles);
        format(&doc, text, FormatOptions { skip_empty_line_insertions: true })
    }

    #[test]
    fn headings_steps_and_comments() {
        let text = "#   Search  \n\nSome notes   \n  indented note\n##Find   \n*   Search for \"a  b\"   \n*Next <x>\n";
        // `<x>` cannot be resolved: an error, so nothing is formatted.
        assert_eq!(spec(text), None);
        let text = "#   Search  \n\nSome notes   \n  indented note\n##Find   \n*   Search for \"a  b\"   \n*Next\n";
        assert_eq!(
            spec(text).unwrap(),
            "# Search\n\nSome notes\n  indented note\n## Find\n* Search for \"a  b\"\n* Next\n"
        );
    }

    #[test]
    fn underlined_headings_become_hash_headings() {
        assert_eq!(spec("Search\n===\nFind\n---\n* s").unwrap(), "# Search\n## Find\n* s\n");
    }

    #[test]
    fn tags_get_blank_lines_around() {
        let text = "# A\ntags: a,b ,\n c\n## S\ntags:x\n* s\n";
        assert_eq!(spec(text).unwrap(), "# A\n\ntags: a, b, \n      c\n\n## S\n\ntags: x\n\n* s\n");
        assert_eq!(compact(text).unwrap(), "# A\ntags: a, b, \n      c\n## S\ntags: x\n* s\n");
        // Blank lines that are already there are not doubled.
        let text = "# A\n\ntags: a\n\n## S\n* s\n";
        assert_eq!(spec(text).unwrap(), text);
    }

    #[test]
    fn tables() {
        let text = "# A\n|id|name|\n|1|alice|\n|22|<id>|\n## S\n* Add\n|tên|x|\n|--|--|\n|a \\| b|😀😀|\n* Next\n";
        assert_eq!(
            spec(text).unwrap(),
            "# A\n   |id|name |\n   |--|-----|\n   |1 |alice|\n   |22|<id> |\n## S\n* Add\n\n   |tên   |x |\n   |------|--|\n   \
             |a \\| b|😀😀|\n* Next\n"
        );
        // Without blank-line insertion the table follows its step directly.
        assert!(compact(text).unwrap().contains("* Add\n   |tên   |x |\n"));
        // A blank line between a step and its table is the one Gauge writes anyway.
        let text = "# A\n## S\n* Add\n\n\n|a|\n|1|\n\n* Next\n";
        assert_eq!(spec(text).unwrap(), "# A\n## S\n* Add\n\n   |a|\n   |-|\n   |1|\n\n* Next\n");
        assert_eq!(compact(text).unwrap(), "# A\n## S\n* Add\n   |a|\n   |-|\n   |1|\n\n* Next\n");
    }

    #[test]
    fn ragged_tables_keep_every_cell() {
        let text = "# A\n|a|b|\n|1|\n|1|2|3|\n## S\n* s\n";
        assert_eq!(spec(text).unwrap(), "# A\n   |a|b| |\n   |-|-|-|\n   |1| | |\n   |1|2|3|\n## S\n* s\n");
    }

    #[test]
    fn blank_lines_after_steps_collapse() {
        let text = "# A\n## S\n* one\n\n\n\n* two\n\n\n";
        assert_eq!(spec(text).unwrap(), "# A\n## S\n* one\n\n* two\n\n");
        // Elsewhere they are kept.
        let text = "# A\n\n\n## S\n* one\n";
        assert_eq!(spec(text).unwrap(), text);
    }

    #[test]
    fn blocks_teardown_and_data_table_reference() {
        let text = "# A\nTable :  data.csv\n## S\n*  Write\n\"\"\"\n  keep  this\n\n\"\"\"\n____\n* done\n";
        assert_eq!(
            spec(text).unwrap(),
            "# A\ntable: data.csv\n## S\n* Write\n\"\"\"\n  keep  this\n\n\"\"\"\n____\n* done\n"
        );
    }

    #[test]
    fn multiline_steps_keep_their_lines() {
        let text = "# A\n## S\n*  first\n   second  \n* next\n";
        let doc = Document::parse(FileKind::Spec, text, Options { multiline_steps: true }, &NoFiles);
        assert_eq!(format(&doc, text, FormatOptions::default()).unwrap(), "# A\n## S\n* first\n   second\n* next\n");
    }

    #[test]
    fn concept_files() {
        let text = "#  Login as <user>  \n*  Type <user>\n|k|v|\n|a|<user>|\n\nLogout\n======\n* Leave\n";
        let doc = Document::parse(FileKind::Concept, text, Options::default(), &NoFiles);
        assert_eq!(
            format(&doc, text, FormatOptions::default()).unwrap(),
            "# Login as <user>\n* Type <user>\n\n   |k|v     |\n   |-|------|\n   |a|<user>|\n\n# Logout\n* Leave\n"
        );
    }

    #[test]
    fn line_endings_and_missing_final_newline() {
        assert_eq!(spec("# A\r\n##  S\r\n* s").unwrap(), "# A\r\n## S\r\n* s\r\n");
    }

    #[test]
    fn formatting_is_stable() {
        let text = "# A\ntags: a\n|id|\n|1|\n* ctx\n## S\ntags: b\n* Add\n|x|\n|1|\n\n___\n* bye\n";
        let once = spec(text).unwrap();
        assert_eq!(spec(&once).unwrap(), once);
        let once = compact(text).unwrap();
        assert_eq!(compact(&once).unwrap(), once);
    }

    #[test]
    fn smallest_difference() {
        assert_eq!(difference("a\nb\nc\n", "a\nb\nc\n"), None);
        assert_eq!(difference("a\nb\nc\n", "a\nB\nc\n"), Some((2..4, "B\n".into())));
        assert_eq!(difference("a\nb\n", "a\nb\nc\n"), Some((4..4, "c\n".into())));
        assert_eq!(difference("a\nb\nc\n", "a\nc\n"), Some((2..4, String::new())));
        assert_eq!(difference("a\na\na\n", "a\na\n"), Some((4..6, String::new())));
        assert_eq!(difference("x", "x\n"), Some((0..1, "x\n".into())));
        assert_eq!(difference("", "a\n"), Some((0..0, "a\n".into())));
    }
}
