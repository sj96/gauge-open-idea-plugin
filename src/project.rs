//! Gauge projects among the IDE's projects, and what the plugin knows of their files: the steps
//! the specifications use, the concepts and the step implementations.
//!
//! Reading a project takes many host calls, and editor requests have to answer within
//! milliseconds. So the catalog of a project is filled a few files at a time ([`GaugeProject::pump`]),
//! kept in the plugin's storage between sessions, and checked against the files' size and
//! modification time when a new instance starts.

use crate::gauge::impls::{self, Lang};
use crate::gauge::parse::{self, Document, FileKind, NoFiles, Options, Resolved, Resolver, Severity};
use crate::gauge::text::LineIndex;
use crate::gauge::{props, scan, step};
use crate::libs::LibraryFile;
use crate::paths;
use openidea_plugin::{FilesChanged, Project, host};
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::rc::Rc;
use std::time::{Duration, Instant};

/// Files larger than this are not read for steps.
const MAX_FILE_BYTES: u64 = 2 << 20;
/// Most files of one kind a project is searched for.
/// How many files of a project are looked at.
const MAX_FILES: usize = 200_000;
/// How many files the IDE gives for one pattern at most. A project with more specifications
/// than this is listed in parts: see [`find_all`].
const FIND_LIMIT: u32 = 10_000;
/// How much one call of [`GaugeProject::pump`] reads at most: bytes of text, with each file
/// looked at counted as [`FILE_WORK`] bytes. Far below what the IDE lets a call compute.
const PUMP_WORK: u64 = 768 * 1024;
const FILE_WORK: u64 = 512;
/// Of how many specifications the scenarios are kept in memory (those read first: all of a
/// project of ordinary size). The scenarios of any other are read from its file when a view
/// shows them: a hundred thousand specifications have a million scenarios, which nothing
/// shows at once.
pub const DETAILED: usize = 3000;
/// The time a call must have left for a part of the cache to be written in it.
const FLUSH_ROOM: Duration = Duration::from_millis(100);
/// From this many files on, a first list of files may be a part of a much larger project.
const UNSURE_FILES: usize = 1000;
/// 200 MiB in pages of 64 KiB: see `memory_is_short`.
#[cfg(target_arch = "wasm32")]
const MEMORY_PAGES: usize = 200 * 16;
/// The catalog of a large project is kept in this many files of the plugin's own folder.
const SHARDS: u32 = 64;
/// How long a project is read without being asked: after that, what is left is read when
/// it is needed (a file or a folder is opened) or asked for (Refresh, Find Usages).
pub const READ_LIMIT: Duration = Duration::from_secs(300);
/// A call with this much time may ask the IDE for the list of files again.
const ROOMY: Duration = Duration::from_millis(280);
/// A catalog of more files than this is not kept between sessions: see `save`.
const STORED_FILES: usize = 1000;
/// How many lists of files in a row must be the same before the list is taken for whole.
const RELISTS: u32 = 6;
/// The same for a project of more than [`LARGE_LIST`] files, where a list is seconds of work.
const LARGE_RELISTS: u32 = 3;
const LARGE_LIST: usize = 10_000;
/// `manifest.json` files looked at when searching an IDE project for Gauge projects.
const MAX_MANIFESTS: u32 = 64;
const STORAGE_VERSION: u32 = 3;

/// What a file is to Gauge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Spec,
    Concept,
    Impl(Lang),
}

/// What `manifest.json` and the default environment say about a project.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Config {
    /// The language runner (`Language` of the manifest).
    pub runner: String,
    pub plugins: Vec<String>,
    /// Directory of the environments, relative to the project (`env`).
    pub env_dir: String,
    pub environments: Vec<String>,
    pub specs_dirs: Vec<String>,
    /// Empty: concepts are read from the whole project.
    pub concepts_dirs: Vec<String>,
    /// Without the dot, lower case.
    pub spec_extensions: Vec<String>,
    /// Empty: the project root.
    pub data_dir: String,
    /// Empty: implementations are looked for in the whole project.
    pub impl_dirs: Vec<String>,
    pub multiline_steps: bool,
    pub csv_delimiter: String,
    /// The properties of the default environment, in the order Gauge loads them.
    pub properties: Vec<props::Property>,
}

impl Config {
    /// The configuration of the Gauge project in directory `prefix` of `project`, or `None`
    /// when the directory has no Gauge manifest.
    pub fn load(project: &Project, prefix: &str) -> Option<Self> {
        let manifest = project.read_file(&paths::join(prefix, "manifest.json")).ok()?;
        let manifest: serde_json::Value = serde_json::from_str(&manifest).ok()?;
        let runner = manifest.get("Language")?.as_str()?.trim().to_owned();
        if runner.is_empty() {
            return None;
        }
        let plugins = manifest
            .get("Plugins")
            .and_then(|p| p.as_array())
            .map(|p| p.iter().filter_map(|v| v.as_str().map(str::to_owned)).collect())
            .unwrap_or_default();
        let env_dir = manifest
            .get("EnvironmentDir")
            .and_then(|v| v.as_str())
            .and_then(paths::clean)
            .filter(|dir| !dir.is_empty())
            .unwrap_or_else(|| "env".to_owned());

        let env_root = paths::join(prefix, &env_dir);
        let mut files = project.find_files(&format!("{env_root}/**/*.properties"), 500).unwrap_or_default();
        files.sort();
        let root = project.root().map(|r| paths::normalize(&r)).unwrap_or_default();
        let mut environments = BTreeSet::new();
        let mut properties = Vec::new();
        for file in &files {
            let file = paths::normalize(file);
            let Some(inside) = paths::relative(&root, &file).and_then(|rel| paths::relative(&env_root, rel)) else {
                continue;
            };
            let Some((environment, _)) = inside.split_once('/') else { continue };
            environments.insert(environment.to_owned());
            if environment == "default"
                && let Ok(text) = project.read_file(&file)
            {
                properties.extend(props::parse(&text));
            }
        }
        Some(Self::from_parts(runner, plugins, env_dir, environments.into_iter().collect(), properties))
    }

    fn from_parts(
        runner: String,
        plugins: Vec<String>,
        env_dir: String,
        environments: Vec<String>,
        properties: Vec<props::Property>,
    ) -> Self {
        let list = |key: &str| -> Vec<String> {
            let value = props::value(&properties, key).unwrap_or_default();
            let mut dirs: Vec<String> = value.split(',').filter_map(paths::clean).collect();
            dirs.retain(|dir| !value.trim().is_empty() && (!dir.is_empty() || value.split(',').count() == 1));
            dirs.dedup();
            dirs
        };
        let mut specs_dirs = list(props::SPECS_DIR);
        if specs_dirs.is_empty() {
            specs_dirs.push("specs".to_owned());
        }
        let mut spec_extensions: Vec<String> = props::value(&properties, props::SPEC_EXTENSIONS)
            .unwrap_or(".spec, .md")
            .split(',')
            .map(|e| e.trim().trim_start_matches('.').to_ascii_lowercase())
            .filter(|e| !e.is_empty())
            .collect();
        if spec_extensions.is_empty() {
            spec_extensions = vec!["spec".to_owned(), "md".to_owned()];
        }
        let data_dir = props::value(&properties, props::DATA_DIR).and_then(paths::clean).unwrap_or_default();
        let multiline_steps = props::value(&properties, props::MULTILINE_STEP).and_then(props::boolean) == Some(true);
        let csv_delimiter =
            props::value(&properties, "csv_delimiter").filter(|d| !d.is_empty()).unwrap_or(",").to_owned();
        // Where each runner reads step files when the project does not say (checked with the
        // real runners). Ruby's folder is not a setting; Java, Go and C# compile the project.
        let mut impl_dirs = list(props::STEP_IMPL_DIR);
        match runner.to_ascii_lowercase().as_str() {
            "ruby" => impl_dirs = vec!["step_implementations".to_owned()],
            "js" | "ts" if impl_dirs.is_empty() => impl_dirs = vec!["tests".to_owned()],
            "python" if impl_dirs.is_empty() => impl_dirs = vec!["step_impl".to_owned()],
            _ => {}
        }
        Self {
            concepts_dirs: list(props::CONCEPTS_DIR),
            impl_dirs,
            specs_dirs,
            spec_extensions,
            data_dir,
            multiline_steps,
            csv_delimiter,
            runner,
            plugins,
            env_dir,
            environments,
            properties,
        }
    }

    /// What the facts kept about the project's files depend on: when it changes they are read again.
    fn key(&self) -> String {
        format!(
            "{}|{}|{}|{}|{}|{}",
            self.runner,
            self.specs_dirs.join(","),
            self.concepts_dirs.join(","),
            self.spec_extensions.join(","),
            self.impl_dirs.join(","),
            self.multiline_steps
        )
    }

    pub fn options(&self) -> Options {
        Options { multiline_steps: self.multiline_steps }
    }

    /// What the file at `rel` (relative to the Gauge project) is, if anything.
    pub fn kind_of(&self, rel: &str) -> Option<Kind> {
        let extension = paths::extension(rel);
        let lower = extension.to_ascii_lowercase();
        if lower == "cpt" {
            return Some(Kind::Concept);
        }
        if lower == "spec" {
            return Some(Kind::Spec);
        }
        if self.spec_extensions.contains(&lower) {
            return self.specs_dirs.iter().any(|dir| paths::is_within(dir, rel)).then_some(Kind::Spec);
        }
        let lang = Lang::of_extension(extension)?;
        let runs = Lang::extensions_of_runner(&self.runner).contains(&extension);
        let placed = self.impl_dirs.is_empty() || self.impl_dirs.iter().any(|dir| paths::is_within(dir, rel));
        (runs && placed).then_some(Kind::Impl(lang))
    }

    /// Whether the concepts of the file at `rel` are part of the project.
    fn reads_concepts_of(&self, rel: &str) -> bool {
        self.concepts_dirs.is_empty()
            || self.concepts_dirs.iter().chain(&self.specs_dirs).any(|dir| paths::is_within(dir, rel))
    }
}

/// A hasher for the tables every file of a project goes through (the steps in use, the
/// texts kept once): the standard one is made to withstand chosen keys, at several times the
/// work, and reading a large project is mostly looking up the steps of its files.
#[derive(Default, Clone, Copy)]
pub struct Quick(u64);

impl std::hash::Hasher for Quick {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        let mut chunks = bytes.chunks_exact(8);
        for chunk in &mut chunks {
            self.write_u64(u64::from_le_bytes(chunk.try_into().expect("eight bytes")));
        }
        for byte in chunks.remainder() {
            self.write_u64(u64::from(*byte));
        }
    }

    fn write_u64(&mut self, word: u64) {
        self.0 = (self.0.rotate_left(5) ^ word).wrapping_mul(0x517c_c1b7_2722_0a95);
    }

    fn write_usize(&mut self, word: usize) {
        self.write_u64(word as u64);
    }
}

type QuickMap<K, V> = HashMap<K, V, std::hash::BuildHasherDefault<Quick>>;

/// A step a file uses: its value and how it reads with named parameters.
///
/// The same step is used by thousands of specifications of a large project: every use is one
/// pointer to a text kept once (a hundred thousand specifications would not fit in the
/// memory the IDE gives a plugin otherwise).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Used(std::sync::Arc<UsedText>);

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct UsedText {
    pub value: String,
    pub text: String,
}

/// The texts in use, and at how many of them the ones no file uses any more are let go.
#[derive(Default)]
struct Texts {
    exact: std::collections::HashSet<std::sync::Arc<UsedText>>,
    by_value: QuickMap<String, Used>,
    limit: usize,
}

thread_local! {
    static USED: RefCell<Texts> = RefCell::default();
}

impl Used {
    /// A use with exactly this text: the steps of a concept are shown as they are written.
    pub fn new(value: String, text: String) -> Self {
        let text = UsedText { value, text };
        USED.with_borrow_mut(|known| {
            if let Some(same) = known.exact.get(&text) {
                return Used(same.clone());
            }
            known.tidy();
            let new = std::sync::Arc::new(text);
            known.exact.insert(new.clone());
            Used(new)
        })
    }

    /// A use of the step with this value, written as the first file seen wrote it: of the
    /// uses in specifications only one example is ever shown, and their parameters differ
    /// from use to use.
    pub fn of_value(value: String, text: impl FnOnce() -> String) -> Self {
        USED.with_borrow_mut(|known| {
            if let Some(same) = known.by_value.get(&value) {
                return same.clone();
            }
            known.tidy();
            let new = Used(std::sync::Arc::new(UsedText { value: value.clone(), text: text() }));
            known.by_value.insert(value, new.clone());
            new
        })
    }
}

impl Texts {
    fn tidy(&mut self) {
        let count = self.exact.len() + self.by_value.len();
        if count >= self.limit.max(50_000) {
            self.exact.retain(|one| std::sync::Arc::strong_count(one) > 1);
            self.by_value.retain(|_, one| std::sync::Arc::strong_count(&one.0) > 1);
            self.limit = 2 * (self.exact.len() + self.by_value.len());
        }
    }
}

impl std::ops::Deref for Used {
    type Target = UsedText;
    fn deref(&self) -> &UsedText {
        &self.0
    }
}

/// The steps of the part of the cache being written or read: a file of the cache names each
/// step once and its specifications say which by number. (Written out for each use, the
/// cache of a project was twice the size of its specifications.)
#[derive(Default)]
struct Pool {
    numbers: HashMap<*const UsedText, u32>,
    steps: Vec<Used>,
}

thread_local! {
    static POOL: RefCell<Option<Pool>> = const { RefCell::new(None) };
}

impl Serialize for Used {
    fn serialize<S: serde::Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        let number = POOL.with_borrow_mut(|pool| {
            let pool = pool.as_mut()?;
            let next = pool.steps.len() as u32;
            let number = *pool.numbers.entry(std::sync::Arc::as_ptr(&self.0)).or_insert(next);
            if number == next {
                pool.steps.push(self.clone());
            }
            Some(number)
        });
        match number {
            Some(number) => to.serialize_u32(number),
            None => self.0.serialize(to),
        }
    }
}

impl<'de> Deserialize<'de> for Used {
    fn deserialize<D: serde::Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        struct Either;
        impl<'de> serde::de::Visitor<'de> for Either {
            type Value = Used;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("a step or its number")
            }
            fn visit_u64<E: serde::de::Error>(self, number: u64) -> Result<Used, E> {
                let found = POOL.with_borrow(|pool| pool.as_ref()?.steps.get(number as usize).cloned());
                found.ok_or_else(|| E::custom("no step of this number"))
            }
            fn visit_map<A: serde::de::MapAccess<'de>>(self, map: A) -> Result<Used, A::Error> {
                let text = UsedText::deserialize(serde::de::value::MapAccessDeserializer::new(map))?;
                Ok(Used::new(text.value, text.text))
            }
        }
        from.deserialize_any(Either)
    }
}

/// A tag, kept once however many specifications have it.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Tag(std::sync::Arc<str>);

impl Tag {
    pub fn new(name: &str) -> Self {
        Tag(name.into())
    }
}

impl std::ops::Deref for Tag {
    type Target = str;
    fn deref(&self) -> &str {
        &self.0
    }
}

impl std::borrow::Borrow<str> for Tag {
    fn borrow(&self) -> &str {
        &self.0
    }
}

impl Serialize for Tag {
    fn serialize<S: serde::Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        to.serialize_str(&self.0)
    }
}

impl<'de> Deserialize<'de> for Tag {
    fn deserialize<D: serde::Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        String::deserialize(from).map(|name| Tag(name.into()))
    }
}

mod shared {
    //! A value behind an `Rc`, written and read as the value.
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    use std::rc::Rc;

    pub fn serialize<T: Serialize, S: Serializer>(value: &Option<Rc<T>>, to: S) -> Result<S::Ok, S::Error> {
        value.as_deref().serialize(to)
    }

