//! What the preview page of a specification shows: its scenarios and steps as they are
//! executed, with the data they run on.
//!
//! A specification with a data table runs once for each row, and a scenario with a table of
//! its own once for each of its rows. The page lets the user go through the rows and writes
//! the values of the chosen row in place of the `<dynamic>` parameters, so the model keeps
//! the rows and the parameter names apart; concepts are expanded here, with the arguments of
//! the step that uses them, and the files special parameters name (`<table:…>`, `<file:…>`)
//! come along with their content.

use crate::editor::Ctx;
use crate::gauge::parse::{DataFile, Document, FileKind, NoFiles, Step, Table};
use crate::gauge::step::{self, PartKind};
use crate::paths;
use serde_json::{Map, Value, json};
use std::collections::HashMap;
use std::rc::Rc;

/// Rows of one table the page gets; the count of all of them is told.
const MAX_ROWS: usize = 500;
/// Longest cell and longest text of a file the page gets (bytes).
const MAX_CELL: usize = 2000;
const MAX_TEXT: usize = 64 << 10;
/// How deep concepts are expanded, and how many steps are shown at most.
const MAX_DEPTH: usize = 6;
const MAX_STEPS: usize = 3000;
/// Data files read for one preview.
const MAX_FILES: usize = 40;

fn clip(text: &str, limit: usize) -> String {
    if text.len() <= limit {
        return text.to_owned();
    }
    let mut cut = limit;
    while !text.is_char_boundary(cut) {
        cut -= 1;
    }
    format!("{}…", &text[..cut])
}

/// The records of a CSV file as Gauge reads them: fields may be quoted (and then hold
/// delimiters, line breaks and `""`), lines starting with `#` are comments, empty lines
/// are skipped.
pub fn csv_records(text: &str, delimiter: &str) -> Vec<Vec<String>> {
    let delimiter = delimiter.chars().next().unwrap_or(',');
    let mut records = Vec::new();
    let mut record: Vec<String> = Vec::new();
    let mut field = String::new();
    let mut chars = text.trim_start_matches('\u{feff}').chars().peekable();
    // At the start of a line, of a field; inside quotes.
    let (mut line_start, mut field_start, mut quoted) = (true, true, false);
    while let Some(c) = chars.next() {
        if quoted {
            match c {
                '"' if chars.peek() == Some(&'"') => {
                    field.push('"');
                    chars.next();
                }
                '"' => quoted = false,
                '\r' if chars.peek() == Some(&'\n') => {}
                c => field.push(c),
            }
            continue;
        }
        if line_start && c == '#' {
            while chars.next_if(|c| *c != '\n').is_some() {}
            chars.next();
            continue;
        }
        match c {
            '\r' if chars.peek() == Some(&'\n') => {}
            '\n' => {
                if !(line_start && field.is_empty()) {
                    record.push(std::mem::take(&mut field));
                    records.push(std::mem::take(&mut record));
                }
                (line_start, field_start) = (true, true);
            }
            '"' if field_start => (quoted, line_start, field_start) = (true, false, false),
            c if c == delimiter => {
                record.push(std::mem::take(&mut field));
                (line_start, field_start) = (false, true);
            }
            c => {
                field.push(c);
                (line_start, field_start) = (false, false);
            }
        }
    }
    if !line_start {
        record.push(field);
        records.push(record);
    }
    records
}

/// A table for the page: its first rows, and how many there are.
fn table_json(headers: Vec<String>, rows: Vec<Vec<String>>) -> Map<String, Value> {
    let total = rows.len();
    let rows: Vec<Vec<String>> =
        rows.into_iter().take(MAX_ROWS).map(|r| r.iter().map(|c| clip(c, MAX_CELL)).collect()).collect();
    let mut map = Map::new();
    map.insert("headers".into(), json!(headers));
    map.insert("rows".into(), json!(rows));
    map.insert("total".into(), json!(total));
    map
}

fn inline_table(table: &Table) -> Map<String, Value> {
    let headers = table.headers.iter().map(|c| c.value.clone()).collect();
    let rows = table.rows.iter().map(|r| r.cells.iter().map(|c| c.value.clone()).collect()).collect();
    let mut map = table_json(headers, rows);
    map.insert("line".into(), json!(table.line));
    map.insert("lines".into(), json!(table.rows.iter().take(MAX_ROWS).map(|r| r.line).collect::<Vec<_>>()));
    map
}

