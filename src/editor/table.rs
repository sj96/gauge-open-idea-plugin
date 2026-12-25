//! A table of a specification or a concept as a grid: read for the Edit Table dialog, and
//! written back the way `gauge format` lays a table out.

use crate::gauge::parse::Document;

/// The cells of a table and the lines it is written on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Grid {
    /// 0-based, inclusive.
    pub start: usize,
    pub end: usize,
    pub header: Vec<String>,
    pub rows: Vec<Vec<String>>,
}

/// No more than this is edited as a grid: the page draws an input for every cell.
pub const MOST_ROWS: usize = 2000;
pub const MOST_COLUMNS: usize = 50;

/// Every table of the file.
pub fn all(doc: &Document) -> Vec<Grid> {
    doc.tables()
        .into_iter()
        .map(|table| {
            let columns = table.rows.iter().map(|r| r.cells.len()).chain([table.headers.len()]).max().unwrap_or(0);
            let line = |cells: &[crate::gauge::parse::Cell]| -> Vec<String> {
                (0..columns).map(|i| cells.get(i).map_or_else(String::new, |c| c.value.clone())).collect()
            };
            Grid {
                start: table.line,
                end: table.end_line(),
                header: line(&table.headers),
                rows: table.rows.iter().map(|r| line(&r.cells)).collect(),
            }
        })
        .collect()
}

/// The table `line` is in.
pub fn at(doc: &Document, line: usize) -> Option<Grid> {
    all(doc).into_iter().find(|g| g.start <= line && line <= g.end)
}

/// What stops a grid from being a table of Gauge, in words for the user.
pub fn problem(header: &[String], rows: &[Vec<String>]) -> Option<String> {
    if header.is_empty() {
        return Some("A table needs at least one column.".to_owned());
    }
    if header.len() > MOST_COLUMNS || rows.len() > MOST_ROWS {
        return Some(format!("A table of at most {MOST_COLUMNS} columns and {MOST_ROWS} rows is edited here."));
    }
    for (i, name) in header.iter().enumerate() {
        if name.trim().is_empty() {
            return Some(format!("Column {} has no name.", i + 1));
        }
        if header[..i].iter().any(|other| other.trim() == name.trim()) {
            return Some(format!("Two columns are named \"{}\".", name.trim()));
        }
    }
    let cells = header.iter().chain(rows.iter().flatten());
    if cells.clone().any(|c| c.contains('|')) {
        return Some("A cell cannot contain the character |.".to_owned());
    }
    if cells.clone().any(|c| c.contains(['\n', '\r'])) {
        return Some("A cell is one line of text.".to_owned());
    }
    None
}

/// The lines of the table, each ending in a new line: indented and with every column as wide
/// as its widest cell, as `gauge format` writes it.
pub fn write(header: &[String], rows: &[Vec<String>]) -> String {
    let cell = |row: &[String], column: usize| row.get(column).map_or("", |c| c.trim()).to_owned();
    let widths: Vec<usize> = (0..header.len())
        .map(|column| {
            // Gauge measures a header in bytes and the cells below it in characters.
            let cells = rows.iter().map(|row| cell(row, column).chars().count());
            cells.chain([cell(header, column).len()]).max().unwrap_or(0)
        })
        .collect();
    let mut out = String::new();
    let mut line = |cells: &dyn Fn(usize) -> String| {
        out.push_str("   |");
        for (column, width) in widths.iter().enumerate() {
            let value = cells(column);
            out.push_str(&value);
            out.extend(std::iter::repeat_n(' ', width.saturating_sub(value.chars().count())));
            out.push('|');
        }
        out.push('\n');
    };
    line(&|column| cell(header, column));
    line(&|column| "-".repeat(widths[column]));
    for row in rows {
        line(&|column| cell(row, column));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gauge::format::{self, FormatOptions};
    use crate::gauge::parse::{FileKind, NoFiles};

    const SPEC: &str = "# Shop\n\n|name|words|\n|-|-|\n|amy|Hello, amy|\n|bo||\n\n## Greets\n* Sign in as <name>\n* Check\n   |a|\n   |-|\n   |1|\n";

    fn parsed(text: &str) -> Document {
        Document::parse(FileKind::Spec, text, Default::default(), &NoFiles)
    }

    #[test]
    fn reads_the_table_of_a_line() {
        let doc = parsed(SPEC);
        assert_eq!(all(&doc).len(), 2);
        let grid = at(&doc, 4).unwrap();
        assert_eq!((grid.start, grid.end), (2, 5));
        assert_eq!(grid.header, ["name", "words"]);
        assert_eq!(grid.rows, [vec!["amy".to_owned(), "Hello, amy".to_owned()], vec!["bo".to_owned(), String::new()]]);
        // The table of a step, and a line outside every table.
        assert_eq!(at(&doc, 10).unwrap().header, ["a"]);
        assert_eq!(at(&doc, 7), None);
    }

    /// What the dialog writes is what `gauge format` would write for the same cells.
    #[test]
    fn writes_a_table_as_the_formatter_does() {
        let doc = parsed(SPEC);
        let grid = at(&doc, 2).unwrap();
        let written = write(&grid.header, &grid.rows);
        let formatted = format::format(&doc, SPEC, FormatOptions::default()).unwrap();
        assert!(formatted.contains(&written), "{written}\n{formatted}");
        assert_eq!(written, "   |name|words     |\n   |----|----------|\n   |amy |Hello, amy|\n   |bo  |          |\n");
        // Vietnamese: a header is measured in bytes, as Gauge does.
        let header = vec!["tên".to_owned()];
        let rows = vec![vec!["Ánh".to_owned()]];
        let text = format!("# S\n\n{}\n## A\n* Sign in\n", write(&header, &rows));
        assert_eq!(format::format(&parsed(&text), &text, FormatOptions::default()).unwrap(), text);
    }

    #[test]
    fn names_what_is_wrong_with_a_grid() {
        let row = |cells: &[&str]| cells.iter().map(|c| (*c).to_owned()).collect::<Vec<_>>();
        assert_eq!(problem(&row(&["a", "b"]), &[row(&["1", ""])]), None);
        assert!(problem(&[], &[]).unwrap().contains("at least one column"));
        assert!(problem(&row(&["a", " "]), &[]).unwrap().contains("Column 2"));
        assert!(problem(&row(&["a", "a "]), &[]).unwrap().contains("Two columns"));
        assert!(problem(&row(&["a"]), &[row(&["x|y"])]).unwrap().contains('|'));
        assert!(problem(&row(&["a"]), &[row(&["x\ny"])]).unwrap().contains("one line"));
    }
}
