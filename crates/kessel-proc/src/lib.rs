//! Kessel's processors: the rannoch actions spice's flows call.
//!
//! Each reader and `decode_stream` is a function over a unit's bytes, and its action reads those
//! bytes from the byte store by the unit's content hash (the `content` field it takes). A reader
//! gives a row as an object whose fields are its table's columns, and the rows a unit fans out
//! into as a list of such objects, each named after its table; `read_version` gives its three
//! values as fields. `unpack` gives a fanned-out row's fields as values a `store` step can read,
//! and `check` reads spice through a read-only connection of its own. Numbers above `i64::MAX`
//! (GUIDs, class ids) are given as their bits in an i64, as spice stores them.
//!
//! Each rev 7 processor (`read_area`, `read_room`, `read_xml`, `read_scpt`, `read_dds`, `read_bnk`,
//! `read_wem`, `read_acb`, and the model and animation readers `read_gr2`, `read_jba`, `read_mph`,
//! `read_amx`, `read_clo` and `read_facefx`) decodes a unit to one tree in the tables a GOM
//! object's tree uses, and gives it with the labels of the slots it fills and a `spice_decode` row
//! that counts the bytes no proven layout covered. A register (`read_sdef` among them) gives its
//! rows and no tree.

mod acb;
mod amx;
mod area;
mod bnk;
mod check;
mod client_gom;
mod clo;
mod dds;
mod decode;
mod facefx;
mod gr2;
mod jba;
mod lookup3;
mod mph;
mod object;
mod registers;
mod room;
mod scpt;
mod sdef;
mod stb;
mod wem;
mod xml;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use kessel_spice::ByteStore;
use rannoch_processor::{Action, Sig};
use serde_json::{Map, Value};

/// Every action's signature, a JSON array of rannoch `Sig`s; the app's build gathers it.
pub const SIGNATURES: &str = include_str!("../signatures.json");

pub use lookup3::lookup3;

/// The crate's actions, one per signature: the readers and `decode_stream` read units' bytes from
/// `store`, and `check` reads the spice database at `spice`.
#[must_use]
pub fn actions(store: &ByteStore, spice: &Path) -> Vec<Arc<dyn Action>> {
    let sigs: Vec<Sig> = serde_json::from_str(SIGNATURES).unwrap_or_default();
    sigs.into_iter()
        .filter_map(|sig| {
            let read: Read = match sig.action.as_str() {
                "unpack" => return Some(Arc::new(Unpack(sig)) as Arc<dyn Action>),
                "check" => {
                    let spice = spice.to_owned();
                    return Some(Arc::new(Check { sig, spice }) as Arc<dyn Action>);
                }
                "decode_stream" => Read::Rows(decode::decode_stream),
                "read_header" => Read::Rows(object::read_header),
                "read_prot" => Read::Rows(object::read_prot),
                "read_stb" => Read::Rows(stb::read_stb),
                "read_client_gom" => Read::Rows(client_gom::read_client_gom),
                "read_pinf" => Read::Rows(registers::read_pinf),
                "read_pbck" => Read::Rows(registers::read_pbck),
                "read_version" => Read::Rows(registers::read_version),
                "read_sdef" => Read::Rows(sdef::read_sdef),
                "read_area" => Read::Tree(area::read_area),
                "read_room" => Read::Tree(room::read_room),
                "read_xml" => Read::Tree(xml::read_xml),
                "read_scpt" => Read::Tree(scpt::read_scpt),
                "read_dds" => Read::Tree(dds::read_dds),
                "read_bnk" => Read::Tree(bnk::read_bnk),
                "read_wem" => Read::Tree(wem::read_wem),
                "read_acb" => Read::Tree(acb::read_acb),
                "read_gr2" => Read::Tree(gr2::read_gr2),
                "read_jba" => Read::Tree(jba::read_jba),
                "read_mph" => Read::Tree(mph::read_mph),
                "read_amx" => Read::Tree(amx::read_amx),
                "read_clo" => Read::Tree(clo::read_clo),
                "read_facefx" => Read::Tree(facefx::read_facefx),
                _ => return None,
            };
            let store = store.clone();
            Some(Arc::new(Reader { sig, store, read }) as Arc<dyn Action>)
        })
        .collect()
}