    pub fn deserialize<'de, T: Deserialize<'de>, D: Deserializer<'de>>(from: D) -> Result<Option<Rc<T>>, D::Error> {
        Ok(Option::<T>::deserialize(from)?.map(Rc::new))
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScenarioFact {
    pub heading: String,
    /// 0-based.
    pub line: u32,
    pub tags: Vec<String>,
}

/// What the catalog keeps of every specification: what the checks, the counts and the
/// completion of the whole project are made of. A hundred thousand of them are in memory.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpecFacts {
    pub heading: String,
    pub line: u32,
    /// The tags of the specification and of its scenarios, each once.
    pub tags: Vec<Tag>,
    /// How many scenarios it has.
    pub count: u32,
    /// Always empty. The steps a specification uses are not part of the catalog: a project
    /// is opened without reading them, and the steps of a file are looked up among the
    /// implementations and concepts when the file is opened. Who uses a step is asked of
    /// the IDE's search when that is wanted (Find Usages).
    pub steps: Vec<Used>,
    /// Its scenarios, for the specifications a view shows: kept for the first [`DETAILED`]
    /// that are read and for those an editor has open, read from the file for any other.
    #[serde(default, skip_serializing_if = "Option::is_none", with = "shared")]
    pub detail: Option<Rc<SpecDetail>>,
}

/// The scenarios of a specification, with what a view shows of each.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpecDetail {
    /// The specification's own tags.
    pub tags: Vec<String>,
    pub scenarios: Vec<ScenarioFact>,
    /// Parse errors: Gauge does not run such a specification.
    pub errors: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConceptFact {
    pub value: String,
    pub text: String,
    pub params: Vec<String>,
    pub line: u32,
    /// UTF-16 columns of the heading text.
    pub start: u32,
    pub end: u32,
    pub steps: Vec<Used>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImplFact {
    pub value: String,
    pub text: String,
    pub params: Vec<String>,
    pub name: Option<String>,
    pub line: u32,
    /// UTF-16 columns of the step text in the source.
    pub start: u32,
    pub end: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Facts {
    Spec(SpecFacts),
    Concepts(Vec<ConceptFact>),
    Impls(Vec<ImplFact>),
}

impl Facts {
    /// Gives back the room that reading the facts from a file of the cache left unused: a
    /// list read item by item is up to twice as large as what it holds.
    fn shrink(&mut self) {
        let Facts::Spec(spec) = self else { return };
        spec.heading.shrink_to_fit();
        spec.tags.shrink_to_fit();
        spec.steps.shrink_to_fit();
    }

    fn is_detailed(&self) -> bool {
        matches!(self, Facts::Spec(spec) if spec.detail.is_some())
    }
}

/// The step with named parameters, the way an implementation would declare it.
pub fn signature(step: &parse::Step) -> String {
    let mut text = step.text.signature();
    if step.tables > 0 {
        text.push_str(" <table>");
    }
    text
}

fn used(steps: &[&parse::Step], exact: bool) -> Vec<Used> {
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for step in steps {
        if !step.is_valid() {
            continue;
        }
        let value = step.value();
        if !value.is_empty() && seen.insert(value.clone()) {
            out.push(if exact { Used::new(value, signature(step)) } else { Used::of_value(value, || signature(step)) });
        }
    }
    out.shrink_to_fit();
    out
}

/// Whether the plugin is close to the memory the IDE gives it (256 MiB; a plugin that asks
/// for more is stopped). No more of a project is taken in then: what is known stays usable.
fn memory_is_short() -> bool {
    #[cfg(target_arch = "wasm32")]
    {
        core::arch::wasm32::memory_size(0) > MEMORY_PAGES
    }
    #[cfg(all(not(target_arch = "wasm32"), test))]
    {
        MEMORY_SHORT.get()
    }
    #[cfg(all(not(target_arch = "wasm32"), not(test)))]
    {
        false
    }
}

#[cfg(test)]
thread_local! {
    /// In a test: how often the text of an editor was read for the catalog.
    pub static NOTES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// In a test: the plugin is close to its memory limit.
    static MEMORY_SHORT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// What the catalog keeps about a file with this text.
pub fn facts(kind: Kind, text: &str, options: Options) -> Facts {
    match kind {
        Kind::Spec => Facts::Spec(spec_facts(&Document::parse(FileKind::Spec, text, options, &NoFiles))),
        Kind::Concept => {
            Facts::Concepts(concept_facts(&Document::parse(FileKind::Concept, text, options, &NoFiles), text))
        }
        Kind::Impl(lang) => Facts::Impls(impl_facts(lang, text)),
    }
}

pub fn spec_facts(doc: &Document) -> SpecFacts {
    let detail = spec_detail(doc);
    let own = detail.tags.iter();
    let mut seen = std::collections::HashSet::new();
    let all = own.chain(detail.scenarios.iter().flat_map(|s| &s.tags)).filter(|tag| seen.insert(tag.as_str()));
    let tags = all.map(|tag| Tag::new(tag)).collect();
    SpecFacts {
        heading: doc.spec.heading.as_ref().map(|h| h.text.clone()).unwrap_or_default(),
        line: doc.spec.heading.as_ref().map_or(0, |h| h.line as u32),
        tags,
        count: detail.scenarios.len() as u32,
        // The steps of a specification are not kept: see [`SpecFacts::steps`].
        steps: Vec::new(),
        detail: Some(Rc::new(detail)),
    }
}

pub fn spec_detail(doc: &Document) -> SpecDetail {
    let names = |tags: &[parse::Tag]| tags.iter().map(|t| t.name.clone()).collect::<Vec<_>>();
    SpecDetail {
        tags: names(&doc.spec.tags),
        scenarios: doc
            .spec
            .scenarios
            .iter()
            .map(|s| ScenarioFact {
                heading: s.heading.text.clone(),
                line: s.heading.line as u32,
                tags: names(&s.tags),
            })
            .collect(),
        errors: doc.issues.iter().filter(|i| i.severity == Severity::Error).count() as u32,
    }
}

/// The facts of a specification without its scenarios, the way a large project is read: by
/// the line where the file is a plain one, by the parser otherwise. See [`scan`].
pub fn light_facts(text: &str, options: Options) -> SpecFacts {
    scanned(text, options).unwrap_or_else(|| {
        let mut facts = spec_facts(&Document::parse(FileKind::Spec, text, options, &NoFiles));
        facts.detail = None;
        facts
    })
}

fn scanned(text: &str, options: Options) -> Option<SpecFacts> {
    let light = scan::spec(text, options)?;
    // (A file has a handful of tags, most often.)
    let mut tags: Vec<Tag> = Vec::with_capacity(light.tags.len());
    for tag in &light.tags {
        if !tags.iter().any(|known| &**known == *tag) {
            tags.push(Tag::new(tag));
        }
    }
    tags.shrink_to_fit();
    Some(SpecFacts {
        heading: light.heading.to_owned(),
        line: light.line,
        tags,
        count: light.scenarios,
        steps: Vec::new(),
        detail: None,
    })
}

pub fn concept_facts(doc: &Document, text: &str) -> Vec<ConceptFact> {
    let index = LineIndex::new(text);
    let valid = doc.concepts.iter().filter(|c| c.is_valid());
    valid
        .map(|concept| {
            let range = index.range(concept.heading.span.clone());
            ConceptFact {
                value: concept.text.value.clone(),
                text: concept.text.signature(),
                params: concept.params().map(str::to_owned).collect(),
                line: concept.heading.line as u32,
                start: range.start.character,
                end: range.end.character,
                steps: used(&concept.steps.iter().collect::<Vec<_>>(), true),
            }
        })
        .collect()
}

pub fn impl_facts(lang: Lang, text: &str) -> Vec<ImplFact> {
    let found = impls::scan(lang, text);
    if found.is_empty() {
        return Vec::new();
    }
    let index = LineIndex::new(text);
    let mut out = Vec::new();
    for binding in found {
        for literal in &binding.texts {
            let parsed = step::parse(&literal.text);
            if parsed.error.is_some() || parsed.value.is_empty() {
                continue;
            }
            let range = index.range(literal.span.clone());
            out.push(ImplFact {
                value: parsed.value.clone(),
                text: literal.text.trim().to_owned(),
                params: parsed.params().map(|p| p.value.clone()).collect(),
                name: binding.name.clone(),
                line: range.start.line,
                start: range.start.character,
                // A literal over several lines: only its first line is marked.
                end: if range.end.line == range.start.line { range.end.character } else { range.start.character },
            });
        }
    }
    out
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Entry {
    size: u64,
    modified: Option<u64>,
    facts: Facts,
}

#[derive(Serialize, Deserialize)]
struct Stored {
    version: u32,
    key: String,
    files: BTreeMap<String, Entry>,
}

/// Where a step is defined.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Definition {
    /// Relative to the Gauge project.
    pub file: String,
    pub line: u32,
    pub start: u32,
    pub end: u32,
    /// The step with named parameters.
    pub text: String,
    pub params: Vec<String>,
    pub concept: bool,
    /// The method or function of an implementation.
    pub name: Option<String>,
    /// Gauge's runner has the step, the sources of the project do not: it is implemented in a
    /// library (a dependency). `file` is its source when that was found (relative to the
    /// Gauge project, or absolute when it is elsewhere in the IDE's project), else empty.
    pub library: bool,
    /// The jar of a step of a library, when the step was read from it.
    pub origin: String,
}

/// A method of a jar that implements steps, with where its source is.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LibraryMethod {
    pub method: crate::jar::Method,
    /// The source file: relative to the Gauge project, absolute when elsewhere, empty when
    /// there is none.
    pub file: String,
    /// The line (0-based) of each of `method.texts` in `file`.
    pub lines: Vec<u32>,
}

/// A jar on the class path of the runner, and the steps read from it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct JarFacts {
    pub name: String,
    pub size: u64,
    pub modified: Option<u64>,
    /// Its Maven artifact id.
    pub artifact: String,
    pub methods: Vec<LibraryMethod>,
    /// Its sources were asked for (they are fetched once).
    pub sought: bool,
}

/// What Gauge's runner said of the project, kept between sessions.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunnerFacts {
    /// Steps the runner has that the sources of the project do not show.
    pub library: Vec<Used>,
    /// The class path the plugin prepared for the runner (a Maven project).
    pub classpath: Option<String>,
    /// The jars of the class path, with the steps they implement.
    #[serde(default)]
    pub jars: Vec<JarFacts>,
    /// The files the runner said it reads for steps (absolute).
    #[serde(default)]
    pub files: Vec<String>,
}

/// The lookups made from the files' facts.
#[derive(Default)]
struct Index {
    /// Step value → its definitions (concepts first).
    defined: HashMap<String, Vec<Definition>>,
    /// Step value → how one of the files that use it writes it.
    used: BTreeMap<String, String>,
    /// Step value → how many concept files use it.
    files: HashMap<String, u32>,
}

/// One Gauge project: a directory with a `manifest.json`.
pub struct GaugeProject {
    /// Root of the IDE project the Gauge project is in.
    pub ide_root: String,
    /// Directory of the Gauge project in it (`""`: the same directory).
    pub prefix: String,
    pub config: Config,
    files: BTreeMap<String, Entry>,
    /// Files still to look at.
    queue: Vec<String>,
    listed: bool,
    complete: bool,
    /// The facts differ from what storage holds.
    modified: bool,
    /// Text read and files looked at so far, in bytes: see [`PUMP_WORK`].
    work: u64,
    /// When the files are listed again, and how many lists in a row did not grow.
    /// What the specifications use, kept up as they come and go: see [`Tally`].
    tally: Tally,
    /// The files of the cache that differ from the catalog, one bit each: see [`SHARDS`].
    dirty: u64,
    /// The files of the cache that are not taken in yet.
    loading: Vec<u32>,
    /// Since when the project is read: see [`READ_LIMIT`].
    since: Option<Instant>,
    /// The project is larger than the plugin's memory: see `memory_is_short`.
    full: bool,
    /// The file and the text the editor last showed: see `note_text`.
    noted: Option<(String, (u64, usize))>,
    /// How many specifications have their scenarios in the catalog: see [`DETAILED`].
    detailed: usize,
    /// The scenarios read from the files for a view: see [`GaugeProject::detail`].
    details: RefCell<HashMap<String, Rc<SpecDetail>>>,
    relist: Option<(Instant, u32)>,
    /// The list of files being asked for, part by part.
    listing: Option<Listing>,
    growing: bool,
    listed_count: usize,
    index: RefCell<Option<Index>>,
    /// Column names of CSV data files, with the size and time they were read at.
    csv: HashMap<String, (u64, Option<u64>, Result<Vec<String>, String>)>,
    /// The project generation the files were last listed at, when no file events arrive.
    generation: u64,
    checked: Option<Instant>,
    runner: RunnerFacts,
    libraries: Vec<LibraryFile>,
    /// What the step files load was read in this session: until then a step that is not in
    /// the step folders may be one of a package.
    pub libraries_asked: bool,
    /// The runner answered (or could not) since the plugin started: until then a step that is
    /// not in the sources may still be one of a library.
    pub runner_asked: bool,
}

impl GaugeProject {
    fn new(ide_root: &str, prefix: &str, config: Config) -> Self {
        let mut project = Self {
            ide_root: ide_root.to_owned(),
            prefix: prefix.to_owned(),
            config,
            files: BTreeMap::new(),
            queue: Vec::new(),
            listed: false,
            complete: false,
            modified: false,
            work: 0,
            tally: Tally::default(),
            dirty: 0,
            loading: Vec::new(),
            since: None,
            full: false,
            noted: None,
            detailed: 0,
            details: RefCell::default(),
            relist: None,
            listing: None,
            growing: false,
            listed_count: usize::MAX,
            index: RefCell::new(None),
            csv: HashMap::new(),
            generation: 0,
            checked: None,
            runner: RunnerFacts::default(),
            libraries: Vec::new(),
            libraries_asked: false,
            runner_asked: false,
        };
        project.restore();
        project
    }

    /// Absolute path of the Gauge project.
    pub fn root(&self) -> String {
        paths::join(&self.ide_root, &self.prefix)
    }

    /// Absolute path of a file given relative to the Gauge project.
    pub fn absolute(&self, rel: &str) -> String {
        paths::join(&self.root(), rel)
    }

