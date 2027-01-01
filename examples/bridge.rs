//! A stand-in for the IDE around the plugin's pages, for the visual checks in `tools/visual`:
//! the files of a Gauge project are given to the SDK's mock host, and each line read from
//! standard input is a message of a page, handled by the plugin's real code. What the plugin
//! did in answer (messages to the page, files opened, runs started) is printed as one line.
//!
//!   cargo run --example bridge -- <project directory> [locale]
//!   {"view":"preview","editor":"specs/a.spec","text":null,"message":"{\"op\":\"load\",\"id\":\"1\"}"}

use openidea_plugin::diagnostics::DiagnosticsProvider;
use openidea_plugin::hover::HoverProvider;
use openidea_plugin::language_features::LanguageFeatures;
use openidea_plugin::mock::MockHost;
use openidea_plugin::providers::{Document, Providers};
use openidea_plugin::syntax::SyntaxProvider;
use openidea_plugin::views::Body;
use openidea_plugin::views::{ViewEvent, Views};
use openidea_plugin::{ExecutionConfigurations, Plugin, Position, Range, RunAnything, TestResults};
use openidea_plugin_gauge::plugin::Gauge;
use serde_json::{Value, json};
use std::io::{BufRead, Write};
use std::path::Path;

fn add(host: &MockHost, root: &Path, dir: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            // The IDE knows a folder from a file: running a folder asks it.
            if let Ok(rel) = path.strip_prefix(root) {
                host.add_dir(&rel.to_string_lossy().replace('\\', "/"));
            }
            add(host, root, &path);
        } else if let (Ok(rel), Ok(text)) = (path.strip_prefix(root), std::fs::read_to_string(&path)) {
            host.add_file(&rel.to_string_lossy().replace('\\', "/"), &text);
        }
    }
}

/// What the plugin answers the editor for a file: colours, structure, folds, problems, code
/// lenses, gutter buttons, and the completion list and hover at the places asked for.
///   {"features":{"file":"specs/a.spec","complete":[5,2],"hover":[5,20]}}
fn features(plugin: &mut Gauge, root: &str, ask: &Value) -> Value {
    let rel = ask["file"].as_str().unwrap_or_default();
    let disk = std::fs::read_to_string(Path::new(root).join(rel)).unwrap_or_default();
    let text = ask["text"].as_str().unwrap_or(&disk).to_owned();
    let language = if rel.ends_with(".cpt") { "gauge-concept" } else { "gauge" };
    let doc =
        Document { path: format!("/project/{rel}"), language: language.to_owned(), version: 1, text: text.clone() };
    // Offsets of the page are UTF-16 code units, the plugin's are bytes.
    let unit = |byte: usize| text[..byte.min(text.len())].encode_utf16().count();
    let at = |v: &Value| Position::new(v[0].as_u64().unwrap_or(0) as u32, v[1].as_u64().unwrap_or(0) as u32);
    let range = |r: &openidea_plugin::Range| json!([r.start.line, r.start.character, r.end.line, r.end.character]);
    // The project is read in slices: ask until the answer is the complete one.
    let mut problems = plugin.diagnostics(&doc);
    for _ in 0..50 {
        let again = plugin.diagnostics(&doc);
        if again.len() == problems.len() {
            break;
        }
        problems = again;
    }
    let tokens: Vec<Value> = plugin
        .highlights(language, &text)
        .iter()
        .map(|t| json!([unit(t.range.start), unit(t.range.end), t.kind.name()]))
        .collect();
    let outline: Vec<Value> = SyntaxProvider::outline(plugin, language, &text)
        .iter()
        .map(|s| json!({ "name": s.name, "detail": s.detail, "kind": format!("{:?}", s.kind), "parent": s.parent, "line": text[..s.name_range.start.min(text.len())].matches('\n').count() }))
        .collect();
    let folds: Vec<Value> =
        SyntaxProvider::folding(plugin, language, &text).iter().map(|f| json!([f.start_line, f.end_line])).collect();
    let completion = ask.get("complete").filter(|v| v.is_array()).map(|v| {
        let list = plugin.completion_list(&doc, at(v), None);
        list.items
            .iter()
            .take(40)
            .map(|i| json!({ "label": i.label, "detail": i.detail, "kind": i.kind.map(|k| format!("{k:?}")), "insert": i.insert_text, "doc": i.documentation }))
            .collect::<Vec<_>>()
    });
    let hover = ask.get("hover").filter(|v| v.is_array()).and_then(|v| plugin.hover(&doc, at(v))).map(|h| h.markdown);
    let definition = ask.get("hover").filter(|v| v.is_array()).map(|v| {
        plugin
            .definition(&doc, at(v))
            .iter()
            .map(|l| json!({ "path": l.path, "line": l.range.start.line }))
            .collect::<Vec<_>>()
    });
    json!({
        "text": text,
        "tokens": tokens,
        "outline": outline,
        "folds": folds,
        "problems": problems.iter().map(|d| json!({ "range": range(&d.range), "severity": format!("{:?}", d.severity), "message": d.message, "code": d.code })).collect::<Vec<_>>(),
        "lenses": plugin.code_lenses(&doc).iter().map(|l| json!({ "line": l.range.start.line, "title": l.title, "command": l.command })).collect::<Vec<_>>(),
        "gutter": plugin.gutter_actions(&doc).iter().map(|g| json!({ "line": g.line, "tooltip": g.tooltip, "command": g.command, "icon": g.icon })).collect::<Vec<_>>(),
        "markers": plugin.line_markers(&doc).iter().map(|m| json!({ "line": m.line, "tooltip": m.tooltip, "icon": m.icon })).collect::<Vec<_>>(),
        "links": plugin.document_links(&doc).len(),
        "completion": completion,
        "hover": hover,
        "definition": definition,
    })
}

