//! Kessel's decoding, which a tool can take alone: each reader turns a unit's bytes into what they
//! decode to, with no store, no SQLite and no rannoch (FR-KESSEL-070). kessel-proc's processors
//! call these readers on the bytes they read from the byte store.
//!
//! A row reader takes the unit's bytes and its action's input, which must hold the unit's
//! `content`; `read_stb` also reads the table's `path`, and `decode_stream` the unit's `kind`. A
//! reader gives a row as an object whose fields are its table's columns, and the rows a unit fans
//! out into as a list of such objects, each named after its table; `read_version` gives its three
//! values as fields. Numbers above `i64::MAX` (GUIDs, class ids) are given as their bits in an i64,
//! as spice stores them. A tree's rows name the tree and its values by their sha256, and its
//! classes and fields by their 64-bit ids; the integers that stand for them are spice's own.
//!
//! Each rev 7 reader (`read_area`, `read_room`, `read_xml`, `read_scpt`, `read_dds`, `read_bnk`,
//! `read_wem`, `read_acb`, and the model and animation readers `read_gr2`, `read_jba`, `read_mph`,
//! `read_amx`, `read_clo` and `read_facefx`) decodes a unit to one [`Tree`] in the tables a GOM
//! object's tree uses, and [`gives_tree`] gives it with the labels of the slots it fills and a
//! `spice_decode` row that counts the bytes no proven layout covered. A bytes value (a room's
//! blob) is held as its sha256 in lowercase hex, and the tree gives each one it read, in read
//! order, with its bytes ([`Tree::blobs`]) for whoever keeps them. A register (`read_sdef` among
//! them) gives its rows and no tree.
//!
//! [`Archive`] reads an MYP archive's file tables and its entries' bytes, and [`objects`] cuts a
//! bucket file into its objects; the app's producer and kessel-proc's read step both call them.
//!
//! A domain decoder turns a unit's bytes into the domain's named facts, each a [`Fact`] about a
//! thing (an object's FQN or a singleton row's row name) with its raw value, and says in its
//! [`Decoded`] which fields it left undecoded and which things it could not decode: [`eras`] reads
//! the era specs of the singleton qstErasPrototype. The graph's decoders (FR-KESSEL-078,
//! FR-KESSEL-079) give every thing's `type` ([`types`]) and its references in the fields the edge
//! list kessel-decode carries proves ([`references`], [`on_edge_list`]).
//!
//! [`names`] gives the names kessel-decode carries by id, each a label where client.gom's own hash
//! proves it (FR-KESSEL-037).

mod acb;
mod amx;
mod area;
mod bnk;
mod bucket;
mod client_gom;
mod clo;
mod dds;
mod decode;
mod eras;
mod facefx;
mod gr2;
mod graph;
mod jba;
mod mph;
mod myp;
mod names;
mod object;
mod registers;
mod room;
mod scpt;
mod sdef;
mod stb;
mod wem;
mod xml;

use std::path::PathBuf;

use serde_json::{Map, Value};

pub use acb::read_acb;
pub use amx::read_amx;
pub use area::read_area;
pub use bnk::read_bnk;
pub use bucket::objects;
pub use client_gom::read_client_gom;
pub use clo::read_clo;
pub use dds::read_dds;
pub use decode::{Tree, decode_stream, gives_tree};
pub use eras::eras;
pub use facefx::read_facefx;
pub use gr2::read_gr2;
pub use graph::{on_edge_list, references, types};
pub use jba::read_jba;
pub use mph::read_mph;
pub use myp::{Archive, Entry};
pub use names::names;
pub use object::{read_header, read_prot};
pub use registers::{read_pbck, read_pinf, read_version};
pub use room::read_room;
pub use scpt::read_scpt;
pub use sdef::read_sdef;
pub use stb::read_stb;
pub use wem::read_wem;
pub use xml::read_xml;

/// A decoded fact: the thing it is about, an object's FQN or a singleton row's row name, the name
/// of what it decodes, and its raw value.
#[derive(Debug, Clone, PartialEq)]
pub struct Fact {
    /// The object's FQN, or the singleton row's row name.
    pub thing: String,
    /// The name of what the fact decodes.
    pub name: String,
    /// Its raw value: a string id or an integer as a JSON number, a GUID as 16 upper-case
    /// hexadecimal digits.
    pub value: Value,
}

/// What a domain decoder gives: its facts, the fields it left undecoded, and the things it could
/// not decode, each with why.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Decoded {
    /// The facts, in the order read.
    pub facts: Vec<Fact>,
    /// Per kind, each field its objects carry that no fact gives.
    pub undecoded: Vec<Undecoded>,
    /// Each thing that gives no fact because its fields did not read, and why: (thing, reason).
    pub failed: Vec<(String, String)>,
}

