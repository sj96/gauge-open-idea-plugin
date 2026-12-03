//! Line table over a document: byte offsets of line starts and conversions between byte
//! offsets and editor positions (0-based line, UTF-16 column).

use openidea_plugin::{Position, Range};

pub struct LineIndex<'a> {
    text: &'a str,
    starts: Vec<usize>,
}

impl<'a> LineIndex<'a> {
    pub fn new(text: &'a str) -> Self {
        let mut starts = vec![0];
        starts.extend(text.bytes().enumerate().filter(|(_, b)| *b == b'\n').map(|(i, _)| i + 1));
        Self { text, starts }
    }

    pub fn text(&self) -> &'a str {
        self.text
    }

    /// Number of editor lines; a trailing newline starts one more (empty) line.
    pub fn line_count(&self) -> usize {
        self.starts.len()
    }

    /// Number of lines a line scanner yields: the empty line after a final newline is not one.
    pub fn content_lines(&self) -> usize {
        match self.starts.last() {
            Some(&last) if last == self.text.len() => self.starts.len() - 1,
            _ => self.starts.len(),
        }
    }

    /// Byte range of a line without its terminator (`\n` or `\r\n`).
    pub fn line_span(&self, line: usize) -> std::ops::Range<usize> {
        let line = line.min(self.starts.len() - 1);
        let start = self.starts[line];
        let mut end = if line + 1 < self.starts.len() { self.starts[line + 1] - 1 } else { self.text.len() };
        if end > start && self.text.as_bytes()[end - 1] == b'\r' {
            end -= 1;
        }
        start..end
    }

    pub fn line_text(&self, line: usize) -> &'a str {
        &self.text[self.line_span(line)]
    }

    /// The line containing `offset` (clamped to the text).
    pub fn line_of(&self, offset: usize) -> usize {
        let offset = offset.min(self.text.len());
        match self.starts.binary_search(&offset) {
            Ok(line) => line,
            Err(next) => next - 1,
        }
    }

    pub fn position(&self, offset: usize) -> Position {
        let mut offset = offset.min(self.text.len());
        while !self.text.is_char_boundary(offset) {
            offset -= 1;
        }
        let line = self.line_of(offset);
        let column: usize = self.text[self.starts[line]..offset].chars().map(char::len_utf16).sum();
        Position::new(line as u32, column as u32)
    }

    /// Byte offset of a position; a column past the end of its line is the end of that line.
    pub fn offset(&self, position: Position) -> usize {
        if position.line as usize >= self.starts.len() {
            return self.text.len();
        }
        let span = self.line_span(position.line as usize);
        let mut column = 0u32;
        for (i, ch) in self.text[span.clone()].char_indices() {
            if column >= position.character {
                return span.start + i;
            }
            column += ch.len_utf16() as u32;
        }
        span.end
    }

    pub fn range(&self, span: std::ops::Range<usize>) -> Range {
        Range::new(self.position(span.start), self.position(span.end))
    }

    /// The whole line as a range (without the terminator).
    pub fn line_range(&self, line: usize) -> Range {
        self.range(self.line_span(line))
    }
}

/// Length of `text` in UTF-16 code units.
pub fn utf16_len(text: &str) -> u32 {
    text.chars().map(|c| c.len_utf16() as u32).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_and_positions() {
        let text = "# Spec\r\n* séance 😀 \"x\"\n\n";
        let index = LineIndex::new(text);
        assert_eq!(index.line_count(), 4);
        assert_eq!(index.content_lines(), 3);
        assert_eq!(index.line_text(0), "# Spec");
        assert_eq!(index.line_text(1), "* séance 😀 \"x\"");
        assert_eq!(index.line_text(2), "");
        let quote = text.find('"').unwrap();
        // "* séance " is 9 UTF-16 units, the emoji 2, the space 1.
        assert_eq!(index.position(quote), Position::new(1, 12));
        assert_eq!(index.offset(Position::new(1, 12)), quote);
        assert_eq!(index.offset(Position::new(1, 500)), index.line_span(1).end);
        assert_eq!(index.offset(Position::new(9, 0)), text.len());
        assert_eq!(index.line_of(text.len()), 3);
    }

    #[test]
    fn empty_and_unterminated_texts() {
        assert_eq!(LineIndex::new("").content_lines(), 0);
        assert_eq!(LineIndex::new("a").content_lines(), 1);
        assert_eq!(LineIndex::new("a\n").content_lines(), 1);
        assert_eq!(LineIndex::new("a\n\n").content_lines(), 2);
        assert_eq!(utf16_len("a😀"), 3);
    }
}
