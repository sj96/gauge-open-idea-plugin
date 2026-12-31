//! The step implementations a Gauge project gets from outside the step files the plugin
//! finds by itself.
//!
//! What counts is what Gauge's runner reads, not what the language could load: checked with
//! the real runners, a step in a package that a JavaScript, TypeScript, Python or Ruby step
//! file merely `require`s or imports is *not* a step for Gauge. Those runners read the files
//! of the step folders (`STEP_IMPL_DIR`), which may be anywhere: `../shared-steps`,
//! `node_modules/shared-steps`. So the files to read are the ones the runner says it reads
//! (`gauge/getImplFiles`), wherever they are.
//!
//! Two runners take more than files of step folders, and for them the sources are followed:
//! Go, where every package the step packages import registers its steps, and C#, where the
//! assemblies of referenced projects are searched.
//!
//! A Java project gets steps from its dependencies. One that is a jar is read compiled (see
//! `jar`). One that is another module of the same build (`shop-tests` depends on
//! `shop-steps`, both folders of the IDE's project) has its sources right there: they are
//! read like the project's own step files, with no build tool, whatever the size of the
//! project.
//!
//! All of these libraries are sources, so each step is read as its author wrote it, with the
//! place to open. (Java and Kotlin libraries are compiled: see `jar`.)

use crate::gauge::impls::Lang;
use crate::paths;
use crate::project::{ImplFact, impl_facts};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet, VecDeque};

/// No more files than this are followed: a project that loads a framework loads hundreds.
const MAX_FILES: usize = 600;
/// The sources of the Maven modules a Java project depends on are whole modules: more files,
/// most of them without a step.
const MAX_MODULE_FILES: usize = 6000;
/// No more `pom.xml` files of the IDE's project are read to find the modules.
const MAX_POMS: usize = 400;
/// A larger file is a bundle or generated: not read.
const MAX_BYTES: u64 = 1 << 20;

/// A file outside the step folders of the project that its step files load.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LibraryFile {
    /// Absolute.
    pub path: String,
    /// Where it comes from, for the user: `shared-steps@1.2.0`, `shared_steps (site-packages)`.
    pub origin: String,
    pub size: u64,
    pub modified: Option<u64>,
    pub steps: Vec<ImplFact>,
    /// What it loads, as written: followed again each time, read again only when it changed.
    pub refs: Vec<String>,
}

/// What a file is, without reading it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stat {
    pub size: u64,
    pub modified: Option<u64>,
    pub directory: bool,
}

/// The files of the IDE's project, as the resolvers need them.
pub trait Tree {
    fn read(&self, path: &str) -> Option<String>;
    fn stat(&self, path: &str) -> Option<Stat>;
    /// The files whose path matches a glob relative to the root of the IDE's project, as
    /// absolute paths. Files the project ignores (`node_modules`) are not listed.
    fn find(&self, glob: &str) -> Vec<String>;

    fn is_file(&self, path: &str) -> bool {
        self.stat(path).is_some_and(|s| !s.directory)
    }
}

/// What the resolvers know of the Gauge project.
pub struct Scope<'a> {
    /// The root of the IDE's project: nothing outside it can be read.
    pub ide_root: &'a str,
    /// The root of the Gauge project (absolute).
    pub root: &'a str,
    /// `Language` of `manifest.json`.
    pub runner: &'a str,
    /// The step files of the project (absolute): where following starts.
    pub seeds: &'a [String],
    /// Whether a file is one of the project's own step files, indexed already.
    pub own: &'a dyn Fn(&str) -> bool,
    /// The files Gauge's runner said it reads for steps (absolute), when it was asked.
    pub runner_files: &'a [String],
}

/// `a/b/../c` → `a/c`.
fn tidy(path: &str) -> String {
    let path = path.replace('\\', "/");
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "." => {}
            "" if !parts.is_empty() => {}
            ".." if parts.last().is_some_and(|p| !p.is_empty() && *p != "..") => {
                parts.pop();
            }
            other => parts.push(other),
        }
    }
    parts.join("/")
}

fn join(dir: &str, rel: &str) -> String {
    tidy(&paths::join(dir, rel))
}

/// The text of the string literal that starts at `text[at]` (a quote).
fn literal(text: &str, at: usize) -> Option<&str> {
    let quote = *text.as_bytes().get(at)?;
    if !matches!(quote, b'"' | b'\'' | b'`') {
        return None;
    }
    let rest = &text[at + 1..];
    let end = rest.find(quote as char)?;
    let inner = &rest[..end];
    (!inner.contains('\n') && !inner.contains("${")).then_some(inner)
}