    /// `path` (absolute) relative to the Gauge project, when it is inside it.
    pub fn relative<'a>(&self, path: &'a str) -> Option<&'a str> {
        paths::relative(&self.prefix, paths::relative(&self.ide_root, path)?)
    }

    /// The path the host's project calls take for a file of the Gauge project.
    pub fn host_path(&self, rel: &str) -> String {
        paths::join(&self.prefix, rel)
    }

    /// Every file has been looked at least once, so a step that is not in the catalog is not
    /// defined anywhere.
    pub fn is_complete(&self) -> bool {
        self.complete
    }

    /// Nothing is left to read: the catalog is as current as the plugin can make it.
    pub fn is_settled(&self) -> bool {
        self.listed && self.queue.is_empty()
    }

    fn storage_key(&self) -> String {
        format!("catalog:{}", self.root())
    }

    fn runner_key(&self) -> String {
        format!("runner:{}", self.root())
    }

    /// The step files of the project (absolute paths).
    pub fn impl_files(&self) -> Vec<String> {
        let own = |rel: &&String| matches!(self.config.kind_of(rel), Some(Kind::Impl(_)));
        self.files.keys().filter(own).map(|rel| self.absolute(rel)).collect()
    }

    /// The files outside the step folders that the step files load, with their steps.
    pub fn libraries(&self) -> &[LibraryFile] {
        &self.libraries
    }

    /// Takes what the step files load; returns whether it differs from what was known.
    pub fn set_libraries(&mut self, libraries: Vec<LibraryFile>) -> bool {
        self.libraries_asked = true;
        if libraries == self.libraries {
            return false;
        }
        self.libraries = libraries;
        if let Ok(json) = serde_json::to_string(&self.libraries) {
            let _ = host::storage::set(&self.libraries_key(), &json);
        }
        self.index.replace(None);
        true
    }

    fn libraries_key(&self) -> String {
        format!("libraries:{}", self.root())
    }

    /// What the runner said the last time it was asked.
    pub fn runner(&self) -> &RunnerFacts {
        &self.runner
    }

    /// Takes what the runner said; returns whether it differs from what was known.
    pub fn set_runner(&mut self, facts: RunnerFacts) -> bool {
        self.runner_asked = true;
        if facts == self.runner {
            return false;
        }
        self.runner = facts;
        if let Ok(json) = serde_json::to_string(&self.runner) {
            let _ = host::storage::set(&self.runner_key(), &json);
        }
        self.index.replace(None);
        true
    }

    fn restore(&mut self) {
        if let Ok(Some(stored)) = host::storage::get(&self.runner_key()) {
            self.runner = serde_json::from_str(&stored).unwrap_or_default();
        }
        if let Ok(Some(stored)) = host::storage::get(&self.libraries_key()) {
            self.libraries = serde_json::from_str(&stored).unwrap_or_default();
        }
        let stored = host::storage::get(&self.storage_key()).ok().flatten();
        let Some(stored) = stored.and_then(|s| serde_json::from_str::<Stored>(&s).ok()) else {
            // A large project is kept in files: they are taken in piece by piece, see `pump`.
            let meta = self.cache_file("meta").and_then(|file| host::fs::read_file(&file).ok());
            if meta.is_some_and(|meta| meta == self.cache_meta()) {
                self.loading = (0..SHARDS).rev().collect();
            }
            return;
        };
        if stored.version == STORAGE_VERSION && stored.key == self.config.key() {
            self.files = stored.files;
            self.tally = Tally::default();
            self.detailed = 0;
            for entry in self.files.values_mut() {
                self.tally.adopt(&mut entry.facts);
                self.tally.count(&entry.facts, true);
                self.detailed += usize::from(entry.facts.is_detailed());
            }
            self.complete = true;
        }
    }

    fn save(&mut self) {
        // The IDE keeps 64 KiB for one value: the catalog of a large project does not fit,
        // and writing it out would take memory the plugin has no room for.
        if self.files.len() > STORED_FILES {
            // Kept in files instead: see `flush`.
            self.modified = false;
            return;
        }
        self.dirty = 0;
        let stored =
            Stored { version: STORAGE_VERSION, key: self.config.key(), files: std::mem::take(&mut self.files) };
        if let Ok(json) = serde_json::to_string(&stored) {
            let _ = host::storage::set(&self.storage_key(), &json);
        }
        self.files = stored.files;
        self.modified = false;
    }

    /// The file of the plugin's own folder that keeps part `name` of the catalog.
    fn cache_file(&self, name: &str) -> Option<String> {
        let dir = host::fs::plugin_dir().ok()?;
        Some(format!("{}/catalog-{:016x}-{name}.json", dir.trim_end_matches('/'), hash(&self.root())))
    }

    /// What tells that the files of the cache are of this project as it is configured.
    fn cache_meta(&self) -> String {
        format!("{STORAGE_VERSION}\n{}", self.config.key())
    }

    /// Takes in one file of the cache. What it says of a file holds until the file is
    /// looked at: one that changed since is read again, one that is gone leaves.
    fn load_shard(&mut self, shard: u32) {
        let Some(file) = self.cache_file(&format!("{shard:02}")) else { return };
        let Ok(text) = host::fs::read_file(&file) else { return };
        self.work += text.len() as u64;
        // The steps of the part first, each once; then the files, which name them by number.
        let Some((steps, files)) = text.split_once('\n') else { return };
        let Ok(steps) = serde_json::from_str::<Vec<Used>>(steps) else { return };
        POOL.set(Some(Pool { numbers: HashMap::new(), steps }));
        let entries = serde_json::from_str::<BTreeMap<String, Entry>>(files);
        POOL.set(None);
        let Ok(entries) = entries else { return };
        for (rel, mut entry) in entries {
            if self.config.kind_of(&rel).is_some() && !self.files.contains_key(&rel) {
                entry.facts.shrink();
                self.tally.adopt(&mut entry.facts);
                self.tally.count(&entry.facts, true);
                self.detailed += usize::from(entry.facts.is_detailed());
                self.files.insert(rel, entry);
            }
        }
        self.index.replace(None);
    }

    /// Writes the parts of the catalog that changed to the cache, one at least and more
    /// while there is time. A large project is read once: the next session starts from here.
    fn flush(&mut self, deadline: Instant) {
        if self.dirty == 0 || self.files.len() <= STORED_FILES {
            return;
        }
        // Not in a question of the editor: a part of a large catalog takes longer to write
        // than the IDE waits for an answer, and every edit changes one.
        if deadline.saturating_duration_since(Instant::now()) < FLUSH_ROOM {
            return;
        }
        let Some(meta) = self.cache_file("meta") else { return };
        if host::fs::write_file(&meta, &self.cache_meta()).is_err() {
            self.dirty = 0;
            return;
        }
        let begun = self.work;
        loop {
            let shard = self.dirty.trailing_zeros();
            // Going through the catalog for the part is work as well.
            self.work += self.files.len() as u64 * 16;
            let part: BTreeMap<&String, &Entry> = self.files.iter().filter(|(rel, _)| shard_of(rel) == shard).collect();
            POOL.set(Some(Pool::default()));
            let files = serde_json::to_string(&part);
            let steps = POOL.take().map(|pool| pool.steps).unwrap_or_default();
            if let (Some(file), Ok(files), Ok(steps)) =
                (self.cache_file(&format!("{shard:02}")), files, serde_json::to_string(&steps))
            {
                self.work += (steps.len() + files.len()) as u64;
                let _ = host::fs::write_file(&file, &format!("{steps}\n{files}"));
            }
            self.dirty &= !(1 << shard);
            if self.dirty == 0 || Instant::now() >= deadline || self.work - begun >= PUMP_WORK {
                break;
            }
        }
    }

    /// Whether the time to read the project by itself is over with files left: see
    /// [`READ_LIMIT`].
    pub fn is_paused(&self) -> bool {
        self.full
            || !(self.listed && self.queue.is_empty()) && self.since.is_some_and(|since| since.elapsed() >= READ_LIMIT)
    }

    /// Whether the project does not fit in the memory the IDE gives a plugin.
    pub fn is_full(&self) -> bool {
        self.full
    }

    /// Reads on for another [`READ_LIMIT`]: the user asked for the whole project.
    pub fn resume(&mut self) {
        self.since = Some(Instant::now());
    }

    /// Reads the files of a folder that are not read yet before the others, until `deadline`.
    pub fn read_folder(&mut self, project: &Project, dir: &str, deadline: Instant) {
        let (inside, others): (Vec<String>, Vec<String>) =
            std::mem::take(&mut self.queue).into_iter().partition(|rel| paths::is_within(dir, rel));
        self.queue = others;
        for rel in inside {
            if Instant::now() >= deadline {
                self.queue.push(rel);
            } else {
                self.refresh(project, &rel, false);
            }
        }
        // What was left goes back where it was read from: the definitions before the rest.
        let config = &self.config;
        self.queue.sort_by_key(|rel| config.kind_of(rel) != Some(Kind::Spec));
    }

    /// Forgets everything and reads the project again.
    pub fn reset(&mut self) {
        self.files.clear();
        self.detailed = 0;
        self.details.borrow_mut().clear();
        self.loading.clear();
        self.dirty = 0;
        self.since = None;
        self.tally = Tally::default();
        self.queue.clear();
        self.csv.clear();
        self.listed = false;
        self.listing = None;
        self.complete = false;
        self.modified = true;
        self.index.replace(None);
    }

    /// Replaces the configuration; a change that moves or reinterprets files reads them again.
    pub fn configure(&mut self, config: Config) {
        let reread = config.key() != self.config.key();
        self.config = config;
        self.csv.clear();
        if reread {
            self.reset();
        }
    }

    /// Looks at the project again for files that changed without the plugin being told.
    pub fn recheck(&mut self) {
        self.since = None;
        self.listed = false;
    }

    /// Reads files until `deadline` (always at least one step, so the catalog fills even when
    /// every call is short of time). Returns whether nothing is left to read.
    pub fn pump(&mut self, project: &Project, deadline: Instant) -> bool {
        // The IDE lists files from its own index, which it fills for a while after a project
        // is opened (minutes for tens of thousands of files) and gives as far as it is: the
        // files are listed again, at longer and longer gaps, until two lists are the same.
        // Listing a large project again is too much for a call that has to answer the editor
        // at once (the IDE stops a plugin that takes half a second there): it waits for a
        // call with time, see [`Self::wants_time`].
        // What the last session knew is there first.
        // (As much of it as one call may do: see below, where the files are read.)
        if !self.full && (!self.loading.is_empty() || !self.queue.is_empty()) && memory_is_short() {
            self.full = true;
            self.loading.clear();
            self.relist = None;
        }
        if self.full {
            return false;
        }
        let begun = self.work;
        while let Some(shard) = self.loading.pop() {
            self.load_shard(shard);
            if self.loading.is_empty() {
                self.complete = true;
            } else if Instant::now() >= deadline || self.work - begun >= PUMP_WORK {
                return false;
            }
        }
        // Read by itself for a limited time only: the rest waits until it is needed.
        if self.is_paused() {
            self.relist = None;
            self.flush(deadline);
            return false;
        }
        if self.since.is_some_and(|since| since.elapsed() >= READ_LIMIT) {
            self.relist = None;
        }
        // The same goes for a small one: while the IDE fills its index, its answer to "which
        // files" can take seconds, and what the plugin has seen so far does not tell how
        // large the project is.
        let roomy = deadline.saturating_duration_since(Instant::now()) >= ROOMY;
        if self.relist_is_due() && roomy {
            self.listed = false;
            self.growing = true;
        }
        if !self.listed {
            if self.growing && !roomy {
                return self.queue.is_empty();
            }
            if self.listing.is_none() {
                self.begin_list(project);
            }
            while !self.list_step(project) {
                if Instant::now() >= deadline {
                    return false;
                }
            }
            if Instant::now() >= deadline {
                return self.finish(deadline);
            }
        }
        // The IDE gives a call a budget of processor work as well as of time, and counts it in
        // instructions, not in seconds: on a fast machine, or when most files come from the
        // file cache, a second of reading is more work than a call may do, and the IDE stops
        // the plugin ("exceeded its CPU budget"). So a call also stops after a fixed amount of
        // text, whatever the clock says; the caller goes on with the next call.
        let start = self.work;
        while let Some(rel) = self.queue.pop() {
            self.refresh(project, &rel, false);
            if Instant::now() >= deadline || self.work - start >= PUMP_WORK {
                break;
            }
        }
        self.finish(deadline)
    }

    fn relist_is_due(&self) -> bool {
        self.listed && self.queue.is_empty() && self.relist.is_some_and(|(at, _)| Instant::now() >= at)
    }

    /// Whether a large project is to be listed again, which only a call with time does.
    pub fn wants_time(&self) -> bool {
        self.relist_is_due() || (!self.listed && self.growing)
    }

    fn finish(&mut self, deadline: Instant) -> bool {
        if !self.queue.is_empty() {
            return false;
        }
        self.complete = true;
        if self.modified {
            self.save();
        }
        self.flush(deadline);
        true
    }

    /// Starts finding the files to look at: where, and with which extension.
    fn begin_list(&mut self, project: &Project) {
        self.since.get_or_insert_with(Instant::now);
        self.generation = project.generation().unwrap_or(0);
        let base = if self.prefix.is_empty() { String::new() } else { format!("{}/", self.prefix) };
        let mut places = vec![(base.clone(), "spec".to_owned()), (base.clone(), "cpt".to_owned())];
        for extension in self.config.spec_extensions.iter().filter(|e| *e != "spec") {
            for dir in &self.config.specs_dirs {
                let dir = if dir.is_empty() { String::new() } else { format!("{dir}/") };
                places.push((format!("{base}{dir}"), extension.clone()));
            }
        }
        for extension in Lang::extensions_of_runner(&self.config.runner) {
            if self.config.impl_dirs.is_empty() {
                places.push((base.clone(), (*extension).to_owned()));
            }
            for dir in &self.config.impl_dirs {
                let dir = if dir.is_empty() { String::new() } else { format!("{dir}/") };
                places.push((format!("{base}{dir}"), (*extension).to_owned()));
            }
        }
        let work =
            places.into_iter().rev().map(|(dir, extension)| (dir, extension, Ask::Start(String::new()))).collect();
        self.listing = Some(Listing { work, found: BTreeSet::new() });
    }

    /// Asks the IDE for one more part of the list. A project of a hundred thousand files is
    /// listed with dozens of questions, each of which the IDE answers in its own time: one
    /// call asks as many as its time allows. Returns whether the list is whole.
    fn list_step(&mut self, project: &Project) -> bool {
        let Some(mut listing) = self.listing.take() else { return true };
        let Some((dir, extension, ask)) = listing.work.pop() else {
            self.end_list(listing.found);
            return true;
        };
        // Without access to the project nothing can be listed: the catalog stays empty.
        let find = |glob: &str| project.find_files(glob, FIND_LIMIT).unwrap_or_default();
        let (found, more) = find_part(&find, (&dir, &extension, FIND_LIMIT as usize), &ask);
        for path in found {
            let path = paths::normalize(&path);
            if listing.found.len() < MAX_FILES
                && let Some(rel) = self.relative(&path)
                && self.config.kind_of(rel).is_some()
            {
                listing.found.insert(rel.to_owned());
            }
        }
        listing.work.extend(more.into_iter().map(|ask| (dir.clone(), extension.clone(), ask)));
        if listing.work.is_empty() {
            self.end_list(listing.found);
            return true;
        }
        self.listing = Some(listing);
        false
    }

    /// Takes the list: files that are gone leave the catalog, the others are looked at.
    fn end_list(&mut self, listed: BTreeSet<String>) {
        self.listed = true;
        // Both are in order: one pass tells what is gone and what is new.
        let mut gone = Vec::new();
        let mut new = Vec::new();
        {
            let mut known = self.files.keys().peekable();
            for rel in &listed {
                while known.peek().is_some_and(|k| *k < rel) {
                    gone.extend(known.next().cloned());
                }
                if known.peek().is_some_and(|k| *k == rel) {
                    known.next();
                } else {
                    new.push(rel.clone());
                }
            }
            gone.extend(known.cloned());
        }
        for rel in gone {
            self.take(&rel);
        }
        // Listed again while the list grows: after 2 s, then 4, 8… up to a minute; a list that
        // did not grow twice in a row is taken for whole (file events tell the rest).
        let count = listed.len();
        // (A list of a large project is seconds of work for the IDE, which goes through all
        // its files for most of the questions: such a project is listed again three times,
        // not six, further apart.)
        let large = count > LARGE_LIST;
        let (gap, still) = match self.relist {
            _ if count != self.listed_count => (Duration::from_secs(2), 0),
            Some((_, still)) if large => (Duration::from_secs([10, 30, 60][(still as usize).min(2)]), still + 1),
            Some((_, still)) => (Duration::from_secs((2u64 << (still + 1).min(5)).min(60)), still + 1),
            None => (Duration::from_secs(2), 0),
        };
        self.listed_count = count;
        let needed = if large { LARGE_RELISTS } else { RELISTS };
        self.relist = (still < needed).then(|| (Instant::now() + gap, still));
        // A list made again only to see whether it grew: the files already known were looked
        // at a moment ago.
        let growing = std::mem::take(&mut self.growing);
        self.queue = if growing { new.into_iter().rev().collect() } else { listed.into_iter().rev().collect() };
        // Read first what everything else is checked against: the concepts and the step
        // implementations, a few files. The specifications follow (the last of the list
        // is read first).
        let config = &self.config;
        self.queue.sort_by_key(|rel| config.kind_of(rel) != Some(Kind::Spec));
    }

    /// Whether parts of the catalog of a large project wait to be written to the cache.
    pub fn is_unsaved(&self) -> bool {
        self.dirty != 0 && self.files.len() > STORED_FILES
    }

    /// Whether the files to look at are known.
    pub fn is_listed(&self) -> bool {
        self.listed
    }

    /// How many listed files are not looked at yet.
    pub fn pending(&self) -> usize {
        self.queue.len()
    }

    /// Whether every concept and step implementation of the project is read: what a step
    /// of an open file is checked against. They are read before the specifications, so
    /// this holds seconds after a project of any size is opened; whether something is
    /// *used* is known only with the specifications ([`GaugeProject::is_complete`]).
    pub fn knows_definitions(&self) -> bool {
        let spec = |rel: &String| self.config.kind_of(rel) == Some(Kind::Spec);
        self.complete
            || (self.listed && self.is_stable() && self.loading.is_empty() && self.queue.last().is_none_or(spec))
    }

    /// Whether the runner of the project may be asked: its definitions are read and the
    /// list of files held still. What was read to its end before that may be the small
    /// part of a large project the IDE showed first, and Gauge's daemon must not be
    /// started for a large one.
    pub fn may_ask_runner(&self) -> bool {
        self.is_stable() && self.knows_definitions()
    }

    /// Whether the list of files was the same twice: before that, the IDE may have shown a
    /// small part of a large project.
    pub fn is_stable(&self) -> bool {
        self.files.len() < UNSURE_FILES || self.relist.is_none_or(|(_, still)| still >= 1)
    }

    /// Whether the list of files may still grow: the IDE has not shown them all yet.
    pub fn is_listing(&self) -> bool {
        self.relist.is_some()
    }

    /// Brings the facts of one file up to date. Unless `force`d, a file whose size and
    /// modification time are the known ones is not read.
    pub fn refresh(&mut self, project: &Project, rel: &str, force: bool) {
        let Some(kind) = self.config.kind_of(rel) else {
            self.forget(rel);
            return;
        };
        self.work += FILE_WORK;
        let path = self.host_path(rel);
        let Ok(stat) = project.stat(&path) else {
            self.forget(rel);
            return;
        };
        if let Some(entry) = self.files.get(rel)
            && !force
            && entry.size == stat.size
            && entry.modified == stat.modified
            && stat.modified.is_some()
        {
            return;
        }
        if stat.size > MAX_FILE_BYTES {
            self.forget(rel);
            return;
        }
        match project.read_file(&path) {
            Ok(text) => {
                self.work += text.len() as u64;
                // Of a large project, the specifications beyond the first are read by the
                // line, without their scenarios.
                let facts = match kind {
                    Kind::Spec if self.detailed >= DETAILED => Facts::Spec(light_facts(&text, self.config.options())),
                    _ => facts(kind, &text, self.config.options()),
                };
                self.store(rel, Entry { size: stat.size, modified: stat.modified, facts });
            }
            Err(_) => self.forget(rel),
        }
    }

    /// Takes the facts of a file from the text an editor shows, which may not be saved yet.
    pub fn note_text(&mut self, rel: &str, text: &str) {
        let Some(kind) = self.config.kind_of(rel) else { return };
        // Every question of the editor comes here, most of them with the same text.
        let noted = (hash(text), text.len());
        if self.noted.as_ref().is_some_and(|(file, of)| file == rel && *of == noted) {
            return;
        }
        #[cfg(test)]
        NOTES.set(NOTES.get() + 1);
        self.note(rel, kind, text);
        self.noted = Some((rel.to_owned(), noted));
    }

    fn note(&mut self, rel: &str, kind: Kind, text: &str) {
        let facts = facts(kind, text, self.config.options());
        match self.files.get(rel) {
            Some(entry) if entry.facts == facts => {}
            Some(entry) => {
                let entry = Entry { size: entry.size, modified: entry.modified, facts };
                self.put(rel, entry);
            }
            None => self.put(rel, Entry { size: 0, modified: None, facts }),
        }
    }

    /// Puts a file in the catalog, in place of what was known of it.
    fn put(&mut self, rel: &str, mut entry: Entry) {
        // (Of this file only: reading the other files of a project does not make the text
        // of the editor be read again with every question.)
        self.noted.take_if(|(file, _)| file == rel);
        self.details.borrow_mut().remove(rel);
        self.tally.adopt(&mut entry.facts);
        self.tally.count(&entry.facts, true);
        self.detailed += usize::from(entry.facts.is_detailed());
        self.dirty |= 1 << shard_of(rel);
        // The index is of the concepts and the implementations: see `with_index`.
        let indexed = !matches!(entry.facts, Facts::Spec(_));
        let old = self.files.insert(rel.to_owned(), entry);
        if let Some(old) = &old {
            self.tally.count(&old.facts, false);
            self.detailed -= usize::from(old.facts.is_detailed());
        }
        if indexed || old.is_some_and(|old| !matches!(old.facts, Facts::Spec(_))) {
            self.index.replace(None);
        }
    }

    /// Takes a file out of the catalog.
    fn take(&mut self, rel: &str) -> bool {
        self.noted.take_if(|(file, _)| file == rel);
        let Some(old) = self.files.remove(rel) else { return false };
        self.details.borrow_mut().remove(rel);
        self.dirty |= 1 << shard_of(rel);
        self.tally.count(&old.facts, false);
        self.detailed -= usize::from(old.facts.is_detailed());
        if !matches!(old.facts, Facts::Spec(_)) {
            self.index.replace(None);
        }
        self.modified = true;
        true
    }

    fn store(&mut self, rel: &str, entry: Entry) {
        if self.files.get(rel) == Some(&entry) {
            return;
        }
        self.put(rel, entry);
        self.modified = true;
    }

    pub fn forget(&mut self, rel: &str) {
        self.take(rel);
        self.csv.remove(rel);
    }

    fn with_index<R>(&self, read: impl FnOnce(&Index) -> R) -> R {
        let mut slot = self.index.borrow_mut();
        let index = slot.get_or_insert_with(|| {
            let mut index = Index::default();
            for (file, entry) in &self.files {
                match &entry.facts {
                    // What the specifications use is counted as they come and go: `Tally`.
                    Facts::Spec(_) => {}
                    Facts::Concepts(concepts) => {
                        let mut here = BTreeSet::new();
                        for step in concepts.iter().flat_map(|c| &c.steps) {
                            if here.insert(step.value.as_str()) {
                                *index.files.entry(step.value.clone()).or_default() += 1;
                            }
                        }
                        for concept in concepts {
                            for step in &concept.steps {
                                index.used.entry(step.value.clone()).or_insert_with(|| step.text.clone());
                            }
                            if !self.config.reads_concepts_of(file) {
                                continue;
                            }
                            let definition = Definition {
                                file: file.clone(),
                                line: concept.line,
                                start: concept.start,
                                end: concept.end,
                                text: concept.text.clone(),
                                params: concept.params.clone(),
                                concept: true,
                                name: None,
                                library: false,
                                origin: String::new(),
                            };
                            // Concepts go first: a concept wins over an implementation.
                            let list = index.defined.entry(concept.value.clone()).or_default();
                            let at = list.iter().position(|d| !d.concept).unwrap_or(list.len());
                            list.insert(at, definition);
                        }
                    }
                    Facts::Impls(impls) => {
                        for step in impls {
                            index.defined.entry(step.value.clone()).or_default().push(Definition {
                                file: file.clone(),
                                line: step.line,
                                start: step.start,
                                end: step.end,
                                text: step.text.clone(),
                                params: step.params.clone(),
                                concept: false,
                                name: step.name.clone(),
                                library: false,
                                origin: String::new(),
                            });
                        }
                    }
                }
            }
            // The steps of the sources the step files load from outside the step folders.
            for library in &self.libraries {
                // Opened in an editor since, a file of a step folder is one of the project's
                // own files: its steps are not listed twice.
                if self.relative(&library.path).is_some_and(|rel| self.files.contains_key(rel)) {
                    continue;
                }
                for step in &library.steps {
                    let list = index.defined.entry(step.value.clone()).or_default();
                    // The project's own implementation of a step comes first.
                    list.push(Definition {
                        file: library.path.clone(),
                        line: step.line,
                        start: step.start,
                        end: step.end,
                        text: step.text.clone(),
                        params: step.params.clone(),
                        concept: false,
                        name: step.name.clone(),
                        library: true,
                        origin: if library.origin.is_empty() {
                            paths::relative(&self.ide_root, &library.path).unwrap_or(&library.path).to_owned()
                        } else {
                            library.origin.clone()
                        },
                    });
                }
            }
            // The steps read from the jars the project depends on: as their author wrote them.
            for jar in &self.runner.jars {
                for found in &jar.methods {
                    for (at, text) in found.method.texts.iter().enumerate() {
                        let parsed = step::parse(text);
                        if parsed.error.is_some() || parsed.value.is_empty() {
                            continue;
                        }
                        let class = found.method.class.rsplit('.').next().unwrap_or_default();
                        index.defined.entry(parsed.value.clone()).or_insert_with(|| {
                            vec![Definition {
                                file: found.file.clone(),
                                line: found.lines.get(at).copied().unwrap_or(0),
                                start: 0,
                                end: 0,
                                text: parsed.signature(),
                                params: parsed.params().map(|p| p.value.clone()).collect(),
                                concept: false,
                                name: Some(format!("{class}.{}", found.method.name)),
                                library: true,
                                origin: jar.name.clone(),
                            }]
                        });
                    }
                }
            }
            // What only the runner has: steps of a library, unless the sources caught up.
            for step in &self.runner.library {
                index.defined.entry(step.value.clone()).or_insert_with(|| {
                    let params = step::parse(&step.text).params().map(|p| p.value.clone()).collect();
                    vec![Definition {
                        file: String::new(),
                        line: 0,
                        start: 0,
                        end: 0,
                        text: step.text.clone(),
                        params,
                        concept: false,
                        name: None,
                        library: true,
                        origin: String::new(),
                    }]
                });
            }
            index
        });
        read(index)
    }

    /// The concepts and implementations of the step with this value, concepts first.
    pub fn definitions(&self, value: &str) -> Vec<Definition> {
        self.with_index(|index| index.defined.get(value).cloned().unwrap_or_default())
    }

    pub fn is_defined(&self, value: &str) -> bool {
        self.with_index(|index| index.defined.contains_key(value))
    }

    /// Whether a concept uses the step with this value.
    pub fn is_used(&self, value: &str) -> bool {
        self.tally.used.contains_key(value) || self.with_index(|index| index.used.contains_key(value))
    }

    /// Every step that is defined, by value, with its first definition.
    pub fn defined_steps(&self) -> Vec<(String, Definition)> {
        self.with_index(|index| {
            let mut steps: Vec<_> =
                index.defined.iter().filter_map(|(v, d)| Some((v.clone(), d.first()?.clone()))).collect();
            steps.sort_by(|a, b| a.0.cmp(&b.0));
            steps
        })
    }

    /// Steps that are used but defined nowhere, by value, with how they are written.
    pub fn undefined_steps(&self) -> Vec<(String, String)> {
        self.with_index(|index| {
            let specs = self.tally.used.iter().map(|(value, (text, _))| (value, text));
            let all: BTreeMap<&String, &String> = specs.chain(index.used.iter()).collect();
            let missing = all.into_iter().filter(|(value, _)| !index.defined.contains_key(*value));
            missing.map(|(value, text)| (value.clone(), text.clone())).collect()
        })
    }

    /// The concept files that use the step with this value. (Specifications are not in the
    /// catalog with their steps: the IDE's search finds those.)
    pub fn files_using(&self, value: &str) -> Vec<String> {
        let uses = |steps: &[Used]| steps.iter().any(|s| s.value == value);
        let files = self.files.iter().filter(|(_, entry)| match &entry.facts {
            Facts::Spec(spec) => uses(&spec.steps),
            Facts::Concepts(concepts) => concepts.iter().any(|c| uses(&c.steps)),
            Facts::Impls(_) => false,
        });
        files.map(|(file, _)| file.clone()).collect()
    }

    /// The steps of the concept with this value, with named parameters.
    pub fn concept_steps(&self, value: &str) -> Vec<String> {
        let concept = self.concepts().find(|(_, c)| c.value == value);
        concept.map(|(_, c)| c.steps.iter().map(|s| s.text.clone()).collect()).unwrap_or_default()
    }

    pub fn tags(&self) -> Vec<String> {
        self.tally.tags.keys().map(|tag| tag.to_string()).collect()
    }

    pub fn tag_names(&self) -> impl Iterator<Item = &str> {
        self.tally.tags.keys().map(|tag| &**tag)
    }

    /// At most `limit` tags that start with `prefix` (as written), in order.
    pub fn tags_starting(&self, prefix: &str, limit: usize) -> Vec<String> {
        let from = self.tally.tags.range::<str, _>((std::ops::Bound::Included(prefix), std::ops::Bound::Unbounded));
        from.take_while(|(tag, _)| tag.starts_with(prefix)).take(limit).map(|(tag, _)| tag.to_string()).collect()
    }

    /// How many concept files use the step with this value.
    pub fn usage_count(&self, value: &str) -> usize {
        let specs = self.tally.used.get(value).map_or(0, |(_, count)| *count as usize);
        specs + self.with_index(|index| index.files.get(value).map_or(0, |count| *count as usize))
    }

    /// The scenarios of the specification at `rel`: from the catalog, or read from the file
    /// (the catalog of a large project keeps them for its first specifications only).
    pub fn detail(&self, host: &Project, rel: &str) -> Option<Rc<SpecDetail>> {
        let Facts::Spec(spec) = &self.files.get(rel)?.facts else { return None };
        if let Some(detail) = &spec.detail {
            return Some(detail.clone());
        }
        if let Some(detail) = self.details.borrow().get(rel) {
            return Some(detail.clone());
        }
        let text = host.read_file(&self.absolute(rel)).ok()?;
        let doc = Document::parse(FileKind::Spec, &text, self.config.options(), &NoFiles);
        let detail = Rc::new(spec_detail(&doc));
        let mut details = self.details.borrow_mut();
        if details.len() >= DETAILED {
            details.clear();
        }
        details.insert(rel.to_owned(), detail.clone());
        Some(detail)
    }

    /// [`GaugeProject::detail`] of `rel` where it is at hand, without reading a file.
    pub fn detail_at_hand(&self, rel: &str) -> Option<Rc<SpecDetail>> {
        match &self.files.get(rel)?.facts {
            Facts::Spec(SpecFacts { detail: Some(detail), .. }) => Some(detail.clone()),
            _ => self.details.borrow().get(rel).cloned(),
        }
    }

    /// Whether [`GaugeProject::detail`] of `rel` is at hand, without reading a file.
    pub fn has_detail(&self, rel: &str) -> bool {
        matches!(self.files.get(rel).map(|e| &e.facts), Some(Facts::Spec(spec)) if spec.detail.is_some())
            || self.details.borrow().contains_key(rel)
    }

    /// The specifications, by path relative to the Gauge project.
    pub fn specs(&self) -> impl Iterator<Item = (&str, &SpecFacts)> {
        self.files.iter().filter_map(|(file, entry)| match &entry.facts {
            Facts::Spec(spec) => Some((file.as_str(), spec)),
            _ => None,
        })
    }

    /// The concepts, by file.
    pub fn concepts(&self) -> impl Iterator<Item = (&str, &ConceptFact)> {
        self.files
            .iter()
            .filter_map(|(file, entry)| match &entry.facts {
                Facts::Concepts(concepts) => Some(concepts.iter().map(move |c| (file.as_str(), c))),
                _ => None,
            })
            .flatten()
    }

    /// The step implementations, by file.
    pub fn implementations(&self) -> impl Iterator<Item = (&str, &ImplFact)> {
        self.files
            .iter()
            .filter_map(|(file, entry)| match &entry.facts {
                Facts::Impls(impls) => Some(impls.iter().map(move |i| (file.as_str(), i))),
                _ => None,
            })
            .flatten()
    }

    /// The source files that hold step implementations, most implementations first.
    pub fn implementation_files(&self) -> Vec<(String, usize)> {
        let mut files: Vec<(String, usize)> = self
            .files
            .iter()
            .filter_map(|(file, entry)| match &entry.facts {
                Facts::Impls(impls) if !impls.is_empty() => Some((file.clone(), impls.len())),
                _ => None,
            })
            .collect();
        files.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        files
    }

    pub fn file_count(&self) -> usize {
        self.files.len()
    }

    /// How many files the project has, read or not.
    pub fn size(&self) -> usize {
        self.listed_count.max(self.files.len())
    }

    /// The path of a data file as a specification names it, relative to the Gauge project.
    ///
    /// As Gauge finds it: an absolute path is taken as it is (so `/users.csv` is a file at
    /// the root of the disk, not of the project), any other from `gauge_data_dir`. `None`
    /// for a file outside the project, which the plugin cannot look at.
    pub fn data_path(&self, path: &str) -> Option<String> {
        let path = path.trim().replace('\\', "/");
        if path.starts_with('/') || path.as_bytes().get(1) == Some(&b':') {
            let root = self.root();
            return paths::relative(root.trim_end_matches('/'), &path)
                .and_then(paths::clean)
                .filter(|rel| !rel.is_empty());
        }
        paths::clean(&paths::join(&self.config.data_dir, &path))
    }

    /// A resolver for the data files the specifications of this project name.
    pub fn files<'a>(&'a mut self, project: &'a Project) -> DataFiles<'a> {
        DataFiles { gauge: RefCell::new(self), project }
    }

    /// The text of a data file as a specification names it, with its path relative to the
    /// Gauge project; or why it cannot be shown.
    pub fn read_data(&self, project: &Project, path: &str) -> Result<(String, String), String> {
        let rel = self.data_path(path).ok_or_else(|| format!("{path} is outside the project."))?;
        let host_path = self.host_path(&rel);
        let stat = project.stat(&host_path).map_err(|_| format!("File {} doesn't exist.", self.absolute(&rel)))?;
        if stat.size > MAX_FILE_BYTES {
            return Err(format!("File {} is too large to show.", self.absolute(&rel)));
        }
        let text =
            project.read_file(&host_path).map_err(|_| format!("File {} cannot be read.", self.absolute(&rel)))?;
        Ok((rel, text))
    }

    fn csv_headers(&mut self, project: &Project, path: &str) -> Resolved<Vec<String>> {
        let Some(rel) = self.data_path(path) else { return Resolved::Unknown };
        let host_path = self.host_path(&rel);
        let stat = match project.stat(&host_path) {
            Ok(stat) => stat,
            Err(openidea_plugin::Error::NotFound(_)) => {
                return Resolved::Missing(format!("File {} doesn't exist.", self.absolute(&rel)));
            }
            Err(_) => return Resolved::Unknown,
        };
        let said = |read: &Result<Vec<String>, String>| match read {
            Ok(headers) => Resolved::Known(headers.clone()),
            Err(why) => Resolved::Missing(why.clone()),
        };
        if let Some((size, modified, read)) = self.csv.get(&rel)
            && *size == stat.size
            && *modified == stat.modified
            && modified.is_some()
        {
            return said(read);
        }
        if stat.size > MAX_FILE_BYTES {
            return Resolved::Unknown;
        }
        let Ok(text) = project.read_file(&host_path) else { return Resolved::Unknown };
        // The names as they are in the file: Gauge does not trim them, so `<name>` does not
        // find a column written `name ,age`. A file Gauge refuses names no column at all.
        let csv = crate::editor::table::csv_read(&text, &self.config.csv_delimiter);
        let read = match csv.refused {
            Some(why) => Err(format!("{rel}: {why}")),
            None => Ok(csv.header),
        };
        let reply = said(&read);
        self.csv.insert(rel, (stat.size, stat.modified, read));
        reply
    }

    fn file_exists(&self, project: &Project, path: &str) -> Resolved<()> {
        let Some(rel) = self.data_path(path) else { return Resolved::Unknown };
        match project.exists(&self.host_path(&rel)) {
            Ok(true) => Resolved::Known(()),
            Ok(false) => Resolved::Missing(format!("File {} doesn't exist.", self.absolute(&rel))),
            Err(_) => Resolved::Unknown,
        }
    }
}

