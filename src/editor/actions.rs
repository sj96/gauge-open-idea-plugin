//! Quick fixes and refactorings: implement a step, create a concept, extract a concept.

use super::Ctx;
use crate::gauge::impls::Lang;
use crate::gauge::parse::{FileKind, Step};
use crate::gauge::step::PartKind;
use crate::gauge::text::LineIndex;
use crate::i18n::tr;
use crate::paths;
use crate::project::GaugeProject;
use openidea_plugin::providers::CodeAction;
use openidea_plugin::{Error, PickItem, Project, Range, TextEdit, host};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
struct Data {
    kind: String,
    line: usize,
    end: usize,
}

fn identifier(text: &str) -> String {
    let mut out = String::new();
    let mut upper = false;
    for ch in text.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(if upper { ch.to_ascii_uppercase() } else { ch });
            upper = false;
        } else {
            upper = !out.is_empty();
        }
    }
    if out.chars().next().is_none_or(|c| c.is_ascii_digit()) {
        out.insert(0, 'p');
    }
    out
}

/// What an implementation of a step declares: its text with named parameters, the names, and a
/// name for the method.
pub struct Signature {
    pub text: String,
    pub params: Vec<String>,
    pub method: String,
}

pub fn signature(step: &Step) -> Signature {
    let mut text = String::new();
    let mut params: Vec<String> = Vec::new();
    let mut words = String::new();
    let name = |wanted: String, params: &Vec<String>| {
        let mut name = wanted.clone();
        let mut n = 1;
        while params.contains(&name) {
            n += 1;
            name = format!("{wanted}{n}");
        }
        name
    };
    for part in &step.text.parts {
        match part.kind {
            PartKind::Text => {
                text.push_str(&part.value);
                words.push_str(&part.value);
                words.push(' ');
            }
            kind => {
                let wanted =
                    if kind == PartKind::Dynamic { identifier(&part.value) } else { format!("arg{}", params.len()) };
                let param = name(wanted, &params);
                text.push_str(&format!("<{param}>"));
                params.push(param);
            }
        }
    }
    for _ in 0..step.tables {
        let param = name("table".to_owned(), &params);
        text.push_str(&format!(" <{param}>"));
        params.push(param);
    }
    let mut method = identifier(&words.to_lowercase());
    if method == "p" {
        method = "implementation".to_owned();
    }
    method.truncate(60);
    Signature { text: text.trim().to_owned(), params, method }
}

/// The code that implements a step in `lang`, indented for where it goes.
pub fn stub(lang: Lang, signature: &Signature, indent: &str) -> String {
    let quoted = signature.text.replace('\\', "\\\\").replace('"', "\\\"");
    let list = |each: &dyn Fn(&str) -> String| signature.params.iter().map(|p| each(p)).collect::<Vec<_>>().join(", ");
    let method = &signature.method;
    let pascal = || {
        let mut chars = method.chars();
        chars.next().map(|c| c.to_ascii_uppercase().to_string() + chars.as_str()).unwrap_or_default()
    };
    let snake = || {
        let mut out = String::new();
        for ch in method.chars() {
            if ch.is_ascii_uppercase() {
                out.push('_');
            }
            out.push(ch.to_ascii_lowercase());
        }
        out
    };
    let lines: Vec<String> = match lang {
        Lang::Java => vec![
            format!("@Step(\"{quoted}\")"),
            format!("public void {method}({}) {{", list(&|p| format!("Object {p}"))),
            "    throw new UnsupportedOperationException(\"Not implemented\");".to_owned(),
            "}".to_owned(),
        ],
        Lang::Kotlin => vec![
            format!("@Step(\"{quoted}\")"),
            format!("fun {method}({}) {{", list(&|p| format!("{p}: Any"))),
            "    TODO(\"Not implemented\")".to_owned(),
            "}".to_owned(),
        ],
        Lang::CSharp => vec![
            format!("[Step(\"{quoted}\")]"),
            format!("public void {}({})", pascal(), list(&|p| format!("string {p}"))),
            "{".to_owned(),
            "    throw new System.NotImplementedException();".to_owned(),
            "}".to_owned(),
        ],
        // gauge-ts: a method with a decorator, in the class of the file.
        Lang::TypeScript if !indent.is_empty() => vec![
            format!("@Step(\"{quoted}\")"),
            format!("public async {method}({}) {{", list(&|p| format!("{p}: any"))),
            "  throw new Error(\"Not implemented\");".to_owned(),
            "}".to_owned(),
        ],
        Lang::JavaScript | Lang::TypeScript => vec![
            format!("step(\"{quoted}\", async function ({}) {{", list(&|p| p.to_owned())),
            "    throw new Error(\"Not implemented\");".to_owned(),
            "});".to_owned(),
        ],
        Lang::Python => vec![
            format!("@step(\"{quoted}\")"),
            format!("def {}({}):", snake(), list(&|p| p.to_owned())),
            "    assert False, \"Not implemented\"".to_owned(),
        ],
        Lang::Ruby => {
            let params = list(&|p| p.to_owned());
            let block = if params.is_empty() { String::new() } else { format!(" |{params}|") };
            vec![
                format!("step '{}' do{block}", signature.text.replace('\\', "\\\\").replace('\'', "\\'")),
                "  raise 'Unimplemented Step'".to_owned(),
                "end".to_owned(),
            ]
        }
        Lang::Go => vec![
            format!("var _ = gauge.Step(\"{quoted}\", func({}) {{", list(&|p| format!("{p} string"))),
            "\tpanic(\"not implemented\")".to_owned(),
            "})".to_owned(),
        ],
    };
    lines.iter().map(|line| format!("{indent}{line}\n")).collect()
}