/// The packages a Go file imports.
pub fn go_refs(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut block = false;
    for line in text.lines() {
        let line = line.trim();
        let spec = if block {
            if line.starts_with(')') {
                block = false;
                continue;
            }
            line
        } else if let Some(rest) = line.strip_prefix("import") {
            let rest = rest.trim_start();
            if rest.starts_with('(') {
                block = true;
                rest[1..].trim_start()
            } else {
                rest
            }
        } else if line.starts_with("func ") || line.starts_with("type ") || line.starts_with("var ") {
            break;
        } else {
            continue;
        };
        if let Some(quote) = spec.find(['"', '`'])
            && let Some(path) = literal(spec, quote)
            && !out.iter().any(|o| o == path)
        {
            out.push(path.to_owned());
        }
    }
    out
}

/// The projects a `.csproj` references: `<ProjectReference Include="..\Shared\Shared.csproj" />`.
pub fn csproj_refs(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for (at, _) in text.match_indices("<ProjectReference") {
        let tag = &text[at..text[at..].find('>').map_or(text.len(), |end| at + end)];
        if let Some(include) = tag.find("Include")
            && let Some(quote) = tag[include..].find(['"', '\''])
            && let Some(path) = literal(tag, include + quote)
        {
            out.push(path.replace('\\', "/"));
        }
    }
    out
}

/// What a `pom.xml` says of its module: its artifact id, and the artifact ids it depends on
/// (plugins and managed versions are not dependencies).
pub fn pom_facts(text: &str) -> (String, Vec<String>) {
    let mut own = String::new();
    let mut needs = Vec::new();
    let mut path: Vec<&str> = Vec::new();
    let mut rest = text;
    while let Some(open) = rest.find('<') {
        let after = &rest[open + 1..];
        // Comments, declarations and CDATA are not elements.
        if let Some(comment) = after.strip_prefix("!--") {
            rest = comment.find("-->").map_or("", |end| &comment[end + 3..]);
            continue;
        }
        let Some(close) = after.find('>') else { break };
        let tag = &after[..close];
        rest = &after[close + 1..];
        if tag.starts_with(['?', '!']) || tag.ends_with('/') {
            continue;
        }
        if tag.starts_with('/') {
            path.pop();
            continue;
        }
        let name = tag.split_whitespace().next().unwrap_or_default();
        path.push(name);
        if name != "artifactId" {
            continue;
        }
        let value = rest.split('<').next().unwrap_or_default().trim();
        match path.as_slice() {
            ["project", "artifactId"] => own = value.to_owned(),
            [.., "dependencies", "dependency", "artifactId"]
                if !path.iter().any(|p| matches!(*p, "plugin" | "dependencyManagement" | "exclusions")) =>
            {
                needs.push(value.to_owned());
            }
            _ => {}
        }
    }
    (own, needs)
}

/// A file a resolver found, with where it comes from.
struct Found {
    path: String,
    origin: String,
}

struct Resolver<'a> {
    tree: &'a dyn Tree,
    scope: &'a Scope<'a>,
    /// Go: the module's path and its folder, and the modules `go.mod` replaces by a folder.
    module: Option<(String, String)>,
    replaced: Vec<(String, String)>,
}