/// The data files of a Gauge project, as the parser asks for them.
pub struct DataFiles<'a> {
    gauge: RefCell<&'a mut GaugeProject>,
    project: &'a Project,
}

impl Resolver for DataFiles<'_> {
    fn csv_headers(&self, path: &str) -> Resolved<Vec<String>> {
        self.gauge.borrow_mut().csv_headers(self.project, path)
    }

    fn file(&self, path: &str) -> Resolved<()> {
        self.gauge.borrow().file_exists(self.project, path)
    }
}

/// An IDE project and the Gauge projects found in it.
struct IdeProject {
    root: String,
    gauge: Vec<GaugeProject>,
    /// The project generation the Gauge projects were looked for at.
    generation: u64,
}

/// A file of a Gauge project.
pub struct Located<'a> {
    /// The IDE project, for host calls.
    pub host: Project,
    pub gauge: &'a mut GaugeProject,
    /// The file, relative to the Gauge project.
    pub rel: String,
}

/// Every Gauge project of the open IDE projects.
#[derive(Default)]
pub struct Workspace {
    projects: Vec<IdeProject>,
    /// File events were asked for: `Some(false)` when the plugin may not have them.
    events: Option<bool>,
}

/// The files of a Maven or Gradle build that say what it depends on, as names or `*end`.
const BUILD_FILES: [&str; 5] = ["pom.xml", "*.gradle", "*.gradle.kts", "gradle.properties", "*.versions.toml"];

