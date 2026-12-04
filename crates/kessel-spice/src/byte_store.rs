//! The content-addressed byte store: each unit's raw bytes once, by their sha256, compressed with
//! zstd, at `<root>/<first two hex digits of the sha256>/<sha256>.zst`.

use std::fmt::Write as _;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

/// Why the byte store could not write a unit.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// A read or write under the store root failed.
    #[error("byte store: {path}: {source}")]
    Io {
        /// The file or directory the failure was at.
        path: PathBuf,
        /// The failure.
        source: io::Error,
    },
}

/// The byte store under one root directory, the one kessel's setting names.
#[derive(Debug, Clone)]
pub struct ByteStore {
    root: PathBuf,
}

impl ByteStore {
    /// The byte store whose files sit under `root`.
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// Where the bytes whose sha256 is `hash` (lowercase hex) are stored:
    /// `<root>/<first two hex digits>/<hash>.zst`.
    #[must_use]
    pub fn path(&self, hash: &str) -> PathBuf {
        let shard = hash.get(..2).unwrap_or(hash);
        self.root.join(shard).join(format!("{hash}.zst"))
    }

    /// Stores `bytes` compressed under their sha256, unless the store already holds them, and
    /// returns that sha256 as lowercase hex.
    ///
    /// # Errors
    /// [`Error::Io`] when the file or its directory cannot be written.
    pub fn put(&self, bytes: &[u8]) -> Result<String, Error> {
        let hash = Sha256::digest(bytes)
            .iter()
            .fold(String::with_capacity(64), |mut hex, b| {
                let _ = write!(hex, "{b:02x}");
                hex
            });
        let path = self.path(&hash);
        if path.exists() {
            return Ok(hash);
        }
        let io = |path: &Path| {
            let path = path.to_owned();
            move |source| Error::Io { path, source }
        };
        let dir = path.parent().unwrap_or(&self.root);
        fs::create_dir_all(dir).map_err(io(dir))?;
        let compressed = zstd::encode_all(bytes, 0).map_err(io(&path))?;
        // Written beside its final name and renamed, so a write cut short never leaves a file
        // that the store would later take for the unit's bytes.
        let partial = path.with_extension(format!("zst.{}.partial", std::process::id()));
        fs::write(&partial, compressed).map_err(io(&partial))?;
        fs::rename(&partial, &path).map_err(io(&path))?;
        Ok(hash)
    }
}