/// Where a new implementation goes in a source file, and how far it is indented.
pub fn insertion(lang: Lang, text: &str) -> (usize, &'static str) {
    let braces: Vec<usize> = text.char_indices().filter(|(_, c)| *c == '}').map(|(i, _)| i).collect();
    let line_start = |at: usize| text[..at].rfind('\n').map_or(0, |i| i + 1);
    match lang {
        Lang::Java | Lang::Kotlin => match braces.last() {
            Some(last) => (line_start(*last), "    "),
            None => (text.len(), ""),
        },
        Lang::CSharp => {
            let scoped = text.lines().any(|l| l.trim_start().starts_with("namespace ") && !l.trim_end().ends_with(';'));
            match (scoped, braces.len()) {
                (true, n) if n >= 2 => (line_start(braces[n - 2]), "        "),
                (_, n) if n >= 1 => (line_start(braces[n - 1]), "    "),
                _ => (text.len(), ""),
            }
        }
        Lang::TypeScript if text.contains("class ") => match braces.last() {
            Some(last) => (line_start(*last), "  "),
            None => (text.len(), ""),
        },
        _ => (text.len(), ""),
    }
}

/// `text` of a source file with the implementation of a step added, and the place of the
/// line to write next: the body of the new method, selected, so that typing replaces it.
pub fn placed(lang: Lang, text: &str, signature: &Signature) -> (String, Range) {
    let (at, indent) = insertion(lang, text);
    let mut addition = stub(lang, signature, indent);
    // Which line of the stub is its body.
    let body = match lang {
        Lang::Java | Lang::Kotlin | Lang::Python => 2,
        Lang::CSharp => 3,
        Lang::TypeScript if !indent.is_empty() => 2,
        _ => 1,
    };
    let before = &text[..at];
    let mut lead = String::new();
    if !before.is_empty() && !before.ends_with('\n') {
        lead.push('\n');
    }
    // An empty line before it, except right after the brace that opens the class.
    let opens = before.trim_end().ends_with('{');
    if !before.trim().is_empty() && !opens && !before.ends_with("\n\n") {
        lead.push('\n');
    }
    addition.insert_str(0, &lead);
    let mut out = String::with_capacity(text.len() + addition.len());
    out.push_str(before);
    out.push_str(&addition);
    out.push_str(&text[at..]);
    let first = out[..at + lead.len()].matches('\n').count() + body;
    let line = out.lines().nth(first).unwrap_or_default();
    let from = line.len() - line.trim_start().len();
    let to = line.trim_end().len();
    let col = |bytes: usize| line[..bytes].encode_utf16().count() as u32;
    let range = Range {
        start: openidea_plugin::Position::new(first as u32, col(from)),
        end: openidea_plugin::Position::new(first as u32, col(to)),
    };
    (out, range)
}