impl Workspace {
    /// Whether `path` can be a file of a Gauge project, as far as is known without asking the
    /// host: `Some(false)` lets a caller skip a file of a project that has no Gauge in it.
    pub fn knows(&self, path: &str) -> Option<bool> {
        let project = self.projects.iter().filter(|p| paths::is_within(&p.root, path)).max_by_key(|p| p.root.len())?;
        if project.gauge.iter().any(|g| g.relative(path).is_some()) {
            return Some(true);
        }
        // A specification or a concept may be the first file of a project created just now.
        (!matches!(paths::extension(path), "spec" | "cpt" | "json")).then_some(false)
    }

    /// The Gauge project `path` (absolute) is in, looking for it when the IDE project is new.
    pub fn locate(&mut self, path: &str) -> Option<Located<'_>> {
        let path = paths::normalize(path);
        let host = host::project_of(&path)?;
        let root = paths::normalize(&host.root().ok()?);
        let at = match self.projects.iter().position(|p| p.root == root) {
            Some(at) => at,
            None => {
                self.projects.push(IdeProject { root: root.clone(), gauge: Vec::new(), generation: 0 });
                let at = self.projects.len() - 1;
                self.discover(at, &host);
                at
            }
        };
        let inside = |p: &IdeProject| p.gauge.iter().position(|g| g.relative(&path).is_some());
        let mut found = inside(&self.projects[at]);
        if found.is_none() && matches!(paths::extension(&path), "spec" | "cpt") {
            // Gauge may have been set up in the project since it was looked at.
            let generation = host.generation().unwrap_or(0);
            if generation != self.projects[at].generation {
                self.discover(at, &host);
                found = inside(&self.projects[at]);
            }
        }
        let index = found?;
        self.watch();
        let events = self.events == Some(true);
        let gauge = &mut self.projects[at].gauge[index];
        gauge.poll(&host, events);
        let rel = gauge.relative(&path)?.to_owned();
        Some(Located { host, gauge, rel })
    }

    /// Every Gauge project known so far.
    pub fn known(&self) -> impl Iterator<Item = &GaugeProject> {
        self.projects.iter().flat_map(|p| p.gauge.iter())
    }

    /// The Gauge project at the root of the IDE project `root`, if it is one.
    pub fn at_root(&mut self, root: &str) -> Option<Located<'_>> {
        let located = self.locate(&paths::join(&paths::normalize(root), "manifest.json"))?;
        located.gauge.prefix.is_empty().then_some(located)
    }

    /// Every Gauge project of the IDE project that holds `path`.
    pub fn all_in(&mut self, path: &str) -> Vec<&mut GaugeProject> {
        let path = paths::normalize(path);
        let Some(host) = host::project_of(&path) else { return Vec::new() };
        let Ok(root) = host.root() else { return Vec::new() };
        let root = paths::normalize(&root);
        if !self.projects.iter().any(|p| p.root == root) {
            self.projects.push(IdeProject { root: root.clone(), gauge: Vec::new(), generation: 0 });
            let at = self.projects.len() - 1;
            self.discover(at, &host);
        }
        if self.projects.iter().any(|p| p.root == root && !p.gauge.is_empty()) {
            self.watch();
        }
        self.projects.iter_mut().filter(|p| p.root == root).flat_map(|p| p.gauge.iter_mut()).collect()
    }

    /// Looks for the Gauge projects of an IDE project, keeping what is known about the ones
    /// that are still there.
    fn discover(&mut self, at: usize, host: &Project) {
        let root = self.projects[at].root.clone();
        let mut known = std::mem::take(&mut self.projects[at].gauge);
        let mut found = Vec::new();
        let mut manifests = host.find_files("**/manifest.json", MAX_MANIFESTS).unwrap_or_default();
        manifests.sort();
        for manifest in manifests {
            let manifest = paths::normalize(&manifest);
            let Some(rel) = paths::relative(&root, &manifest) else { continue };
            let prefix = paths::parent(rel);
            let Some(config) = Config::load(host, prefix) else { continue };
            match known.iter().position(|g| g.prefix == prefix) {
                Some(existing) => {
                    let mut gauge = known.swap_remove(existing);
                    gauge.configure(config);
                    found.push(gauge);
                }
                None => found.push(GaugeProject::new(&root, prefix, config)),
            }
        }
        // The innermost project a file is in comes first.
        found.sort_by(|a, b| b.prefix.len().cmp(&a.prefix.len()).then_with(|| a.prefix.cmp(&b.prefix)));
        self.projects[at].gauge = found;
        self.projects[at].generation = host.generation().unwrap_or(0);
    }

    /// Whether a file says what a Maven or Gradle build depends on.
    pub fn is_build_file(path: &str) -> bool {
        let name = paths::name(path);
        BUILD_FILES.iter().any(|pattern| match pattern.strip_prefix('*') {
            Some(end) => name.ends_with(end),
            None => name == *pattern,
        })
    }

    /// Asks for the file events that keep the catalogs current, once a Gauge project is known.
    fn watch(&mut self) {
        if self.events.is_some() {
            return;
        }
        let mut globs: Vec<String> =
            ["spec", "cpt", "md", "properties", "csv"].iter().map(|e| format!("**/*.{e}")).collect();
        globs.extend(Lang::EXTENSIONS.iter().map(|e| format!("**/*.{e}")));
        globs.push("**/manifest.json".to_owned());
        // What says the dependencies of a Java project, wherever it is in the build (a parent
        // pom, another module, the settings of a Gradle build). (None of these was asked
        // for: a dependency added to a build file on disk was not heard of at all, and its
        // steps were missing until the IDE was restarted.)
        globs.extend(BUILD_FILES.iter().map(|name| format!("**/{name}")));
        let globs: Vec<&str> = globs.iter().map(String::as_str).collect();
        self.events = Some(host::subscribe_paths("files-changed", &globs).is_ok());
    }

    /// Applies a batch of file changes to the catalogs.
    pub fn files_changed(&mut self, batch: &FilesChanged) {
        let changed = batch.created.iter().chain(&batch.modified).map(|p| (paths::normalize(p), true));
        let removed = batch.removed.iter().map(|p| (paths::normalize(p), false));
        let changes: Vec<(String, bool)> = changed.chain(removed).collect();
        let Some(first) = changes.first() else { return };
        let root = batch.project.as_deref().map(paths::normalize);
        let Some(at) = self.projects.iter().position(|p| match &root {
            Some(root) => p.root == *root,
            None => paths::is_within(&p.root, &first.0),
        }) else {
            return;
        };
        let Some(host) = host::project_of(&paths::join(&self.projects[at].root, "manifest.json")) else { return };
        if changes.iter().any(|(path, _)| paths::name(path) == "manifest.json") {
            self.discover(at, &host);
        }
        for gauge in &mut self.projects[at].gauge {
            let mut reconfigure = false;
            let mut touched = 0usize;
            for (path, exists) in &changes {
                let Some(rel) = gauge.relative(path) else { continue };
                if paths::extension(rel) == "properties" && paths::is_within(&gauge.config.env_dir, rel) {
                    reconfigure = true;
                } else if gauge.config.kind_of(rel).is_some() {
                    touched += 1;
                    if touched > 500 {
                        // Too much to read in one go (a branch switch): look at everything again.
                        gauge.recheck();
                    } else if *exists {
                        gauge.refresh(&host, rel, true);
                    } else {
                        gauge.forget(rel);
                    }
                } else {
                    gauge.csv.remove(rel);
                }
            }
            if reconfigure && let Some(config) = Config::load(&host, &gauge.prefix) {
                gauge.configure(config);
            }
            if gauge.is_settled() && gauge.modified {
                gauge.save();
            }
        }
    }

    pub fn project_closed(&mut self, root: &str) {
        let root = paths::normalize(root);
        self.projects.retain(|p| p.root != root);
    }

    /// Looks at every known project again, as after a change of settings.
    pub fn reload(&mut self) {
        self.projects.clear();
    }
}

impl GaugeProject {
    /// Looks at the files again when the project changed, at most every two seconds: all of
    /// them without file events, the new ones with.
    fn poll(&mut self, host: &Project, events: bool) {
        if !self.listed || self.checked.is_some_and(|at| at.elapsed() < Duration::from_secs(2)) {
            return;
        }
        self.checked = Some(Instant::now());
        if host.generation().unwrap_or(0) != self.generation {
            if events {
                // What changed in a file is told by the file events; a project that changed
                // without one has more files in the list of the IDE, which is still filling.
                self.generation = host.generation().unwrap_or(0);
                self.relist = match self.relist {
                    // The list had held still: the IDE knows the whole project, and what
                    // changes now comes with a file event. One list more, to be sure, and for
                    // a large project (where a list is a second of work for the IDE and for
                    // the plugin) not after every change but a minute later.
                    None if self.size() > LARGE_LIST => {
                        Some((Instant::now() + Duration::from_secs(60), LARGE_RELISTS - 1))
                    }
                    None if self.size() > UNSURE_FILES => Some((Instant::now() + Duration::from_secs(2), RELISTS - 1)),
                    // That one list is waited for already.
                    Some((at, still))
                        if still + 1 >= if self.size() > LARGE_LIST { LARGE_RELISTS } else { RELISTS } =>
                    {
                        Some((at, still))
                    }
                    _ => Some((Instant::now(), 0)),
                };
                return;
            }
            if let Some(config) = Config::load(host, &self.prefix) {
                self.configure(config);
            }
            self.recheck();
        }
    }
}

/// The steps and tags of the specifications, each with the number of specifications (or
/// scenarios) that have it. A large project has a hundred thousand of them: counted as each
/// file comes and goes, where going through them all would take longer than the IDE gives an
/// editor question.
#[derive(Default)]
struct Tally {
    /// Step value → how one specification writes it, and how many use it.
    used: QuickMap<String, (String, u32)>,
    tags: BTreeMap<Tag, u32>,
}

