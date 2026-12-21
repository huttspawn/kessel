//! The content-addressed byte store: each unit's raw bytes once, by their sha256, compressed with
//! zstd, at `<root>/<first two hex digits of the sha256>/<sha256>.zst`.

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use sha2::{Digest, Sha256};

use crate::Error;

/// The writes this process has begun, which number their partial files.
static WRITES: AtomicU64 = AtomicU64::new(0);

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
        // that the store would later take for the unit's bytes. Each write has a partial file of
        // its own, so two threads putting the same bytes at once each rename a whole file.
        let n = WRITES.fetch_add(1, Ordering::Relaxed);
        let partial = path.with_extension(format!("zst.{}.{n}.partial", std::process::id()));
        fs::write(&partial, compressed).map_err(io(&partial))?;
        fs::rename(&partial, &path).map_err(io(&path))?;
        Ok(hash)
    }

    /// The bytes the store holds under `hash` (lowercase hex sha256), decompressed.
    ///
    /// # Errors
    /// [`Error::Io`] when the store holds no file for `hash` or its file cannot be read or
    /// decompressed.
    pub fn get(&self, hash: &str) -> Result<Vec<u8>, Error> {
        let path = self.path(hash);
        let io = |source| Error::Io {
            path: path.clone(),
            source,
        };
        let compressed = fs::read(&path).map_err(io)?;
        zstd::decode_all(compressed.as_slice()).map_err(io)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::ByteStore;

    #[test]
    fn get_gives_back_the_bytes_put_stored() {
        let root =
            std::env::temp_dir().join(format!("kessel-byte-store-get-{}", std::process::id()));
        let store = ByteStore::new(&root);
        let hash = store.put(b"cnv.test.alex.taxi").unwrap();
        assert_eq!(store.get(&hash).unwrap(), b"cnv.test.alex.taxi");
        assert!(store.get(&"0".repeat(64)).is_err());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn the_same_bytes_put_at_once_by_many_threads_are_stored_once() {
        let root =
            std::env::temp_dir().join(format!("kessel-byte-store-many-{}", std::process::id()));
        let store = ByteStore::new(&root);
        for round in 0..20_u64 {
            // Bytes that do not compress to nothing, other in each round.
            let mut x = round + 1;
            let bytes: Vec<u8> = (0..1 << 16)
                .map(|_| {
                    x ^= x << 13;
                    x ^= x >> 7;
                    x ^= x << 17;
                    x.to_le_bytes()[0]
                })
                .collect();
            std::thread::scope(|scope| {
                let puts: Vec<_> = (0..16).map(|_| scope.spawn(|| store.put(&bytes))).collect();
                for put in puts {
                    put.join().unwrap().unwrap();
                }
            });
            let hash = store.put(&bytes).unwrap();
            assert_eq!(store.get(&hash).unwrap(), bytes);
        }
        let partial = |path: &std::path::Path| path.to_string_lossy().ends_with(".partial");
        for shard in std::fs::read_dir(&root).unwrap() {
            for file in std::fs::read_dir(shard.unwrap().path()).unwrap() {
                assert!(!partial(&file.unwrap().path()));
            }
        }
        std::fs::remove_dir_all(root).unwrap();
    }
}
