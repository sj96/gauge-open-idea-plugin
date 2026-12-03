//! Step text: literal text with static (`"…"`), dynamic (`<…>`) and special (`<prefix:…>`)
//! parameters. Mirrors `processStepText` of Gauge's parser, keeping byte spans.

use std::ops::Range;

/// Placeholder a parameter leaves in a step value.
pub const PLACEHOLDER: &str = "{}";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PartKind {
    Text,
    Static,
    Dynamic,
    Special,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Part {
    pub kind: PartKind,
    /// Byte range in the parsed text; a parameter's includes its delimiters.
    pub span: Range<usize>,
    /// The text Gauge sees: the unescaped argument, or the literal text.
    pub value: String,
}

impl Part {
    pub fn is_param(&self) -> bool {
        self.kind != PartKind::Text
    }

    /// The range between a parameter's delimiters (the whole range of a text part).
    pub fn inner(&self) -> Range<usize> {
        if self.is_param() && self.span.len() >= 2 { self.span.start + 1..self.span.end - 1 } else { self.span.clone() }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StepError {
    pub message: String,
    pub span: Range<usize>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StepText {
    /// Literal text with `{}` for each parameter, trimmed. The raw text when `error` is set.
    pub value: String,
    pub parts: Vec<Part>,
    pub error: Option<StepError>,
}

impl StepText {
    /// A step whose text is taken literally (the text of a step followed by a `"""` block).
    pub fn literal(text: &str) -> Self {
        let start = text.len() - text.trim_start().len();
        let trimmed = text.trim();
        let parts = if trimmed.is_empty() {
            Vec::new()
        } else {
            vec![Part { kind: PartKind::Text, span: start..start + trimmed.len(), value: trimmed.to_owned() }]
        };
        Self { value: trimmed.to_owned(), parts, error: None }
    }

    pub fn params(&self) -> impl Iterator<Item = &Part> {
        self.parts.iter().filter(|p| p.is_param())
    }

    pub fn param_count(&self) -> usize {
        self.params().count()
    }

    /// The step with every parameter as a named placeholder (`Say <greeting> to <name>`): how
    /// Gauge lists steps, and what an implementation binds to.
    pub fn signature(&self) -> String {
        let mut out = String::new();
        for part in &self.parts {
            if part.is_param() {
                out.push('<');
                out.push_str(&part.value);
                out.push('>');
            } else {
                out.push_str(&part.value);
            }
        }
        out.trim().to_owned()
    }

    /// The pieces of literal text between the parameters, trimmed and without the empty ones, as
    /// ranges of `source` (the text the parts index into). Two steps with the same value have
    /// the same pieces in the same order.
    pub fn fragments(&self, source: &str) -> Vec<Range<usize>> {
        let texts = self.parts.iter().filter(|p| !p.is_param());
        texts
            .filter_map(|part| {
                let raw = source.get(part.span.clone())?;
                let start = part.span.start + (raw.len() - raw.trim_start().len());
                (!raw.trim().is_empty()).then(|| start..start + raw.trim().len())
            })
            .collect()
    }

    /// The step as it is written in a specification, with canonical delimiters.
    pub fn display(&self) -> String {
        let mut out = String::new();
        for part in &self.parts {
            match part.kind {
                PartKind::Text => out.push_str(&part.value),
                PartKind::Static => {
                    out.push('"');
                    out.push_str(&escape_static(&part.value));
                    out.push('"');
                }
                PartKind::Dynamic | PartKind::Special => {
                    out.push('<');
                    out.push_str(&part.value);
                    out.push('>');
                }
            }
        }
        out.trim().to_owned()
    }
}

/// A static argument as it has to be written between quotes.
pub fn escape_static(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            other => out.push(other),
        }
    }
    out
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    Default,
    Quotes,
    Dynamic,
    Special,
}

impl State {
    fn in_param(self) -> bool {
        self != State::Default
    }
}

/// Parses the text of a step (what follows the `*`).
pub fn parse(text: &str) -> StepText {
    let mut parts: Vec<Part> = Vec::new();
    // Gauge's intermediate value, with `{static}` / `{dynamic}` / `{special}` markers.
    let mut marked = String::new();
    let mut literal = String::new();
    let mut literal_start = 0usize;
    let mut arg = String::new();
    let mut open = 0usize;
    let mut state = State::Default;
    let mut escaped: Option<State> = None;

    let fail = |parts: Vec<Part>, message: String, span: Range<usize>| StepText {
        value: text.trim().to_owned(),
        parts,
        error: Some(StepError { message, span }),
    };
    let flush_literal = |parts: &mut Vec<Part>, literal: &mut String, start: usize, end: usize| {
        if end > start {
            parts.push(Part { kind: PartKind::Text, span: start..end, value: std::mem::take(literal) });
        }
        literal.clear();
    };

    for (at, ch) in text.char_indices() {
        let next = at + ch.len_utf8();
        if let Some(previous) = escaped.take() {
            state = previous;
            if state == State::Default {
                // Outside a parameter only `{` and `}` are unescaped; anything else keeps its backslash.
                if ch != '{' && ch != '}' {
                    literal.push('\\');
                    marked.push('\\');
                }
                literal.push(ch);
                marked.push(ch);
            } else {
                arg.push(match ch {
                    't' => '\t',
                    'n' => '\n',
                    other => other,
                });
            }
            continue;
        }
        if ch == '\\' {
            escaped = Some(state);
            continue;
        }
        match (state, ch) {
            (State::Default, '<') => {
                flush_literal(&mut parts, &mut literal, literal_start, at);
                open = at;
                state = State::Dynamic;
            }
            (State::Default, '"') => {
                flush_literal(&mut parts, &mut literal, literal_start, at);
                open = at;
                state = State::Quotes;
            }
            (State::Dynamic | State::Special, '>') => {
                let kind = if state == State::Special { PartKind::Special } else { PartKind::Dynamic };
                marked.push_str(if kind == PartKind::Special { "{special}" } else { "{dynamic}" });
                parts.push(Part { kind, span: open..next, value: std::mem::take(&mut arg) });
                state = State::Default;
                literal_start = next;
            }
            (State::Quotes, '"') => {
                marked.push_str("{static}");
                parts.push(Part { kind: PartKind::Static, span: open..next, value: std::mem::take(&mut arg) });
                state = State::Default;
                literal_start = next;
            }
            (State::Default, '{' | '}') => {
                flush_literal(&mut parts, &mut literal, literal_start, at);
                return fail(parts, format!("'{ch}' is a reserved character and should be escaped"), at..next);
            }
            (State::Dynamic, ':') => {
                state = State::Special;
                arg.push(ch);
            }
            _ if state.in_param() => arg.push(ch),
            _ => {
                literal.push(ch);
                marked.push(ch);
            }
        }
    }

    if escaped.is_some() {
        // A trailing backslash: Gauge stops in its escape state and reports nothing, dropping the
        // backslash and whatever parameter was still open.
        if state == State::Default {
            flush_literal(&mut parts, &mut literal, literal_start, text.len());
        }
    } else {
        match state {
            State::Quotes => {
                parts.push(Part { kind: PartKind::Static, span: open..text.len(), value: arg });
                return fail(parts, "String not terminated".into(), open..text.len());
            }
            State::Dynamic | State::Special => {
                let kind = if state == State::Special { PartKind::Special } else { PartKind::Dynamic };
                parts.push(Part { kind, span: open..text.len(), value: arg });
                return fail(parts, "Dynamic parameter not terminated".into(), open..text.len());
            }
            State::Default => flush_literal(&mut parts, &mut literal, literal_start, text.len()),
        }
    }

    // Literal text that reads like one of Gauge's own markers cannot be told from a parameter.
    let markers = ["{static}", "{dynamic}", "{special}"];
    let found: usize = markers.iter().map(|m| marked.matches(m).count()).sum();
    let params = parts.iter().filter(|p| p.is_param()).count();
    if found != params {
        return fail(parts, "Step text should not have '{static}' or '{dynamic}' or '{special}'".into(), 0..text.len());
    }
    let mut value = marked;
    for marker in markers {
        value = value.replace(marker, PLACEHOLDER);
    }
    StepText { value: value.trim().to_owned(), parts, error: None }
}

/// The value of a step text regardless of its arguments: what two usages of one step share.
pub fn value_of(text: &str) -> Option<String> {
    let parsed = parse(text);
    parsed.error.is_none().then_some(parsed.value)
}

/// The type and the value of a special parameter (`file:data.txt` → `("file", "data.txt")`).
pub fn special(arg: &str) -> Option<(&str, &str)> {
    let (kind, value) = arg.split_once(':')?;
    Some((kind.trim(), value.trim()))
}

/// Whether a special parameter type is one Gauge resolves (`file`, `table`).
pub fn is_known_special(kind: &str) -> bool {
    matches!(kind, "file" | "table")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(step: &StepText) -> Vec<(PartKind, &str)> {
        step.parts.iter().map(|p| (p.kind, p.value.as_str())).collect()
    }

    #[test]
    fn plain_text() {
        let step = parse("Open the home page");
        assert_eq!(step.value, "Open the home page");
        assert_eq!(kinds(&step), [(PartKind::Text, "Open the home page")]);
        assert!(step.error.is_none());
    }

    #[test]
    fn static_dynamic_and_special_parameters() {
        let text = r#"Login as "admin" with <password> and <file:data/key.txt>"#;
        let step = parse(text);
        assert_eq!(step.value, "Login as {} with {} and {}");
        assert_eq!(
            kinds(&step),
            [
                (PartKind::Text, "Login as "),
                (PartKind::Static, "admin"),
                (PartKind::Text, " with "),
                (PartKind::Dynamic, "password"),
                (PartKind::Text, " and "),
                (PartKind::Special, "file:data/key.txt"),
            ]
        );
        assert_eq!(&text[step.parts[1].span.clone()], "\"admin\"");
        assert_eq!(&text[step.parts[1].inner()], "admin");
        assert_eq!(&text[step.parts[5].span.clone()], "<file:data/key.txt>");
        assert_eq!(step.display(), text);
    }

    #[test]
    fn escapes() {
        // Inside a parameter the backslash is consumed; outside it is kept unless it guards a brace.
        let step = parse(r#"Say "a \"quoted\" word\n" to \"nobody\" in \{braces\}"#);
        assert_eq!(step.value, r#"Say {} to \"nobody\" in {braces}"#);
        assert_eq!(step.parts[1].value, "a \"quoted\" word\n");
        assert!(step.error.is_none());
        // `<` and `>` are literal inside quotes, quotes are literal inside a dynamic parameter.
        let step = parse(r#"A "<b>" and <c "d">"#);
        assert_eq!(step.value, "A {} and {}");
        assert_eq!(step.parts[1].value, "<b>");
        assert_eq!(step.parts[3].value, "c \"d\"");
    }

    #[test]
    fn errors() {
        let step = parse(r#"Say "hello"#);
        assert_eq!(step.error.as_ref().unwrap().message, "String not terminated");
        assert_eq!(step.error.as_ref().unwrap().span, 4..10);
        assert_eq!(step.value, "Say \"hello");
        let step = parse("Use <name");
        assert_eq!(step.error.unwrap().message, "Dynamic parameter not terminated");
        let step = parse("Use {name}");
        let error = step.error.unwrap();
        assert_eq!(error.message, "'{' is a reserved character and should be escaped");
        assert_eq!(error.span, 4..5);
        let step = parse(r"Bad \{static\} text");
        assert_eq!(step.error.unwrap().message, "Step text should not have '{static}' or '{dynamic}' or '{special}'");
    }

    #[test]
    fn special_parameter_starts_at_the_first_colon() {
        let step = parse("See <table: data.csv> and <a:b:c> but \"x:y\"");
        assert_eq!(step.parts[1].kind, PartKind::Special);
        assert_eq!(special(&step.parts[1].value), Some(("table", "data.csv")));
        assert_eq!(special(&step.parts[3].value), Some(("a", "b:c")));
        assert_eq!(step.parts[5].kind, PartKind::Static);
        assert!(is_known_special("file") && is_known_special("table") && !is_known_special("a"));
    }

    #[test]
    fn value_is_trimmed_and_unicode_safe() {
        let step = parse("  Đăng nhập với \"người dùng\" 😀 ");
        assert_eq!(step.value, "Đăng nhập với {} 😀");
        assert_eq!(step.parts[1].value, "người dùng");
        let literal = StepText::literal("  keep \"quotes\" as is ");
        assert_eq!(literal.value, "keep \"quotes\" as is");
        assert_eq!(literal.param_count(), 0);
    }

    #[test]
    fn trailing_backslash_is_dropped() {
        let step = parse("Path ends with \\");
        assert_eq!(step.value, "Path ends with");
        assert!(step.error.is_none());
    }

    #[test]
    fn signature_and_fragments() {
        let text = "  Say \"hello\" to <name>  <x>now ";
        let step = parse(text);
        assert_eq!(step.value, "Say {} to {}  {}now");
        assert_eq!(step.signature(), "Say <hello> to <name>  <x>now");
        let fragments: Vec<&str> = step.fragments(text).into_iter().map(|r| &text[r]).collect();
        assert_eq!(fragments, ["Say", "to", "now"]);
        // The same value written with other spacing around it has the same pieces.
        let other = "Say <a> to <b>  <c>now";
        let pieces: Vec<&str> = parse(other).fragments(other).into_iter().map(|r| &other[r]).collect();
        assert_eq!(pieces, fragments);
        assert!(parse("<a> <b>").fragments("<a> <b>").is_empty());
    }

    #[test]
    fn display_escapes_static_arguments() {
        let step = parse(r#"Type "a \"b\" \\ c""#);
        assert_eq!(step.parts[1].value, "a \"b\" \\ c");
        assert_eq!(step.display(), r#"Type "a \"b\" \\ c""#);
        assert_eq!(value_of("Type \"x\""), Some("Type {}".into()));
        assert_eq!(value_of("Type \"x"), None);
    }
}
