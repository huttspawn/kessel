//! MYP archives (.tor): a 40-byte header, then a linked list of file tables, each a 12-byte header
//! and 34-byte entries. The header's u32 at byte 28, which FR-KESSEL-028 records as the number of
//! file tables, is not the length of the list in 67 of the live install's 101 archives, so the
//! list is followed to its end and not bounded by it. An entry's bytes start at its position plus its header size and run for
//! its packed size; flag 0 is stored, flag 1 is Zstandard when the bytes start with the zstd magic
//! and zlib only when they do not.

use std::collections::HashSet;
use std::fs::File;
use std::io::{Read as _, Seek as _, SeekFrom};
use std::path::{Path, PathBuf};

use crate::Error;

/// The zstd frame magic, 28 B5 2F FD.
pub(crate) const ZSTD_MAGIC: [u8; 4] = [0x28, 0xB5, 0x2F, 0xFD];

/// The most packed bytes the first block of a zstd frame can take: its frame header (at most 18
/// bytes), its block header (3) and a block of at most 128 KB.
const FIRST_BLOCK: u64 = 128 * 1024 + 32;

/// One archive: its file name, what its header gives, and its entries.
#[derive(Debug)]
pub struct Archive {
    /// The archive's file name.
    pub name: String,
    /// The header's u32 at byte 28, as read.
    pub file_tables: u32,
    /// The header's u32 at byte 24.
    pub file_count: u32,
    /// Every entry of every file table, in table order.
    pub entries: Vec<Entry>,
    file: File,
    path: PathBuf,
}

/// One file entry of an archive's file tables.
#[derive(Debug, Clone)]
pub struct Entry {
    /// Where the entry's per-file header starts in the archive.
    pub position: u64,
    /// The per-file header's size; the entry's bytes follow it.
    pub header_size: u32,
    /// The entry's bytes as the archive holds them.
    pub packed_size: u32,
    /// The entry's bytes decompressed.
    pub size: u32,
    /// The lookup3 of the entry's path.
    pub key: u64,
    /// The entry's crc32.
    pub crc32: u32,
    /// The compression flag: 0 stored, 1 compressed.
    pub compression: u16,
}

