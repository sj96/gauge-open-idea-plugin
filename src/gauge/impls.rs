//! Step implementations in the languages Gauge has runners for: where the source binds a step
//! text to code (`@Step("…")`, `step("…", fn)`, `[Step("…")]`, …).
//!
//! The sources are not parsed: a small lexer skips comments and strings, and the step texts are
//! the string literals in the arguments of the binding. That is all the IDE needs to list, find
//! and rename steps, and it keeps working on code that does not compile yet.

use std::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Lang {
    Java,
    Kotlin,
    CSharp,
    JavaScript,
    TypeScript,
    Python,
    Ruby,
    Go,
}

impl Lang {
    /// Every file extension a step implementation can have.
    pub const EXTENSIONS: [&'static str; 10] = ["java", "kt", "cs", "js", "mjs", "cjs", "ts", "py", "rb", "go"];

    pub fn of_extension(extension: &str) -> Option<Self> {
        Some(match extension {
            "java" => Self::Java,
            "kt" => Self::Kotlin,
            "cs" => Self::CSharp,
            "js" | "mjs" | "cjs" => Self::JavaScript,
            "ts" => Self::TypeScript,
            "py" => Self::Python,
            "rb" => Self::Ruby,
            "go" => Self::Go,
            _ => return None,
        })
    }

    pub fn of_path(path: &str) -> Option<Self> {
        let name = path.rsplit(['/', '\\']).next()?;
        Self::of_extension(name.rsplit_once('.')?.1)
    }

    /// The extensions of the sources a runner (the `Language` of `manifest.json`) executes.
    /// An unknown runner may be written in anything.
    pub fn extensions_of_runner(runner: &str) -> &'static [&'static str] {
        match runner.to_ascii_lowercase().as_str() {
            "java" => &["java", "kt"],
            "kotlin" => &["kt", "java"],
            "csharp" | "dotnet" => &["cs"],
            "js" | "javascript" => &["js", "mjs", "cjs", "ts"],
            "ts" | "typescript" => &["ts", "js"],
            "python" => &["py"],
            "ruby" => &["rb"],
            "go" => &["go"],
            _ => &Self::EXTENSIONS,
        }
    }

    /// The identifier that binds a step, to tell quickly that a file has none.
    fn keyword(self) -> &'static str {
        match self {
            Self::Java | Self::Kotlin | Self::CSharp | Self::Go => "Step",
            Self::Python | Self::Ruby => "step",
            // `step(…)`, and `Step` of a compiled TypeScript decorator.
            Self::JavaScript => "tep",
            Self::TypeScript => "tep",
        }
    }

    fn hash_comments(self) -> bool {
        matches!(self, Self::Python | Self::Ruby)
    }

    /// `'x'` is a character, not a string.
    fn char_literals(self) -> bool {
        matches!(self, Self::Java | Self::Kotlin | Self::CSharp | Self::Go)
    }

    /// Every string argument is a step text of its own, not only the first argument.
    fn variadic(self) -> bool {
        matches!(self, Self::CSharp | Self::Kotlin | Self::Ruby)
    }
}

/// A string literal holding a step text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Literal {
    /// The step text, with the escapes of the language resolved.
    pub text: String,
    /// The text between the quotes in the source.
    pub span: Range<usize>,
    /// `text` is the source text of `span` as written, so offsets in one are offsets in the other.
    pub exact: bool,
}

/// One binding of step texts to code.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StepImpl {
    /// The step text and its aliases.
    pub texts: Vec<Literal>,
    /// The method or function, when it has a name.
    pub name: Option<String>,
    /// Where the binding starts in the source.
    pub start: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Tok {
    Ident(Range<usize>),
    Str(Literal),
    Punct(u8),
    Newline,
}

