//! The IDE's side of the tests: OpenIDEA's real backend (`ide_host::Host`) with a project
//! open in window "main", and its real plugin host with the packaged plugin installed the
//! way the IDE installs one from a directory. Nothing of the plugin is linked in: only
//! `plugin.toml`, `dist/plugin.wasm` and the files the package ships are used.
#![allow(dead_code)]

use ide_host::plugins::{CommandAnswer, Consent, HostWorkspace, PluginEvent, PluginHost, set_editor_providers};
use ide_host::{Host, HostConfig};
use ide_plugin::{EditorContext, Invocation, Limits, ProviderDocument, ViewEvent};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub const ID: &str = "sj96.gauge";
pub const WINDOW: &str = "main";

/// What the package ships, as `openidea-plugin pack` takes it.
const PACKAGE: &[&str] = &[
    "plugin.toml",
    "settings",
    "README.md",
    "dist",
    "icons",
    "languages",
    "snippets",
    "templates",
    "mcp",
    "web",
];

pub fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").canonicalize().unwrap()
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        let kind = entry.file_type().unwrap();
        if kind.is_dir() {
            copy_dir(&entry.path(), &target);
        } else if kind.is_symlink() {
            // A link stays a link (a step file shared between Ruby projects).
            #[cfg(unix)]
            std::os::unix::fs::symlink(std::fs::read_link(entry.path()).unwrap(), &target).unwrap();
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

type Published = Arc<Mutex<std::collections::BTreeMap<PathBuf, Vec<ide_core::Diagnostic>>>>;

pub struct Ide {
    pub host: Arc<Host>,
    pub plugins: Arc<PluginHost>,
    /// The project: a copy of the sample shop (tools/visual/shop).
    pub root: PathBuf,
    /// Everything the plugin host told the window, as the frontend receives it (JSON).
    events: Arc<Mutex<Vec<Value>>>,
    /// The problems the plugin published for a file (the IDE draws them with the ones it
    /// asks for): the steps nothing implements, what is wrong with a data file.
    published: Published,
    /// The arguments of every call of the stand-in `gauge`.
    pub gauge_log: PathBuf,
    _tmp: tempfile::TempDir,
}

impl Ide {
    /// Call inside a tokio runtime (`#[tokio::test(flavor = "multi_thread")]`).
    pub async fn start() -> Self {
        Self::start_with(true).await
    }

    /// A project the user has not trusted yet (Restricted Mode).
    pub async fn start_untrusted() -> Self {
        Self::start_with(false).await
    }

    /// The project of `integration/gauge/project` with the real `gauge` (and its Java
    /// runner, html-report and json-report) that `integration/gauge/setup.sh` installs:
    /// specifications are really run.
    pub async fn start_real() -> Self {
        let tools = gauge_tools();
        let gauge = tools.join("bin/gauge");
        assert!(gauge.is_file(), "no Gauge at {}: run integration/gauge/setup.sh first", gauge.display());
        Self::start_project(true, &repo().join("integration/gauge/project"), "shop", &gauge).await
    }

    /// The Maven project of `integration/gauge/maven/shop`, some of whose steps are in a
    /// library (`integration/gauge/maven/library`, installed into the local Maven repository
    /// first), with the real `gauge`, its Java runner and the real `mvn`.
    pub async fn start_maven() -> Self {
        Self::start_java("maven").await
    }

    /// The same shop built with Gradle.
    pub async fn start_gradle() -> Self {
        Self::start_java("gradle").await
    }

    async fn start_java(build: &str) -> Self {
        let tools = gauge_tools();
        let gauge = tools.join("bin/gauge");
        assert!(gauge.is_file(), "no Gauge at {}: run integration/gauge/setup.sh first", gauge.display());
        let maven = which("mvn").expect("mvn on the PATH");
        let library = repo().join("integration/gauge/maven/library");
        let built = std::process::Command::new(&maven)
            .args(["-q", "-B", "install", "-DskipTests", &format!("-DbuildDirectory={}", std::env::temp_dir().join("gauge-openidea-library").display())])
            .current_dir(&library)
            .output()
            .expect("mvn runs");
        assert!(built.status.success(), "mvn install of the step library: {}", String::from_utf8_lossy(&built.stdout));
        let _ = std::fs::remove_dir_all(library.join("target"));
        // What the IDE's own environment would hold on a machine where Gauge is installed.
        // SAFETY: set before the IDE of this test process starts any thread that reads it.
        unsafe {
            std::env::set_var("GAUGE_HOME", tools.join("home"));
            let path = format!("{}:{}", tools.join("bin").display(), std::env::var("PATH").unwrap_or_default());
            std::env::set_var("PATH", path);
        }
        let ide = Self::start_project(true, &repo().join(format!("integration/gauge/{build}/shop")), "shop", &gauge).await;
        let tool = if build == "gradle" { which("gradle").expect("gradle on the PATH") } else { maven };
        let capability = if build == "gradle" { "process:gradle" } else { "process:mvn" };
        ide.plugins.choose_program(ID, capability, Some(&ide.root), Some(&tool)).expect("approve the build tool");
        ide
    }

    /// The workspace of `integration/gauge/languages/<language>`: a Gauge project (`shop`)
    /// that gets some of its steps from outside its own step files, with the real `gauge`
    /// and the real runner of that language.
    pub async fn start_language(language: &str) -> Self {
        let tools = gauge_tools();
        let gauge = tools.join("bin/gauge");
        assert!(gauge.is_file(), "no Gauge at {}: run integration/gauge/setup.sh first", gauge.display());
        // SAFETY: set before the IDE of this test process starts any thread that reads it.
        unsafe {
            std::env::set_var("GAUGE_HOME", tools.join("home"));
            let path = format!("{}:{}", tools.join("bin").display(), std::env::var("PATH").unwrap_or_default());
            std::env::set_var("PATH", path);
            // The python that has getgauge (the runner starts in its plugin folder).
            std::env::set_var("GAUGE_PYTHON_COMMAND", tools.join("python-venv/bin/python"));
        }
        let from = repo().join(format!("integration/gauge/languages/{language}"));
        let prepare = |root: &Path| {
            // What the project's own package manager installs.
            let (program, args, dir): (&str, &[&str], PathBuf) = match language {
                "ts" => ("npm", &["ci", "--silent"], root.to_path_buf()),
                "ruby" => ("bundle", &["install", "--quiet"], root.join("shop")),
                _ => return,
            };
            let done = std::process::Command::new(program).args(args).current_dir(dir).output().expect("it runs");
            assert!(done.status.success(), "{program}: {}", String::from_utf8_lossy(&done.stderr));
        };
        Self::start_prepared(true, &from, language, &gauge, &prepare).await
    }

    async fn start_with(trusted: bool) -> Self {
        let stub = repo().join("integration/fixtures/gauge");
        Self::start_project(trusted, &repo().join("tools/visual/shop"), "shop", &stub).await
    }

    async fn start_project(trusted: bool, project: &Path, name: &str, gauge: &Path) -> Self {
        Self::start_prepared(trusted, project, name, gauge, &|_| {}).await
    }

    async fn start_prepared(trusted: bool, project: &Path, name: &str, gauge: &Path, prepare: &dyn Fn(&Path)) -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let base = tmp.path().canonicalize().unwrap();
        let root = base.join(name);
        copy_dir(project, &root);
        prepare(&root);
        // What an earlier run left behind is not part of the project.
        for made in ["reports", "logs", "gauge_bin", ".gauge"] {
            let _ = std::fs::remove_dir_all(root.join(made));
        }
        let package = base.join("package");
        stage_package(&package);

        let events: Arc<Mutex<Vec<Value>>> = Arc::default();
        let published: Published = Arc::default();
        let told = published.clone();
        let seen = events.clone();
        let sink = move |client: Option<&str>, event: PluginEvent| {
            let mut value = serde_json::to_value(&event).unwrap_or(Value::Null);
            if let Some(object) = value.as_object_mut() {
                object.insert("_client".into(), client.map_or(Value::Null, |c| c.into()));
            }
            seen.lock().unwrap().push(value);
        };
        let limits =
            Limits { edit_soft: Duration::from_secs(5), edit_hard: Duration::from_secs(10), ..Default::default() };
        let plugins = Arc::new(PluginHost::new(base.join("plugins"), Arc::new(sink), limits).unwrap());

        // The languages plugins declare join the IDE's own, as in the desktop app.
        let mut languages = ide_language::LanguageRegistry::load(None).unwrap();
        languages.attach_plugins(plugins.language_store().clone());
        // The mind map is off as installed: these tests use it, as a user who turned it on.
        std::fs::create_dir_all(base.join("config")).unwrap();
        std::fs::write(base.join("config/settings.toml"), format!("[plugins.\"{ID}\"]\nmindMap = true\n")).unwrap();
        let host = Arc::new(Host::new(HostConfig {
            config_dir: base.join("config"),
            data_dir: base.join("data"),
            local_data_dir: base.join("local"),
            languages: Arc::new(languages),
            syntax: Arc::default(),
            sink_for: Box::new(move |_| {
                let told = told.clone();
                Arc::new(move |event: ide_core::IdeEvent| {
                    if let ide_core::IdeEvent::Diagnostics { path, items, .. } = event {
                        told.lock().unwrap().insert(path.into_path_buf(), items);
                    }
                })
            }),
            owner: |w| w,
            runtime: tokio::runtime::Handle::current(),
            project_environment: false,
        }));
        host.open_project(WINDOW, &root).unwrap();
        if trusted {
            host.set_project_trust(&root, true, false).await.unwrap();
        }
        plugins.set_workspace(Some(Arc::new(HostWorkspace(Arc::downgrade(&host)))));
        host.set_plugin_host(&plugins);
        set_editor_providers(Some(&plugins));
        plugins.install_from_dir(&package, &Consent::all()).expect("the IDE refuses the package");

        // The `gauge` the user approved for this project.
        let gauge_log = base.join("gauge-calls.log");
        plugins.choose_program(ID, "process:gauge", Some(&root), Some(gauge)).expect("approve gauge");
        // The IDE asks for the run configurations when it lists them.
        plugins.refresh_run_configurations(&root);
        Self { host, plugins, root, events, published, gauge_log, _tmp: tmp }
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

    /// What the editor shows for a file: the problems the plugin answers when asked and
    /// the ones it published, by line.
    pub fn problems(&self, rel: &str) -> Vec<ide_core::Diagnostic> {
        let answered = self.plugins.provide_diagnostics(&self.doc(rel), &ide_core::CancellationToken::new());
        let mut all: Vec<ide_core::Diagnostic> = answered.into_iter().flat_map(|(_, list)| list).collect();
        let path = self.path(rel);
        let same = |known: &Path| known == path || known.canonicalize().ok() == path.canonicalize().ok();
        let published = self.published.lock().unwrap();
        all.extend(published.iter().filter(|(known, _)| same(known)).flat_map(|(_, list)| list.iter().cloned()));
        all.sort_by(|a, b| (a.range.start.line, &a.message).cmp(&(b.range.start.line, &b.message)));
        all
    }

    /// The user opens a file in an editor tab.
    pub async fn open(&self, rel: &str) -> ide_core::DocId {
        ide_host::ops::doc::doc_open(&self.host, WINDOW, self.path(rel)).await.unwrap().id
    }

    /// The user types `text` at the end of an open file and saves it; the window then
    /// tells the plugins, as the frontend does.
    pub async fn append_and_save(&self, rel: &str, text: &str) {
        let doc = self.open(rel).await;
        let project = self.host.project(WINDOW).unwrap();
        let lines = self.text(rel).split('\n').count() as u32;
        let end = ide_core::Pos::new(lines, 0);
        let edit = ide_core::TextEdit { range: ide_core::Range::new(end, end), new_text: text.into() };
        project.documents.apply_edits(doc, &[edit]).unwrap();
        ide_host::ops::doc::doc_save(&self.host, WINDOW, doc).await.unwrap();
        assert!(self.text(rel).ends_with(text), "the file was not saved");
        let saved = ide_plugin::WorkbenchEvent::FileSaved(self.path(rel).to_string_lossy().into_owned());
        self.deliver(vec![saved]);
    }

    /// Workbench events as the window reports them, delivered before this returns.
    pub fn deliver(&self, events: Vec<ide_plugin::WorkbenchEvent>) {
        self.plugins.post_window_events(WINDOW, events, None);
        self.plugins.flush_events();
        assert!(self.plugins.wait_events(Duration::from_secs(10)), "the events were not delivered");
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

    /// A command that starts a run: the plugin asks the window to start it and waits. The
    /// window's answer is given here; what the window was asked to run is returned
    /// (`config.command`, `config.args`, `debug`, ...), or the error the user would see.
    pub fn run_request(&self, id: &str, arg: Option<&str>, invocation: Invocation) -> Result<Value, String> {
        self.request(move |plugins| plugins.run_command(ID, id, arg, invocation).map(|_| ()))
    }

    /// The same for something done in a web page of the plugin (its ▶ buttons).
    pub fn page_run_request(&self, view: &str, message: Value, invocation: Invocation) -> Result<Value, String> {
        let event = ViewEvent::Message { text: message.to_string() };
        self.request(move |plugins| plugins.view_event(ID, view, event, invocation))
    }

    fn request(&self, call: impl FnOnce(&PluginHost) -> ide_core::IdeResult<()> + Send) -> Result<Value, String> {
        self.clear();
        std::thread::scope(|scope| {
            let worker = scope.spawn(|| call(&self.plugins));
            let mut found = None;
            let end = std::time::Instant::now() + Duration::from_secs(20);
            while found.is_none() && !worker.is_finished() && std::time::Instant::now() < end {
                std::thread::sleep(Duration::from_millis(20));
                found = self.events("windowRequest").into_iter().next();
            }
            if found.is_none() {
                found = self.events("windowRequest").into_iter().next();
            }
            if let Some(event) = &found {
                let request = event["requestId"].as_str().unwrap_or_default();
                if !request.is_empty() {
                    self.plugins.answer_command(WINDOW, request, CommandAnswer::Value(None));
                }
            }
            let result = worker.join().unwrap();
            match (found, result) {
                (Some(event), _) => Ok(event["request"].clone()),
                (None, Err(e)) => Err(e.message),
                (None, Ok(())) => Err("nothing was started".into()),
            }
        })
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
            .view_event(ID, view, ViewEvent::Message { text: message.to_string() }, invocation)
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

    /// The argument run buttons, lenses and markers hand to `run-at`: a place in a file.
    pub fn place(&self, rel: &str, line: u32) -> String {
        serde_json::json!({ "line": line, "path": self.path(rel) }).to_string()
    }

    /// Runs what the window was asked to run (`request`, of [`Ide::run_request`]) the way
    /// the IDE's Run tool window does: that program, those arguments, in that directory.
    /// What it printed, stdout then stderr.
    pub fn execute(&self, request: &Value) -> String {
        let config = &request["config"];
        let args: Vec<&str> = config["args"].as_array().unwrap().iter().map(|a| a.as_str().unwrap()).collect();
        let tools = gauge_tools();
        let path = format!("{}:{}", tools.join("bin").display(), std::env::var("PATH").unwrap_or_default());
        // What the configuration adds to the environment of the run.
        let env: Vec<(String, String)> = config["env"]
            .as_object()
            .map(|env| env.iter().map(|(k, v)| (k.clone(), v.as_str().unwrap_or_default().to_owned())).collect())
            .unwrap_or_default();
        let output = std::process::Command::new(tools.join("bin/gauge"))
            .args(&args)
            .envs(env)
            .current_dir(config["cwd"].as_str().map_or(self.root.clone(), PathBuf::from))
            .env("GAUGE_HOME", tools.join("home"))
            .env("PATH", path)
            .output()
            .expect("gauge runs");
        format!("{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr))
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

/// The program `name` on the `PATH`.
pub fn which(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path).map(|dir| dir.join(name)).find(|file| file.is_file())
}

/// Where `integration/gauge/setup.sh` put Gauge: `$GAUGE_TOOLS`, or `~/gauge-tools`.
pub fn gauge_tools() -> PathBuf {
    std::env::var_os("GAUGE_TOOLS")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join("gauge-tools"))
}
