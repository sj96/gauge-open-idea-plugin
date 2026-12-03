//! The Gauge language itself, independent of the IDE: specification and concept files, step
//! text, formatting.

pub mod format;
pub mod parse;
pub mod step;
pub mod text;

pub use parse::{Document, FileKind, Options};