/// The step implementations of a source file.
pub fn scan(lang: Lang, text: &str) -> Vec<StepImpl> {
    if !text.contains(lang.keyword()) {
        return Vec::new();
    }
    let tokens = lex(lang, text);
    let ident = |i: usize| match tokens.get(i) {
        Some((Tok::Ident(span), _)) => Some(&text[span.clone()]),
        _ => None,
    };
    let punct = |i: usize, b: u8| matches!(tokens.get(i), Some((Tok::Punct(p), _)) if *p == b);
    // The token before a dotted name that ends at `i` (`a.b.Step` → what precedes `a`).
    let before_path = |mut i: usize| {
        while i >= 2 && punct(i - 1, b'.') && ident(i - 2).is_some() {
            i -= 2;
        }
        i.checked_sub(1)
    };
    let mut found = Vec::new();
    // For every open `[`: whether it starts a C# attribute list rather than an index.
    let mut brackets: Vec<bool> = Vec::new();
    let mut line_start = true;
    let mut i = 0;
    while i < tokens.len() {
        let first_on_line = std::mem::replace(&mut line_start, matches!(tokens[i].0, Tok::Newline));
        match tokens[i].0 {
            Tok::Punct(b'[') => {
                let before = tokens[..i].iter().rev().find(|(t, _)| *t != Tok::Newline);
                brackets.push(!matches!(before, Some((Tok::Ident(_) | Tok::Punct(b')'), _))));
            }
            Tok::Punct(b']') => {
                brackets.pop();
            }
            _ => {}
        }
        let Some(name) = ident(i) else {
            i += 1;
            continue;
        };
        // A decorator of TypeScript compiled to JavaScript, as a package ships it:
        // `gauge_ts_1.Step("…")`, or `(0, gauge_ts_1.Step)("…")`.
        let wrapped = punct(i + 1, b')') && punct(i + 2, b'(');
        let compiled = lang == Lang::JavaScript
            && name == "Step"
            && i >= 2
            && punct(i - 1, b'.')
            && ident(i - 2).is_some_and(|module| module.contains("gauge"))
            && (wrapped || punct(i + 1, b'('));
        let called = punct(i + 1, b'(') || (compiled && wrapped);
        let prefix = before_path(i);
        let after = |b: u8| prefix.is_some_and(|p| punct(p, b));
        let decorator = name == "Step" && called && after(b'@');
        let function = name == "step"
            && called
            && (!punct(i.wrapping_sub(1), b'.') || (i >= 2 && ident(i - 2) == Some("gauge")))
            && !matches!(ident(i.wrapping_sub(1)), Some("function" | "def" | "fun"));
        let (binds, start) = match lang {
            Lang::Java | Lang::Kotlin => (decorator, prefix),
            Lang::TypeScript => (decorator || function, if decorator { prefix } else { Some(i) }),
            Lang::JavaScript => (function || compiled, Some(i)),
            Lang::Python => (name == "step" && called && after(b'@'), prefix),
            Lang::CSharp => {
                (name == "Step" && called && brackets.last() == Some(&true) && (after(b'[') || after(b',')), Some(i))
            }
            Lang::Go => (name == "Step" && called && i >= 2 && punct(i - 1, b'.') && ident(i - 2).is_some(), Some(i)),
            Lang::Ruby => (
                name == "step" && first_on_line && (called || matches!(tokens.get(i + 1), Some((Tok::Str(_), _)))),
                Some(i),
            ),
        };
        if !binds {
            i += 1;
            continue;
        }
        let open = match (called, compiled && wrapped) {
            (_, true) => i + 3,
            (true, false) => i + 2,
            (false, false) => i + 1,
        };
        let (texts, end) = arguments(lang, &tokens, open, called);
        if !texts.is_empty() {
            let start = start.map_or(tokens[i].1, |s| tokens[s].1);
            found.push(StepImpl { texts, name: declared_name(lang, text, &tokens, end), start });
        }
        i = end.max(i + 1);
    }
    found
}