/// The name in a table cell that is a dynamic parameter (`<name>`).
fn dynamic_cell(cell: &str) -> Option<&str> {
    let name = cell.strip_prefix('<')?.strip_suffix('>')?.trim();
    (!name.is_empty() && !name.contains(['<', '>', ':'])).then_some(name)
}

struct Builder<'a> {
    ctx: &'a Ctx<'a>,
    /// What special parameters name, by the parameter (`table:users.csv`).
    files: Map<String, Value>,
    /// Concept files parsed for this preview, by path in the Gauge project.
    concepts: HashMap<String, Option<Rc<Document>>>,
    steps: usize,
    read: usize,
}

impl Builder<'_> {
    fn read(&mut self, path: &str) -> Result<(String, String), String> {
        let (Some(gauge), Some(host)) = (self.ctx.gauge, self.ctx.host.as_ref()) else {
            return Err("Data files are read in a Gauge project (no manifest.json found).".to_owned());
        };
        if self.read >= MAX_FILES {
            return Err("Too many data files to show.".to_owned());
        }
        self.read += 1;
        let (rel, text) = gauge.read_data(host, path)?;
        Ok((gauge.absolute(&rel), text))
    }

    fn csv(&mut self, path: &str) -> Map<String, Value> {
        let delimiter = self.ctx.gauge.map_or(",", |g| g.config.csv_delimiter.as_str()).to_owned();
        let mut map = match self.read(path) {
            Ok((file, text)) => {
                let mut records = csv_records(&text, &delimiter).into_iter();
                let headers = records.next().unwrap_or_default();
                let mut map = table_json(headers, records.collect());
                map.insert("file".into(), json!(file));
                map
            }
            Err(error) => {
                let mut map = table_json(Vec::new(), Vec::new());
                map.insert("error".into(), json!(error));
                map
            }
        };
        map.insert("path".into(), json!(path));
        map
    }

    /// The data table a specification or a scenario runs on.
    fn data(&mut self, table: Option<&Table>, file: Option<&DataFile>) -> Value {
        if let Some(table) = table {
            let mut map = inline_table(table);
            map.insert("kind".into(), json!("inline"));
            return Value::Object(map);
        }
        let Some(file) = file else { return Value::Null };
        let mut map = self.csv(&file.path);
        map.insert("kind".into(), json!("csv"));
        map.insert("line".into(), json!(file.line));
        Value::Object(map)
    }

    /// Reads what a special parameter names, once.
    fn special(&mut self, value: &str) {
        if self.files.contains_key(value) {
            return;
        }
        let Some((kind, path)) = step::special(value) else { return };
        let entry = match kind {
            "table" => {
                let mut map = self.csv(path);
                map.insert("kind".into(), json!("table"));
                Value::Object(map)
            }
            "file" => match self.read(path) {
                Ok((file, text)) => json!({
                    "kind": "file", "path": path, "file": file, "size": text.len(),
                    "lines": text.lines().count(), "text": clip(&text, MAX_TEXT),
                }),
                Err(error) => json!({ "kind": "file", "path": path, "error": error }),
            },
            _ => json!({ "kind": kind, "path": path, "error": format!("Gauge has no parameter type '{kind}'.") }),
        };
        self.files.insert(value.to_owned(), entry);
    }

    /// The concept file `rel` of the Gauge project, parsed.
    fn concept_file(&mut self, rel: &str) -> Option<Rc<Document>> {
        if let Some(known) = self.concepts.get(rel) {
            return known.clone();
        }
        let (gauge, host) = (self.ctx.gauge?, self.ctx.host.as_ref()?);
        let parsed = host
            .read_file(&gauge.host_path(rel))
            .ok()
            .map(|text| Rc::new(Document::parse(FileKind::Concept, &text, gauge.config.options(), &NoFiles)));
        self.concepts.insert(rel.to_owned(), parsed.clone());
        parsed
    }

    /// A step for the page. `bound` holds the arguments of the concept the step is in, by
    /// parameter name; `file` is the concept file of the step, for a step not of the document.
    fn step(
        &mut self,
        step: &Step,
        bound: &HashMap<String, Value>,
        file: Option<&str>,
        stack: &mut Vec<String>,
    ) -> Value {
        self.steps += 1;
        let mut out = Map::new();
        out.insert("line".into(), json!(step.line));
        if let Some(file) = file {
            out.insert("file".into(), json!(file));
        }
        if let Some(error) = &step.text.error {
            out.insert("error".into(), json!(error.message));
        }
        let mut parts = Vec::new();
        let mut table = step.table.as_ref().map(|table| {
            let mut map = inline_table(table);
            // A cell that names a parameter of the concept gets its argument.
            if let Some(Value::Array(rows)) = map.get_mut("rows") {
                for cell in rows.iter_mut().filter_map(Value::as_array_mut).flatten() {
                    let argument = cell.as_str().and_then(dynamic_cell).and_then(|name| bound.get(name));
                    match argument.map(|a| (a["k"].as_str().unwrap_or_default(), a["v"].as_str().unwrap_or_default())) {
                        Some(("s", value)) => *cell = json!(value),
                        Some(("d", name)) => *cell = json!(format!("<{name}>")),
                        Some(("x", value)) => *cell = json!(format!("<{value}>")),
                        _ => {}
                    }
                }
            }
            Value::Object(map)
        });
        // A cell may name a file as well: `<file:note.txt>`, `<table:fees.csv>`.
        let named: Vec<String> = table
            .iter()
            .filter_map(|t| t["rows"].as_array())
            .flatten()
            .filter_map(Value::as_array)
            .flatten()
            .filter_map(|cell| cell.as_str()?.strip_prefix('<')?.strip_suffix('>'))
            .filter(|inner| step::special(inner).is_some_and(|(kind, _)| step::is_known_special(kind)))
            .map(str::to_owned)
            .collect();
        for inner in named {
            self.special(&inner);
        }
        for part in &step.text.parts {
            let piece = match part.kind {
                PartKind::Text => json!({ "k": "t", "v": part.value }),
                PartKind::Static => json!({ "k": "s", "v": part.value }),
                PartKind::Special => {
                    self.special(&part.value);
                    json!({ "k": "x", "v": part.value })
                }
                PartKind::Dynamic => match bound.get(&part.value) {
                    Some(argument) => {
                        let mut argument = argument.clone();
                        // A table given to the concept is the table of the step that takes it.
                        if let Some(given) = argument.as_object_mut().and_then(|a| a.remove("table")) {
                            table.get_or_insert(given);
                        }
                        argument["p"] = json!(part.value);
                        argument
                    }
                    None => json!({ "k": "d", "v": part.value }),
                },
            };
            parts.push(piece);
        }
        if let Some(block) = &step.block {
            out.insert("block".into(), json!(clip(&block.content, MAX_TEXT)));
        }
        // What the step is: a concept to expand, an implementation, or nothing yet.
        if let Some(gauge) = self.ctx.gauge.filter(|_| step.is_valid()) {
            let value = step.value();
            let definitions = gauge.definitions(&value);
            if definitions.is_empty() {
                if gauge.is_complete() {
                    out.insert("undefined".into(), json!(true));
                }
            } else if let Some(concept) = definitions.iter().find(|d| d.concept) {
                let mut expanded = Map::new();
                expanded.insert("file".into(), json!(gauge.absolute(&concept.file)));
                expanded.insert("line".into(), json!(concept.line));
                let doc = self.concept_file(&concept.file);
                let found = doc.as_ref().and_then(|doc| {
                    let at_line = doc.concepts.iter().find(|c| c.heading.line == concept.line as usize);
                    at_line
                        .filter(|c| c.text.value == value)
                        .or_else(|| doc.concepts.iter().find(|c| c.text.value == value))
                });
                if stack.contains(&value) {
                    expanded.insert("circular".into(), json!(true));
                } else if let Some(found) = found.filter(|_| stack.len() < MAX_DEPTH && self.steps < MAX_STEPS) {
                    // The arguments in the order the concept names its parameters: those in
                    // the text, then the inline table and the text block.
                    let mut arguments: Vec<Value> = parts.iter().filter(|p| p["k"] != "t").cloned().collect();
                    if step.tables > 0 {
                        arguments
                            .push(json!({ "k": "i", "v": "table", "table": table.clone().unwrap_or(Value::Null) }));
                    }
                    if let Some(block) = &step.block {
                        arguments.push(json!({ "k": "s", "v": clip(&block.content, MAX_CELL) }));
                    }
                    let inner: HashMap<String, Value> = found.params().map(str::to_owned).zip(arguments).collect();
                    let file = gauge.absolute(&concept.file);
                    stack.push(value);
                    let steps: Vec<Value> =
                        found.steps.iter().map(|s| self.step(s, &inner, Some(&file), stack)).collect();
                    stack.pop();
                    expanded.insert("steps".into(), json!(steps));
                }
                out.insert("concept".into(), Value::Object(expanded));
            } else if definitions.first().is_some_and(|d| d.library) {
                // Gauge's runner has the step, the sources do not: nothing to open.
                out.insert("library".into(), json!(true));
            } else if let Some(implementation) = definitions.first() {
                out.insert(
                    "impl".into(),
                    json!({
                        "file": gauge.absolute(&implementation.file),
                        "line": implementation.line,
                        "name": implementation.name,
                    }),
                );
            }
        }
        out.insert("parts".into(), json!(parts));
        if let Some(table) = table.filter(|t| !t.is_null()) {
            out.insert("table".into(), table);
        }
        Value::Object(out)
    }

    fn steps(&mut self, steps: &[Step]) -> Vec<Value> {
        let bound = HashMap::new();
        let mut out = Vec::new();
        for step in steps {
            if self.steps >= MAX_STEPS {
                break;
            }
            out.push(self.step(step, &bound, None, &mut Vec::new()));
        }
        out
    }
}

