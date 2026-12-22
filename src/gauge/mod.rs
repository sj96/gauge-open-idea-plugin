//! The Gauge language itself, independent of the IDE: specification and concept files, step
//! text, formatting.

pub mod format;
pub mod impls;
pub mod parse;
pub mod props;
pub mod scan;
pub mod step;
pub mod text;

pub use parse::{Document, FileKind, Options};
