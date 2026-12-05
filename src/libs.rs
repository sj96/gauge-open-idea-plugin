//! The step implementations a Gauge project gets from outside its own step folders.
//!
//! Every runner loads more than the files of the project: a JavaScript file `require`s a
//! package of `node_modules`, a Python file imports a module of the virtual environment, a
//! Ruby file requires a gem, a C# project references another project, a Go package imports
//! another. The steps bound there are steps of the project. For these languages a library is
//! its source, so the sources are read: from the step files of the project, what they load is
//! followed the way the language resolves it, and scanned like a step file. That gives each
//! step as its author wrote it and the place to open.
//!
//! (Java and Kotlin libraries are compiled: see `jar`.)

use crate::gauge::impls::Lang;
use crate::paths;
use crate::project::{ImplFact, impl_facts};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet, VecDeque};

/// No more files than this are followed: a project that loads a framework loads hundreds.
const MAX_FILES: usize = 600;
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

    fn is_dir(&self, path: &str) -> bool {
        self.stat(path).is_some_and(|s| s.directory)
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

fn skip_space(text: &str, mut at: usize) -> usize {
    while text.as_bytes().get(at).is_some_and(|b| b.is_ascii_whitespace()) {
        at += 1;
    }
    at
}

/// Whether the word that starts at `at` stands alone (not the end of a longer name).
fn word_at(text: &str, at: usize, word: &str) -> bool {
    let before = at.checked_sub(1).and_then(|i| text.as_bytes().get(i));
    let after = text.as_bytes().get(at + word.len());
    let part = |b: &u8| b.is_ascii_alphanumeric() || matches!(*b, b'_' | b'$' | b'.');
    text[at..].starts_with(word)
        && !before.is_some_and(part)
        && !after.is_some_and(|b| b.is_ascii_alphanumeric() || *b == b'_')
}

/// What a JavaScript or TypeScript file loads: `require('x')`, `import … from 'x'`,
/// `import 'x'`, `export … from 'x'`, `import('x')`.
pub fn node_refs(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for (at, _) in text.match_indices("require").chain(text.match_indices("import")).chain(text.match_indices("from")) {
        let word = ["require", "import", "from"].into_iter().find(|w| word_at(text, at, w));
        let Some(word) = word else { continue };
        let mut next = skip_space(text, at + word.len());
        if text.as_bytes().get(next) == Some(&b'(') {
            next = skip_space(text, next + 1);
        } else if word == "require" {
            continue;
        }
        if let Some(found) = literal(text, next)
            && !found.is_empty()
            && !out.iter().any(|o| o == found)
        {
            out.push(found.to_owned());
        }
    }
    out
}

/// What a Python file imports, as `import` would name it: `pkg.mod`, `.sibling`, `..up.mod`.
/// `from a import b` names both `a` and `a.b` (b may be a module).
pub fn python_refs(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut add = |name: String| {
        if !name.is_empty() && !out.contains(&name) {
            out.push(name);
        }
    };
    // A statement over several lines in parentheses, or continued with a backslash, is one.
    let joined = text.replace("\\\n", " ");
    let mut lines = joined.lines();
    while let Some(line) = lines.next() {
        let line = line.split('#').next().unwrap_or_default().trim();
        let mut statement = line.to_owned();
        if statement.contains('(') && !statement.contains(')') {
            for more in lines.by_ref() {
                statement.push(' ');
                statement.push_str(more.split('#').next().unwrap_or_default().trim());
                if more.contains(')') {
                    break;
                }
            }
        }
        let names = |list: &str| -> Vec<String> {
            let list = list.replace(['(', ')'], " ");
            list.split(',').filter_map(|n| n.split_whitespace().next().map(str::to_owned)).collect()
        };
        if let Some(rest) = statement.strip_prefix("import ") {
            names(rest).into_iter().for_each(&mut add);
        } else if let Some(rest) = statement.strip_prefix("from ")
            && let Some((module, what)) = rest.split_once(" import ")
        {
            let module = module.trim();
            add(module.to_owned());
            for name in names(what) {
                if name != "*" {
                    let dot = if module.ends_with('.') { "" } else { "." };
                    add(format!("{module}{dot}{name}"));
                }
            }
        }
    }
    out
}

/// What a Ruby file loads: `require 'x'` as `x`, `require_relative 'x'` as `./x`.
pub fn ruby_refs(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        let (relative, rest) =
            match (line.strip_prefix("require_relative"), line.strip_prefix("require"), line.strip_prefix("load")) {
                (Some(rest), _, _) => (true, rest),
                (None, Some(rest), _) | (None, None, Some(rest)) => (false, rest),
                _ => continue,
            };
        let rest = rest.trim_start().trim_start_matches('(').trim_start();
        let Some(name) = literal(rest, 0) else { continue };
        let name = if relative && !name.starts_with('.') { format!("./{name}") } else { name.to_owned() };
        if !out.contains(&name) {
            out.push(name);
        }
    }
    out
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

/// A value of a flat JSON object as text, for `package.json`.
fn json(text: &str) -> serde_json::Value {
    serde_json::from_str(text).unwrap_or(serde_json::Value::Null)
}

/// The file a package's `package.json` names as what `require('package')` loads.
fn node_main(manifest: &serde_json::Value) -> String {
    let pick = |value: &serde_json::Value| -> Option<String> {
        match value {
            serde_json::Value::String(path) => Some(path.clone()),
            serde_json::Value::Object(conditions) => ["require", "node", "default", "import"]
                .iter()
                .find_map(|c| conditions.get(*c).and_then(|v| v.as_str()).map(str::to_owned)),
            _ => None,
        }
    };
    let exports = &manifest["exports"];
    let from_exports = pick(exports.get(".").unwrap_or(exports));
    from_exports.or_else(|| manifest["main"].as_str().map(str::to_owned)).unwrap_or_else(|| "index.js".to_owned())
}

/// A file a resolver found, with where it comes from.
struct Found {
    path: String,
    origin: String,
    /// The folder imports of this file are resolved against besides its own (Python: the
    /// folder its package was found in).
    base: String,
}

struct Resolver<'a> {
    tree: &'a dyn Tree,
    scope: &'a Scope<'a>,
    /// Python: the `site-packages` folders of the virtual environments of the project.
    site_packages: Vec<String>,
    /// Ruby: the `lib` folders of the gems of `Gemfile.lock`, with the gem's name.
    gems: Vec<(String, String)>,
    /// Go: the module's path and its folder.
    module: Option<(String, String)>,
}