/// The folder step implementations of a runner are kept in, where the project has none yet.
fn home_of(runner: &str) -> (&'static str, &'static str) {
    match runner.to_ascii_lowercase().as_str() {
        "java" => ("src/test/java", "StepImplementation.java"),
        "kotlin" => ("src/test/kotlin", "StepImplementation.kt"),
        "csharp" | "dotnet" => ("", "StepImplementation.cs"),
        "js" | "javascript" => ("tests", "step_implementation.js"),
        "ts" | "typescript" => ("tests", "StepImplementation.ts"),
        "python" => ("step_impl", "step_impl.py"),
        "ruby" => ("step_implementations", "step_implementation.rb"),
        "go" => ("stepImpl", "step_implementation.go"),
        _ => ("", "StepImplementation.java"),
    }
}

/// The path offered for a new file of step implementations: beside the file that has most
/// of them (`files` is in that order), else where the runner keeps them; a name no file has.
pub fn new_path(runner: &str, files: &[String], taken: impl Fn(&str) -> bool) -> String {
    let (home, default) = home_of(runner);
    let (folder, name) = match files.first() {
        Some(first) => {
            let extension = paths::extension(first);
            let stem = default.rsplit_once('.').map_or(default, |(stem, _)| stem);
            (paths::parent(first).to_owned(), format!("{stem}.{extension}"))
        }
        None => (home.to_owned(), default.to_owned()),
    };
    let (stem, extension) = name.rsplit_once('.').unwrap_or((&name, ""));
    let at = |n: usize| {
        let name = if n == 1 { format!("{stem}.{extension}") } else { format!("{stem}{n}.{extension}") };
        if folder.is_empty() { name } else { format!("{folder}/{name}") }
    };
    (1..1000).map(at).find(|path| !taken(path)).unwrap_or_else(|| at(1))
}

/// An identifier a class can have, from the name of its file.
fn class_name(rel: &str) -> String {
    let name = paths::name(rel);
    let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
    let mut out = String::new();
    let mut upper = true;
    for ch in stem.chars() {
        if ch.is_alphanumeric() {
            out.push(if upper { ch.to_ascii_uppercase() } else { ch });
            upper = false;
        } else {
            upper = true;
        }
    }
    if out.is_empty() || out.starts_with(|c: char| c.is_ascii_digit()) {
        out.insert_str(0, "Steps");
    }
    out
}

/// What a new file of step implementations starts with: what the runner needs to find
/// steps in it. `sibling` is a file of the same folder: its package or namespace is taken.
pub fn new_file(lang: Lang, rel: &str, sibling: Option<&str>) -> String {
    let class = class_name(rel);
    let line_of = |word: &str| {
        sibling?.lines().map(str::trim).find(|l| l.starts_with(word)).map(|l| l.trim_end_matches([';', '{', ' ']).to_owned())
    };
    // (A Java or Kotlin file without a sibling: the folders under the source root.)
    let package = || {
        line_of("package ").or_else(|| {
            let folder = paths::parent(rel);
            let under = ["src/test/java/", "src/test/kotlin/", "src/main/java/", "src/main/kotlin/"]
                .iter()
                .find_map(|root| folder.strip_prefix(root));
            under.filter(|p| !p.is_empty()).map(|p| format!("package {}", p.replace('/', ".")))
        })
    };
    match lang {
        Lang::Java => {
            let package = package().map(|p| format!("{p};\n\n")).unwrap_or_default();
            format!("{package}import com.thoughtworks.gauge.Step;\n\npublic class {class} {{\n}}\n")
        }
        Lang::Kotlin => {
            let package = package().map(|p| format!("{p}\n\n")).unwrap_or_default();
            format!("{package}import com.thoughtworks.gauge.Step\n\nclass {class} {{\n}}\n")
        }
        Lang::CSharp => {
            let namespace = line_of("namespace ").unwrap_or_else(|| "namespace Steps".to_owned());
            format!("using Gauge.CSharp.Lib.Attribute;\n\n{namespace}\n{{\n    public class {class}\n    {{\n    }}\n}}\n")
        }
        Lang::JavaScript => "/* globals gauge*/\n\"use strict\";\n".to_owned(),
        Lang::TypeScript => format!("import {{ Step }} from \"gauge-ts\";\n\nexport default class {class} {{\n}}\n"),
        Lang::Python => "from getgauge.python import step\n".to_owned(),
        Lang::Ruby => String::new(),
        Lang::Go => {
            let package = line_of("package ").unwrap_or_else(|| "package stepImpl".to_owned());
            format!("{package}\n\nimport \"github.com/getgauge-contrib/gauge-go/gauge\"\n")
        }
    }
}