impl Tally {
    /// Gives the tags of `facts` the texts already kept for them.
    fn adopt(&self, facts: &mut Facts) {
        let Facts::Spec(spec) = facts else { return };
        for tag in &mut spec.tags {
            if let Some((kept, _)) = self.tags.get_key_value(&**tag) {
                *tag = kept.clone();
            }
        }
    }

    fn count(&mut self, facts: &Facts, add: bool) {
        let Facts::Spec(spec) = facts else { return };
        for step in &spec.steps {
            match self.used.get_mut(step.value.as_str()) {
                Some(one) if add => one.1 += 1,
                Some(one) if one.1 > 1 => one.1 -= 1,
                Some(_) => {
                    self.used.remove(step.value.as_str());
                }
                None if add => {
                    self.used.insert(step.value.clone(), (step.text.clone(), 1));
                }
                None => {}
            }
        }
        for tag in &spec.tags {
            match self.tags.get_mut(&**tag) {
                Some(count) if add => *count += 1,
                Some(count) if *count > 1 => *count -= 1,
                Some(_) => {
                    self.tags.remove(&**tag);
                }
                None if add => {
                    self.tags.insert(tag.clone(), 1);
                }
                None => {}
            }
        }
    }
}

fn hash(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |hash: u64, byte| (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3))
}

/// The file of the cache that keeps what is known of `rel`.
fn shard_of(rel: &str) -> u32 {
    (hash(rel) % u64::from(SHARDS)) as u32
}

/// A list of files in the making: the patterns left to ask for (folder, extension, which
/// file names) and the files found so far, relative to the Gauge project.
struct Listing {
    work: Vec<(String, String, Ask)>,
    found: BTreeSet<String>,
}

/// The file names one question is about.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Ask {
    /// Those that start with this.
    Start(String),
    /// Those that start with this and go on with one of these characters.
    Group(String, Vec<char>),
}

/// Every file `<dir>**/*.<extension>`: see [`find_part`].
#[cfg(test)]
fn find_all(find: &dyn Fn(&str) -> Vec<String>, dir: &str, extension: &str, limit: usize) -> Vec<String> {
    let mut out = Vec::new();
    let mut work = vec![Ask::Start(String::new())];
    while let Some(ask) = work.pop() {
        let (found, more) = find_part(find, (dir, extension, limit), &ask);
        out.extend(found);
        work.extend(more);
    }
    out
}

/// A character that stands for itself in a pattern, and in a class of characters.
fn plain(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '_' | '-' | '.' | ' ')
}

/// The characters as a class of a pattern, without its brackets (`-` last: a range otherwise).
fn class(chars: impl Iterator<Item = char> + Clone) -> String {
    let mut class: String = chars.clone().filter(|c| *c != '-').collect();
    if chars.into_iter().any(|c| c == '-') {
        class.push('-');
    }
    class
}

/// One step of listing the files `<dir>**/*.<extension>`, where `find` gives at most `limit`
/// files for a pattern (the IDE: 10 000) and does not say that there are more: the files of
/// `ask` that are known whole, and what to ask next.
///
/// A full answer is taken for a cut one and asked again in parts, by how the file names go
/// on after what they are known to start with. What a question costs the IDE is going
/// through all the files of the project, unless the answer is cut early: a hundred thousand
/// files take it a tenth of a second and more. So the parts are made as large as the cut
/// answer lets expect (`TC_0[0-8]*` and the rest, not ten patterns), the names a cut answer
/// all share are skipped in one step, and "every other name" is one pattern.
fn find_part(
    find: &dyn Fn(&str) -> Vec<String>,
    (dir, extension, limit): (&str, &str, usize),
    ask: &Ask,
) -> (Vec<String>, Vec<Ask>) {
    let pattern = |names: &str| format!("{dir}**/{names}.{extension}");
    let singles = |prefix: &str, chars: &[char]| chars.iter().map(|c| Ask::Start(format!("{prefix}{c}"))).collect();
    let prefix = match ask {
        Ask::Start(prefix) => prefix,
        Ask::Group(prefix, chars) => {
            let found = find(&pattern(&format!("{prefix}[{}]*", class(chars.iter().copied()))));
            return match found.len() {
                // Nothing, where the answer before had such names: a class is not read as
                // one here. One by one, then.
                0 => (found, singles(prefix, chars)),
                n if n < limit => (found, Vec::new()),
                _ if chars.len() == 1 => (Vec::new(), singles(prefix, chars)),
                _ => {
                    let (left, right) = chars.split_at(chars.len() / 2);
                    let half = |chars: &[char]| match chars {
                        [one] => Ask::Start(format!("{prefix}{one}")),
                        _ => Ask::Group(prefix.clone(), chars.to_vec()),
                    };
                    (Vec::new(), vec![half(left), half(right)])
                }
            };
        }
    };
    let found = find(&pattern(&format!("{prefix}*")));
    if found.len() < limit || prefix.chars().count() >= 48 {
        return (found, Vec::new());
    }
    // The names of the answer, after what they are known to start with.
    let rest_of = |path: &String| {
        let name = paths::name(&path.replace('\\', "/")).to_owned();
        let stem = name.strip_suffix(extension).and_then(|n| n.strip_suffix('.')).unwrap_or(&name).to_owned();
        stem.strip_prefix(prefix.as_str()).map(str::to_owned)
    };
    let rests: Vec<String> = found.iter().filter_map(rest_of).collect();
    // What all of them go on with: skipped in one step, with one pattern for the names
    // that leave it somewhere on the way.
    let mut common: Vec<char> =
        rests.first().map(|rest| rest.chars().take_while(|c| plain(*c)).collect()).unwrap_or_default();
    for rest in &rests {
        let same = common.iter().zip(rest.chars()).take_while(|(a, b)| **a == *b).count();
        common.truncate(same);
    }
    common.truncate(48usize.saturating_sub(prefix.chars().count()));
    let mut out = Vec::new();
    let mut start = prefix.clone();
    if !common.is_empty() {
        let mut leaving = Vec::new();
        let mut so_far = prefix.clone();
        for c in &common {
            leaving.push(format!("{so_far}[!{c}]*"));
            if !so_far.is_empty() {
                leaving.push(so_far.clone());
            }
            so_far.push(*c);
        }
        let others = find(&pattern(&format!("{{{}}}", leaving.join(","))));
        if others.len() < limit {
            out.extend(others);
            start = so_far;
        }
        // (Cut: more names leave the common start than fit in an answer. Not skipped then.)
    }
    // How the names go on after `start`, and how many of the answer with each character.
    let mut next: BTreeMap<char, usize> = BTreeMap::new();
    let skip = start.len() - prefix.len();
    let count = |names: &[String], skip: usize, next: &mut BTreeMap<char, usize>| {
        for name in names {
            if let Some(c) = name.get(skip..).and_then(|rest| rest.chars().next()).filter(|c| plain(*c)) {
                *next.entry(c).or_default() += 1;
            }
        }
    };
    count(&rests, skip, &mut next);
    if next.is_empty() {
        return (found, Vec::new());
    }
    // The parts: characters together while the cut answer has room for their names, each
    // part one pattern. The last part is "every other name", which takes in the names that
    // go on with a character the answer did not show, and the name that ends here.
    let room = limit - limit / 10;
    let mut groups: Vec<Vec<char>> = Vec::new();
    let mut size = 0;
    for (c, names) in &next {
        if groups.is_empty() || size + names > room {
            groups.push(Vec::new());
            size = 0;
        }
        groups.last_mut().expect("a group").push(*c);
        size += names;
    }
    let last = if groups.len() > 1 { groups.pop().unwrap_or_default() } else { Vec::new() };
    let asked: Vec<char> = groups.iter().flatten().copied().collect();
    let mut more: Vec<Ask> = groups
        .into_iter()
        .map(|chars| match chars.as_slice() {
            [one] => Ask::Start(format!("{start}{one}")),
            _ => Ask::Group(start.clone(), chars),
        })
        .collect();
    let rest = |without: &[char]| {
        let others = format!("{start}[!{}]*", class(without.iter().copied()));
        match start.is_empty() {
            true => pattern(&others),
            false => pattern(&format!("{{{others},{start}}}")),
        }
    };
    let others = find(&rest(&asked));
    if others.len() < limit {
        out.extend(others);
        return (out, more);
    }
    // More other names than fit: the characters of the last part are asked for as well,
    // and the other names until the answer is whole, each time without the characters
    // the cut answer showed.
    more.extend(singles(&start, &last));
    let mut known: BTreeSet<char> = next.keys().copied().collect();
    let others = loop {
        let all: Vec<char> = known.iter().copied().collect();
        let others = find(&rest(&all));
        let before = known.len();
        if others.len() >= limit {
            let rests: Vec<String> = others.iter().filter_map(rest_of).collect();
            let mut shown = BTreeMap::new();
            count(&rests, skip, &mut shown);
            for c in shown.into_keys() {
                if known.insert(c) {
                    more.push(Ask::Start(format!("{start}{c}")));
                }
            }
        }
        if known.len() == before {
            break others;
        }
    };
    out.extend(others);
    (out, more)
}

#[cfg(test)]
mod tests {
    use super::*;
    use openidea_plugin::mock::MockHost;

    const SPEC: &str = "# Search\ntags: web, smoke\n\n## Find a word\ntags: fast\n* Open \"https://example.org\"\n* Search for \"gauge\" in <site>\n* Undefined step\n\n## Another\n* Login as \"admin\"\n";
    const CONCEPT: &str = "# Login as <user>\n* Open \"https://example.org/login\"\n* Type <user>\n";
    const JAVA: &str = "class Steps {\n    @Step(\"Open <url>\")\n    public void open(String url) {}\n\n    @Step({\"Search for <query> in <site>\", \"Find <query> on <site>\"})\n    public void search(String query, String site) {}\n\n    @Step(\"Type <text>\")\n    public void type(String text) {}\n}\n";

    fn project(mock: &MockHost) {
        mock.add_file("manifest.json", r#"{"Language": "java", "Plugins": ["html-report"]}"#);
        mock.add_file("env/default/default.properties", "gauge_reports_dir = reports\noverwrite_reports = true\n");
        mock.add_file("env/ci/ci.properties", "x = y\n");
        mock.add_file("specs/search.spec", SPEC);
        mock.add_file("specs/concepts/login.cpt", CONCEPT);
        mock.add_file("src/test/java/Steps.java", JAVA);
        mock.add_file("README.md", "# Not a specification\n* nor a step\n");
    }

    fn far() -> Instant {
        Instant::now() + Duration::from_secs(60)
    }

    #[test]
    fn reads_the_configuration() {
        let mock = MockHost::install();
        project(&mock);
        let mut workspace = Workspace::default();
        let located = workspace.locate("/project/specs/search.spec").expect("a Gauge project");
        assert_eq!(located.rel, "specs/search.spec");
        let config = &located.gauge.config;
        assert_eq!(config.runner, "java");
        assert_eq!(config.plugins, ["html-report"]);
        assert_eq!(config.environments, ["ci", "default"]);
        assert_eq!(config.specs_dirs, ["specs"]);
        assert_eq!(config.spec_extensions, ["spec", "md"]);
        assert!(!config.multiline_steps);
        assert_eq!(config.kind_of("specs/a.spec"), Some(Kind::Spec));
        assert_eq!(config.kind_of("elsewhere/a.spec"), Some(Kind::Spec));
        assert_eq!(config.kind_of("specs/a.md"), Some(Kind::Spec));
        assert_eq!(config.kind_of("README.md"), None);
        assert_eq!(config.kind_of("a/b.cpt"), Some(Kind::Concept));
        assert_eq!(config.kind_of("src/A.java"), Some(Kind::Impl(Lang::Java)));
        assert_eq!(config.kind_of("src/a.py"), None);
        assert_eq!(located.gauge.root(), "/project");
    }

    #[test]
    fn settings_of_the_default_environment() {
        let properties = props::parse(
            "gauge_specs_dir = ./specs/, more/specs\ngauge_concepts_dir = concepts\ngauge_spec_file_extensions = .spec\n\
             gauge_data_dir = data\nallow_multiline_step = true\nSTEP_IMPL_DIR = tests, lib/steps\ncsv_delimiter = ;\n",
        );
        let config = Config::from_parts("js".into(), vec![], "env".into(), vec![], properties);
        assert_eq!(config.specs_dirs, ["specs", "more/specs"]);
        assert_eq!(config.concepts_dirs, ["concepts"]);
        assert_eq!(config.spec_extensions, ["spec"]);
        assert_eq!(config.data_dir, "data");
        assert_eq!(config.impl_dirs, ["tests", "lib/steps"]);
        assert_eq!(config.csv_delimiter, ";");
        assert!(config.multiline_steps);
        assert_eq!(config.kind_of("specs/a.md"), None);
        assert_eq!(config.kind_of("tests/a.js"), Some(Kind::Impl(Lang::JavaScript)));
        assert_eq!(config.kind_of("src/a.js"), None);
        assert!(config.reads_concepts_of("concepts/a.cpt") && config.reads_concepts_of("specs/a.cpt"));
        assert!(!config.reads_concepts_of("other/a.cpt"));
    }

    #[test]
    fn one_call_reads_a_bounded_amount_whatever_the_clock_says() {
        // 60 files of 50 KB with a deadline a minute away: a machine that reads them all in
        // one call would do more work than the IDE lets a call do.
        let mock = MockHost::install();
        project(&mock);
        let big = format!("# Big\n\n## One\n{}", "* Open \"https://example.com\"\n".repeat(1700));
        for n in 0..60 {
            mock.add_file(&format!("specs/big/s{n}.spec"), &big);
        }
        let mut workspace = Workspace::default();
        let located = workspace.locate("/project/specs/search.spec").unwrap();
        let (host, gauge) = (located.host, located.gauge);
        assert!(!gauge.pump(&host, far()), "the first call must stop before the end");
        let after_one = gauge.file_count();
        assert!(
            // The concept and the step file, a few bytes, are read first.
            after_one >= 1 && (after_one as u64 - 2) * (big.len() as u64) <= PUMP_WORK + big.len() as u64,
            "{after_one} files"
        );
        let mut calls = 1;
        while !gauge.pump(&host, far()) {
            calls += 1;
            assert!(calls < 20);
        }
        assert!(gauge.is_complete());
        assert_eq!(gauge.file_count(), 63);
        assert!(calls >= 3, "{calls} calls");
    }

    /// The facts read by the line are the parser's, for every file the scanner answers for.
    fn same_as_the_parser(text: &str, options: Options) -> bool {
        let mut full = spec_facts(&Document::parse(FileKind::Spec, text, options, &NoFiles));
        full.detail = None;
        let light = light_facts(text, options);
        // (The text of a use is that of the first file with the step: compared by value.)
        let plain = |facts: &SpecFacts| {
            let steps: Vec<String> = facts.steps.iter().map(|s| s.value.clone()).collect();
            let tags: Vec<String> = facts.tags.iter().map(|t| t.to_string()).collect();
            (facts.heading.clone(), facts.line, tags, facts.count, steps)
        };
        assert_eq!(plain(&full), plain(&light), "in:\n{text}");
        scanned(text, options).is_some()
    }

    #[test]
    fn reads_a_specification_by_the_line_as_the_parser_does() {
        let plain = "# Pay the bill\ntags: team-1, slow\n\nSome words about it.\n\n## With a card\ntags: TC-1\n\
                     * Sign in as \"an\" with <password>\n* Pay 12 > 10 with \"a <b> c\"\n\n## In cash\n* Open the shop\n\
                     * Sign in as \"binh\" with <other>\n___\n* Close the shop\n";
        assert!(same_as_the_parser(plain, Options::default()), "a plain file is read by the line");
        // Whatever a step says: its text is not read, so no step sends a file to the parser.
        for text in [
            "# S\n## A\n* Pay \\\"x\\\" here\n",
            "# S\n## A\n* Pay {x}\n",
            "# S\n## A\n* Read <file:a.txt>\n",
            "# S\n## A\n* Unfinished \"x\n",
        ] {
            assert!(same_as_the_parser(text, Options::default()), "read by the line:\n{text}");
        }
        // What the scanner leaves to the parser.
        for text in [
            "Spec\n====\n## A\n* Open\n",
            "# S\n## A\n* Pay\n   |a|b|\n   |1|2|\n",
            "# S\ntable: data.csv\n## A\n* Pay <a>\n",
            "# S\n## A\n* Say\n\"\"\"\nwords\n\"\"\"\n",
            "# S\ntags: a,\n  b\n## A\n* Open\n",
            "# S\ntags: a\ntags: b\n## A\n* Open\n",
            "# S\n## A\n* Open\n## a\n* Open\n",
            "# S\n# T\n## A\n* Open\n",
            "## A\n* Open\n# S\n",
            "* Open\n# S\n## A\n",
            "# S\n## A\n*\n",
            "# S\n##\n* Open\n",
            "# S\n## A\n* Open\n__\n* Close\n",
            "# S\n## A\n* Open\n___\ntags: late\n* Close\n",
            "no heading\n* Open\n",
            "",
        ] {
            assert!(!same_as_the_parser(text, Options::default()), "left to the parser:\n{text}");
        }
        assert!(!same_as_the_parser(plain, Options { multiline_steps: true }));
        // Files made of every kind of line in every order: the two always agree.
        let lines = [
            "# Spec",
            "# Other",
            "## One",
            "## Two",
            "## one",
            "##",
            "### Three",
            "tags: a, b",
            "tags : c",
            "Tags: d,",
            "tags:",
            "* Open the shop",
            "* Pay \"1\" with <card>",
            "* Pay \"2\" with <cash>",
            "* Bad \"x",
            "* A {b}",
            "*",
            "** bold **",
            "* Read <file:x.txt>",
            "* Esc \\\"a\\\"",
            "|a|b|",
            "|1|2|",
            "table: x.csv",
            "___",
            "__",
            "====",
            "----",
            "\"\"\"",
            "words",
            "  * Indented step  ",
            "\t## Tabbed",
            "",
            "",
            "* Say > this < that",
            "*Tight",
        ];
        let usual = [2, 3, 7, 11, 12, 13, 28, 31, 33];
        let mut seed = 0x2545_f491_4f6c_dd1d_u64;
        let mut next = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        let (mut answered, total) = (0, 30_000);
        for _ in 0..total {
            let mut text = String::new();
            // Most files start as a specification does, and half of the lines are usual ones.
            if next() % 4 != 0 {
                text.push_str("# Spec\n");
            }
            for _ in 0..(next() >> 8) % 9 {
                let seed = next();
                let pick = (seed >> 20) as usize;
                text.push_str(lines[if seed % 2 == 0 { usual[pick % usual.len()] } else { pick % lines.len() }]);
                text.push_str(if (seed >> 40) % 16 == 0 { "\r\n" } else { "\n" });
            }
            answered += usize::from(same_as_the_parser(&text, Options::default()));
        }
        assert!(answered > total / 10, "the scanner answered for {answered} of {total}");
        // And the specifications of the test projects of this repository.
        fn walk(dir: &std::path::Path, found: &mut Vec<std::path::PathBuf>) {
            for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
                let path = entry.path();
                if path.is_dir() && !path.ends_with("target") && !path.ends_with("node_modules") {
                    walk(&path, found);
                } else if path.extension().is_some_and(|e| e == "spec") {
                    found.push(path);
                }
            }
        }
        let mut files = Vec::new();
        for dir in ["tests", "templates", "integration", "tools"] {
            walk(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(dir), &mut files);
        }
        assert!(files.len() >= 20, "{} files", files.len());
        let plain =
            files.iter().filter(|file| same_as_the_parser(&std::fs::read_to_string(file).unwrap(), Options::default()));
        println!("{} of {} specifications of the repository are read by the line", plain.count(), files.len());
    }