impl Resolver<'_> {
    fn inside(&self, path: &str) -> bool {
        paths::is_within(self.scope.ide_root, path)
    }

    fn go(&self, reference: &str) -> Vec<Found> {
        let Some((module, home)) = &self.module else { return Vec::new() };
        let replaced = self.replaced.iter().find_map(|(path, dir)| Some(join(dir, paths::relative(path, reference)?)));
        let dir = match (replaced, paths::relative(module, reference)) {
            (Some(dir), _) => dir,
            (None, Some(inner)) => join(home, inner),
            (None, None) => format!("{home}/vendor/{reference}"),
        };
        let Some(rel) = paths::relative(self.scope.ide_root, &dir) else { return Vec::new() };
        let files = self.tree.find(&paths::join(rel, "*.go"));
        let source = files.into_iter().map(|f| paths::normalize(&f)).filter(|f| !f.ends_with("_test.go"));
        source.map(|path| Found { path, origin: reference.to_owned() }).collect()
    }

    /// Where a file the runner reads comes from, for the user: the package of `node_modules`
    /// or of `site-packages` it is in, else its folder.
    fn origin(&self, path: &str) -> String {
        if let Some(at) = path.rfind("/node_modules/") {
            let inner = &path[at + 14..];
            let parts = if inner.starts_with('@') { 2 } else { 1 };
            let package: Vec<&str> = inner.split('/').take(parts).collect();
            let home = format!("{}{}", &path[..at + 14], package.join("/"));
            let manifest = self.tree.read(&format!("{home}/package.json"));
            let manifest: serde_json::Value =
                manifest.and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default();
            let version = manifest["version"].as_str().map(|v| format!("@{v}")).unwrap_or_default();
            return format!("{}{version}", package.join("/"));
        }
        if let Some(at) = path.rfind("/site-packages/") {
            let package = path[at + 15..].split('/').next().unwrap_or_default().trim_end_matches(".py");
            return format!("{package} (site-packages)");
        }
        let dir = paths::parent(path);
        paths::relative(self.scope.ide_root, dir).filter(|rel| !rel.is_empty()).unwrap_or(dir).to_owned()
    }
}

fn refs(lang: Lang, text: &str) -> Vec<String> {
    if lang == Lang::Go { go_refs(text) } else { Vec::new() }
}

/// The module of `go.mod` nearest to the Gauge project: its path and folder, and the modules
/// it replaces by a folder (`replace example.com/shared => ../shared`).
fn go_module(tree: &dyn Tree, scope: &Scope) -> Option<((String, String), Vec<(String, String)>)> {
    let mut at = scope.root.to_owned();
    loop {
        if let Some(text) = tree.read(&format!("{at}/go.mod")) {
            let module = text.lines().find_map(|l| l.trim().strip_prefix("module "))?;
            let mut replaced = Vec::new();
            for line in text.lines() {
                let line = line.trim().trim_start_matches("replace").trim();
                if let Some((from, to)) = line.split_once("=>") {
                    let path = from.split_whitespace().next().unwrap_or_default();
                    let to = to.split_whitespace().next().unwrap_or_default();
                    // Another module by its path is in the module cache, outside the project.
                    if !path.is_empty() && (to.starts_with('.') || to.starts_with('/')) {
                        replaced.push((path.to_owned(), join(&at, to)));
                    }
                }
            }
            return Some(((module.trim().trim_matches('"').to_owned(), at), replaced));
        }
        if at == scope.ide_root || !paths::is_within(scope.ide_root, &at) {
            return None;
        }
        at = paths::parent(&at).to_owned();
    }
}

/// The C# sources of the projects the Gauge project references, with the project's name.
fn referenced_projects(tree: &dyn Tree, scope: &Scope) -> Vec<Found> {
    let Some(rel) = paths::relative(scope.ide_root, scope.root) else { return Vec::new() };
    let mut queue: VecDeque<String> =
        tree.find(&paths::join(rel, "*.csproj")).into_iter().map(|p| paths::normalize(&p)).collect();
    let mut seen: HashSet<String> = queue.iter().cloned().collect();
    let mut out = Vec::new();
    while let Some(project) = queue.pop_front() {
        let Some(text) = tree.read(&project) else { continue };
        for reference in csproj_refs(&text) {
            let other = join(paths::parent(&project), &reference);
            if !paths::is_within(scope.ide_root, &other) || !seen.insert(other.clone()) || !tree.is_file(&other) {
                continue;
            }
            let dir = paths::parent(&other);
            let name = paths::name(&other).trim_end_matches(".csproj").to_owned();
            let Some(rel) = paths::relative(scope.ide_root, dir) else { continue };
            for path in tree.find(&paths::join(rel, "**/*.cs")) {
                let path = paths::normalize(&path);
                let built = paths::relative(dir, &path).is_some_and(|r| r.starts_with("bin/") || r.starts_with("obj/"));
                if !built {
                    out.push(Found { path, origin: name.clone() });
                }
            }
            queue.push_back(other);
        }
    }
    out
}

