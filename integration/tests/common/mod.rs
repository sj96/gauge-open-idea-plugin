//! The IDE's side of the tests: OpenIDEA's real backend (`ide_host::Host`) with a project
//! open in window "main", and its real plugin host with the packaged plugin installed the
//! way the IDE installs one from a directory. Nothing of the plugin is linked in: only
//! `plugin.toml`, `dist/plugin.wasm` and the files the package ships are used.
#![allow(dead_code)]

use ide_host::plugins::{Consent, HostWorkspace, PluginEvent, PluginHost, set_editor_providers};
use ide_host::{Host, HostConfig};
use ide_plugin::{EditorContext, Invocation, Limits, ProviderDocument, ViewEvent};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub const ID: &str = "sj96.gauge";
pub const WINDOW: &str = "main";

/// What the package ships, as `openidea-plugin pack` takes it.
const PACKAGE: &[&str] =
    &["plugin.toml", "settings.schema.json", "README.md", "dist", "icons", "languages", "snippets", "templates", "mcp", "web"];

pub fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").canonicalize().unwrap()
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).unwrap();
        }
    }
}

/// The package as it would be shipped, in a directory of its own.
pub fn stage_package(to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for name in PACKAGE {
        let from = repo().join(name);
        if from.is_dir() {
            copy_dir(&from, &to.join(name));
        } else if from.is_file() {
            std::fs::copy(&from, to.join(name)).unwrap();
        }
    }
}

pub struct Ide {
    pub host: Arc<Host>,
    pub plugins: Arc<PluginHost>,
    /// The project: a copy of the sample shop (tools/visual/shop).
    pub root: PathBuf,
    /// Everything the plugin host told the window, as the frontend receives it (JSON).
    events: Arc<Mutex<Vec<Value>>>,
    /// The arguments of every call of the stand-in `gauge`.
    pub gauge_log: PathBuf,
    _tmp: tempfile::TempDir,
}

impl Ide {
    /// Call inside a tokio runtime (`#[tokio::test(flavor = "multi_thread")]`).
    pub fn start() -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let base = tmp.path().canonicalize().unwrap();
        let root = base.join("shop");
        copy_dir(&repo().join("tools/visual/shop"), &root);
        let package = base.join("package");
        stage_package(&package);

        let host = Arc::new(Host::new(HostConfig {
            config_dir: base.join("config"),
            data_dir: base.join("data"),
            local_data_dir: base.join("local"),
            languages: Arc::new(ide_language::LanguageRegistry::load(None).unwrap()),
            syntax: Arc::default(),
            sink_for: Box::new(|_| Arc::new(ide_core::NullSink)),
            owner: |w| w,
            runtime: tokio::runtime::Handle::current(),
            project_environment: false,
        }));
        host.open_project(WINDOW, &root).unwrap();

        let events: Arc<Mutex<Vec<Value>>> = Arc::default();
        let seen = events.clone();
        let sink = move |client: Option<&str>, event: PluginEvent| {
            let mut value = serde_json::to_value(&event).unwrap_or(Value::Null);
            if let Some(object) = value.as_object_mut() {
                object.insert("_client".into(), client.map_or(Value::Null, |c| c.into()));
            }
            seen.lock().unwrap().push(value);
        };
        let limits = Limits { edit_soft: Duration::from_secs(5), edit_hard: Duration::from_secs(10), ..Default::default() };
        let plugins = Arc::new(PluginHost::new(base.join("plugins"), Arc::new(sink), limits).unwrap());
        plugins.set_workspace(Some(Arc::new(HostWorkspace(Arc::downgrade(&host)))));
        set_editor_providers(Some(&plugins));
        plugins.install_from_dir(&package, &Consent::all()).expect("the IDE refuses the package");

        // The `gauge` the user approved for this project: the stand-in.
        let gauge_log = base.join("gauge-calls.log");
        let stub = repo().join("integration/fixtures/gauge");
        plugins.choose_program(ID, "process:gauge", Some(&root), Some(&stub)).expect("approve gauge");
        Self { host, plugins, root, events, gauge_log, _tmp: tmp }
    }

    pub fn path(&self, rel: &str) -> PathBuf {
        self.root.join(rel)
    }

    pub fn text(&self, rel: &str) -> String {
        std::fs::read_to_string(self.path(rel)).unwrap()
    }

    /// A file of the project as an editor hands it to providers.
    pub fn doc(&self, rel: &str) -> ProviderDocument {
        let language = if rel.ends_with(".cpt") { "gauge-concept" } else { "gauge" };
        ProviderDocument { path: self.path(rel), language: language.into(), version: 1, text: self.text(rel) }
    }

    /// What the window knows when the user acts: the project, and the focused editor with
    /// the caret on `line` (0-based).
    pub fn invocation(&self, editor: Option<(&str, u32)>) -> Invocation {
        Invocation {
            client: Some(WINDOW.into()),
            workspace_root: Some(self.root.clone()),
            editor: editor.map(|(rel, line)| EditorContext {
                path: self.path(rel),
                language: "gauge".into(),
                selections: vec![ide_core::Range::new(ide_core::Pos::new(line, 0), ide_core::Pos::new(line, 0))],
            }),
            ..Default::default()
        }
    }

    pub fn command(&self, id: &str, arg: Option<&str>, invocation: Invocation) -> Option<String> {
        self.plugins.run_command(ID, id, arg, invocation).unwrap_or_else(|e| panic!("command {id}: {e:?}"))
    }

    /// Forget the events so far.
    pub fn clear(&self) {
        self.events.lock().unwrap().clear();
    }

    /// The events of one kind (`"viewMessage"`, `"windowRequest"`, ...) since the last `clear`.
    pub fn events(&self, kind: &str) -> Vec<Value> {
        let all = self.events.lock().unwrap();
        all.iter().filter(|e| e["type"] == kind || e.get(kind).is_some()).cloned().collect()
    }

    pub fn all_events(&self) -> Vec<Value> {
        self.events.lock().unwrap().clone()
    }

    /// A web page of the plugin posts `message`; what the plugin posts back to that page.
    pub fn page(&self, view: &str, message: Value, invocation: Invocation) -> Vec<Value> {
        self.clear();
        self.plugins
            .view_event(ID, view, ViewEvent::Message(message.to_string()), invocation)
            .unwrap_or_else(|e| panic!("page {view}: {e:?}"));
        self.page_messages(view)
    }

    pub fn page_messages(&self, view: &str) -> Vec<Value> {
        let all = self.events.lock().unwrap();
        let text = serde_json::to_string(&*all).unwrap();
        let _ = text;
        all.iter()
            .filter_map(|e| find_view_message(e, view))
            .map(|m| serde_json::from_str(&m).unwrap_or(Value::String(m)))
            .collect()
    }

    pub fn gauge_calls(&self) -> Vec<String> {
        std::fs::read_to_string(&self.gauge_log).unwrap_or_default().lines().map(str::to_owned).collect()
    }
}

/// The message of a `ViewMessage` event for `view`, wherever serde put its fields.
fn find_view_message(event: &Value, view: &str) -> Option<String> {
    let inner = event.get("viewMessage").or_else(|| event.get("ViewMessage")).unwrap_or(event);
    (inner.get("view")?.as_str()? == view).then(|| inner.get("message")?.as_str().map(str::to_owned)).flatten()
}