/// A field objects of a kind carry that no fact gives, and how many objects carry it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Undecoded {
    /// The kind of the objects, as the load's record names it.
    pub kind: String,
    /// The field's id.
    pub field: u64,
    /// The number of objects that carry it.
    pub objects: usize,
}

/// Why a unit could not be read.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The bytes end before something the layout puts there.
    #[error("{0}: the bytes end before it")]
    Short(&'static str),
    /// The bytes are not what the layout puts there.
    #[error("{0}")]
    Layout(String),
    /// The zstd payload does not decompress.
    #[error("payload: {0}")]
    Zstd(std::io::Error),
    /// An archive could not be read.
    #[error("{path}: {source}")]
    Io {
        /// The archive.
        path: PathBuf,
        /// The failure.
        source: std::io::Error,
    },
    /// An archive is not what the MYP layout puts there, or an entry does not decompress.
    #[error("{0}: {1}")]
    Archive(PathBuf, String),
}

/// `n` bytes of `b` at `at`, or [`Error::Short`] naming `what`.
fn take<'b>(b: &'b [u8], at: usize, n: usize, what: &'static str) -> Result<&'b [u8], Error> {
    b.get(at..at.checked_add(n).ok_or(Error::Short(what))?)
        .ok_or(Error::Short(what))
}

/// The little-endian u16 at `at`.
fn u16_at(b: &[u8], at: usize, what: &'static str) -> Result<u16, Error> {
    let s = take(b, at, 2, what)?;
    Ok(u16::from_le_bytes([s[0], s[1]]))
}

/// The little-endian u32 at `at`.
fn u32_at(b: &[u8], at: usize, what: &'static str) -> Result<u32, Error> {
    let s = take(b, at, 4, what)?;
    Ok(u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}

/// The little-endian u64 at `at`, as its bits in an i64.
fn u64_at(b: &[u8], at: usize, what: &'static str) -> Result<i64, Error> {
    let mut eight = [0; 8];
    eight.copy_from_slice(take(b, at, 8, what)?);
    Ok(i64::from_le_bytes(eight))
}

/// The little-endian f32 at `at`, as an f64.
fn f32_at(b: &[u8], at: usize, what: &'static str) -> Result<f64, Error> {
    Ok(f64::from(f32::from_bits(u32_at(b, at, what)?)))
}

/// A `usize` from a count or offset the bytes give, or [`Error::Short`] naming `what`.
fn size(n: impl TryInto<usize>, what: &'static str) -> Result<usize, Error> {
    n.try_into().map_err(|_| Error::Short(what))
}

/// A reader's place in a unit, moving past what it reads.
#[derive(Debug)]
struct Cursor<'b> {
    b: &'b [u8],
    at: usize,
}

impl Cursor<'_> {
    fn bytes(&mut self, n: usize, what: &'static str) -> Result<&[u8], Error> {
        let s = take(self.b, self.at, n, what)?;
        self.at += n;
        Ok(s)
    }

    fn u8(&mut self, what: &'static str) -> Result<u8, Error> {
        Ok(self.bytes(1, what)?[0])
    }

    fn u16(&mut self, what: &'static str) -> Result<u16, Error> {
        let v = u16_at(self.b, self.at, what)?;
        self.at += 2;
        Ok(v)
    }

    fn u32(&mut self, what: &'static str) -> Result<u32, Error> {
        let v = u32_at(self.b, self.at, what)?;
        self.at += 4;
        Ok(v)
    }

    fn f32(&mut self, what: &'static str) -> Result<f64, Error> {
        let v = f32_at(self.b, self.at, what)?;
        self.at += 4;
        Ok(v)
    }

    /// `n` bytes as UTF-8 text.
    fn text(&mut self, n: usize, what: &'static str) -> Result<String, Error> {
        let bytes = self.bytes(n, what)?;
        std::str::from_utf8(bytes)
            .map(str::to_owned)
            .map_err(|e| Error::Layout(format!("{what} is not UTF-8: {e}")))
    }
}

/// The byte spans a reader read, to count the bytes of a unit it did not.
#[derive(Debug, Default)]
struct Spans(Vec<(usize, usize)>);

impl Spans {
    /// Records `n` bytes read at `at`.
    fn read(&mut self, at: usize, n: usize) {
        self.0.push((at, at.saturating_add(n)));
    }

    /// The bytes of a unit of `len` bytes that no span covers.
    fn unread(mut self, len: usize) -> usize {
        self.0.sort_unstable();
        let (mut covered, mut end) = (0, 0);
        for (start, stop) in self.0 {
            let (start, stop) = (start.max(end), stop.min(len));
            if stop > start {
                covered += stop - start;
                end = stop;
            }
        }
        len - covered
    }
}