/// The Java and Kotlin sources of the Maven modules of the IDE's project that the Gauge
/// project depends on, directly or through another module, with the module's artifact id.
fn maven_modules(tree: &dyn Tree, scope: &Scope) -> Vec<Found> {
    // The build file of the Gauge project: its own, or the nearest above it.
    let mut home = scope.root.trim_end_matches('/').to_owned();
    let first = loop {
        if let Some(text) = tree.read(&format!("{home}/pom.xml")) {
            break text;
        }
        if home == scope.ide_root || !paths::is_within(scope.ide_root, &home) {
            return Vec::new();
        }
        home = paths::parent(&home).to_owned();
    };
    let (own, needs) = pom_facts(&first);
    if needs.is_empty() {
        return Vec::new();
    }
    // The modules of the IDE's project by their artifact id, read only when one is needed.
    let mut modules: BTreeMap<String, (String, Vec<String>)> = BTreeMap::new();
    for pom in tree.find("**/pom.xml").into_iter().take(MAX_POMS) {
        let pom = paths::normalize(&pom);
        let dir = paths::parent(&pom).to_owned();
        // (A copy of a pom in the output of a build is not a module.)
        if dir == home || pom.contains("/target/") {
            continue;
        }
        let Some(text) = tree.read(&pom) else { continue };
        let (artifact, needs) = pom_facts(&text);
        if !artifact.is_empty() && artifact != own {
            modules.entry(artifact).or_insert((dir, needs));
        }
    }
    let mut out = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let mut queue: VecDeque<String> = needs.into();
    while let Some(artifact) = queue.pop_front() {
        let Some((dir, needs)) = modules.get(&artifact) else { continue };
        if !seen.insert(artifact.clone()) {
            continue;
        }
        queue.extend(needs.iter().cloned());
        let Some(rel) = paths::relative(scope.ide_root, dir) else { continue };
        for extension in ["java", "kt"] {
            for path in tree.find(&paths::join(rel, &format!("src/**/*.{extension}"))) {
                out.push(Found { path: paths::normalize(&path), origin: artifact.clone() });
            }
        }
    }
    out
}