/// The line of the step the action *Create step implementation* is about, when `action` is that one.
pub fn implement_line(action: &CodeAction) -> Option<usize> {
    let data = serde_json::from_str::<Data>(action.data.as_deref()?).ok()?;
    (data.kind == "implement").then_some(data.line)
}

fn step_lines(ctx: &Ctx, selection: Range) -> Vec<Step> {
    let (from, to) = (selection.start.line as usize, selection.end.line as usize);
    ctx.doc.steps().into_iter().filter(|s| s.line <= to && s.end_line >= from).cloned().collect()
}

const EDIT_TABLE: &str = "edit-table";

const OPEN_DATA: &str = "open-data";

/// The first line of the table the action Edit Table… is about, when `action` is that one.
pub fn table_line(action: &CodeAction) -> Option<usize> {
    let data = serde_json::from_str::<Data>(action.data.as_deref()?).ok()?;
    (data.kind == EDIT_TABLE).then_some(data.line)
}

/// The data file an action on a step opens or makes: the command (`edit-table` for a CSV
/// file, `open-data` for a text file), the line of the step and the file as written there.
pub fn data_file(action: &CodeAction) -> Option<(&'static str, usize, String)> {
    let data = serde_json::from_str::<Data>(action.data.as_deref()?).ok()?;
    let (kind, path) = data.kind.split_once('\n')?;
    let command = [EDIT_TABLE, OPEN_DATA].into_iter().find(|known| *known == kind)?;
    Some((command, data.line, path.to_owned()))
}

fn action(title: String, kind: &str, preferred: bool, data: &Data) -> CodeAction {
    CodeAction {
        title,
        kind: Some(kind.to_owned()),
        preferred,
        edits: Vec::new(),
        data: serde_json::to_string(data).ok(),
    }
}