fn u32_at(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

fn u64_at(b: &[u8], at: usize) -> u64 {
    let mut eight = [0; 8];
    eight.copy_from_slice(&b[at..at + 8]);
    u64::from_le_bytes(eight)
}

impl Archive {
    /// Reads the header and every file table of the archive at `path`; an entry at position 0 is
    /// an empty slot and is not an entry.
    ///
    /// # Errors
    /// [`Error::Io`] when the file cannot be read and [`Error::Archive`] when it is not an MYP
    /// archive or its file table list returns to a table it has been through.
    pub fn open(path: &Path) -> Result<Self, Error> {
        let io = |source| Error::Io {
            path: path.to_owned(),
            source,
        };
        let mut file = File::open(path).map_err(io)?;
        let mut header = [0; 40];
        file.read_exact(&mut header).map_err(io)?;
        if &header[..3] != b"MYP" {
            return Err(Error::Archive(path.to_owned(), "no MYP magic".to_owned()));
        }
        let mut table = u64_at(&header, 12);
        let (file_count, file_tables) = (u32_at(&header, 24), u32_at(&header, 28));
        let mut entries = Vec::new();
        let mut seen = HashSet::new();
        while table != 0 {
            if !seen.insert(table) {
                return Err(Error::Archive(
                    path.to_owned(),
                    format!("the file table list returns to {table}"),
                ));
            }
            file.seek(SeekFrom::Start(table)).map_err(io)?;
            let mut head = [0; 12];
            file.read_exact(&mut head).map_err(io)?;
            let count = usize::try_from(u32_at(&head, 0)).unwrap_or(usize::MAX);
            let mut slots = vec![0; count.saturating_mul(34)];
            file.read_exact(&mut slots).map_err(io)?;
            entries.extend(slots.as_chunks::<34>().0.iter().filter_map(|e| {
                let position = u64_at(e, 0);
                (position != 0).then(|| Entry {
                    position,
                    header_size: u32_at(e, 8),
                    packed_size: u32_at(e, 12),
                    size: u32_at(e, 16),
                    key: u64_at(e, 20),
                    crc32: u32_at(e, 28),
                    compression: u16::from_le_bytes([e[32], e[33]]),
                })
            }));
            table = u64_at(&head, 4);
        }
        Ok(Self {
            name: path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
            file_tables,
            file_count,
            entries,
            file,
            path: path.to_owned(),
        })
    }

    /// Up to `n` packed bytes of `entry`.
    fn packed(&mut self, entry: &Entry, n: u64) -> Result<Vec<u8>, Error> {
        let io = |source| Error::Io {
            path: self.path.clone(),
            source,
        };
        let at = entry.position + u64::from(entry.header_size);
        self.file.seek(SeekFrom::Start(at)).map_err(io)?;
        let mut packed = Vec::new();
        (&mut self.file)
            .take(n.min(u64::from(entry.packed_size)))
            .read_to_end(&mut packed)
            .map_err(io)?;
        Ok(packed)
    }

    /// The bytes of `entry`, decompressed.
    ///
    /// # Errors
    /// [`Error::Io`] when the archive cannot be read and [`Error::Archive`] when the entry does
    /// not decompress.
    pub fn read(&mut self, entry: &Entry) -> Result<Vec<u8>, Error> {
        let packed = self.packed(entry, u64::MAX)?;
        decompress(entry, &packed).map_err(|e| self.entry_error(entry, &e))
    }

    /// The first `n` bytes of `entry`, decompressed, or fewer when the entry is shorter. A zstd
    /// entry decodes only its first block, so `n` is at most a block (128 KB).
    ///
    /// # Errors
    /// As [`Archive::read`].
    pub fn head(&mut self, entry: &Entry, n: u64) -> Result<Vec<u8>, Error> {
        let packed = self.packed(entry, FIRST_BLOCK)?;
        let mut head = Vec::new();
        let read = match (entry.compression, packed.starts_with(&ZSTD_MAGIC)) {
            (0, _) => {
                head.extend(packed.iter().take(usize::try_from(n).unwrap_or(usize::MAX)));
                Ok(())
            }
            (1, true) => zstd::stream::read::Decoder::with_buffer(packed.as_slice())
                .and_then(|d| d.take(n).read_to_end(&mut head).map(drop)),
            (1, false) => flate2::read::ZlibDecoder::new(packed.as_slice())
                .take(n)
                .read_to_end(&mut head)
                .map(drop),
            (flag, _) => return Err(self.entry_error(entry, &format!("compression flag {flag}"))),
        };
        read.map_err(|e| self.entry_error(entry, &e))?;
        Ok(head)
    }

    fn entry_error(&self, entry: &Entry, why: &dyn std::fmt::Display) -> Error {
        Error::Archive(
            self.path.clone(),
            format!("entry {:016x}: {why}", entry.key),
        )
    }
}

/// `packed` as `entry`'s compression flag says: 0 stored; 1 Zstandard when the bytes start with
/// the zstd magic, else zlib.
fn decompress(entry: &Entry, packed: &[u8]) -> Result<Vec<u8>, String> {
    match (entry.compression, packed.starts_with(&ZSTD_MAGIC)) {
        (0, _) => Ok(packed.to_vec()),
        (1, true) => zstd::decode_all(packed).map_err(|e| format!("zstd: {e}")),
        (1, false) => {
            let mut out = Vec::with_capacity(usize::try_from(entry.size).unwrap_or(0));
            flate2::read::ZlibDecoder::new(packed)
                .read_to_end(&mut out)
                .map_err(|e| format!("zlib: {e}"))?;
            Ok(out)
        }
        (flag, _) => Err(format!("compression flag {flag}")),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::Archive;

    /// An archive whose header gives `file_count` at byte 24 and `file_tables` at byte 28, and
    /// whose chain is two tables of one stored entry each.
    fn archive(file_count: u32, file_tables: u32) -> Vec<u8> {
        let mut b = b"MYP\0".to_vec();
        b.resize(40, 0);
        b[12..20].copy_from_slice(&40_u64.to_le_bytes());
        b[24..28].copy_from_slice(&file_count.to_le_bytes());
        b[28..32].copy_from_slice(&file_tables.to_le_bytes());
        let second: u64 = 40 + 12 + 34;
        for (key, next) in [(1_u64, second), (2, 0)] {
            b.extend_from_slice(&1_u32.to_le_bytes());
            b.extend_from_slice(&next.to_le_bytes());
            let mut entry = [0_u8; 34];
            entry[0..8].copy_from_slice(&1_u64.to_le_bytes());
            entry[20..28].copy_from_slice(&key.to_le_bytes());
            b.extend_from_slice(&entry);
        }
        b
    }

    #[test]
    fn the_header_gives_file_tables_at_28_and_the_file_count_at_24_and_the_chain_is_followed() {
        let path = std::env::temp_dir().join(format!("kessel-myp-{}.tor", std::process::id()));
        std::fs::write(&path, archive(7, 1)).unwrap();
        let read = Archive::open(&path).unwrap();
        std::fs::remove_file(&path).unwrap();
        assert_eq!((read.file_tables, read.file_count), (1, 7));
        let keys: Vec<u64> = read.entries.iter().map(|e| e.key).collect();
        assert_eq!(keys, [1, 2]);
    }
}