/// The files with steps that are not the project's own step files: the ones the runner says
/// it reads, and for Go and C# what the step files bring in. `known` is what was found the
/// last time: a file that did not change is not read again.
pub fn resolve(tree: &dyn Tree, scope: &Scope, known: &[LibraryFile]) -> Vec<LibraryFile> {
    let runner = scope.runner.to_ascii_lowercase();
    let module = if runner == "go" { go_module(tree, scope) } else { None };
    let (module, replaced) = module.map_or((None, Vec::new()), |(module, replaced)| (Some(module), replaced));
    let resolver = Resolver { tree, scope, module, replaced };
    let known: BTreeMap<&str, &LibraryFile> = known.iter().map(|k| (k.path.as_str(), k)).collect();
    let mut queue: VecDeque<Found> = VecDeque::new();
    let mut seen: HashSet<String> = HashSet::new();
    // The project's own step files are where following starts; they are indexed already.
    for seed in scope.seeds {
        seen.insert(seed.clone());
        if runner != "go" {
            continue;
        }
        let Some(text) = tree.read(seed) else { continue };
        for reference in go_refs(&text) {
            queue.extend(resolver.go(&reference));
        }
    }
    for file in scope.runner_files {
        let path = tidy(file);
        let origin = resolver.origin(&path);
        queue.push_back(Found { path, origin });
    }
    if matches!(runner.as_str(), "csharp" | "dotnet") {
        queue.extend(referenced_projects(tree, scope));
    }
    let java = matches!(runner.as_str(), "java" | "kotlin");
    if java {
        queue.extend(maven_modules(tree, scope));
    }
    let most = if java { MAX_MODULE_FILES } else { MAX_FILES };
    let mut out = Vec::new();
    while let Some(found) = queue.pop_front() {
        if out.len() >= most {
            break;
        }
        if !resolver.inside(&found.path) || !seen.insert(found.path.clone()) || (scope.own)(&found.path) {
            continue;
        }
        let Some(lang) = Lang::of_path(&found.path) else { continue };
        let Some(stat) = tree.stat(&found.path).filter(|s| !s.directory && s.size <= MAX_BYTES) else { continue };
        let same = known
            .get(found.path.as_str())
            .filter(|k| k.size == stat.size && k.modified == stat.modified && stat.modified.is_some());
        let file = match same {
            Some(known) => LibraryFile { origin: found.origin.clone(), ..(*known).clone() },
            None => {
                let Some(text) = tree.read(&found.path) else { continue };
                LibraryFile {
                    path: found.path.clone(),
                    origin: found.origin.clone(),
                    size: stat.size,
                    modified: stat.modified,
                    steps: impl_facts(lang, &text),
                    refs: refs(lang, &text),
                }
            }
        };
        for reference in &file.refs {
            queue.extend(resolver.go(reference));
        }
        out.push(file);
    }
    out.sort_by(|a, b| a.path.cmp(&b.path));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    /// Files by path; what was read is noted.
    #[derive(Default)]
    struct Files {
        files: BTreeMap<String, String>,
        ignored: Vec<&'static str>,
        read: RefCell<Vec<String>>,
    }

    impl Files {
        fn of(files: &[(&str, &str)]) -> Self {
            let files = files.iter().map(|(path, text)| ((*path).to_owned(), (*text).to_owned())).collect();
            Self { files, ignored: vec!["node_modules/", ".venv/"], read: RefCell::default() }
        }
    }

    impl Tree for Files {
        fn read(&self, path: &str) -> Option<String> {
            self.read.borrow_mut().push(path.to_owned());
            self.files.get(path).cloned()
        }

        fn stat(&self, path: &str) -> Option<Stat> {
            if let Some(text) = self.files.get(path) {
                return Some(Stat { size: text.len() as u64, modified: Some(1), directory: false });
            }
            let inside = format!("{path}/");
            self.files.keys().any(|k| k.starts_with(&inside)).then_some(Stat {
                size: 0,
                modified: None,
                directory: true,
            })
        }

        fn find(&self, glob: &str) -> Vec<String> {
            // `dir/*.ext` and `dir/**/*.ext` are all the resolvers ask for.
            let (dir, pattern) = glob.rsplit_once('/').unwrap_or(("", glob));
            let (dir, deep) = match dir {
                "**" => ("", true),
                _ => dir.strip_suffix("/**").map_or((dir, false), |d| (d, true)),
            };
            let extension = pattern.trim_start_matches('*');
            let base = if dir.is_empty() { "/work/".to_owned() } else { format!("/work/{dir}/") };
            let matches = |path: &&String| {
                let Some(rest) = path.strip_prefix(&base) else { return false };
                rest.ends_with(extension)
                    && (deep || !rest.contains('/'))
                    && !self.ignored.iter().any(|i| path.contains(i))
            };
            self.files.keys().filter(matches).cloned().collect()
        }
    }

    fn found(tree: &Files, runner: &str, root: &str, seeds: &[&str]) -> Vec<(String, String, Vec<String>)> {
        found_with(tree, runner, root, seeds, &[])
    }

    fn found_with(
        tree: &Files,
        runner: &str,
        root: &str,
        seeds: &[&str],
        runner_files: &[&str],
    ) -> Vec<(String, String, Vec<String>)> {
        let seeds: Vec<String> = seeds.iter().map(|s| (*s).to_owned()).collect();
        let runner_files: Vec<String> = runner_files.iter().map(|s| (*s).to_owned()).collect();
        let own = |path: &str| seeds.iter().any(|s| s == path);
        let scope = Scope { ide_root: "/work", root, runner, seeds: &seeds, own: &own, runner_files: &runner_files };
        let files = resolve(tree, &scope, &[]);
        let steps = |f: &LibraryFile| f.steps.iter().map(|s| s.text.clone()).collect();
        files.iter().filter(|f| !f.steps.is_empty()).map(|f| (f.path.clone(), f.origin.clone(), steps(f))).collect()
    }

    #[test]
    fn what_go_and_csharp_bring_in_is_read_from_their_sources() {
        let go = "package steps\n\nimport \"fmt\"\nimport (\n\tm \"github.com/getgauge-contrib/gauge-go/gauge\"\n\t_ \"example.com/shop/shared\"\n)\n\nfunc init() { x := \"not/an/import\" }\n";
        assert_eq!(go_refs(go), ["fmt", "github.com/getgauge-contrib/gauge-go/gauge", "example.com/shop/shared"]);
        let csproj = "<Project><ItemGroup>\n<ProjectReference Include=\"..\\Shared\\Shared.csproj\" />\n<ProjectReference\n  Include='../Other/Other.csproj'></ProjectReference>\n<PackageReference Include=\"Gauge.CSharp.Lib\" /></ItemGroup></Project>";
        assert_eq!(csproj_refs(csproj), ["../Shared/Shared.csproj", "../Other/Other.csproj"]);
        assert_eq!(tidy("/a/b/../c/./d//e"), "/a/c/d/e");
    }

    /// As the real runners do: a package a step file merely requires gives Gauge no step; the
    /// files the runner says it reads do, wherever they are.
    #[test]
    fn the_files_the_runner_reads_are_libraries_and_what_a_step_file_requires_is_not() {
        let tree = Files::of(&[
            ("/work/shop/tests/steps.js", "require('only-required');\nstep('Own', () => {});"),
            ("/work/shop/node_modules/only-required/index.js", "step('Not a step for Gauge', () => {});"),
            ("/work/shop/node_modules/shared-steps/package.json", r#"{"name":"shared-steps","version":"1.2.0"}"#),
            (
                "/work/shop/node_modules/shared-steps/index.js",
                "step('Open the shop as <user>', async (user) => {});\nstep(['Close the shop', 'Shut the shop'], () => {});",
            ),
            ("/work/node_modules/@acme/pay/package.json", r#"{"name":"@acme/pay","version":"3.0.0"}"#),
            (
                "/work/node_modules/@acme/pay/steps.ts",
                "import { Step } from 'gauge-ts';\nexport class Pay {\n  @Step('Pay <amount> by card')\n  public async pay(amount: string) {}\n}",
            ),
            ("/work/shared/steps/more.js", "step('From a folder beside <x>', (x) => {});"),
            ("/outside/steps.js", "step('Outside the project of the IDE', () => {});"),
        ]);
        let told = [
            "/work/shop/tests/steps.js",
            "/work/shop/node_modules/shared-steps/index.js",
            "/work/shop/../node_modules/@acme/pay/steps.ts",
            "/work/shop/../shared/steps/more.js",
            "/outside/steps.js",
        ];
        assert_eq!(
            found_with(&tree, "js", "/work/shop", &["/work/shop/tests/steps.js"], &told),
            [
                (
                    "/work/node_modules/@acme/pay/steps.ts".to_owned(),
                    "@acme/pay@3.0.0".to_owned(),
                    vec!["Pay <amount> by card".to_owned()]
                ),
                (
                    "/work/shared/steps/more.js".to_owned(),
                    "shared/steps".to_owned(),
                    vec!["From a folder beside <x>".to_owned()]
                ),
                (
                    "/work/shop/node_modules/shared-steps/index.js".to_owned(),
                    "shared-steps@1.2.0".to_owned(),
                    vec!["Open the shop as <user>".to_owned(), "Close the shop".to_owned(), "Shut the shop".to_owned()]
                ),
            ]
        );
        assert!(found(&tree, "js", "/work/shop", &["/work/shop/tests/steps.js"]).is_empty());
    }

    #[test]
    fn python_and_ruby_files_the_runner_reads_are_named_by_where_they_are() {
        let tree = Files::of(&[
            ("/work/shop/step_impl/steps.py", "import shared_steps\n@step('Own')\ndef own(): pass\n"),
            (
                "/work/python-shared/steplib/steps.py",
                "from getgauge.python import step\n\n@step(\"Open the shop as <user>\")\ndef open_shop(user):\n    pass\n",
            ),
            (
                "/work/shop/.venv/lib/python3.11/site-packages/shared_steps/pay.py",
                "@step('Pay <amount> by card')\ndef pay(amount): pass\n",
            ),
            ("/work/gems/steps/shop.rb", "step 'Close the shop', 'Shut the shop' do\nend\n"),
        ]);
        let told = [
            "/work/shop/../python-shared/steplib/steps.py",
            "/work/shop/.venv/lib/python3.11/site-packages/shared_steps/pay.py",
            "/work/gems/steps/shop.rb",
        ];
        assert_eq!(
            found_with(&tree, "python", "/work/shop", &["/work/shop/step_impl/steps.py"], &told),
            [
                (
                    "/work/gems/steps/shop.rb".to_owned(),
                    "gems/steps".to_owned(),
                    vec!["Close the shop".to_owned(), "Shut the shop".to_owned()]
                ),
                (
                    "/work/python-shared/steplib/steps.py".to_owned(),
                    "python-shared/steplib".to_owned(),
                    vec!["Open the shop as <user>".to_owned()]
                ),
                (
                    "/work/shop/.venv/lib/python3.11/site-packages/shared_steps/pay.py".to_owned(),
                    "shared_steps (site-packages)".to_owned(),
                    vec!["Pay <amount> by card".to_owned()]
                ),
            ]
        );
    }

    #[test]
    fn go_packages_of_the_module_and_of_vendor_are_followed() {
        let tree = Files::of(&[
            (
                "/work/go.mod",
                "module example.com/shop\n\ngo 1.22\n\nreplace example.com/kit => ./kit\n\nreplace (\n\texample.com/far v1.0.0 => example.com/fork v1.0.1\n)\n",
            ),
            (
                "/work/e2e/stepImpl/steps.go",
                "package stepImpl\n\nimport (\n\t_ \"example.com/shop/shared\"\n\t_ \"github.com/acme/steps\"\n\t_ \"example.com/kit/login\"\n)\n",
            ),
            (
                "/work/kit/login/login.go",
                "package login\n\nvar _ = gauge.Step(\"Sign in as <user>\", func(u string) {})\n",
            ),
            (
                "/work/shared/shop.go",
                "package shared\n\nimport \"github.com/getgauge-contrib/gauge-go/gauge\"\n\nvar _ = gauge.Step(\"Open the shop as <user>\", func(user string) {})\n",
            ),
            ("/work/shared/shop_test.go", "package shared\nvar _ = gauge.Step(\"Only in a test\", func() {})\n"),
            (
                "/work/vendor/github.com/acme/steps/pay.go",
                "package steps\n\nvar _ = gauge.Step(\"Pay <amount> by card\", func(a string) {})\n",
            ),
        ]);
        assert_eq!(
            found(&tree, "go", "/work/e2e", &["/work/e2e/stepImpl/steps.go"]),
            [
                (
                    "/work/kit/login/login.go".to_owned(),
                    "example.com/kit/login".to_owned(),
                    vec!["Sign in as <user>".to_owned()]
                ),
                (
                    "/work/shared/shop.go".to_owned(),
                    "example.com/shop/shared".to_owned(),
                    vec!["Open the shop as <user>".to_owned()]
                ),
                (
                    "/work/vendor/github.com/acme/steps/pay.go".to_owned(),
                    "github.com/acme/steps".to_owned(),
                    vec!["Pay <amount> by card".to_owned()]
                ),
            ]
        );
    }

    #[test]
    fn the_sources_of_referenced_csharp_projects_are_read() {
        let tree = Files::of(&[
            (
                "/work/Shop/Shop.csproj",
                "<Project><ItemGroup><ProjectReference Include=\"..\\Shared\\Shared.csproj\" /></ItemGroup></Project>",
            ),
            ("/work/Shop/StepImplementation.cs", "public class Own { [Step(\"Own\")] public void A() {} }"),
            (
                "/work/Shared/Shared.csproj",
                "<Project><ItemGroup><ProjectReference Include=\"../Pay/Pay.csproj\" /></ItemGroup></Project>",
            ),
            (
                "/work/Shared/Steps/ShopSteps.cs",
                "using Gauge.CSharp.Lib.Attribute;\npublic class ShopSteps {\n    [Step(\"Open the shop as <user>\")]\n    public void Open(string user) {}\n    [Step(\"Close the shop\", \"Shut the shop\")]\n    public void Close() {}\n}",
            ),
            ("/work/Shared/obj/Debug/Generated.cs", "public class G { [Step(\"Generated\")] public void A() {} }"),
            ("/work/Pay/Pay.csproj", "<Project></Project>"),
            (
                "/work/Pay/Card.cs",
                "public class Card { [Step(\"Pay <amount> by card\")] public void Pay(string amount) {} }",
            ),
        ]);
        assert_eq!(
            found(&tree, "dotnet", "/work/Shop", &["/work/Shop/StepImplementation.cs"]),
            [
                ("/work/Pay/Card.cs".to_owned(), "Pay".to_owned(), vec!["Pay <amount> by card".to_owned()]),
                (
                    "/work/Shared/Steps/ShopSteps.cs".to_owned(),
                    "Shared".to_owned(),
                    vec!["Open the shop as <user>".to_owned(), "Close the shop".to_owned(), "Shut the shop".to_owned()]
                ),
            ]
        );
    }

    /// Reported: the steps of a Maven dependency were not read. A dependency that is another
    /// module of the same build was read only as a jar, which needs `mvn` to run and the
    /// module to be installed; its sources are in the IDE's project.
    #[test]
    fn the_sources_of_the_maven_modules_a_java_project_depends_on_are_read() {
        let pom = |artifact: &str, needs: &[&str]| {
            let needs: String = needs
                .iter()
                .map(|n| format!("<dependency><groupId>com.acme</groupId><artifactId>{n}</artifactId></dependency>"))
                .collect();
            format!(
                "<?xml version=\"1.0\"?>\n<project xmlns=\"http://maven.apache.org/POM/4.0.0\">\n<!-- <artifactId>old</artifactId> -->\n<parent><groupId>com.acme</groupId><artifactId>shop-parent</artifactId></parent>\n<artifactId>{artifact}</artifactId>\n<dependencyManagement><dependencies><dependency><artifactId>managed-only</artifactId></dependency></dependencies></dependencyManagement>\n<dependencies>{needs}</dependencies>\n<build><plugins><plugin><artifactId>gauge-maven-plugin</artifactId><dependencies><dependency><artifactId>of-a-plugin</artifactId></dependency></dependencies></plugin></plugins></build>\n</project>"
            )
        };
        assert_eq!(
            pom_facts(&pom("shop-tests", &["shop-steps", "gauge-java"])),
            ("shop-tests".to_owned(), vec!["shop-steps".to_owned(), "gauge-java".to_owned()])
        );
        let step = |class: &str, text: &str| {
            format!("import com.thoughtworks.gauge.Step;\npublic class {class} {{\n    @Step(\"{text}\")\n    public void run() {{}}\n}}\n")
        };
        let tree = Files::of(&[
            ("/work/pom.xml", &pom("shop-parent", &[])),
            ("/work/tests/pom.xml", &pom("shop-tests", &["shop-steps", "gauge-java"])),
            ("/work/tests/manifest.json", "{\"Language\": \"java\"}"),
            ("/work/tests/src/test/java/Own.java", &step("Own", "Own step")),
            ("/work/steps/pom.xml", &pom("shop-steps", &["shop-core"])),
            ("/work/steps/src/main/java/com/acme/ShopSteps.java", &step("ShopSteps", "Open the shop as <user>")),
            ("/work/steps/src/main/java/com/acme/Plain.java", "public class Plain {}"),
            ("/work/steps/target/pom.xml", &pom("shop-steps", &[])),
            ("/work/core/pom.xml", &pom("shop-core", &[])),
            ("/work/core/src/main/kotlin/Pay.kt", "class Pay {\n    @Step(\"Pay <amount> by card\")\n    fun pay(amount: String) {}\n}\n"),
            ("/work/other/pom.xml", &pom("not-needed", &[])),
            ("/work/other/src/main/java/Other.java", &step("Other", "Not a dependency")),
            ("/work/managed/pom.xml", &pom("managed-only", &[])),
            ("/work/managed/src/main/java/Managed.java", &step("Managed", "Only managed")),
        ]);
        assert_eq!(
            found(&tree, "java", "/work/tests", &["/work/tests/src/test/java/Own.java"]),
            [
                ("/work/core/src/main/kotlin/Pay.kt".to_owned(), "shop-core".to_owned(), vec!["Pay <amount> by card".to_owned()]),
                (
                    "/work/steps/src/main/java/com/acme/ShopSteps.java".to_owned(),
                    "shop-steps".to_owned(),
                    vec!["Open the shop as <user>".to_owned()]
                ),
            ]
        );
        // Another runner's project next to a pom is not looked at this way.
        assert_eq!(found(&tree, "js", "/work/tests", &[]), []);
    }

    #[test]
    fn a_file_that_did_not_change_is_not_read_again() {
        let tree = Files::of(&[
            ("/work/shop/tests/steps.js", "step('Own', () => {});"),
            ("/work/shop/node_modules/shared-steps/index.js", "step('One', () => {});"),
            ("/work/shop/node_modules/shared-steps/more.js", "step('Two', () => {});"),
        ]);
        let seeds = vec!["/work/shop/tests/steps.js".to_owned()];
        let told = vec![
            "/work/shop/node_modules/shared-steps/index.js".to_owned(),
            "/work/shop/node_modules/shared-steps/more.js".to_owned(),
        ];
        let own = |path: &str| seeds.iter().any(|s| s == path);
        let scope = Scope {
            ide_root: "/work",
            root: "/work/shop",
            runner: "js",
            seeds: &seeds,
            own: &own,
            runner_files: &told,
        };
        let first = resolve(&tree, &scope, &[]);
        assert_eq!(first.len(), 2);
        tree.read.borrow_mut().clear();
        let second = resolve(&tree, &scope, &first);
        assert_eq!(second, first);
        let read = tree.read.borrow();
        assert!(!read.iter().any(|p| p.ends_with("index.js") || p.ends_with("more.js")), "{read:?}");
    }
}
