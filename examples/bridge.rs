//! A stand-in for the IDE around the plugin's pages, for the visual checks in `tools/visual`:
//! the files of a Gauge project are given to the SDK's mock host, and each line read from
//! standard input is a message of a page, handled by the plugin's real code. What the plugin
//! did in answer (messages to the page, files opened, runs started) is printed as one line.
//!
//!   cargo run --example bridge -- <project directory> [locale]
//!   {"view":"preview","editor":"specs/a.spec","text":null,"message":"{\"op\":\"load\",\"id\":\"1\"}"}

use openidea_plugin::ExecutionConfigurations;
use openidea_plugin::mock::MockHost;
use openidea_plugin::views::{ViewEvent, Views};
use openidea_plugin_gauge::plugin::Gauge;
use serde_json::{Value, json};
use std::io::{BufRead, Write};
use std::path::Path;

fn add(host: &MockHost, root: &Path, dir: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            add(host, root, &path);
        } else if let (Ok(rel), Ok(text)) = (path.strip_prefix(root), std::fs::read_to_string(&path)) {
            host.add_file(&rel.to_string_lossy().replace('\\', "/"), &text);
        }
    }
}

fn main() {
    let mut args = std::env::args().skip(1);
    let root = args.next().expect("the directory of a Gauge project");
    let granted =
        ["project.read", "project.write", "editor.read", "editor.write", "storage", "events", "process:gauge"];
    let host = MockHost::install().with_capabilities(&granted);
    if let Some(locale) = args.next() {
        host.set_locale(&locale);
    }
    add(&host, Path::new(&root), Path::new(&root));
    let mut plugin = Gauge::default();
    host.set_execution_configurations(plugin.execution_configurations("/project"));
    let (mut messages, mut opened, mut runs, mut texts) = (0, 0, 0, 0);
    let stdout = std::io::stdout();
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { break };
        let Ok(request) = serde_json::from_str::<Value>(&line) else { continue };
        let view = request["view"].as_str().unwrap_or_default();
        if let Some(rel) = request["editor"].as_str() {
            // The document of a custom editor: what is on disk, or what the user typed.
            let disk = std::fs::read_to_string(Path::new(&root).join(rel)).unwrap_or_default();
            let text = request["text"].as_str().unwrap_or(&disk);
            host.add_file(rel, text);
            host.open_editor(&format!("/project/{rel}"), "gauge", text, &[(0, 0, 0, 0)]);
        }
        let event = ViewEvent::Message(request["message"].as_str().unwrap_or_default().to_owned());
        let error = plugin.handle(view, event, &host.invocation()).err().map(|e| format!("{e:?}"));
        let posted = host.view_messages();
        let locations = host.opened_locations();
        let started = host.configuration_runs();
        let as_text = host.opened_as_text();
        let reply = json!({
            "error": error,
            "messages": posted[messages..].iter().filter(|(to, _)| to == view).map(|(_, m)| m).collect::<Vec<_>>(),
            "code": as_text[texts..].to_vec(),
            "opened": locations[opened..].iter().map(|(path, line, _)| json!({ "path": path, "line": line })).collect::<Vec<_>>(),
            "runs": started[runs..].iter().map(|(id, _, args, debug)| json!({ "config": id, "args": args, "debug": debug })).collect::<Vec<_>>(),
        });
        (messages, opened, runs, texts) = (posted.len(), locations.len(), started.len(), as_text.len());
        let mut out = stdout.lock();
        let _ = writeln!(out, "{reply}");
        let _ = out.flush();
    }
}