/// The step texts among the arguments that start at token `from`, and the token after them.
fn arguments(lang: Lang, tokens: &[(Tok, usize)], from: usize, parenthesised: bool) -> (Vec<Literal>, usize) {
    let mut texts: Vec<Literal> = Vec::new();
    let mut depth = 1usize;
    let mut argument = 0usize;
    // Inside the list that is the first argument: `@Step({"a", "b"})`, `step(["a", "b"], …)`.
    let mut list = false;
    let mut joins = false;
    let mut fresh = true;
    let mut i = from;
    while i < tokens.len() {
        match &tokens[i].0 {
            Tok::Str(literal) if depth == 1 || (depth == 2 && list) => {
                if depth == 1 && argument > 0 && !lang.variadic() {
                    // A later argument of a call that takes one text.
                } else if joins && !fresh && !texts.is_empty() {
                    // `"a" + "b"`: one text; its place in the source is the first literal's.
                    let last = texts.last_mut().expect("checked");
                    last.text.push_str(&literal.text);
                    last.exact = false;
                } else {
                    texts.push(literal.clone());
                }
                fresh = false;
                joins = lang == Lang::Python;
            }
            Tok::Punct(b'+') => joins = true,
            Tok::Punct(b'(' | b'[' | b'{') => {
                if depth == 1 && argument == 0 && fresh {
                    list = true;
                }
                if !parenthesised && depth == 1 && tokens[i].0 == Tok::Punct(b'{') {
                    // A Ruby block: `step 'text' { … }`.
                    return (texts, i);
                }
                depth += 1;
                joins = false;
            }
            Tok::Punct(b')' | b']' | b'}') => {
                depth -= 1;
                if depth == 0 {
                    return (texts, i + 1);
                }
                if depth == 1 {
                    list = false;
                }
                joins = false;
            }
            Tok::Punct(b',') => {
                if depth == 1 {
                    argument += 1;
                }
                fresh = true;
                joins = false;
            }
            Tok::Newline => {
                let continues = matches!(tokens.get(i.wrapping_sub(1)), Some((Tok::Punct(b','), _)));
                if !parenthesised && depth == 1 && !continues {
                    return (texts, i);
                }
            }
            Tok::Ident(_) => {
                if !parenthesised && depth == 1 {
                    // `do`, or a keyword argument: the texts are over.
                    return (texts, i);
                }
                joins = false;
            }
            Tok::Str(_) | Tok::Punct(_) => joins = false,
        }
        i += 1;
    }
    (texts, i)
}

