//! What the plugin shows and does in editors of specification and concept files.

pub mod actions;
pub mod completion;
pub mod diagnostics;
pub mod features;
pub mod index;
pub mod syntax;
pub mod table;

use crate::gauge::parse::{Document, FileKind, NoFiles};
use crate::gauge::text::LineIndex;
use crate::paths;
use crate::project::{GaugeProject, Kind, Workspace};
use openidea_plugin::{Position, Project, Range};
use std::rc::Rc;
use std::time::{Duration, Instant};

/// The last file parsed: the providers of one editor version share one parse.
pub struct Cached {
    path: String,
    version: u64,
    len: usize,
    doc: Rc<Document>,
}

/// A specification or concept file an editor shows, and the Gauge project around it.
pub struct Ctx<'a> {
    /// Absolute, with `/`.
    pub path: String,
    pub text: &'a str,
    pub index: LineIndex<'a>,
    pub kind: FileKind,
    pub doc: Rc<Document>,
    /// The IDE project, when the file is in a Gauge project.
    pub host: Option<Project>,
    pub gauge: Option<&'a GaugeProject>,
    /// The file relative to the Gauge project.
    pub rel: String,
}

impl<'a> Ctx<'a> {
    /// The file at `path` when it is a specification or a concept file. The catalog of its
    /// project is read on for `budget`, and takes the steps of `text`.
    pub fn open(
        workspace: &'a mut Workspace,
        cache: &mut Option<Cached>,
        path: &str,
        version: Option<u64>,
        text: &'a str,
        budget: Duration,
    ) -> Option<Self> {
        let path = paths::normalize(path);
        let cached = cache
            .as_ref()
            .filter(|c| Some(c.version) == version && c.path == path && c.len == text.len())
            .map(|c| c.doc.clone());
        let (kind, doc, host, gauge, rel) = match workspace.locate(&path) {
            Some(located) => {
                let kind = match located.gauge.config.kind_of(&located.rel)? {
                    Kind::Spec => FileKind::Spec,
                    Kind::Concept => FileKind::Concept,
                    Kind::Impl(_) => return None,
                };
                let (host, gauge, rel) = (located.host, located.gauge, located.rel);
                gauge.pump(&host, Instant::now() + budget);
                gauge.note_text(&rel, text);
                let doc = cached.unwrap_or_else(|| {
                    let options = gauge.config.options();
                    Rc::new(Document::parse(kind, text, options, &gauge.files(&host)))
                });
                (kind, doc, Some(host), Some(&*gauge), rel)
            }
            None => {
                let kind = match paths::extension(&path).to_ascii_lowercase().as_str() {
                    "spec" => FileKind::Spec,
                    "cpt" => FileKind::Concept,
                    _ => return None,
                };
                let doc = cached.unwrap_or_else(|| Rc::new(Document::parse(kind, text, Default::default(), &NoFiles)));
                (kind, doc, None, None, String::new())
            }
        };
        if let Some(version) = version {
            *cache = Some(Cached { path: path.clone(), version, len: text.len(), doc: doc.clone() });
        }
        Some(Self { path, text, index: LineIndex::new(text), kind, doc, host, gauge, rel })
    }

    pub fn range(&self, span: std::ops::Range<usize>) -> Range {
        self.index.range(span)
    }

    pub fn offset(&self, at: Position) -> usize {
        self.index.offset(at)
    }

    /// The range of whole lines, without the line break of the last.
    pub fn lines(&self, from: usize, to: usize) -> Range {
        self.index.range(self.index.line_span(from).start..self.index.line_span(to).end)
    }
}