impl Resolver<'_> {
    fn inside(&self, path: &str) -> bool {
        paths::is_within(self.scope.ide_root, path)
    }

    /// The folders from `dir` up to the root of the IDE's project.
    fn upwards(&self, dir: &str) -> Vec<String> {
        let mut out = Vec::new();
        let mut at = dir.to_owned();
        while self.inside(&at) {
            out.push(at.clone());
            if at == self.scope.ide_root {
                break;
            }
            at = paths::parent(&at).to_owned();
        }
        out
    }

    fn label(&self, path: &str) -> String {
        paths::relative(self.scope.ide_root, path).unwrap_or(path).to_owned()
    }

    fn node_file(&self, path: &str) -> Option<String> {
        let direct = ["", ".js", ".cjs", ".mjs", ".ts"].iter().map(|e| format!("{path}{e}"));
        let found = direct.into_iter().find(|p| !p.ends_with(".d.ts") && self.tree.is_file(p));
        found.or_else(|| {
            if !self.tree.is_dir(path) {
                return None;
            }
            let manifest = self.tree.read(&format!("{path}/package.json")).map(|text| json(&text));
            let main = manifest.as_ref().map(node_main);
            let entry = main.and_then(|main| self.node_file(&join(path, &main)).filter(|p| p != path));
            entry.or_else(|| {
                ["index.js", "index.cjs", "index.mjs", "index.ts"]
                    .iter()
                    .map(|i| format!("{path}/{i}"))
                    .find(|p| self.tree.is_file(p))
            })
        })
    }

    fn node(&self, from: &Found, reference: &str) -> Vec<Found> {
        let dir = paths::parent(&from.path);
        if reference.starts_with('.') {
            let found = self.node_file(&join(dir, reference));
            return found
                .map(|path| Found { origin: from.origin.clone(), base: String::new(), path })
                .into_iter()
                .collect();
        }
        if reference.starts_with('/') || reference.starts_with("node:") {
            return Vec::new();
        }
        let mut parts = reference.splitn(if reference.starts_with('@') { 3 } else { 2 }, '/');
        let package = match (reference.starts_with('@'), parts.next(), parts.next()) {
            (true, Some(scope), Some(name)) => format!("{scope}/{name}"),
            (false, Some(name), rest) => {
                parts = rest.unwrap_or_default().splitn(1, '/');
                name.to_owned()
            }
            _ => return Vec::new(),
        };
        let inner = reference.strip_prefix(&package).unwrap_or_default().trim_start_matches('/');
        let _ = parts;
        for up in self.upwards(dir) {
            let home = format!("{up}/node_modules/{package}");
            let Some(manifest) = self.tree.read(&format!("{home}/package.json")).map(|text| json(&text)) else {
                continue;
            };
            let version = manifest["version"].as_str().map(|v| format!("@{v}")).unwrap_or_default();
            let path = if inner.is_empty() { self.node_file(&home) } else { self.node_file(&join(&home, inner)) };
            return path
                .map(|path| Found { path, origin: format!("{package}{version}"), base: String::new() })
                .into_iter()
                .collect();
        }
        Vec::new()
    }

    /// The files that make the module `name` under `base`: its packages' `__init__.py` on the
    /// way, and the module itself.
    fn python_module(&self, base: &str, name: &str) -> Vec<String> {
        let mut out = Vec::new();
        let mut at = base.to_owned();
        let parts: Vec<&str> = name.split('.').filter(|p| !p.is_empty()).collect();
        for (i, part) in parts.iter().enumerate() {
            let package = format!("{at}/{part}/__init__.py");
            let module = format!("{at}/{part}.py");
            if self.tree.is_file(&package) {
                out.push(package);
                at = format!("{at}/{part}");
            } else if self.tree.is_file(&module) {
                out.push(module);
                if i + 1 < parts.len() {
                    // A name of a module, not a module under it.
                    break;
                }
            } else if self.tree.is_dir(&format!("{at}/{part}")) {
                // A namespace package: a folder without `__init__.py`.
                at = format!("{at}/{part}");
            } else {
                // Not here; what was found on the way (a package of the name) stays only
                // when the whole name is a name inside it.
                return if i + 1 == parts.len() { out } else { Vec::new() };
            }
        }
        out
    }

    fn python(&self, from: &Found, reference: &str) -> Vec<Found> {
        if reference.starts_with("getgauge") {
            return Vec::new();
        }
        let dots = reference.len() - reference.trim_start_matches('.').len();
        let name = &reference[dots..];
        if dots > 0 {
            let mut base = paths::parent(&from.path).to_owned();
            for _ in 1..dots {
                base = paths::parent(&base).to_owned();
            }
            let files = self.python_module(&base, name);
            return files
                .into_iter()
                .map(|path| Found { path, origin: from.origin.clone(), base: from.base.clone() })
                .collect();
        }
        // As `sys.path` has them: where the file's own package was found, the project, its
        // step folders (the folders of the files following starts from), the environment.
        let mut bases = vec![from.base.clone(), self.scope.root.to_owned()];
        bases.extend(self.scope.seeds.iter().map(|seed| paths::parent(seed).to_owned()));
        bases.push(self.scope.ide_root.to_owned());
        let mut seen = HashSet::new();
        for base in bases.into_iter().filter(|b| !b.is_empty() && seen.insert(b.clone())) {
            let files = self.python_module(&base, name);
            if !files.is_empty() {
                let origin = self.label(&base);
                return files
                    .into_iter()
                    .map(|path| Found { path, origin: origin.clone(), base: base.clone() })
                    .collect();
            }
        }
        for site in &self.site_packages {
            let files = self.python_module(site, name);
            if !files.is_empty() {
                let package = name.split('.').next().unwrap_or(name);
                let origin = format!("{package} (site-packages)");
                return files
                    .into_iter()
                    .map(|path| Found { path, origin: origin.clone(), base: site.clone() })
                    .collect();
            }
        }
        Vec::new()
    }

    fn ruby(&self, from: &Found, reference: &str) -> Vec<Found> {
        let file = |path: String| {
            let with = if path.ends_with(".rb") { path } else { format!("{path}.rb") };
            self.tree.is_file(&with).then_some(with)
        };
        if reference.starts_with('.') {
            let found = file(join(paths::parent(&from.path), reference));
            return found
                .map(|path| Found { path, origin: from.origin.clone(), base: from.base.clone() })
                .into_iter()
                .collect();
        }
        // The load path: the gem the file is in, the project and its `lib`, then the gems.
        let mut bases = vec![(from.base.clone(), from.origin.clone())];
        for dir in [self.scope.root, self.scope.ide_root] {
            bases.push((format!("{dir}/lib"), self.label(&format!("{dir}/lib"))));
            bases.push((dir.to_owned(), self.label(dir)));
        }
        bases.extend(self.gems.iter().cloned());
        for (base, origin) in bases.into_iter().filter(|(b, _)| !b.is_empty()) {
            if let Some(path) = file(join(&base, reference)) {
                return vec![Found { path, origin, base }];
            }
        }
        Vec::new()
    }

    fn go(&self, reference: &str) -> Vec<Found> {
        let Some((module, home)) = &self.module else { return Vec::new() };
        let dir = match paths::relative(module, reference) {
            Some(inner) => join(home, inner),
            None => format!("{home}/vendor/{reference}"),
        };
        let Some(rel) = paths::relative(self.scope.ide_root, &dir) else { return Vec::new() };
        let files = self.tree.find(&paths::join(rel, "*.go"));
        let source = files.into_iter().map(|f| paths::normalize(&f)).filter(|f| !f.ends_with("_test.go"));
        source.map(|path| Found { path, origin: reference.to_owned(), base: String::new() }).collect()
    }

    fn follow(&self, lang: Lang, from: &Found, reference: &str) -> Vec<Found> {
        match lang {
            Lang::JavaScript | Lang::TypeScript => self.node(from, reference),
            Lang::Python => self.python(from, reference),
            Lang::Ruby => self.ruby(from, reference),
            Lang::Go => self.go(reference),
            Lang::Java | Lang::Kotlin | Lang::CSharp => Vec::new(),
        }
    }
}