/// The name of the method or function declared after a binding that ends at token `from`.
fn declared_name(lang: Lang, text: &str, tokens: &[(Tok, usize)], from: usize) -> Option<String> {
    if matches!(lang, Lang::JavaScript | Lang::Ruby | Lang::Go) {
        return None;
    }
    let ident = |i: usize| match tokens.get(i) {
        Some((Tok::Ident(span), _)) => Some(&text[span.clone()]),
        _ => None,
    };
    let punct = |i: usize, b: u8| matches!(tokens.get(i), Some((Tok::Punct(p), _)) if *p == b);
    let mut i = from;
    let limit = (from + 80).min(tokens.len());
    // The attribute list a C# binding sits in closes first.
    if lang == Lang::CSharp {
        while i < limit && !punct(i, b']') {
            i += 1;
        }
    }
    while i < limit {
        match &tokens[i].0 {
            // Another annotation, with its arguments.
            Tok::Punct(b'@' | b'[') => {
                let attribute = tokens[i].0 == Tok::Punct(b'[');
                i += 1;
                let mut depth = usize::from(attribute);
                while i < limit {
                    match tokens[i].0 {
                        Tok::Punct(b'(' | b'[') => depth += 1,
                        Tok::Punct(b')' | b']') => {
                            depth = depth.saturating_sub(1);
                            if depth == 0 {
                                break;
                            }
                        }
                        Tok::Ident(_) | Tok::Punct(b'.') if depth == 0 => {
                            if !punct(i + 1, b'(') && !punct(i + 1, b'.') {
                                break;
                            }
                        }
                        Tok::Newline if depth == 0 => break,
                        _ => {}
                    }
                    i += 1;
                }
            }
            Tok::Punct(b'{' | b';' | b'=') => return None,
            Tok::Ident(_) => {
                let name = ident(i)?;
                if lang == Lang::Python {
                    if name == "def" {
                        return ident(i + 1).map(str::to_owned);
                    }
                } else if punct(i + 1, b'(') {
                    return Some(name.to_owned());
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

fn lex(lang: Lang, text: &str) -> Vec<(Tok, usize)> {
    let bytes = text.as_bytes();
    let mut tokens = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        let start = at;
        let b = bytes[at];
        let next = bytes.get(at + 1).copied();
        match b {
            b'\n' => {
                at += 1;
                tokens.push((Tok::Newline, start));
            }
            b' ' | b'\t' | b'\r' => at += 1,
            b'/' if !lang.hash_comments() && next == Some(b'/') => at = line_end(bytes, at),
            b'/' if !lang.hash_comments() && next == Some(b'*') => {
                at = text[at + 2..].find("*/").map_or(bytes.len(), |end| at + 2 + end + 2);
            }
            b'#' if lang.hash_comments() => at = line_end(bytes, at),
            b'\'' if lang.char_literals() => {
                // A character: `'a'`, `'\''`. Kotlin and Go have nothing else in single quotes.
                at += 1;
                while at < bytes.len() && bytes[at] != b'\'' && bytes[at] != b'\n' {
                    at += if bytes[at] == b'\\' { 2 } else { 1 };
                }
                at = (at + 1).min(bytes.len());
            }
            b'"' | b'\'' | b'`' => {
                let raw = b == b'`' && lang == Lang::Go;
                let (literal, end) = string(lang, text, at, raw, false);
                at = end;
                tokens.push((Tok::Str(literal), start));
            }
            b'@' | b'$' if lang == Lang::CSharp && matches!(next, Some(b'"' | b'@' | b'$')) => {
                // `@"verbatim"`, `$"interpolated"`, `$@"both"`.
                let mut quote = at;
                while quote < bytes.len() && matches!(bytes[quote], b'@' | b'$') {
                    quote += 1;
                }
                if bytes.get(quote) == Some(&b'"') {
                    let verbatim = bytes[at..quote].contains(&b'@');
                    let (literal, end) = string(lang, text, quote, verbatim, verbatim);
                    at = end;
                    tokens.push((Tok::Str(literal), start));
                } else {
                    at += 1;
                    tokens.push((Tok::Punct(b), start));
                }
            }
            _ if b == b'_' || b.is_ascii_alphabetic() || b >= 0x80 => {
                while at < bytes.len() && (bytes[at] == b'_' || bytes[at].is_ascii_alphanumeric() || bytes[at] >= 0x80)
                {
                    at += 1;
                }
                let word = &text[start..at];
                let quoted = matches!(bytes.get(at), Some(b'"' | b'\''));
                let prefix = word.len() <= 3 && word.bytes().all(|c| b"rRuUbBfF".contains(&c));
                if lang == Lang::Python && quoted && prefix {
                    let raw = word.contains(['r', 'R']);
                    let (literal, end) = string(lang, text, at, raw, false);
                    at = end;
                    tokens.push((Tok::Str(literal), start));
                } else {
                    tokens.push((Tok::Ident(start..at), start));
                }
            }
            _ => {
                at += 1;
                tokens.push((Tok::Punct(b), start));
            }
        }
    }
    tokens
}

fn line_end(bytes: &[u8], from: usize) -> usize {
    bytes[from..].iter().position(|&b| b == b'\n').map_or(bytes.len(), |i| from + i)
}

/// The string literal whose opening quote is at `quote`, and the offset after it. A `raw` string
/// has no backslash escapes; in a `doubled` one two quotes stand for one.
fn string(lang: Lang, text: &str, quote: usize, raw: bool, doubled: bool) -> (Literal, usize) {
    let bytes = text.as_bytes();
    let q = bytes[quote];
    let triple = q != b'`' && bytes.get(quote + 1) == Some(&q) && bytes.get(quote + 2) == Some(&q);
    let multiline = triple || q == b'`';
    let raw = raw || (triple && matches!(lang, Lang::Kotlin | Lang::CSharp));
    let width = if triple { 3 } else { 1 };
    let start = quote + width;
    let mut at = start;
    let end;
    loop {
        match bytes.get(at) {
            None => {
                end = at;
                break;
            }
            Some(b'\n') if !multiline => {
                end = at;
                break;
            }
            Some(b'\\') if !raw => at += 2,
            Some(&b) if b == q => {
                if doubled && bytes.get(at + 1) == Some(&q) {
                    at += 2;
                } else if !triple || (bytes.get(at + 1) == Some(&q) && bytes.get(at + 2) == Some(&q)) {
                    end = at;
                    at += width;
                    break;
                } else {
                    at += 1;
                }
            }
            Some(_) => at += 1,
        }
    }
    let end = end.min(bytes.len());
    let at = at.min(bytes.len());
    // An escape can leave `end` inside a character at the end of the file.
    let source = text.get(start..end).unwrap_or_default();
    let value = if doubled {
        source.replace(&format!("{0}{0}", q as char), &(q as char).to_string())
    } else if raw {
        source.to_owned()
    } else {
        unescape(source)
    };
    let exact = value == source && !multiline;
    (Literal { text: value, span: start..start + source.len(), exact }, at)
}

fn unescape(source: &str) -> String {
    if !source.contains('\\') {
        return source.to_owned();
    }
    let mut out = String::with_capacity(source.len());
    let mut chars = source.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('r') => out.push('\r'),
            Some('0') => out.push('\0'),
            Some('u') => {
                let braced = chars.peek() == Some(&'{');
                if braced {
                    chars.next();
                }
                let mut code = String::new();
                while code.len() < if braced { 6 } else { 4 } {
                    match chars.peek() {
                        Some(h) if h.is_ascii_hexdigit() => code.push(chars.next().expect("peeked")),
                        _ => break,
                    }
                }
                if braced && chars.peek() == Some(&'}') {
                    chars.next();
                }
                match u32::from_str_radix(&code, 16).ok().and_then(char::from_u32) {
                    Some(decoded) => out.push(decoded),
                    None => out.push_str(&code),
                }
            }
            Some(other) => out.push(other),
            None => {}
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(lang: Lang, source: &str) -> Vec<(Vec<String>, Option<String>)> {
        scan(lang, source).into_iter().map(|s| (s.texts.into_iter().map(|t| t.text).collect(), s.name)).collect()
    }

    fn one(text: &str, name: Option<&str>) -> (Vec<String>, Option<String>) {
        (vec![text.to_owned()], name.map(str::to_owned))
    }

    #[test]
    fn java() {
        let source = r#"
package demo;
import com.thoughtworks.gauge.Step;

public class Steps {
    // @Step("commented out")
    /* @Step("also commented") */
    private static final String NOT_A_STEP = "@Step(\"in a string\")";

    @Step("Search for <query>")
    public void searchFor(String query) { find("Step(\"x\")"); }

    @ContinueOnFailure
    @Step({"Open <page>", "Go to <page>"})
    @SuppressWarnings("unchecked")
    public void open(String page) {}

    @com.thoughtworks.gauge.Step("Say \"hi\" to " + "<name>")
    void greet(String name) {}

    @Step(value = "Close")
    public void close() {}

    void helper() { step("not java"); }
}
"#;
        let found = scan(Lang::Java, source);
        assert_eq!(
            texts(Lang::Java, source),
            [
                one("Search for <query>", Some("searchFor")),
                (vec!["Open <page>".into(), "Go to <page>".into()], Some("open".into())),
                one("Say \"hi\" to <name>", Some("greet")),
                one("Close", Some("close")),
            ]
        );
        let first = &found[0].texts[0];
        assert!(first.exact);
        assert_eq!(&source[first.span.clone()], "Search for <query>");
        assert_eq!(&source[found[0].start..found[0].start + 5], "@Step");
        assert!(!found[2].texts[0].exact, "a joined text is not where the source has it");
        assert_eq!(&source[found[2].start..found[2].start + 4], "@com");
    }

    #[test]
    fn kotlin_and_typescript() {
        let kotlin = "class S {\n  @Step(\"A <x>\", \"B <x>\")\n  fun both(x: String) {}\n  @Step(\"\"\"Raw \\n\"\"\")\n  fun raw() {}\n}\n";
        assert_eq!(
            texts(Lang::Kotlin, kotlin),
            [(vec!["A <x>".into(), "B <x>".into()], Some("both".into())), one("Raw \\n", Some("raw"))]
        );
        let ts = "export default class S {\n  @Step(['A', \"B\"])\n  public async both() {}\n\n  @Step(`C <d>`)\n  \
                  c(d: string) {}\n}\nstep('plain', async () => {});\n";
        assert_eq!(
            texts(Lang::TypeScript, ts),
            [(vec!["A".into(), "B".into()], Some("both".into())), one("C <d>", Some("c")), one("plain", None)]
        );
    }

    #[test]
    fn csharp() {
        let source = r#"
public class Steps {
    [Step("Add <a> and <b>")]
    public void Add(int a, int b) { var x = items[Step("no")]; }

    [ContinueOnFailure, Step("One", "Two")]
    public void Both() {}

    [Gauge.CSharp.Lib.Attribute.Step(@"Say ""hi"" to C:\path")]
    [Obsolete("old")]
    public void Verbatim() {}

    void Call() { Runner.Step("not an attribute"); char c = '"'; }
}
"#;
        assert_eq!(
            texts(Lang::CSharp, source),
            [
                one("Add <a> and <b>", Some("Add")),
                (vec!["One".into(), "Two".into()], Some("Both".into())),
                one("Say \"hi\" to C:\\path", Some("Verbatim")),
            ]
        );
    }

    #[test]
    fn javascript() {
        let source = r#"
const { step } = require('gauge');
// step("commented", () => {});
step("Open <url>", async function (url) { await goto("step('inner')"); });
step(['Alias one', "Alias two"], { continueOnFailure: true }, async () => {});
gauge.step('Namespaced', () => other("x"));
step("Joined " +
     'text', fn);
foo.step("someone else's");
function step(a) {}
step(variable, fn);
"#;
        assert_eq!(
            texts(Lang::JavaScript, source),
            [
                one("Open <url>", None),
                (vec!["Alias one".into(), "Alias two".into()], None),
                one("Namespaced", None),
                one("Joined text", None),
            ]
        );
    }

    #[test]
    fn typescript_decorators_compiled_to_javascript() {
        // What `tsc` makes of `@Step("…") public async pay(amount) {}` in a published package.
        let source = r#"
"use strict";
const gauge_ts_1 = require("gauge-ts");
class Pay {
    async pay(amount) { }
    async close() { }
}
__decorate([
    (0, gauge_ts_1.Step)("Pay <amount> by card"),
    __metadata("design:type", Function)
], Pay.prototype, "pay", null);
__decorate([
    gauge_ts_1.Step(["Close the shop", "Shut the shop"]),
], Pay.prototype, "close", null);
other.Step("not Gauge's");
"#;
        assert_eq!(
            texts(Lang::JavaScript, source),
            [one("Pay <amount> by card", None), (vec!["Close the shop".into(), "Shut the shop".into()], None)]
        );
    }

    #[test]
    fn python() {
        let source = "from getgauge.python import step\n\n# @step(\"no\")\n@step(\"Vowels in <word>\")\ndef \
                      vowels(word):\n    assert step(\"x\")\n\n@continue_on_failure([RuntimeError])\n@step([\"A\", \
                      'B'])\n@other\ndef both():\n    pass\n\n@step(r\"Raw \\d\" \"joined\")\nasync def raw():\n    \
                      \"\"\"@step(\"doc\")\"\"\"\n";
        assert_eq!(
            texts(Lang::Python, source),
            [
                one("Vowels in <word>", Some("vowels")),
                (vec!["A".into(), "B".into()], Some("both".into())),
                one("Raw \\djoined", Some("raw")),
            ]
        );
    }

    #[test]
    fn ruby_and_go() {
        let ruby = "require 'x'\n# step 'no' do\nstep 'Say <a>' do |a|\n  puts \"step 'inner'\"\nend\nstep \
                    \"One\", 'Two' do\nend\nstep('Parens', continue_on_failure: true) { |x| }\n  step 'Indented' do\n  \
                    end\nfoo step 'not first'\n";
        assert_eq!(
            texts(Lang::Ruby, ruby),
            [
                one("Say <a>", None),
                (vec!["One".into(), "Two".into()], None),
                one("Parens", None),
                one("Indented", None)
            ]
        );
        let go = "package steps\nvar _ = gauge.Step(\"Vowels <w>\", func(w string) { m.Step(1) })\nfunc init() {\n\t\
                  gauge.Step(`Raw \\n`, f)\n\tc := '\"'\n}\n";
        assert_eq!(texts(Lang::Go, go), [one("Vowels <w>", None), one("Raw \\n", None)]);
    }

    #[test]
    fn broken_sources_do_not_break_the_scan() {
        for (lang, source) in [
            (Lang::Java, "@Step(\"unterminated\n@Step(\"Next\")\nvoid next() {}"),
            (Lang::Java, "@Step("),
            (Lang::Java, "@Step(\"a\\"),
            (Lang::JavaScript, "step(`never closed"),
            (Lang::Python, "@step('''never closed"),
            (Lang::CSharp, "[Step(@\"never closed"),
            (Lang::Ruby, "step 'a',\n"),
            (Lang::Go, "x.Step(\"é\\"),
        ] {
            let _ = scan(lang, source);
        }
        assert_eq!(texts(Lang::Java, "@Step(\"unterminated\n@Step(\"Next\")\nvoid next() {}").len(), 1);
    }

    #[test]
    fn languages() {
        assert_eq!(Lang::of_path("/p/src/Steps.java"), Some(Lang::Java));
        assert_eq!(Lang::of_path("tests\\step.mjs"), Some(Lang::JavaScript));
        assert_eq!(Lang::of_path("/p/a.b/noext"), None);
        assert_eq!(Lang::extensions_of_runner("Java"), ["java", "kt"]);
        assert_eq!(Lang::extensions_of_runner("made-up").len(), Lang::EXTENSIONS.len());
    }
}