/// The NUL-terminated text at `at` and the offset of its NUL.
fn text_at(b: &[u8], at: usize, what: &'static str) -> Result<(String, usize), Error> {
    let rest = b.get(at..).ok_or(Error::Short(what))?;
    let len = rest
        .iter()
        .position(|&c| c == 0)
        .ok_or(Error::Short(what))?;
    let text = std::str::from_utf8(&rest[..len])
        .map_err(|e| Error::Layout(format!("{what} is not UTF-8: {e}")))?;
    Ok((text.to_owned(), at + len))
}

/// The text at `at` after its u32 LE byte length, its terminating NULs dropped, and the offset
/// after it.
fn len_text(b: &[u8], at: usize, what: &'static str) -> Result<(String, usize), Error> {
    let len = usize::try_from(u32_at(b, at, what)?).map_err(|_| Error::Short(what))?;
    let bytes = take(b, at + 4, len, what)?;
    let text = std::str::from_utf8(bytes)
        .map_err(|e| Error::Layout(format!("{what} is not UTF-8: {e}")))?;
    Ok((text.trim_end_matches('\0').to_owned(), at + 4 + len))
}

/// A GOM number read unsigned at `at`, and the offset after it: a first byte below 0xC0 is the
/// value; 0xC0-0xCF are followed by (b - 0xBF) or (b - 0xC7) big-endian bytes; 0xD0 by one
/// byte; 0xD2 is a prefix flag before the real prefix. The value is given as its bits in an i64.
fn number(b: &[u8], at: usize, what: &'static str) -> Result<(i64, usize), Error> {
    let first = *b.get(at).ok_or(Error::Short(what))?;
    let len = match first {
        0..0xC0 => return Ok((i64::from(first), at + 1)),
        0xC0..=0xC7 => first - 0xBF,
        0xC8..=0xCF => first - 0xC7,
        0xD0 => 1,
        0xD2 => return number(b, at + 1, what),
        _ => {
            return Err(Error::Layout(format!(
                "{what}: no GOM number at {first:#04x}"
            )));
        }
    };
    let digits = take(b, at + 1, usize::from(len), what)?;
    let value = digits.iter().fold(0_u64, |v, &d| v << 8 | u64::from(d));
    Ok((value.cast_signed(), at + 1 + usize::from(len)))
}

/// Whether the object named `fqn` is a singleton: its name has no dot (FR-KESSEL-031).
fn is_singleton(fqn: &str) -> bool {
    !fqn.contains('.')
}

/// The row name (FR-KESSEL-071) of the entry keyed `key` of the map the singleton `fqn` holds at
/// `field`: the singleton's FQN, the field id in 16 hexadecimal digits and the key, an integer as
/// an unsigned decimal or a text as it is, joined by '#'. None for a key that is neither.
fn row_name(fqn: &str, field: u64, key: &decode::Scalar) -> Option<String> {
    let key = match (key.int, &key.text) {
        (Some(int), _) => int.cast_unsigned().to_string(),
        (None, Some(text)) => text.clone(),
        (None, None) => return None,
    };
    Some(format!("{fqn}#{field:016x}#{key}"))
}

/// A row: its columns and their values.
fn row<const N: usize>(columns: [(&str, Value); N]) -> Value {
    Value::Object(
        columns
            .into_iter()
            .map(|(c, v)| (c.to_owned(), v))
            .collect(),
    )
}

/// The output fields `fields` as an action gives them.
fn gives<const N: usize>(fields: [(&str, Value); N]) -> Map<String, Value> {
    fields.into_iter().map(|(f, v)| (f.to_owned(), v)).collect()
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn gom_numbers_read_as_claim_23_gives_them() {
        assert_eq!(number(&[0x17], 0, "n").unwrap(), (0x17, 1));
        assert_eq!(number(&[0xC9, 0x01, 0xD1], 0, "n").unwrap(), (0x1D1, 3));
        assert_eq!(number(&[0xC9, 0x00, 0x15], 0, "n").unwrap(), (21, 3));
        assert_eq!(
            number(&[0xCA, 0x0B, 0x15, 0xDE], 0, "n").unwrap(),
            (726_494, 4)
        );
        let guid = [0xCF, 0xE0, 0, 0, 0, 0x02, 0x08, 0xC0, 0x2E];
        assert_eq!(
            number(&guid, 0, "n").unwrap().0,
            0xE000_0000_0208_C02E_u64.cast_signed()
        );
        assert_eq!(number(&[0xD0, 0xF0], 0, "n").unwrap(), (0xF0, 2));
        assert_eq!(number(&[0xD2, 0x05], 0, "n").unwrap(), (5, 2));
        assert!(number(&[0xCB, 1], 0, "n").is_err());
        assert!(number(&[0xD3], 0, "n").is_err());
    }
}