/// What the plugin answers outside the text: its tool window, the quick fixes and the
/// formatting of a file, Run Anything, and the test tree made from a run's output.
///   {"panels":{"file":"specs/a.spec","fix":[34,5],"anything":"gauge run --t","output":"..."}}
fn panels(plugin: &mut Gauge, host: &MockHost, root: &str, ask: &Value) -> Value {
    let rel = ask["file"].as_str().unwrap_or_default();
    let disk = std::fs::read_to_string(Path::new(root).join(rel)).unwrap_or_default();
    let text = ask["text"].as_str().unwrap_or(&disk).to_owned();
    let doc =
        Document { path: format!("/project/{rel}"), language: "gauge".to_owned(), version: 1, text: text.clone() };
    for _ in 0..50 {
        plugin.diagnostics(&doc);
    }
    let tree = match plugin.render("specs", None, &host.invocation()) {
        Ok(view) => {
            let items = match view.body {
                Body::Tree(items) => items
                    .iter()
                    .map(|i| json!({ "key": i.key, "parent": i.parent, "label": i.label, "icon": i.icon, "detail": i.detail }))
                    .collect(),
                _ => Vec::new(),
            };
            json!({ "items": items, "status": view.status })
        }
        Err(error) => json!({ "error": format!("{error:?}") }),
    };
    let at = Position::new(ask["fix"][0].as_u64().unwrap_or(0) as u32, ask["fix"][1].as_u64().unwrap_or(0) as u32);
    let fixes: Vec<Value> = plugin
        .code_actions(&doc, Range::new(at, at))
        .iter()
        .map(|a| json!({ "title": a.title, "kind": a.kind, "preferred": a.preferred }))
        .collect();
    let formatted = match plugin.format(
        &doc,
        None,
        openidea_plugin::language_features::FormatOptions { tab_size: 3, insert_spaces: true },
    ) {
        Ok(edits) => {
            json!({ "edits": edits.iter().map(|e| json!({ "from": [e.range.start.line, e.range.start.character], "to": [e.range.end.line, e.range.end.character], "text": e.text })).collect::<Vec<_>>() })
        }
        Err(error) => json!({ "error": format!("{error:?}") }),
    };
    let anything: Vec<Value> = plugin
        .suggest("/project", "gauge", ask["anything"].as_str().unwrap_or("gauge "))
        .iter()
        .map(|i| json!({ "label": i.label, "detail": i.detail }))
        .collect();
    use openidea_plugin::PluginTestEvent as E;
    let line = |l: &Option<openidea_plugin::Location>| l.as_ref().map(|l| l.range.start.line);
    let events: Vec<Value> = plugin
        .parse("gauge.run", ask["output"].as_str().unwrap_or_default())
        .iter()
        .map(|e| match e {
            E::SuiteStarted(t) => json!({ "on": "suite", "id": t.id, "parent": t.parent, "name": t.name, "line": line(&t.location) }),
            E::TestStarted(t) => json!({ "on": "test", "id": t.id, "parent": t.parent, "name": t.name, "line": line(&t.location) }),
            E::Passed(t) => json!({ "on": "passed", "id": t.id, "ms": t.duration_ms }),
            E::Failed(t) => json!({ "on": "failed", "id": t.id, "ms": t.duration_ms, "message": t.message, "line": line(&t.location) }),
            E::Skipped(t) => json!({ "on": "skipped", "id": t.id, "reason": t.reason }),
            E::Output(t) => json!({ "on": "output", "id": t.id, "text": t.text }),
            E::Other { kind, data } => json!({ "on": "other", "kind": kind, "data": data }),
        })
        .collect();
    json!({ "tree": tree, "fixes": fixes, "format": formatted, "anything": anything, "events": events })
}

