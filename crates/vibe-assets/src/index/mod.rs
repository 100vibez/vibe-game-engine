//! Index file format support.
//!
//! Index files map asset GUIDs to their locations within pack files,
//! enabling fast asset lookup without scanning pack contents.

mod header;
mod reader;
mod writer;

pub use header::*;
pub use reader::*;
pub use writer::*;
