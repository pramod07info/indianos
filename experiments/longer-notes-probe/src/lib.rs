#![no_std]
//! Host/target harness for the same candidate source that can be
//! integrated into the native Notes service. No production import yet.
#[path="../../../userland/rust/src/ui/terminal/terminal_fs.rs"]
mod terminal_fs;
#[path="../../../userland/rust/src/ui/notes/long_document/mod.rs"]
mod long_document;
pub use long_document::*;