fn main() {
    let mut args = std::env::args().skip(1);
    let root = args.next().expect("the directory of a Gauge project");
    let granted =
        ["project.read", "project.write", "editor.read", "editor.write", "storage", "events", "process:gauge"];
    let host = MockHost::install().with_capabilities(&granted);
    // The mind map is off as installed: these pages are those of a user who turned it on.
    host.set_setting("mindMap", "true");
    if let Some(locale) = args.next() {
        host.set_locale(&locale);
    }
    add(&host, Path::new(&root), Path::new(&root));
    // No IDE here to run Gauge in: the pages are shown from what the sources say.
    let mut plugin = Gauge::default().offline();
    let declared = plugin.execution_configurations("/project");
    // The configurations of single files and folders: id, name, and what each runs.
    let targets: Vec<(String, String, String)> = declared
        .iter()
        .map(|c| &c.launch.config)
        .filter(|c| c.id.starts_with("gauge.at."))
        .map(|c| (c.id.clone(), c.name.clone(), c.args.last().cloned().unwrap_or_default()))
        .collect();
    host.set_execution_configurations(declared);
    let (mut messages, mut opened, mut runs, mut texts) = (0, 0, 0, 0);
    let stdout = std::io::stdout();
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { break };
        let Ok(request) = serde_json::from_str::<Value>(&line) else { continue };
        if request.get("panels").is_some() {
            let reply = panels(&mut plugin, &host, &root, &request["panels"]);
            let mut out = stdout.lock();
            let _ = writeln!(out, "{reply}");
            let _ = out.flush();
            continue;
        }
        if request.get("features").is_some() {
            let reply = features(&mut plugin, &root, &request["features"]);
            let mut out = stdout.lock();
            let _ = writeln!(out, "{reply}");
            let _ = out.flush();
            continue;
        }
        let view = request["view"].as_str().unwrap_or_default();
        if let Some(rel) = request["editor"].as_str() {
            // The document of a custom editor: what is on disk, or what the user typed.
            let disk = std::fs::read_to_string(Path::new(&root).join(rel)).unwrap_or_default();
            let text = request["text"].as_str().unwrap_or(&disk);
            host.add_file(rel, text);
            host.open_editor(&format!("/project/{rel}"), "gauge", text, &[(0, 0, 0, 0)]);
        }
        // What a run printed (the IDE hands it to the plugin as it comes), and the caret
        // moving in the code: the pages are told, as in the IDE.
        if let Some(output) = request["output"].as_str() {
            plugin.parse("gauge.run", output);
        }
        if request.get("caret").is_some_and(|c| c.is_object()) {
            let event = openidea_plugin::Event::Other { kind: "caret-moved".into(), data: request["caret"].to_string() };
            plugin.handle_events(&[event], &host.invocation());
        }
        let error = match request["message"].as_str() {
            Some(message) => {
                plugin.handle(view, ViewEvent::Message(message.to_owned()), &host.invocation()).err().map(|e| format!("{e:?}"))
            }
            None => None,
        };
        let posted = host.view_messages();
        let locations = host.opened_locations();
        let started = host.configuration_runs();
        let as_text = host.opened_as_text();
        let reply = json!({
            "error": error,
            "messages": posted[messages..].iter().filter(|(to, _)| to == view).map(|(_, m)| m).collect::<Vec<_>>(),
            "code": as_text[texts..].to_vec(),
            "opened": locations[opened..].iter().map(|(path, line, _)| json!({ "path": path, "line": line })).collect::<Vec<_>>(),
            // The configuration of one file or folder ends with it: shown as the command would be,
            // what the run adds first (as the page tests read it), then the target.
            "runs": started[runs..].iter().map(|(_, id, args, debug)| {
                let target = targets.iter().find(|(own, _, _)| own == id);
                let all: Vec<String> = args.iter().cloned().chain(target.map(|(_, _, rel)| rel.clone())).collect();
                json!({ "config": id, "name": target.map(|(_, name, _)| name.clone()), "args": all, "debug": debug })
            }).collect::<Vec<_>>(),
        });
        (messages, opened, runs, texts) = (posted.len(), locations.len(), started.len(), as_text.len());
        let mut out = stdout.lock();
        let _ = writeln!(out, "{reply}");
        let _ = out.flush();
    }
}