fn refs(lang: Lang, text: &str) -> Vec<String> {
    match lang {
        Lang::JavaScript | Lang::TypeScript => node_refs(text),
        Lang::Python => python_refs(text),
        Lang::Ruby => ruby_refs(text),
        Lang::Go => go_refs(text),
        Lang::Java | Lang::Kotlin | Lang::CSharp => Vec::new(),
    }
}

/// The `site-packages` folders of the virtual environments in the project.
fn site_packages(tree: &dyn Tree, scope: &Scope) -> Vec<String> {
    let mut out = Vec::new();
    for base in [scope.root, scope.ide_root] {
        for name in [".venv", "venv", "env", ".env"] {
            let home = format!("{base}/{name}");
            let Some(config) = tree.read(&format!("{home}/pyvenv.cfg")) else { continue };
            // `version = 3.11.4` (venv), `version_info = 3.11.4.final.0` (virtualenv).
            let version = config.lines().find_map(|line| {
                let (key, value) = line.split_once('=')?;
                matches!(key.trim(), "version" | "version_info").then(|| value.trim().to_owned())
            });
            let mut numbers = version.as_deref().unwrap_or_default().split('.');
            let candidates = [
                format!(
                    "{home}/lib/python{}.{}/site-packages",
                    numbers.next().unwrap_or("3"),
                    numbers.next().unwrap_or("0")
                ),
                format!("{home}/Lib/site-packages"),
            ];
            for candidate in candidates {
                if tree.is_dir(&candidate) && !out.contains(&candidate) {
                    out.push(candidate);
                }
            }
        }
    }
    out
}

