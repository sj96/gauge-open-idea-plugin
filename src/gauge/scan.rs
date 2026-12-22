//! What a catalog keeps of a specification, read without building the document: the heading,
//! the tags, the number of scenarios and the steps it uses.
//!
//! The parser makes everything an editor asks about a file (tokens, spans, tables, problems),
//! and going through a hundred thousand files that way is most of what reading a large
//! project costs. This reads a file line by line and allocates only what is kept. It handles
//! the plain files a project is mostly made of, and says `None` for anything else (a table, a
//! heading by underline, an escape in a step, tags over several lines, something Gauge calls
//! an error): the caller parses those. Where it answers, the answer is the parser's own; the
//! tests compare the two.

use super::parse::Options;

/// A specification as far as the catalog needs it. The texts are slices of the file.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Light<'a> {
    pub heading: &'a str,
    /// 0-based.
    pub line: u32,
    /// Of the specification and of its scenarios, in the order written.
    pub tags: Vec<&'a str>,
    pub scenarios: u32,
    /// The text after the `*` of every step, trimmed.
    pub steps: Vec<&'a str>,
}

/// The value of a step text and how it reads with named parameters, for a text without
/// escapes, braces or special parameters. `None` for any other: the parser decides those.
pub fn step(text: &str, value: &mut String, mut signature: Option<&mut String>) -> Option<()> {
    value.clear();
    if let Some(signature) = signature.as_deref_mut() {
        signature.clear();
    }
    let bytes = text.as_bytes();
    let mut at = 0;
    while at < bytes.len() {
        // The text up to the next parameter, in one piece.
        let stop = bytes[at..].iter().position(|b| matches!(b, b'"' | b'<' | b'\\' | b'{' | b'}'));
        let end = stop.map_or(bytes.len(), |stop| at + stop);
        value.push_str(&text[at..end]);
        if let Some(signature) = signature.as_deref_mut() {
            signature.push_str(&text[at..end]);
        }
        if end == bytes.len() {
            break;
        }
        let close = match bytes[end] {
            b'"' => b'"',
            b'<' => b'>',
            _ => return None,
        };
        let inner = end + 1;
        let length = bytes[inner..].iter().position(|b| *b == close || matches!(b, b'\\' | b'{' | b'}'))?;
        let argument = &text[inner..inner + length];
        if bytes[inner + length] != close || (close == b'>' && argument.contains(':')) {
            return None;
        }
        value.push_str("{}");
        if let Some(signature) = signature.as_deref_mut() {
            signature.push('<');
            signature.push_str(argument);
            signature.push('>');
        }
        at = inner + length + 1;
    }
    for text in std::iter::once(&mut *value).chain(signature) {
        let trimmed = text.trim();
        if trimmed.len() != text.len() {
            *text = trimmed.to_owned();
        }
    }
    (!value.is_empty()).then_some(())
}

fn is_underline(text: &str) -> bool {
    let first = text.as_bytes()[0];
    matches!(first, b'=' | b'-' | b'_') && text.bytes().all(|b| b == first)
}

fn is_tags(text: &str) -> Option<&str> {
    ["tags:", "tags :"]
        .into_iter()
        .find(|p| text.get(..p.len()).is_some_and(|head| head.eq_ignore_ascii_case(p)))
        .map(|p| &text[p.len()..])
}

fn is_data_table(text: &str) -> bool {
    text.get(..5).is_some_and(|head| head.eq_ignore_ascii_case("table"))
        && text[5..].trim_start_matches([' ', '\t', '\x0c']).starts_with(':')
}

/// Reads a specification. `None`: not a plain one, the parser has to read it.
pub fn spec(text: &str, options: Options) -> Option<Light<'_>> {
    if options.multiline_steps {
        return None;
    }
    let mut out = Light::default();
    let mut has_heading = false;
    // Whether the specification or the scenario the line is in has its tags already.
    let mut tagged = false;
    let mut names: Vec<&str> = Vec::new();
    let mut after_step = false;
    for (number, line) in text.split('\n').enumerate() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let bytes = line.as_bytes();
        // A `"""` after a step makes the step's text literal.
        if after_step && line == "\"\"\"" {
            return None;
        }
        after_step = false;
        if bytes[0] == b'#' && bytes.get(1) == Some(&b'#') && bytes.get(2) != Some(&b'#') {
            let name = line[2..].trim();
            // Two scenarios of one name, whatever their case: Gauge takes the first.
            let same = |other: &&str| {
                other.eq_ignore_ascii_case(name)
                    || ((!name.is_ascii() || !other.is_ascii()) && other.to_lowercase() == name.to_lowercase())
            };
            if !has_heading || name.is_empty() || names.iter().any(same) {
                return None;
            }
            names.push(name);
            out.scenarios += 1;
            tagged = false;
        } else if bytes[0] == b'#' && bytes.get(1) != Some(&b'#') {
            let name = line[1..].trim();
            if has_heading || name.is_empty() {
                return None;
            }
            has_heading = true;
            out.heading = name;
            out.line = number as u32;
        } else if is_underline(line) {
            // A heading by underline; of a teardown only the usual one is taken.
            if bytes[0] != b'_' || line.len() < 3 || !has_heading {
                return None;
            }
            // (Tags after it would be the specification's: the parser says whether they count.)
            tagged = true;
        } else if bytes[0] == b'*' && bytes.get(1) != Some(&b'*') {
            let step = line[1..].trim();
            if !has_heading || step.is_empty() {
                return None;
            }
            out.steps.push(step);
            after_step = true;
        } else if let Some(rest) = is_tags(line) {
            if tagged || !has_heading || line.ends_with(',') {
                return None;
            }
            let before = out.tags.len();
            out.tags.extend(rest.split(',').map(str::trim).filter(|tag| !tag.is_empty()));
            tagged = out.tags.len() > before;
        } else if (bytes[0] == b'|' && line.ends_with('|')) || is_data_table(line) {
            return None;
        }
        // Anything else is a comment.
    }
    has_heading.then_some(out)
}
