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

/// A table too large for the grid: what it has, and what the grid holds.
fn too_large(columns: usize, rows: usize) -> String {
    let has = if rows > MOST_ROWS { format!("{rows} rows") } else { format!("{columns} columns") };
    format!("This table has {has}: the grid edits at most {MOST_ROWS} rows and {MOST_COLUMNS} columns. Edit it as text.")
}

/// What stops a grid from being a table of Gauge, in words for the user.
pub fn problem(header: &[String], rows: &[Vec<String>]) -> Option<String> {
    if header.is_empty() {
        return Some("A table needs at least one column.".to_owned());
    }
    if header.len() > MOST_COLUMNS || rows.len() > MOST_ROWS {
        return Some(too_large(header.len(), rows.len()));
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

/// A CSV file as a grid, and what the grid cannot keep of it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Csv {
    /// The comment lines (`#…`) before the first record: written back as they are.
    pub leading: String,
    /// Comment lines further down: a grid has no place for them.
    pub comments: usize,
    pub header: Vec<String>,
    pub rows: Vec<Vec<String>>,
    /// The first row (from 1) that had another number of values than the header, with how
    /// many: Gauge refuses the whole file for it. In the grid it is filled or cut to fit.
    pub uneven: Option<(usize, usize)>,
    /// Why Gauge does not read the file at all (a quote out of place, an uneven row).
    pub refused: Option<String>,
}

/// What in the text of a CSV file Gauge's reader stops at: a quote that is not where one may
/// be. With the line it is on, from 1.
pub fn csv_error(text: &str, delimiter: &str) -> Option<String> {
    let delimiter = delimiter.chars().next().unwrap_or(',');
    let mut chars = text.trim_start_matches('\u{feff}').chars().peekable();
    // At the start of a line, of a value; inside quotes; just after the closing quote.
    let (mut line_start, mut value_start, mut quoted, mut closed) = (true, true, false, false);
    let (mut line, mut opened) = (1, 1);
    while let Some(c) = chars.next() {
        if quoted {
            match c {
                '"' if chars.peek() == Some(&'"') => {
                    chars.next();
                }
                '"' => (quoted, closed) = (false, true),
                '\n' => line += 1,
                _ => {}
            }
            continue;
        }
        if line_start && c == '#' {
            while chars.next_if(|c| *c != '\n').is_some() {}
            continue;
        }
        match c {
            '\n' => {
                line += 1;
                (line_start, value_start, closed) = (true, true, false);
            }
            '\r' => {}
            c if c == delimiter => (line_start, value_start, closed) = (false, true, false),
            _ if closed => return Some(format!("line {line}: text after a closing quote")),
            '"' if value_start => (quoted, line_start, value_start, opened) = (true, false, false, line),
            '"' => return Some(format!("line {line}: a quote (\") inside a value that is not quoted")),
            _ => (line_start, value_start) = (false, false),
        }
    }
    quoted.then(|| format!("line {opened}: a quote (\") is not closed"))
}

/// Reads a CSV file as Gauge does (see [`crate::preview::csv_records`]).
pub fn csv_read(text: &str, delimiter: &str) -> Csv {
    let mut records = crate::preview::csv_records(text, delimiter).into_iter();
    let header = records.next().unwrap_or_default();
    let mut uneven = None;
    let rows: Vec<Vec<String>> = records
        .enumerate()
        .map(|(i, mut row)| {
            if row.len() != header.len() && uneven.is_none() {
                uneven = Some((i + 1, row.len()));
            }
            row.resize(header.len(), String::new());
            row
        })
        .collect();
    let body = text.trim_start_matches('\u{feff}');
    let mut leading = String::new();
    let mut lines = body.split_inclusive('\n');
    let mut rest = 0;
    for line in lines.by_ref() {
        if line.starts_with('#') {
            leading.push_str(line);
        } else if !line.trim().is_empty() {
            break;
        }
        rest += line.len();
    }
    if !leading.is_empty() && !leading.ends_with('\n') {
        leading.push('\n');
    }
    let comments = body[rest.min(body.len())..].lines().filter(|l| l.starts_with('#')).count();
    let refused = csv_error(text, delimiter).or_else(|| {
        uneven.map(|(row, values): (usize, usize)| {
            let s = |n: usize| if n == 1 { "" } else { "s" };
            format!("row {row} has {values} value{} for {} column{}", s(values), header.len(), s(header.len()))
        })
    });
    Csv { leading, comments, header, rows, uneven, refused }
}

/// What stops a grid from being a CSV file Gauge reads as a table.
pub fn csv_problem(header: &[String], rows: &[Vec<String>]) -> Option<String> {
    if header.is_empty() {
        return Some("A table needs at least one column.".to_owned());
    }
    if header.len() > MOST_COLUMNS || rows.len() > MOST_ROWS {
        return Some(too_large(header.len(), rows.len()));
    }
    for (i, name) in header.iter().enumerate() {
        if name.trim().is_empty() {
            return Some(format!("Column {} has no name.", i + 1));
        }
        if header[..i].iter().any(|other| other.trim() == name.trim()) {
            return Some(format!("Two columns are named \"{}\".", name.trim()));
        }
    }
    if header.iter().chain(rows.iter().flatten()).any(|c| c.contains(['\n', '\r'])) {
        return Some("A cell is one line of text.".to_owned());
    }
    None
}

/// The records of a CSV file: a value is quoted when it has to be (the delimiter, a quote,
/// a space at an end, a `#` that would make its line a comment).
pub fn csv_write(header: &[String], rows: &[Vec<String>], delimiter: &str) -> String {
    let delimiter = delimiter.chars().next().unwrap_or(',');
    let lone = header.len() == 1;
    let field = |value: &str, first: bool| -> String {
        let quoted = value.contains([delimiter, '"', '\n', '\r'])
            || value != value.trim()
            || (first && value.starts_with('#'))
            || (lone && value.is_empty());
        if quoted { format!("\"{}\"", value.replace('"', "\"\"")) } else { value.to_owned() }
    };
    let mut out = String::new();
    for record in std::iter::once(header).chain(rows.iter().map(Vec::as_slice)) {
        let cells: Vec<String> =
            (0..header.len()).map(|i| field(record.get(i).map_or("", String::as_str), i == 0)).collect();
        out.push_str(&cells.join(&delimiter.to_string()));
        out.push('\n');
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

    #[test]
    fn reads_a_csv_file_as_a_grid() {
        let text = "# users of the shop\nname;words\namy;\"Hello; amy\"\n# later\nbo\nchi;Hi;extra\n";
        let csv = csv_read(text, ";");
        assert_eq!(csv.leading, "# users of the shop\n");
        assert_eq!(csv.comments, 1);
        assert_eq!(csv.header, ["name", "words"]);
        assert_eq!(csv.rows, [["amy", "Hello; amy"], ["bo", ""], ["chi", "Hi"]]);
        assert_eq!(csv.uneven, Some((2, 1)), "the first row that does not fit, and its size");
        assert_eq!(csv.refused.as_deref(), Some("row 2 has 1 value for 2 columns"));
        assert_eq!(csv_read("a,b\n1,2\n", ",").refused, None);
        // What Gauge's reader stops at (checked with `gauge validate`): the whole file is refused.
        let refused = |text: &str| csv_read(text, ",").refused;
        assert_eq!(
            refused("name, \"full, name\" ,age\na,b,c\n").as_deref(),
            Some("line 1: a quote (\") inside a value that is not quoted")
        );
        assert_eq!(refused("a\n\"x\"y\n").as_deref(), Some("line 2: text after a closing quote"));
        assert_eq!(refused("a\n\"x\n").as_deref(), Some("line 2: a quote (\") is not closed"));
        assert_eq!(refused("# it's \"fine\" here\na\n\"x \"\"y\"\"\"\n"), None);
        assert_eq!(csv_read("", ","), Csv::default());
    }

    #[test]
    fn writes_a_grid_as_a_csv_file_gauge_reads_back() {
        let s = |cells: &[&str]| cells.iter().map(|c| (*c).to_owned()).collect::<Vec<_>>();
        let header = s(&["name", "words"]);
        let rows = vec![s(&["amy", "Hello, amy"]), s(&["#bo", "say \"hi\""]), s(&["", " spaced "])];
        let text = csv_write(&header, &rows, ",");
        assert_eq!(text, "name,words\namy,\"Hello, amy\"\n\"#bo\",\"say \"\"hi\"\"\"\n,\" spaced \"\n");
        let back = csv_read(&text, ",");
        assert_eq!((back.header, back.rows, back.uneven), (header.clone(), rows, None));
        // One column: an empty value is still a record, not an empty line.
        let one = csv_write(&s(&["id"]), &[s(&[""]), s(&["#1"])], ",");
        assert_eq!(one, "id\n\"\"\n\"#1\"\n");
        assert_eq!(csv_read(&one, ",").rows, [[""], ["#1"]]);
        // Another delimiter: the comma is an ordinary character.
        assert_eq!(csv_write(&header, &[s(&["a", "x, y; z"])], ";"), "name;words\na;\"x, y; z\"\n");
    }

    #[test]
    fn names_what_is_wrong_with_a_csv_grid() {
        let s = |cells: &[&str]| cells.iter().map(|c| (*c).to_owned()).collect::<Vec<_>>();
        assert_eq!(
            csv_problem(&s(&["a", "b"]), &[s(&["x|y", "2"])]),
            None,
            "a | is an ordinary character in a CSV file"
        );
        assert!(csv_problem(&s(&["a", ""]), &[]).unwrap().contains("Column 2 has no name"));
        assert!(csv_problem(&s(&["a", "a"]), &[]).unwrap().contains("Two columns"));
        assert!(csv_problem(&[], &[]).is_some());
    }
}
