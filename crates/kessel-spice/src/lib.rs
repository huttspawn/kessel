//! Spice's ontology and its byte store.
//!
//! The ontology is spice's tables, kept as migratr migrations in [`MIGRATIONS_DIR`]; the app's
//! build gathers them with rannoch's into the one schema its store opens. [`Spice`] writes the
//! rows kessel-proc's processors send, each send in one transaction. The byte store,
//! [`ByteStore`], keeps the raw bytes of each unit spice decodes once, by their sha256,
//! compressed, on disk outside SQLite.

mod byte_store;
mod rows;

use std::io;
use std::path::PathBuf;

pub use byte_store::ByteStore;
pub use rows::Spice;

/// Where this crate's migratr migrations directory is, for the app's `build.rs`.
pub const MIGRATIONS_DIR: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/migrations");

/// Why spice could not keep a unit's bytes or a processor's rows.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// A read or write under the byte store's root failed.
    #[error("byte store: {path}: {source}")]
    Io {
        /// The file or directory the failure was at.
        path: PathBuf,
        /// The failure.
        source: io::Error,
    },
    /// A row sent is not one spice can write: its table or a column is not a plain name, it is
    /// not an object, or a value does not fit a column.
    #[error("spice: {0}")]
    Row(String),
    /// SQLite refused a row or the transaction.
    #[error("spice: {0}")]
    Sql(#[from] rusqlite::Error),
}
