//! Spice's ontology and its byte store.
//!
//! The ontology is spice's tables, kept as migratr migrations in [`MIGRATIONS_DIR`]; the app's
//! build gathers them with rannoch's into the one schema its store opens. The byte store,
//! [`ByteStore`], keeps the raw bytes of each unit spice decodes once, by their sha256,
//! compressed, on disk outside SQLite.

mod byte_store;

pub use byte_store::{ByteStore, Error};

/// Where this crate's migratr migrations directory is, for the app's `build.rs`.
pub const MIGRATIONS_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/migrations");