/// What can be done about the selected lines.
pub fn offer(ctx: &Ctx, selection: Range) -> Vec<CodeAction> {
    let mut out = Vec::new();
    // Dashes where a tear down was meant: the line becomes underscores, as many as there were dashes.
    if let Some(line) = super::diagnostics::dashes_for_teardown(ctx)
        && (selection.start.line as usize..=selection.end.line as usize).contains(&line)
    {
        let span = ctx.index.line_span(line);
        let text = &ctx.text[span.clone()];
        let start = span.start + (text.len() - text.trim_start().len());
        let dashes = text.trim().len();
        let edit = TextEdit { range: ctx.range(start..start + dashes), text: "_".repeat(dashes) };
        out.push(CodeAction {
            title: tr("Make this line the tear down (___)", "Đổi dòng này thành tear down (___)").to_owned(),
            kind: Some("quickfix".to_owned()),
            preferred: true,
            edits: vec![(ctx.path.clone(), vec![edit])],
            data: None,
        });
    }
    // A table at the caret: it opens as a grid in the dialog Edit Table.
    if let Some(grid) = super::table::at(&ctx.doc, selection.start.line as usize) {
        let data = Data { kind: EDIT_TABLE.to_owned(), line: grid.start, end: grid.end };
        out.push(action(tr("Edit Table…", "Sửa bảng…").to_owned(), "quickfix", true, &data));
    }
    // A step that takes a file: the CSV file opens in the same dialog, the text file in an
    // editor, and a file that is not there is made. The first is the answer to an error
    // on the parameter (`users.csv doesn't exist`), so it comes first in the list.
    else {
        let line = selection.start.line as usize;
        for mark in super::features::data_marks(ctx).into_iter().filter(|m| m.line == line) {
            let kind = if mark.table { EDIT_TABLE } else { OPEN_DATA };
            let data = Data { kind: format!("{kind}\n{}", mark.path), line, end: line };
            let title = match (mark.table, mark.about.is_some()) {
                (true, true) => format!("{}: {}…", tr("Edit Table", "Sửa bảng"), mark.name),
                (false, true) => format!("{} {}", tr("Open", "Mở"), mark.name),
                (true, false) => format!("{} {}…", tr("Create", "Tạo"), mark.name),
                (false, false) => format!("{} {}", tr("Create", "Tạo"), mark.name),
            };
            out.push(action(title, "quickfix", true, &data));
        }
    }
    let Some(gauge) = ctx.gauge else { return out };
    let steps = step_lines(ctx, selection);
    if gauge.is_complete() {
        for step in steps.iter().filter(|s| s.is_valid() && !gauge.is_defined(&s.value())).take(3) {
            let data = |kind: &str| Data { kind: kind.to_owned(), line: step.line, end: step.end_line };
            let shown = step.text.display();
            let implement = format!("{} '{shown}'", tr("Create step implementation for", "Tạo cài đặt cho step"));
            out.push(action(implement, "quickfix", true, &data("implement")));
            let concept = format!("{} '{shown}'", tr("Create concept", "Tạo concept"));
            out.push(action(concept, "quickfix", false, &data("concept")));
        }
    }
    let selected = selection.start != selection.end;
    if selected && let (Some(first), Some(last)) = (steps.first(), steps.last()) {
        let scope = |line: usize| match ctx.kind {
            FileKind::Spec => ctx.doc.scenario_at(line).map(|s| s.heading.line),
            FileKind::Concept => ctx.doc.concept_at(line).map(|c| c.heading.line),
        };
        if scope(first.line) == scope(last.line) && steps.iter().all(|s| s.is_valid()) {
            let data = Data { kind: "extract".to_owned(), line: first.line, end: last.end_line };
            out.push(action(
                tr("Extract concept…", "Tách thành concept…").to_owned(),
                "refactor.extract",
                false,
                &data,
            ));
        }
    }
    out
}

/// Asks which file of `files` to write to.
fn choose(title: &str, files: Vec<String>) -> Result<String, Error> {
    match files.len() {
        0 => Err(Error::NotFound(title.to_owned())),
        1 => Ok(files.into_iter().next().unwrap_or_default()),
        _ => {
            let items: Vec<PickItem> = files.iter().map(|f| PickItem::new(f, paths::name(f)).description(f)).collect();
            host::pick(title, &items)?.ok_or(Error::Cancelled)
        }
    }
}

/// An edit that adds `addition` to the file `rel`, at `at` (the end when `None`).
fn append(
    gauge: &GaugeProject,
    project: &Project,
    rel: &str,
    place: impl FnOnce(&str) -> (usize, String),
) -> Result<(String, Vec<TextEdit>), Error> {
    let host_path = paths::join(&gauge.prefix, rel);
    let text = project.read_file(&host_path)?;
    let (at, mut addition) = place(&text);
    let before = &text[..at];
    if !before.is_empty() && !before.ends_with('\n') {
        addition.insert(0, '\n');
    }
    if !before.trim().is_empty() && !before.ends_with("\n\n") && !addition.starts_with("\n\n") {
        addition.insert(0, '\n');
    }
    let position = LineIndex::new(&text).position(at);
    Ok((gauge.absolute(rel), vec![TextEdit { range: Range { start: position, end: position }, text: addition }]))
}

fn concept_files(gauge: &GaugeProject) -> Vec<String> {
    let mut files: Vec<String> = gauge.concepts().map(|(file, _)| file.to_owned()).collect();
    files.dedup();
    files
}