/// The `lib` folders of the gems `Gemfile.lock` names: installed under `vendor/bundle`, or
/// a folder of the project (`PATH`, `remote: ../shared`).
fn gems(tree: &dyn Tree, scope: &Scope) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for base in [scope.root, scope.ide_root] {
        let Some(lock) = tree.read(&format!("{base}/Gemfile.lock")) else { continue };
        // The Ruby version folder of `vendor/bundle/ruby` is not in the lock file.
        let mut homes = Vec::new();
        for major in 2..=4 {
            for minor in 0..=9 {
                let home = format!("{base}/vendor/bundle/ruby/{major}.{minor}.0/gems");
                if tree.is_dir(&home) {
                    homes.push(home);
                }
            }
        }
        let mut section = "";
        let mut remote = String::new();
        for line in lock.lines() {
            if !line.starts_with(' ') {
                section = line.trim();
                continue;
            }
            let entry = line.trim();
            if let Some(path) = entry.strip_prefix("remote:") {
                remote = path.trim().to_owned();
            } else if line.starts_with("    ")
                && !line.starts_with("     ")
                && let Some((name, version)) = entry.split_once(" (")
            {
                let version = version.trim_end_matches(')');
                let label = format!("{name}-{version}");
                if section == "PATH" {
                    out.push((join(base, &format!("{remote}/lib")), label));
                } else {
                    out.extend(homes.iter().map(|home| (format!("{home}/{label}/lib"), label.clone())));
                }
            }
        }
        break;
    }
    out.retain(|(dir, _)| tree.is_dir(dir));
    out
}