/// A reader or `decode_stream`: the unit's bytes and the action's input in, its output fields out.
type Rows = fn(&[u8], &Map<String, Value>) -> Result<Map<String, Value>, Error>;

/// How an action reads a unit's bytes.
#[derive(Clone, Copy)]
enum Read {
    /// A reader or `decode_stream`.
    Rows(Rows),
    /// A rev 7 processor: the unit's bytes in, its tree out; the bytes values it holds are kept in
    /// the byte store.
    Tree(fn(&[u8], &ByteStore) -> Result<decode::Tree, Error>),
}

/// Why a unit could not be read.
#[derive(Debug, thiserror::Error)]
pub(crate) enum Error {
    /// The bytes end before something the layout puts there.
    #[error("{0}: the bytes end before it")]
    Short(&'static str),
    /// The bytes are not what the layout puts there.
    #[error("{0}")]
    Layout(String),
    /// The zstd payload does not decompress.
    #[error("payload: {0}")]
    Zstd(std::io::Error),
    /// The byte store could not keep a bytes value.
    #[error("byte store: {0}")]
    Store(#[from] kessel_spice::Error),
}

/// A reader as a rannoch action over the byte store.
struct Reader {
    sig: Sig,
    store: ByteStore,
    read: Read,
}

impl Action for Reader {
    fn sig(&self) -> &Sig {
        &self.sig
    }

    fn run(&self, _: &Value, input: &Map<String, Value>) -> Result<Map<String, Value>, String> {
        let content = input.get("content").and_then(Value::as_str);
        let content = content.ok_or_else(|| format!("{}: no content", self.sig.action))?;
        let bytes = self.store.get(content).map_err(|e| e.to_string())?;
        let failed = |e: Error| format!("{} {content}: {e}", self.sig.action);
        match self.read {
            Read::Rows(read) => read(&bytes, input).map_err(failed),
            Read::Tree(decode) => match decode(&bytes, &self.store) {
                // A store that cannot write fails the action; the unit is not at fault.
                Err(e @ Error::Store(_)) => Err(failed(e)),
                decoded => Ok(decode::gives_tree(
                    &self.sig.action,
                    &input["content"],
                    decoded,
                )),
            },
        }
    }
}

/// `unpack`: the fields of the object its input holds in `row`, as its output.
struct Unpack(Sig);

impl Action for Unpack {
    fn sig(&self) -> &Sig {
        &self.0
    }

    fn run(&self, _: &Value, input: &Map<String, Value>) -> Result<Map<String, Value>, String> {
        input
            .get("row")
            .and_then(Value::as_object)
            .cloned()
            .ok_or_else(|| "unpack: row is not an object".to_owned())
    }
}

/// `check`: the build's `spice_check` rows, read from the spice database at `spice`.
struct Check {
    sig: Sig,
    spice: PathBuf,
}

impl Action for Check {
    fn sig(&self) -> &Sig {
        &self.sig
    }

    fn run(&self, _: &Value, input: &Map<String, Value>) -> Result<Map<String, Value>, String> {
        check::check(&self.spice, input)
    }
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
    fn every_signature_has_its_action() {
        let store = ByteStore::new("unused");
        let sigs: Vec<Sig> = serde_json::from_str(SIGNATURES).unwrap();
        assert_eq!(actions(&store, Path::new("unused")).len(), sigs.len());
        assert_eq!(sigs.len(), 25);
    }

    #[test]
    fn unpack_gives_the_fields_of_its_row() {
        let unpack =
            Unpack(serde_json::from_value(serde_json::json!({ "action": "unpack" })).unwrap());
        let row = serde_json::json!({ "content": "c", "guid": 7 });
        let out = unpack
            .run(&Value::Null, &gives([("row", row.clone())]))
            .unwrap();
        assert_eq!(Value::Object(out), row);
        assert!(
            unpack
                .run(&Value::Null, &gives([("row", Value::Null)]))
                .is_err()
        );
    }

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