/// The preview of the specification `ctx` is open on.
pub fn model(ctx: &Ctx) -> Value {
    let spec = &ctx.doc.spec;
    let mut builder = Builder { ctx, files: Map::new(), concepts: HashMap::new(), steps: 0, read: 0 };
    let data = builder.data(spec.table.as_ref(), spec.data_file.as_ref());
    let contexts = builder.steps(&spec.contexts);
    let scenarios: Vec<Value> = spec
        .scenarios
        .iter()
        .map(|scenario| {
            json!({
                "name": scenario.heading.text,
                "line": scenario.heading.line,
                "tags": scenario.tags.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(),
                "data": builder.data(scenario.table.as_ref(), scenario.data_file.as_ref()),
                "steps": builder.steps(&scenario.steps),
            })
        })
        .collect();
    let teardown = builder.steps(&spec.teardown);
    json!({
        "path": ctx.path,
        "file": paths::name(&ctx.path),
        "spec": ctx.kind == FileKind::Spec,
        "name": spec.heading.as_ref().map(|h| h.text.as_str()),
        "line": spec.heading.as_ref().map_or(0, |h| h.line),
        "tags": spec.tags.iter().map(|t| t.name.as_str()).collect::<Vec<_>>(),
        "data": data,
        "contexts": contexts,
        "scenarios": scenarios,
        "teardown": teardown,
        "teardownLine": spec.teardown_line,
        // A line of dashes where the tear down was meant (`---` for `___`).
        "dashes": crate::editor::diagnostics::dashes_for_teardown(ctx),
        "files": builder.files,
        "project": ctx.gauge.is_some(),
        "truncated": builder.steps >= MAX_STEPS,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::Workspace;
    use openidea_plugin::mock::MockHost;
    use std::time::Duration;

    #[test]
    fn reads_csv_as_gauge_does() {
        let text = "\u{feff}name,note\r\n# a comment\n\nann,\"says \"\"hi\"\", twice\"\nbob,\"two\nlines\"\ncy,";
        assert_eq!(
            csv_records(text, ","),
            [vec!["name", "note"], vec!["ann", "says \"hi\", twice"], vec!["bob", "two\nlines"], vec!["cy", ""],]
        );
        assert_eq!(csv_records("a;b\n1;2\n", ";"), [vec!["a", "b"], vec!["1", "2"]]);
        assert!(csv_records("", ",").is_empty());
    }

    fn preview(spec: &str, files: &[(&str, &str)]) -> Value {
        let host = MockHost::install();
        host.add_file("manifest.json", "{\"Language\": \"java\"}");
        host.add_file("specs/a.spec", spec);
        for (path, text) in files {
            host.add_file(path, text);
        }
        let mut workspace = Workspace::default();
        let ctx = Ctx::open(&mut workspace, &mut None, "/project/specs/a.spec", None, spec, Duration::from_secs(2));
        model(&ctx.expect("a specification"))
    }

    fn text_of(step: &Value) -> String {
        let parts = step["parts"].as_array().unwrap().iter();
        let texts = parts.map(|p| match p["k"].as_str().unwrap() {
            "t" => p["v"].as_str().unwrap().to_owned(),
            "s" => format!("\"{}\"", p["v"].as_str().unwrap()),
            _ => format!("<{}>", p["v"].as_str().unwrap()),
        });
        texts.collect()
    }

    #[test]
    fn keeps_rows_and_parameters_apart() {
        let spec = "# Users\ntags: a, b\n\n   |name|age|\n   |----|---|\n   |ann |3  |\n   |bob |4  |\n\n* Open \"app\"\n\n\
                    ## Greets\ntags: c\n* Say \"hi\" to <name> aged <age>\n   |k|v|\n   |-|-|\n   |n|<name>|\n___\n* Close\n";
        let model = preview(spec, &[]);
        assert_eq!((model["name"].as_str(), model["line"].as_u64()), (Some("Users"), Some(0)));
        assert_eq!(model["tags"], json!(["a", "b"]));
        assert_eq!(model["data"]["kind"], "inline");
        assert_eq!(model["data"]["headers"], json!(["name", "age"]));
        assert_eq!(model["data"]["rows"], json!([["ann", "3"], ["bob", "4"]]));
        assert_eq!(model["data"]["lines"], json!([5, 6]));
        assert_eq!(text_of(&model["contexts"][0]), "Open \"app\"");
        let scenario = &model["scenarios"][0];
        assert_eq!((scenario["name"].as_str(), scenario["tags"][0].as_str()), (Some("Greets"), Some("c")));
        assert!(scenario["data"].is_null());
        let step = &scenario["steps"][0];
        assert_eq!(text_of(step), "Say \"hi\" to <name> aged <age>");
        assert_eq!(step["parts"][3], json!({ "k": "d", "v": "name" }));
        assert_eq!(step["table"]["rows"], json!([["n", "<name>"]]));
        assert_eq!(text_of(&model["teardown"][0]), "Close");
        assert_eq!(model["teardownLine"], 16);
    }

    #[test]
    fn says_where_dashes_stand_for_a_tear_down() {
        let model = preview("# S\n\n## A\n* Open\n---\n* Close\n", &[]);
        assert_eq!(model["dashes"], 4);
        assert_eq!(model["scenarios"][0]["steps"].as_array().unwrap().len(), 2);
        assert!(preview("# S\n\n## A\n* Open\n___\n* Close\n", &[])["dashes"].is_null());
    }

    #[test]
    fn expands_concepts_with_their_arguments() {
        let spec = "# S\n\n   |who|\n   |---|\n   |ann|\n\n## A\n* Greet <who> with \"hello\"\n* Loop\n";
        let concepts = "# Greet <person> with <words>\n* Say <words> to <person>\n* Wave\n\n# Loop\n* Loop\n";
        let java = "class A { @Step(\"Say <a> to <b>\") void say() {} }";
        let model = preview(spec, &[("specs/c.cpt", concepts), ("src/A.java", java)]);
        let step = &model["scenarios"][0]["steps"][0];
        assert_eq!(step["concept"]["file"], "/project/specs/c.cpt");
        let inner = step["concept"]["steps"].as_array().unwrap();
        assert_eq!(text_of(&inner[0]), "Say \"hello\" to <who>");
        assert_eq!(inner[0]["parts"][3], json!({ "k": "d", "v": "who", "p": "person" }));
        assert_eq!(inner[0]["file"], "/project/specs/c.cpt");
        assert_eq!(inner[0]["impl"]["file"], "/project/src/A.java");
        assert_eq!(inner[1]["undefined"], true);
        // A concept that uses itself is shown once.
        let looping = &model["scenarios"][0]["steps"][1]["concept"];
        assert_eq!(looping["steps"][0]["concept"]["circular"], true);
    }

    #[test]
    fn brings_the_data_files() {
        let spec = "# S\ntable: users.csv\n\n## A\ntable: more.csv\n* Load <table:users.csv> and <file:note.txt> for <name>\n* Read <table:missing.csv>\n";
        let files =
            [("users.csv", "name,age\nann,3\nbob,4\n"), ("more.csv", "city\nHue\n"), ("note.txt", "one\ntwo\n")];
        let model = preview(spec, &files);
        assert_eq!(model["data"]["kind"], "csv");
        assert_eq!(model["data"]["file"], "/project/users.csv");
        assert_eq!(model["data"]["rows"], json!([["ann", "3"], ["bob", "4"]]));
        assert_eq!(model["data"]["total"], 2);
        assert_eq!(model["scenarios"][0]["data"]["rows"], json!([["Hue"]]));
        assert!(model["files"]["table:missing.csv"]["error"].as_str().unwrap().contains("missing.csv"));
        let table = &model["files"]["table:users.csv"];
        assert_eq!((table["kind"].as_str(), table["headers"][1].as_str()), (Some("table"), Some("age")));
        let spec = "# S\n## A\n* Fill\n   |k|v|\n   |-|-|\n   |note|<file:note.txt>|\n";
        let cells = preview(spec, &[("note.txt", "hello\n")]);
        assert_eq!(cells["files"]["file:note.txt"]["text"], "hello\n");
        let file = &model["files"]["file:note.txt"];
        assert_eq!((file["text"].as_str(), file["lines"].as_u64()), (Some("one\ntwo\n"), Some(2)));
    }
}