/// The module of `go.mod` nearest to the Gauge project: its path and folder.
fn go_module(tree: &dyn Tree, scope: &Scope) -> Option<(String, String)> {
    let mut at = scope.root.to_owned();
    loop {
        if let Some(text) = tree.read(&format!("{at}/go.mod")) {
            let module = text.lines().find_map(|l| l.trim().strip_prefix("module "))?;
            return Some((module.trim().trim_matches('"').to_owned(), at));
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
                    out.push(Found { path, origin: name.clone(), base: String::new() });
                }
            }
            queue.push_back(other);
        }
    }
    out
}

/// The files outside the project's step folders that its step files load, with their steps.
/// `known` is what was found the last time: a file that did not change is not read again.
pub fn resolve(tree: &dyn Tree, scope: &Scope, known: &[LibraryFile]) -> Vec<LibraryFile> {
    let runner = scope.runner.to_ascii_lowercase();
    let family = match runner.as_str() {
        "js" | "javascript" | "ts" | "typescript" => Lang::JavaScript,
        "python" => Lang::Python,
        "ruby" => Lang::Ruby,
        "go" => Lang::Go,
        "csharp" | "dotnet" => Lang::CSharp,
        _ => return Vec::new(),
    };
    let resolver = Resolver {
        tree,
        scope,
        site_packages: if family == Lang::Python { site_packages(tree, scope) } else { Vec::new() },
        gems: if family == Lang::Ruby { gems(tree, scope) } else { Vec::new() },
        module: if family == Lang::Go { go_module(tree, scope) } else { None },
    };
    let known: BTreeMap<&str, &LibraryFile> = known.iter().map(|k| (k.path.as_str(), k)).collect();
    let mut queue: VecDeque<Found> = VecDeque::new();
    let mut seen: HashSet<String> = HashSet::new();
    // The project's own step files are where following starts; they are indexed already.
    for seed in scope.seeds {
        seen.insert(seed.clone());
        let Some(lang) = Lang::of_path(seed) else { continue };
        let Some(text) = tree.read(seed) else { continue };
        let from = Found { path: seed.clone(), origin: String::new(), base: String::new() };
        for reference in refs(lang, &text) {
            queue.extend(resolver.follow(lang, &from, &reference));
        }
    }
    if family == Lang::CSharp {
        queue.extend(referenced_projects(tree, scope));
    }
    let mut out = Vec::new();
    while let Some(found) = queue.pop_front() {
        if out.len() >= MAX_FILES {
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
            queue.extend(resolver.follow(lang, &found, reference));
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
            let (dir, deep) = dir.strip_suffix("/**").map_or((dir, false), |d| (d, true));
            let extension = pattern.trim_start_matches('*');
            let base = format!("/work/{dir}/");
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
        let seeds: Vec<String> = seeds.iter().map(|s| (*s).to_owned()).collect();
        let own = |path: &str| seeds.iter().any(|s| s == path);
        let scope = Scope { ide_root: "/work", root, runner, seeds: &seeds, own: &own };
        let files = resolve(tree, &scope, &[]);
        let steps = |f: &LibraryFile| f.steps.iter().map(|s| s.text.clone()).collect();
        files.iter().filter(|f| !f.steps.is_empty()).map(|f| (f.path.clone(), f.origin.clone(), steps(f))).collect()
    }

    #[test]
    fn what_each_language_loads_is_read_from_its_source() {
        let js = "const a = require('shared-steps');\nimport { b } from \"@acme/steps/extra\";\nimport './local';\nexport * from '../up.js';\nconst lazy = await import('lazy');\nrequire(name); // required('x') from 'y'";
        assert_eq!(node_refs(js), ["shared-steps", "./local", "lazy", "@acme/steps/extra", "../up.js", "y"]);
        let py = "import os, shared.steps as s\nfrom getgauge.python import step\nfrom . import helpers\nfrom ..common import (\n    login,\n    logout as out,\n)\n# import nothing\n";
        assert_eq!(
            python_refs(py),
            [
                "os",
                "shared.steps",
                "getgauge.python",
                "getgauge.python.step",
                ".",
                ".helpers",
                "..common",
                "..common.login",
                "..common.logout"
            ]
        );
        let rb = "require 'shared_steps'\nrequire_relative \"lib/helpers\"\nrequire('json')\nputs 'require nothing'\n";
        assert_eq!(ruby_refs(rb), ["shared_steps", "./lib/helpers", "json"]);
        let go = "package steps\n\nimport \"fmt\"\nimport (\n\tm \"github.com/getgauge-contrib/gauge-go/gauge\"\n\t_ \"example.com/shop/shared\"\n)\n\nfunc init() { x := \"not/an/import\" }\n";
        assert_eq!(go_refs(go), ["fmt", "github.com/getgauge-contrib/gauge-go/gauge", "example.com/shop/shared"]);
        let csproj = "<Project><ItemGroup>\n<ProjectReference Include=\"..\\Shared\\Shared.csproj\" />\n<ProjectReference\n  Include='../Other/Other.csproj'></ProjectReference>\n<PackageReference Include=\"Gauge.CSharp.Lib\" /></ItemGroup></Project>";
        assert_eq!(csproj_refs(csproj), ["../Shared/Shared.csproj", "../Other/Other.csproj"]);
        assert_eq!(tidy("/a/b/../c/./d//e"), "/a/c/d/e");
    }

    #[test]
    fn a_node_package_and_what_it_requires_are_followed() {
        let tree = Files::of(&[
            (
                "/work/shop/tests/steps.js",
                "require('shared-steps');\nrequire('@acme/pay/steps');\nrequire('../support/more');\nrequire('fs');\nstep('Own', () => {});",
            ),
            ("/work/shop/support/more.js", "step('From a folder beside <x>', (x) => {});"),
            (
                "/work/shop/node_modules/shared-steps/package.json",
                r#"{"name":"shared-steps","version":"1.2.0","main":"lib/index.js"}"#,
            ),
            ("/work/shop/node_modules/shared-steps/lib/index.js", "require('./shop');\nrequire('deep');"),
            (
                "/work/shop/node_modules/shared-steps/lib/shop.js",
                "step('Open the shop as <user>', async (user) => {});\nstep(['Close the shop', 'Shut the shop'], () => {});",
            ),
            // A package of a package, and one hoisted to the folder above the Gauge project.
            ("/work/shop/node_modules/shared-steps/node_modules/deep/package.json", r#"{"version":"0.1.0"}"#),
            (
                "/work/shop/node_modules/shared-steps/node_modules/deep/index.js",
                "gauge.step('Deep <a> and <b>', () => {});",
            ),
            (
                "/work/node_modules/@acme/pay/package.json",
                r#"{"name":"@acme/pay","version":"3.0.0","exports":{".":{"require":"./main.cjs"}}}"#,
            ),
            (
                "/work/node_modules/@acme/pay/steps.ts",
                "import { Step } from 'gauge-ts';\nexport class Pay {\n  @Step('Pay <amount> by card')\n  public async pay(amount: string) {}\n}",
            ),
            ("/work/shop/node_modules/unused/index.js", "step('Never loaded', () => {});"),
        ]);
        assert_eq!(
            found(&tree, "js", "/work/shop", &["/work/shop/tests/steps.js"]),
            [
                (
                    "/work/node_modules/@acme/pay/steps.ts".to_owned(),
                    "@acme/pay@3.0.0".to_owned(),
                    vec!["Pay <amount> by card".to_owned()]
                ),
                (
                    "/work/shop/node_modules/shared-steps/lib/shop.js".to_owned(),
                    "shared-steps@1.2.0".to_owned(),
                    vec!["Open the shop as <user>".to_owned(), "Close the shop".to_owned(), "Shut the shop".to_owned()]
                ),
                (
                    "/work/shop/node_modules/shared-steps/node_modules/deep/index.js".to_owned(),
                    "deep@0.1.0".to_owned(),
                    vec!["Deep <a> and <b>".to_owned()]
                ),
                ("/work/shop/support/more.js".to_owned(), String::new(), vec!["From a folder beside <x>".to_owned()]),
            ]
        );
    }

    #[test]
    fn python_imports_are_followed_into_the_project_and_its_virtual_environment() {
        let tree = Files::of(&[
            (
                "/work/shop/step_impl/steps.py",
                "from getgauge.python import step\nimport shared_steps\nfrom common.login import sign_in\nfrom . import local\n",
            ),
            ("/work/shop/step_impl/local.py", "@step('Own')\ndef own(): pass\n"),
            (
                "/work/shop/common/login.py",
                "from getgauge.python import step\n@step('Sign in as <user>')\ndef sign_in(user):\n    pass\n",
            ),
            ("/work/shop/.venv/pyvenv.cfg", "home = /usr/bin\nversion = 3.11.4\n"),
            (
                "/work/shop/.venv/lib/python3.11/site-packages/shared_steps/__init__.py",
                "from .shop import *\nfrom . import pay\n",
            ),
            (
                "/work/shop/.venv/lib/python3.11/site-packages/shared_steps/shop.py",
                "from getgauge.python import step\n\n@step(\"Open the shop as <user>\")\ndef open_shop(user):\n    pass\n\n@step([\"Close the shop\", \"Shut the shop\"])\ndef close():\n    pass\n",
            ),
            (
                "/work/shop/.venv/lib/python3.11/site-packages/shared_steps/pay.py",
                "from getgauge.python import step\n@step('Pay <amount> by card')\ndef pay(amount): pass\n",
            ),
            (
                "/work/shop/.venv/lib/python3.11/site-packages/other/__init__.py",
                "@step('Never imported')\ndef never(): pass\n",
            ),
        ]);
        let seeds = ["/work/shop/step_impl/steps.py", "/work/shop/step_impl/local.py"];
        assert_eq!(
            found(&tree, "python", "/work/shop", &seeds),
            [
                (
                    "/work/shop/.venv/lib/python3.11/site-packages/shared_steps/pay.py".to_owned(),
                    "shared_steps (site-packages)".to_owned(),
                    vec!["Pay <amount> by card".to_owned()]
                ),
                (
                    "/work/shop/.venv/lib/python3.11/site-packages/shared_steps/shop.py".to_owned(),
                    "shared_steps (site-packages)".to_owned(),
                    vec!["Open the shop as <user>".to_owned(), "Close the shop".to_owned(), "Shut the shop".to_owned()]
                ),
                ("/work/shop/common/login.py".to_owned(), "shop".to_owned(), vec!["Sign in as <user>".to_owned()]),
            ]
        );
    }

    #[test]
    fn ruby_requires_are_followed_into_the_project_and_its_gems() {
        let tree = Files::of(&[
            (
                "/work/shop/step_implementations/steps.rb",
                "require 'shared_steps'\nrequire_relative '../support/more'\nrequire 'path_steps'\nrequire 'json'\n",
            ),
            ("/work/shop/support/more.rb", "step 'From a folder beside <x>' do |x|\nend\n"),
            (
                "/work/shop/Gemfile.lock",
                "PATH\n  remote: ../gems/path_steps\n  specs:\n    path_steps (0.1.0)\n\nGEM\n  remote: https://rubygems.org/\n  specs:\n    shared_steps (1.2.0)\n      gauge-ruby (>= 0.5)\n\nPLATFORMS\n  ruby\n",
            ),
            (
                "/work/shop/vendor/bundle/ruby/3.3.0/gems/shared_steps-1.2.0/lib/shared_steps.rb",
                "require 'shared_steps/shop'\n",
            ),
            (
                "/work/shop/vendor/bundle/ruby/3.3.0/gems/shared_steps-1.2.0/lib/shared_steps/shop.rb",
                "step 'Open the shop as <user>' do |user|\nend\nstep 'Close the shop', 'Shut the shop' do\nend\n",
            ),
            ("/work/gems/path_steps/lib/path_steps.rb", "step 'Pay <amount> by card' do |amount|\nend\n"),
        ]);
        assert_eq!(
            found(&tree, "ruby", "/work/shop", &["/work/shop/step_implementations/steps.rb"]),
            [
                (
                    "/work/gems/path_steps/lib/path_steps.rb".to_owned(),
                    "path_steps-0.1.0".to_owned(),
                    vec!["Pay <amount> by card".to_owned()]
                ),
                ("/work/shop/support/more.rb".to_owned(), String::new(), vec!["From a folder beside <x>".to_owned()]),
                (
                    "/work/shop/vendor/bundle/ruby/3.3.0/gems/shared_steps-1.2.0/lib/shared_steps/shop.rb".to_owned(),
                    "shared_steps-1.2.0".to_owned(),
                    vec!["Open the shop as <user>".to_owned(), "Close the shop".to_owned(), "Shut the shop".to_owned()]
                ),
            ]
        );
    }

    #[test]
    fn go_packages_of_the_module_and_of_vendor_are_followed() {
        let tree = Files::of(&[
            ("/work/go.mod", "module example.com/shop\n\ngo 1.22\n"),
            (
                "/work/e2e/stepImpl/steps.go",
                "package stepImpl\n\nimport (\n\t_ \"example.com/shop/shared\"\n\t_ \"github.com/acme/steps\"\n)\n",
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

    #[test]
    fn a_file_that_did_not_change_is_not_read_again() {
        let tree = Files::of(&[
            ("/work/shop/tests/steps.js", "require('shared-steps');"),
            ("/work/shop/node_modules/shared-steps/package.json", r#"{"version":"1.0.0"}"#),
            ("/work/shop/node_modules/shared-steps/index.js", "require('./more');\nstep('One', () => {});"),
            ("/work/shop/node_modules/shared-steps/more.js", "step('Two', () => {});"),
        ]);
        let seeds = vec!["/work/shop/tests/steps.js".to_owned()];
        let own = |path: &str| seeds.iter().any(|s| s == path);
        let scope = Scope { ide_root: "/work", root: "/work/shop", runner: "js", seeds: &seeds, own: &own };
        let first = resolve(&tree, &scope, &[]);
        assert_eq!(first.len(), 2);
        tree.read.borrow_mut().clear();
        let second = resolve(&tree, &scope, &first);
        assert_eq!(second, first);
        let read = tree.read.borrow();
        assert!(!read.iter().any(|p| p.ends_with("index.js") || p.ends_with("more.js")), "{read:?}");
    }
}