/// The edits of an action the user picked.
pub fn resolve(ctx: &Ctx, mut action: CodeAction) -> Result<CodeAction, Error> {
    let (Some(gauge), Some(project)) = (ctx.gauge, ctx.host.as_ref()) else { return Ok(action) };
    let Some(data) = action.data.as_deref().and_then(|d| serde_json::from_str::<Data>(d).ok()) else {
        return Ok(action);
    };
    let steps: Vec<&Step> =
        ctx.doc.steps().into_iter().filter(|s| s.line >= data.line && s.end_line <= data.end).collect();
    let first = *steps.first().ok_or(Error::Stale)?;
    match data.kind.as_str() {
        "concept" => {
            let title = tr("Concept file", "File concept");
            let file = choose(title, concept_files(gauge)).map_err(|error| match error {
                Error::NotFound(_) => Error::Failed(
                    tr(
                        "No concept file found. Create one with 'Gauge: New Concept File' first.",
                        "Chưa có file concept nào. Hãy tạo bằng lệnh 'Gauge: New Concept File' trước.",
                    )
                    .to_owned(),
                ),
                other => other,
            })?;
            let heading = signature(first).text;
            action.edits = vec![append(gauge, project, &file, |text| (text.len(), format!("# {heading}\n* \n")))?];
        }
        "extract" => {
            let name = host::input(tr("Concept name", "Tên concept"), None)?.ok_or(Error::Cancelled)?;
            let name = name.trim().trim_start_matches('#').trim().to_owned();
            if name.is_empty() {
                return Err(Error::Cancelled);
            }
            // The dynamic parameters the steps take from around them become the concept's.
            let mut params: Vec<String> = Vec::new();
            for step in &steps {
                for part in step.text.parts.iter().filter(|p| p.kind == PartKind::Dynamic) {
                    if !params.contains(&part.value) {
                        params.push(part.value.clone());
                    }
                }
            }
            let arguments: String = params.iter().map(|p| format!(" <{p}>")).collect();
            let from = ctx.index.line_span(data.line).start;
            let to = ctx.index.line_span(data.end).end;
            let body = ctx.text[from..to].lines().map(str::trim_start).collect::<Vec<_>>().join("\n");
            let concept = format!("# {name}{arguments}\n{body}\n");
            let own = ctx.kind == FileKind::Concept;
            let file =
                if own { ctx.rel.clone() } else { choose(tr("Concept file", "File concept"), concept_files(gauge))? };
            let indent = &ctx.text[from..ctx.index.line_span(data.line).end];
            let indent = &indent[..indent.len() - indent.trim_start().len()];
            let usage = TextEdit { range: ctx.range(from..to), text: format!("{indent}* {name}{arguments}") };
            if own {
                let end = ctx.index.position(ctx.text.len());
                let lead = if ctx.text.ends_with("\n\n") {
                    ""
                } else if ctx.text.ends_with('\n') {
                    "\n"
                } else {
                    "\n\n"
                };
                let added = TextEdit { range: Range { start: end, end }, text: format!("{lead}{concept}") };
                action.edits = vec![(ctx.path.clone(), vec![usage, added])];
            } else {
                action.edits =
                    vec![(ctx.path.clone(), vec![usage]), append(gauge, project, &file, |text| (text.len(), concept))?];
            }
        }
        _ => {}
    }
    Ok(action)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::Workspace;
    use openidea_plugin::Position;
    use openidea_plugin::mock::MockHost;
    use std::time::Duration;

    const JAVA: &str = "class A {\n    @Step(\"Open <page> page\")\n    public void open(String p) {}\n}\n";
    const SPEC: &str =
        "# S\n## A\n* Open \"home\" page\n* Sign in as \"amy\" with <file:a.txt>\n* Check <name> is in\n";

    #[test]
    fn writes_stubs() {
        let signature =
            Signature { text: "Sign in as <arg0>".into(), params: vec!["arg0".into()], method: "signInAs".into() };
        assert!(
            stub(Lang::Java, &signature, "    ")
                .starts_with("    @Step(\"Sign in as <arg0>\")\n    public void signInAs(Object arg0) {\n")
        );
        assert!(stub(Lang::Python, &signature, "").contains("def sign_in_as(arg0):"));
        assert!(stub(Lang::CSharp, &signature, "").contains("public void SignInAs(string arg0)"));
        assert!(stub(Lang::Ruby, &signature, "").starts_with("step 'Sign in as <arg0>' do |arg0|\n"));
        assert!(
            stub(Lang::JavaScript, &signature, "").starts_with("step(\"Sign in as <arg0>\", async function (arg0) {")
        );
        assert!(stub(Lang::Go, &signature, "").contains("func(arg0 string)"));
        assert_eq!(insertion(Lang::Java, JAVA), (JAVA.len() - 2, "    "));
        let cs = "namespace N\n{\n    class A\n    {\n    }\n}\n";
        assert_eq!(insertion(Lang::CSharp, cs), (cs.find("    }").unwrap(), "        "));
    }

    /// The step goes into the class of the file, and the place to go on writing is the
    /// body of the new method, all of it (typing replaces the line that says "not implemented").
    #[test]
    fn places_a_step_and_says_where_to_write_on() {
        let signature = Signature { text: "Sign in as <arg0>".into(), params: vec!["arg0".into()], method: "signInAs".into() };
        let (java, body) = placed(Lang::Java, JAVA, &signature);
        assert_eq!(
            java,
            "class A {\n    @Step(\"Open <page> page\")\n    public void open(String p) {}\n\n    @Step(\"Sign in as <arg0>\")\n    public void signInAsWith(Object arg0) {\n        throw new UnsupportedOperationException(\"Not implemented\");\n    }\n}\n"
                .replace("signInAsWith", "signInAs")
        );
        assert_eq!((body.start, body.end), (Position::new(6, 8), Position::new(6, 67)));
        // A file just made: no empty line after the brace that opens the class.
        let fresh = new_file(Lang::Java, "src/test/java/shop/cart/CartSteps.java", None);
        assert_eq!(fresh, "package shop.cart;\n\nimport com.thoughtworks.gauge.Step;\n\npublic class CartSteps {\n}\n");
        let (java, body) = placed(Lang::Java, &fresh, &signature);
        assert!(java.contains("public class CartSteps {\n    @Step(\"Sign in as <arg0>\")\n"), "{java}");
        assert_eq!(body.start, Position::new(7, 8));
        // The package of a file beside it wins over the folders.
        assert!(new_file(Lang::Java, "src/x/B.java", Some("package shop;\nclass A {}")).starts_with("package shop;\n"));
        // The other runners: what they need to find the step, and the body line.
        let python = new_file(Lang::Python, "step_impl/cart.py", None);
        let (text, body) = placed(Lang::Python, &python, &signature);
        assert_eq!(text, "from getgauge.python import step\n\n@step(\"Sign in as <arg0>\")\ndef sign_in_as(arg0):\n    assert False, \"Not implemented\"\n");
        assert_eq!((body.start, body.end), (Position::new(4, 4), Position::new(4, 35)));
        let ts = new_file(Lang::TypeScript, "tests/cart-steps.ts", None);
        let (text, body) = placed(Lang::TypeScript, &ts, &signature);
        assert_eq!(
            text,
            "import { Step } from \"gauge-ts\";\n\nexport default class CartSteps {\n  @Step(\"Sign in as <arg0>\")\n  public async signInAs(arg0: any) {\n    throw new Error(\"Not implemented\");\n  }\n}\n"
        );
        assert_eq!(body.start, Position::new(5, 4));
        let (text, body) = placed(Lang::JavaScript, &new_file(Lang::JavaScript, "tests/a.js", None), &signature);
        assert!(text.ends_with("\nstep(\"Sign in as <arg0>\", async function (arg0) {\n    throw new Error(\"Not implemented\");\n});\n"), "{text}");
        assert_eq!(body.start.line as usize, text.lines().position(|l| l.contains("throw")).unwrap());
        let (text, body) = placed(Lang::Ruby, "", &signature);
        assert_eq!(text.lines().nth(body.start.line as usize), Some("  raise 'Unimplemented Step'"));
        let cs = new_file(Lang::CSharp, "Cart.cs", None);
        let (text, body) = placed(Lang::CSharp, &cs, &signature);
        assert_eq!(text.lines().nth(body.start.line as usize).map(str::trim), Some("throw new System.NotImplementedException();"));
        assert!(text.contains("    public class Cart\n    {\n        [Step("), "{text}");
    }

    /// The path offered for a new file: beside the file with most steps, a name not taken;
    /// without any such file, where the runner keeps its steps.
    #[test]
    fn offers_a_place_for_a_new_file() {
        let none = |_: &str| false;
        assert_eq!(new_path("java", &[], none), "src/test/java/StepImplementation.java");
        assert_eq!(new_path("python", &[], none), "step_impl/step_impl.py");
        let files = ["src/test/java/shop/Steps.java".to_owned()];
        assert_eq!(new_path("java", &files, none), "src/test/java/shop/StepImplementation.java");
        let taken = |path: &str| path.ends_with("/StepImplementation.java");
        assert_eq!(new_path("java", &files, taken), "src/test/java/shop/StepImplementation2.java");
        assert_eq!(new_path("java", &["src/k/S.kt".to_owned()], none), "src/k/StepImplementation.kt");
    }

    #[test]
    fn turns_dashes_into_a_tear_down() {
        let host = MockHost::install();
        host.add_file("manifest.json", "{\"Language\": \"java\", \"Plugins\": []}");
        let text = "# S\n\n## A\n* Open\n   ----\n* Close\n";
        host.add_file("specs/a.spec", text);
        let mut workspace = Workspace::default();
        let mut cache = None;
        let ctx = Ctx::open(&mut workspace, &mut cache, "/project/specs/a.spec", Some(1), text, Duration::from_secs(5))
            .unwrap();
        let on = |line: u32| Range { start: Position::new(line, 0), end: Position::new(line, 0) };
        let offered = offer(&ctx, on(4));
        let fix = offered.iter().find(|a| a.title.contains("tear down")).expect("the quick fix on the line of dashes");
        assert!(fix.preferred);
        let (path, edits) = &fix.edits[0];
        assert_eq!(path, "/project/specs/a.spec");
        assert_eq!(
            (edits[0].range.start, edits[0].range.end, edits[0].text.as_str()),
            (Position::new(4, 3), Position::new(4, 7), "____")
        );
        assert!(offer(&ctx, on(3)).iter().all(|a| !a.title.contains("tear down")));
    }

    #[test]
    fn implements_a_step_and_extracts_a_concept() {
        let host = MockHost::install();
        host.add_file("manifest.json", "{\"Language\": \"java\"}");
        host.add_file("src/A.java", JAVA);
        host.add_file("specs/c.cpt", "# Existing\n* Open \"x\" page\n");
        host.add_file("specs/a.spec", SPEC);
        let mut workspace = Workspace::default();
        let mut cache = None;
        let ctx = Ctx::open(&mut workspace, &mut cache, "/project/specs/a.spec", Some(1), SPEC, Duration::from_secs(5))
            .unwrap();
        let line = |n: u32| Range { start: Position::new(n, 2), end: Position::new(n, 2) };
        assert!(offer(&ctx, line(2)).is_empty());
        let mut offered = offer(&ctx, line(3));
        // (The file the step takes is not there: making it comes first.)
        assert_eq!(offered.remove(0).title, "Create a.txt");
        assert_eq!(offered.len(), 2);
        assert!(offered[0].title.contains("Sign in as \"amy\" with <file:a.txt>"), "{}", offered[0].title);

        // (Where the step is implemented is asked by the plugin: see `create_step`.)
        assert_eq!(implement_line(&offered[0]), Some(3));
        assert_eq!(implement_line(&offered[1]), None);

        let concept = resolve(&ctx, offered[1].clone()).unwrap();
        assert_eq!(concept.edits[0].0, "/project/specs/c.cpt");
        assert_eq!(concept.edits[0].1[0].text, "\n# Sign in as <arg0> with <arg1>\n* \n");

        let selection = Range { start: Position::new(3, 0), end: Position::new(4, 5) };
        let extract =
            offer(&ctx, selection).into_iter().find(|a| a.kind.as_deref() == Some("refactor.extract")).unwrap();
        host.answer_next_prompt(Some(&["Enter the site"]));
        let extracted = resolve(&ctx, extract).unwrap();
        assert_eq!(extracted.edits[0].1[0].text, "* Enter the site <name>");
        assert_eq!(
            extracted.edits[1].1[0].text,
            "\n# Enter the site <name>\n* Sign in as \"amy\" with <file:a.txt>\n* Check <name> is in\n"
        );
    }
}