    /// What the catalog of a large project takes in memory: the IDE gives a plugin 256 MiB.
    /// Run alone: `cargo test --lib memory_of_a_large_project -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn memory_of_a_large_project() {
        use crate::counted::{IN_USE, PEAK};
        use std::sync::atomic::Ordering;
        let mock = MockHost::install();
        project(&mock);
        let count = 20_000;
        for n in 0..count {
            // Ten scenarios of six steps, from two hundred steps with their own values.
            let mut text = format!("# Pay the bill {n}\ntags: team-{}, regression\n\n", n % 40);
            for s in 0..10 {
                text.push_str(&format!("## Case {s} of bill {n}\ntags: TC-{}\n", n * 10 + s));
                for k in 0..6 {
                    let step = (n * 7 + s * 13 + k * 31) % 200;
                    text.push_str(&format!("* Step number {step} of the shop with \"value {n}\" and \"{s}\"\n"));
                }
                text.push('\n');
            }
            mock.add_file(&format!("specs/module-{:02}/TC_{n:05}.spec", n % 50), &text);
        }
        let before = IN_USE.load(Ordering::Relaxed);
        PEAK.store(before, Ordering::Relaxed);
        let mut workspace = Workspace::default();
        let located = workspace.locate("/project/specs/search.spec").unwrap();
        let (host, gauge) = (located.host, located.gauge);
        let reading = Instant::now();
        while !gauge.pump(&host, far()) {}
        println!("read {count} in {:?}", reading.elapsed());
        assert!(gauge.specs().count() >= count, "{}", gauge.specs().count());
        let catalog = IN_USE.load(Ordering::Relaxed) - before;
        {
            let text = host.read_file("/project/specs/module-07/TC_00007.spec").unwrap();
            let clock = Instant::now();
            for _ in 0..2000 {
                drop(host.read_file("/project/specs/module-07/TC_00007.spec"));
            }
            println!("  read_file (mock): {:?} each, {} bytes", clock.elapsed() / 2000, text.len());
            let clock = Instant::now();
            for _ in 0..2000 {
                drop(Document::parse(FileKind::Spec, &text, gauge.config.options(), &NoFiles));
            }
            println!("  parse: {:?} each", clock.elapsed() / 2000);
            let clock = Instant::now();
            for _ in 0..2000 {
                drop(light_facts(&text, gauge.config.options()));
            }
            println!("  read by the line: {:?} each", clock.elapsed() / 2000);
            let doc = Document::parse(FileKind::Spec, &text, gauge.config.options(), &NoFiles);
            let clock = Instant::now();
            for _ in 0..2000 {
                drop(spec_facts(&doc));
            }
            println!("  facts of the parsed: {:?} each", clock.elapsed() / 2000);
            let json = serde_json::to_string(&spec_facts(&doc)).unwrap();
            println!("  facts as JSON: {} bytes", json.len());
        }
        let clock = Instant::now();
        let _ = gauge.definitions("Open {}");
        println!("index of {count}: {:?}", clock.elapsed());
        let clock = Instant::now();
        gauge.relist = Some((Instant::now(), 0));
        let mut calls = 0;
        let mut longest = Duration::ZERO;
        loop {
            let one = Instant::now();
            let done = gauge.pump(&host, far());
            longest = longest.max(one.elapsed());
            calls += 1;
            if done {
                break;
            }
        }
        println!("listed again in {calls} calls, {:?}, longest {longest:?}", clock.elapsed());
        // What the calls that go through the whole catalog take (20,000 specifications
        // here; a hundred thousand take five times as long, the plugin's wasm two to three
        // times more). The IDE gives a question of the editor 50 ms, and stops at 500 ms.
        let time = |name: &str, run: &dyn Fn()| {
            let clock = Instant::now();
            run();
            println!("  {name}: {:?}", clock.elapsed());
        };
        time("files_using (one concept's lens)", &|| {
            drop(gauge.files_using("Step number {} of the shop with {} and {}"))
        });
        time("usage_count", &|| drop(gauge.usage_count("Step number {} of the shop with {} and {}")));
        time("tags (completion)", &|| drop(gauge.tags()));
        time("tags_starting", &|| drop(gauge.tags_starting("TC-12", 40)));
        time("undefined_steps (completion)", &|| drop(gauge.undefined_steps()));
        time("defined_steps (completion)", &|| drop(gauge.defined_steps()));
        time("concepts scan (diagnostics)", &|| drop(gauge.concepts().count()));
        time("run::targets", &|| drop(crate::run::targets(gauge)));
        time("run::catalog", &|| drop(crate::run::catalog(gauge, &[])));
        time("specs search", &|| drop(gauge.specs().filter(|(f, _)| f.to_lowercase().contains("tc_001")).count()));
        gauge.dirty = 1;
        let clock = Instant::now();
        gauge.flush(far());
        println!("  flush of one part: {:?}", clock.elapsed());
        gauge.index.replace(None);
        time("index again", &|| drop(gauge.is_defined("x")));
        let all = IN_USE.load(Ordering::Relaxed) - before;
        let peak = PEAK.load(Ordering::Relaxed) - before;
        let per = |bytes: usize| bytes / count;
        println!(
            "{count} specifications: catalog {} MiB ({} B each), with index {} MiB, peak {} MiB",
            catalog >> 20,
            per(catalog),
            all >> 20,
            peak >> 20
        );
        println!("for 100000: about {} MiB, peak {} MiB", (per(all) * 100_000) >> 20, (per(peak) * 100_000) >> 20);
    }

    #[test]
    fn a_large_project_starts_from_the_cache_of_the_last_session() {
        let mock = MockHost::install();
        project(&mock);
        for n in 0..STORED_FILES + 200 {
            let text = format!("# Bill {n}\ntags: t{}\n\n## Pay {n}\n* Open \"https://example.org\"\n", n % 7);
            mock.add_file(&format!("specs/m{}/TC_{n:05}.spec", n % 9), &text);
        }
        let count = {
            let mut workspace = Workspace::default();
            let located = workspace.locate("/project/specs/search.spec").unwrap();
            let (host, gauge) = (located.host, located.gauge);
            // The concepts and the implementations are read before the specifications.
            while gauge.file_count() < 2 {
                assert!(!gauge.pump(&host, Instant::now()));
            }
            assert!(gauge.is_defined("Open {}") && gauge.specs().count() == 0, "the step files are read first");
            while !gauge.pump(&host, far()) {}
            // Written piece by piece, with the calls that follow.
            while gauge.dirty != 0 {
                gauge.pump(&host, far());
            }
            gauge.file_count()
        };
        // The next session: everything is known before a file of the project is read.
        let mut workspace = Workspace::default();
        let located = workspace.locate("/project/specs/search.spec").unwrap();
        let (host, gauge) = (located.host, located.gauge);
        assert_eq!(gauge.loading.len(), SHARDS as usize);
        while !gauge.loading.is_empty() {
            gauge.pump(&host, Instant::now());
        }
        assert_eq!(gauge.file_count(), count);
        assert!(gauge.is_complete() && gauge.tags().contains(&"t3".to_owned()));
        // Looked at again, nothing is lost or doubled (a file whose size and time are the
        // known ones is not read again: the test host has no times, the desktop suite shows it).
        while !gauge.pump(&host, far()) {}
        assert_eq!(gauge.file_count(), count);
    }

    /// The IDE lists files from an index it fills for a while after a project is opened:
    /// the plugin stood at the 2,000 specifications of the first answer. The list is asked
    /// for again until it is the same twice, only in calls with time; and until then a
    /// large project is not taken for known (a runner would be started for a part of it),
    /// while a small one is at once (its runner was no longer asked: 29 checks failed).
    #[test]
    fn lists_again_while_the_ide_fills_its_index() {
        let mock = MockHost::install();
        project(&mock);
        let spec = |n: usize| format!("# Bill {n}\n\n## Pay {n}\n* Open \"https://example.org\"\n");
        for n in 0..300 {
            mock.add_file(&format!("specs/m{}/TC_{n:05}.spec", n % 9), &spec(n));
        }
        let mut workspace = Workspace::default();
        let located = workspace.locate("/project/specs/search.spec").unwrap();
        let (host, gauge) = (located.host, located.gauge);
        while !gauge.pump(&host, far()) {}
        let first = gauge.file_count();
        // A small project is known with its first list.
        assert!(gauge.may_ask_runner() && gauge.is_listing());
        // The IDE's index has more now.
        for n in 300..1500 {
            mock.add_file(&format!("specs/m{}/TC_{n:05}.spec", n % 9), &spec(n));
        }
        let due = |gauge: &mut GaugeProject| gauge.relist = gauge.relist.map(|(_, still)| (Instant::now(), still));
        // A call that has to answer the editor at once does not list a project again.
        due(gauge);
        assert!(gauge.wants_time());
        gauge.pump(&host, Instant::now());
        assert_eq!(gauge.file_count(), first);
        // A call with time does, and reads what is new.
        while !gauge.pump(&host, far()) || gauge.file_count() == first {}
        assert_eq!(gauge.file_count(), first + 1200);
        // The list grew: it may grow again, and a project this large is not known yet.
        assert!(gauge.is_complete() && !gauge.may_ask_runner());
        due(gauge);
        while gauge.wants_time() {
            gauge.pump(&host, far());
        }
        assert_eq!(gauge.file_count(), first + 1200);
        assert!(gauge.may_ask_runner());
    }

    /// Every question of the editor wrote a part of the cache of a large project (3 to
    /// 4 ms each, while typing): it is written only by calls with time to spare.
    #[test]
    fn writes_the_cache_only_in_calls_with_time() {
        let mock = MockHost::install();
        project(&mock);
        for n in 0..STORED_FILES + 50 {
            mock.add_file(
                &format!("specs/m{}/TC_{n:05}.spec", n % 9),
                &format!("# Bill {n}\n\n## Pay {n}\n* Open \"x\"\n"),
            );
        }
        let mut workspace = Workspace::default();
        let located = workspace.locate("/project/specs/search.spec").unwrap();
        let (host, gauge) = (located.host, located.gauge);
        while !gauge.pump(&host, far()) {}
        while gauge.dirty != 0 {
            gauge.pump(&host, far());
        }
        // A file changes, as with every key typed.
        mock.add_file(
            "specs/m0/TC_00000.spec",
            "# Bill 0 again\n\n## Pay 0\n* Open \"y\"\n\n## Refund\n* Open \"z\"\n",
        );
        gauge.refresh(&host, "specs/m0/TC_00000.spec", true);
        let dirty = gauge.dirty;
        assert_ne!(dirty, 0);
        for _ in 0..5 {
            gauge.pump(&host, Instant::now() + Duration::from_millis(12));
        }
        assert_eq!(gauge.dirty, dirty, "a question of the editor writes nothing");
        gauge.pump(&host, far());
        assert_eq!(gauge.dirty, 0);
    }

    /// The text of a step was kept once for every specification that uses it (a hundred
    /// thousand specifications went over the memory the IDE gives a plugin), then once for
    /// the project. Now the steps of a specification are not kept at all: a project is
    /// opened without them, by the line and by the parser alike.
    #[test]
    fn keeps_no_step_of_a_specification() {
        let mock = MockHost::install();
        project(&mock);
        for n in 0..200 {
            mock.add_file(
                &format!("specs/TC_{n:03}.spec"),
                &format!("# Bill {n}\n\n## Pay {n}\n* Wait \"{n}\" seconds\n* Nobody wrote this\n"),
            );
        }
        // One the parser reads (a table).
        mock.add_file("specs/table.spec", "# T\n\n|a|\n|-|\n|1|\n\n## One\n* Wait <a> seconds\n");
        let mut workspace = Workspace::default();
        let located = workspace.locate("/project/specs/search.spec").unwrap();
        let (host, gauge) = (located.host, located.gauge);
        while !gauge.pump(&host, far()) {}
        assert_eq!(gauge.specs().count(), 202);
        assert!(gauge.specs().all(|(_, spec)| spec.steps.is_empty()));
        assert!(!gauge.is_used("Wait {} seconds") && gauge.usage_count("Nobody wrote this") == 0);
        // What a concept uses is known: concepts are read for what they are made of.
        assert!(gauge.is_used("Type {}"));
    }

    /// Close to the memory the IDE gives a plugin (it stops one that asks for more),
    /// reading stops and says so; what is known stays usable.
    #[test]
    fn stops_reading_when_memory_is_short() {
        let mock = MockHost::install();
        project(&mock);
        for n in 0..400 {
            mock.add_file(&format!("specs/TC_{n:03}.spec"), &format!("# Bill {n}\n\n## Pay {n}\n* Open \"x\"\n"));
        }
        let mut workspace = Workspace::default();
        let located = workspace.locate("/project/specs/search.spec").unwrap();
        let (host, gauge) = (located.host, located.gauge);
        while gauge.file_count() < 50 {
            gauge.pump(&host, Instant::now());
        }
        let known = gauge.file_count();
        assert!(gauge.pending() > 0 && !gauge.is_full());
        MEMORY_SHORT.set(true);
        for _ in 0..3 {
            assert!(!gauge.pump(&host, far()));
        }
        MEMORY_SHORT.set(false);
        assert!(gauge.is_full() && !gauge.is_complete());
        assert_eq!(gauge.file_count(), known, "nothing more is taken in");
        assert!(gauge.is_defined("Open {}"), "what is known is still there");
    }

    #[test]
    fn stops_reading_by_itself_after_the_limit() {
        let mock = MockHost::install();
        project(&mock);
        let mut workspace = Workspace::default();
        let located = workspace.locate("/project/specs/search.spec").unwrap();
        let (host, gauge) = (located.host, located.gauge);
        assert!(!gauge.pump(&host, Instant::now()));
        let known = gauge.file_count();
        // Five minutes later, with files left.
        gauge.since = Instant::now().checked_sub(READ_LIMIT);
        assert!(gauge.is_paused());
        assert!(!gauge.pump(&host, far()));
        assert_eq!(gauge.file_count(), known, "nothing is read by itself any more");
        // A folder the user opens is read, and asking for the whole project reads on.
        gauge.read_folder(&host, "specs/concepts", far());
        assert!(gauge.file_count() > known || gauge.pending() == 0);
        gauge.resume();
        while !gauge.pump(&host, far()) {}
        assert!(gauge.is_complete() && !gauge.is_paused());
    }

    /// Patterns as the IDE reads them, as far as [`find_all`] writes them: `**/`, `*`, a class
    /// `[!…]` and plain text.
    fn matches(glob: &str, path: &str) -> bool {
        // `{a,b}`: one of them.
        if let (Some(open), Some(close)) = (glob.find('{'), glob.find('}')) {
            let (before, after) = (&glob[..open], &glob[close + 1..]);
            return glob[open + 1..close].split(',').any(|one| matches(&format!("{before}{one}{after}"), path));
        }
        fn go(p: &[char], s: &[char]) -> bool {
            match p {
                [] => s.is_empty(),
                ['*', '*', '/', rest @ ..] => {
                    go(rest, s) || s.iter().position(|c| *c == '/').is_some_and(|i| go(p, &s[i + 1..]))
                }
                ['*', rest @ ..] => (0..=s.len()).take_while(|&i| i == 0 || s[i - 1] != '/').any(|i| go(rest, &s[i..])),
                ['[', '!', rest @ ..] => {
                    let end = rest.iter().position(|c| *c == ']').unwrap();
                    !s.is_empty() && s[0] != '/' && !rest[..end].contains(&s[0]) && go(&rest[end + 1..], &s[1..])
                }
                ['[', rest @ ..] if rest.contains(&']') => {
                    let end = rest.iter().position(|c| *c == ']').unwrap();
                    !s.is_empty() && rest[..end].contains(&s[0]) && go(&rest[end + 1..], &s[1..])
                }
                [c, rest @ ..] => s.first() == Some(c) && go(rest, &s[1..]),
            }
        }
        go(&glob.chars().collect::<Vec<_>>(), &path.chars().collect::<Vec<_>>())
    }

    #[test]
    fn lists_more_files_than_the_ide_gives_for_one_pattern() {
        // 2 500 specifications where one pattern gives 100: names with a long common start, as
        // teams number them, names in Vietnamese, names that start with a character of patterns.
        let mut files: Vec<String> = (0..2300).map(|n| format!("specs/m{}/TC_{n:05}.spec", n % 7)).collect();
        files.extend((0..150).map(|n| format!("specs/Đăng nhập {n}.spec")));
        files.extend((0..40).map(|n| format!("specs/[x]{n}.spec")));
        files.extend(["specs/TC_.spec", "specs/TC_0.spec", "specs/a-b.spec", "notes/TC_1.cpt"].map(str::to_owned));
        files.extend((0..6).map(|n| format!("other/TC_{n}.spec")));
        let asked = std::cell::Cell::new(0);
        let find = |glob: &str| {
            asked.set(asked.get() + 1);
            // In no order of names, as the index of the IDE gives them.
            let mut all: Vec<&String> = files.iter().filter(|f| matches(glob, f)).collect();
            all.sort_by_key(|f| f.bytes().rev().map(u64::from).sum::<u64>());
            all.into_iter().take(100).cloned().collect::<Vec<_>>()
        };
        let mut got = find_all(&find, "specs/", "spec", 100);
        got.sort();
        got.dedup();
        let mut expected: Vec<String> =
            files.iter().filter(|f| f.starts_with("specs/") && f.ends_with(".spec")).cloned().collect();
        expected.sort();
        assert_eq!(got.len(), expected.len());
        assert_eq!(got, expected);
        assert!(asked.get() < 400, "{} patterns", asked.get());
        // A project below the limit is one question.
        asked.set(0);
        assert_eq!(find_all(&find, "other/", "spec", 100).len(), 6);
        assert_eq!(asked.get(), 1);
    }

    /// What listing costs: a question whose answer is not cut makes the IDE go through
    /// every file of the project. A hundred thousand numbered specifications took 135
    /// questions when each part was one more character of the name.
    #[test]
    fn lists_a_hundred_thousand_files_with_few_questions() {
        let files: Vec<String> = (0..100_000).map(|n| format!("specs/module-{:02}/TC_{n:05}.spec", n % 50)).collect();
        let (asked, whole) = (std::cell::Cell::new(0), std::cell::Cell::new(0));
        let find = |glob: &str| {
            // The names here are plain: a pattern is told from its text alone.
            let names = glob.strip_prefix("specs/**/").unwrap().strip_suffix(".spec").unwrap();
            let one = |names: &str, name: &str| match names.split_once('[') {
                None => name.starts_with(names.trim_end_matches('*')) && (names.ends_with('*') || name == names),
                Some((start, class)) => {
                    let (class, _) = class.split_once(']').unwrap();
                    let next = name.strip_prefix(start).and_then(|rest| rest.chars().next());
                    next.is_some_and(|c| class.strip_prefix('!').map_or(class.contains(c), |not| !not.contains(c)))
                }
            };
            let any = |name: &str| names.trim_matches(['{', '}']).split(',').any(|names| one(names, name));
            let stem = |file: &String| file[16..file.len() - 5].to_owned();
            let found: Vec<String> = files.iter().filter(|f| any(&stem(f))).take(10_000).cloned().collect();
            asked.set(asked.get() + 1);
            whole.set(whole.get() + usize::from(found.len() < 10_000));
            found
        };
        let mut got = find_all(&find, "specs/", "spec", 10_000);
        got.sort();
        got.dedup();
        assert_eq!(got.len(), files.len());
        assert!(
            whole.get() <= 25 && asked.get() <= 60,
            "{} questions, {} of them through every file",
            asked.get(),
            whole.get()
        );
        println!("{} questions, {} of them through every file", asked.get(), whole.get());
    }

    #[test]
    fn builds_the_catalog() {
        let mock = MockHost::install();
        project(&mock);
        let mut workspace = Workspace::default();
        let located = workspace.locate("/project/specs/search.spec").unwrap();
        let (host, gauge) = (located.host, located.gauge);
        assert!(!gauge.is_complete());
        assert!(gauge.pump(&host, far()));
        assert!(gauge.is_complete() && gauge.is_settled());
        assert_eq!(gauge.file_count(), 3);

        let open = gauge.definitions("Open {}");
        assert_eq!(open.len(), 1);
        assert_eq!((open[0].file.as_str(), open[0].line, open[0].concept), ("src/test/java/Steps.java", 1, false));
        assert_eq!((open[0].start, open[0].end), (11, 21));
        assert_eq!(open[0].name.as_deref(), Some("open"));
        assert_eq!(open[0].params, ["url"]);

        let login = gauge.definitions("Login as {}");
        assert!(login[0].concept);
        assert_eq!(
            (login[0].file.as_str(), login[0].line, login[0].start, login[0].end),
            ("specs/concepts/login.cpt", 0, 2, 17)
        );
        assert!(gauge.is_defined("Find {} on {}"), "an alias is a step of its own");
        assert!(!gauge.is_defined("Undefined step"));
        assert!(gauge.is_used("Type {}"), "a step used by a concept is used");
        assert!(!gauge.is_used("Find {} on {}"));
        // (A step only a specification uses is not in the catalog.)
        assert!(gauge.undefined_steps().is_empty());
        assert_eq!(gauge.tags(), ["fast", "smoke", "web"]);
        let specs: Vec<_> =
            gauge.specs().map(|(file, spec)| (file, spec.heading.as_str(), spec.count as usize)).collect();
        assert_eq!(specs, [("specs/search.spec", "Search", 2)]);
        assert_eq!(gauge.implementation_files(), [("src/test/java/Steps.java".to_owned(), 4)]);
        assert_eq!(gauge.concepts().count(), 1);
        assert_eq!(gauge.implementations().count(), 4);
    }

    #[test]
    fn the_catalog_survives_a_new_instance() {
        let mock = MockHost::install();
        project(&mock);
        {
            let mut workspace = Workspace::default();
            let located = workspace.locate("/project/specs/search.spec").unwrap();
            located.gauge.pump(&located.host, far());
        }
        assert!(mock.storage().contains_key("catalog:/project"));
        let mut workspace = Workspace::default();
        let located = workspace.locate("/project/specs/search.spec").unwrap();
        assert!(located.gauge.is_complete(), "what was stored is usable at once");
        assert!(!located.gauge.is_settled(), "but the files are checked again");
        assert!(located.gauge.is_defined("Open {}"));
    }

    #[test]
    fn follows_file_changes() {
        let mock = MockHost::install();
        project(&mock);
        let mut workspace = Workspace::default();
        {
            let located = workspace.locate("/project/specs/search.spec").unwrap();
            located.gauge.pump(&located.host, far());
        }
        assert!(mock.path_subscriptions().contains_key("files-changed"));
        mock.add_file("specs/concepts/login.cpt", "# Sign in as <user>\n* Type <user>\n");
        mock.add_file("specs/new.spec", "# New\n## S\n* Sign in as \"x\"\n");
        workspace.files_changed(&FilesChanged {
            project: Some("/project".into()),
            generation: Some(2),
            created: vec!["/project/specs/new.spec".into()],
            modified: vec!["/project/specs/concepts/login.cpt".into()],
            removed: vec!["/project/src/test/java/Steps.java".into()],
        });
        let located = workspace.locate("/project/specs/new.spec").unwrap();
        let gauge = located.gauge;
        assert!(gauge.is_defined("Sign in as {}") && !gauge.is_defined("Login as {}"));
        assert!(!gauge.is_defined("Open {}"), "the implementations went with their file");
        assert_eq!(gauge.specs().count(), 2);
    }

    #[test]
    fn unsaved_text_counts() {
        let mock = MockHost::install();
        project(&mock);
        let mut workspace = Workspace::default();
        let located = workspace.locate("/project/specs/concepts/login.cpt").unwrap();
        located.gauge.pump(&located.host, far());
        located.gauge.note_text(&located.rel, "# Log in as <user>\n* Type <user>\n");
        assert!(located.gauge.is_defined("Log in as {}") && !located.gauge.is_defined("Login as {}"));
    }

    #[test]
    fn nested_and_missing_projects() {
        let mock = MockHost::install();
        mock.add_file("web/manifest.json", r#"{"name": "a web app manifest"}"#);
        mock.add_file("tests/e2e/manifest.json", r#"{"Language": "python"}"#);
        mock.add_file("tests/e2e/specs/a.spec", "# A\n## S\n* Step one\n");
        mock.add_file("tests/e2e/step_impl/steps.py", "@step(\"Step one\")\ndef one():\n    pass\n");
        mock.add_file("src/app.py", "@step(\"Not in the Gauge project\")\ndef x(): pass\n");
        let mut workspace = Workspace::default();
        assert!(workspace.locate("/project/src/app.py").is_none());
        assert_eq!(workspace.knows("/project/src/app.py"), Some(false));
        assert_eq!(workspace.knows("/project/src/new.spec"), None);
        assert_eq!(workspace.knows("/elsewhere/a.py"), None);
        assert!(workspace.at_root("/project").is_none());
        let located = workspace.locate("/project/tests/e2e/specs/a.spec").unwrap();
        assert_eq!((located.gauge.prefix.as_str(), located.rel.as_str()), ("tests/e2e", "specs/a.spec"));
        located.gauge.pump(&located.host, far());
        assert!(located.gauge.is_defined("Step one"));
        assert!(!located.gauge.is_defined("Not in the Gauge project"));
        assert_eq!(located.gauge.absolute("specs/a.spec"), "/project/tests/e2e/specs/a.spec");
    }

    #[test]
    fn data_files() {
        let mock = MockHost::install();
        project(&mock);
        mock.add_file("data/users.csv", "\u{feff}# the users\nname,\"full, name\",age\nalice,Alice A,3\n");
        // As `gauge validate` has it: names are not trimmed, a row that does not fit or a
        // quote out of place makes the file no table at all.
        mock.add_file("data/spaced.csv", "name , age\namy,3\n");
        mock.add_file("data/uneven.csv", "a,b\n1,2\n3\n");
        mock.add_file("data/quote.csv", "name, \"full\" ,age\na,b,c\n");
        mock.add_file("data/notes.txt", "hello");
        let mut workspace = Workspace::default();
        let located = workspace.locate("/project/specs/search.spec").unwrap();
        let host = located.host;
        let files = located.gauge.files(&host);
        assert_eq!(
            files.csv_headers("data/users.csv"),
            Resolved::Known(vec!["name".to_owned(), "full, name".to_owned(), "age".to_owned()])
        );
        assert_eq!(files.csv_headers("data/spaced.csv"), Resolved::Known(vec!["name ".to_owned(), " age".to_owned()]));
        assert_eq!(
            files.csv_headers("data/uneven.csv"),
            Resolved::Missing("data/uneven.csv: row 2 has 1 value for 2 columns".into())
        );
        assert!(
            matches!(files.csv_headers("data/quote.csv"), Resolved::Missing(why) if why.contains("line 1: a quote"))
        );
        // An absolute path is a place on the disk, not in the project.
        assert_eq!(files.csv_headers("/project/data/users.csv"), files.csv_headers("data/users.csv"));
        assert_eq!(files.csv_headers("/users.csv"), Resolved::Unknown);
        assert_eq!(files.file("data/notes.txt"), Resolved::Known(()));
        assert_eq!(files.file("data/none.txt"), Resolved::Missing("File /project/data/none.txt doesn't exist.".into()));
        assert!(matches!(files.csv_headers("none.csv"), Resolved::Missing(_)));
        assert_eq!(files.file("../outside.txt"), Resolved::Unknown);
    }
}
