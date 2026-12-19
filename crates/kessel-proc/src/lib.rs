//! Kessel's processors: the rannoch actions spice's flows call.
//!
//! Each reader and `decode_stream` is kessel-decode's, a function over a unit's bytes, and its
//! action reads those bytes from the byte store by the unit's content hash (the `content` field it
//! takes) and gives what the reader gives. A rev 7 processor's action keeps the bytes values its
//! tree holds (a room's blobs) in the byte store before it gives the tree's rows. `unpack` gives a
//! fanned-out row's fields as values a `store` step can read, and `check` reads spice through a
//! read-only connection of its own.

mod check;
mod lookup3;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use kessel_decode::Tree;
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
                "decode_stream" => Read::Rows(kessel_decode::decode_stream),
                "read_header" => Read::Rows(kessel_decode::read_header),
                "read_prot" => Read::Rows(kessel_decode::read_prot),
                "read_stb" => Read::Rows(kessel_decode::read_stb),
                "read_client_gom" => Read::Rows(kessel_decode::read_client_gom),
                "read_pinf" => Read::Rows(kessel_decode::read_pinf),
                "read_pbck" => Read::Rows(kessel_decode::read_pbck),
                "read_version" => Read::Rows(kessel_decode::read_version),
                "read_sdef" => Read::Rows(kessel_decode::read_sdef),
                "read_area" => Read::Tree(kessel_decode::read_area),
                "read_room" => Read::Tree(kessel_decode::read_room),
                "read_xml" => Read::Tree(kessel_decode::read_xml),
                "read_scpt" => Read::Tree(kessel_decode::read_scpt),
                "read_dds" => Read::Tree(kessel_decode::read_dds),
                "read_bnk" => Read::Tree(kessel_decode::read_bnk),
                "read_wem" => Read::Tree(kessel_decode::read_wem),
                "read_acb" => Read::Tree(kessel_decode::read_acb),
                "read_gr2" => Read::Tree(kessel_decode::read_gr2),
                "read_jba" => Read::Tree(kessel_decode::read_jba),
                "read_mph" => Read::Tree(kessel_decode::read_mph),
                "read_amx" => Read::Tree(kessel_decode::read_amx),
                "read_clo" => Read::Tree(kessel_decode::read_clo),
                "read_facefx" => Read::Tree(kessel_decode::read_facefx),
                _ => return None,
            };
            let store = store.clone();
            Some(Arc::new(Reader { sig, store, read }) as Arc<dyn Action>)
        })
        .collect()
}

/// A reader or `decode_stream`: the unit's bytes and the action's input in, its output fields out.
type Rows = fn(&[u8], &Map<String, Value>) -> Result<Map<String, Value>, kessel_decode::Error>;

/// How an action reads a unit's bytes.
#[derive(Clone, Copy)]
enum Read {
    /// A reader or `decode_stream`.
    Rows(Rows),
    /// A rev 7 processor: the unit's bytes in, its tree out, with each bytes value it read and its
    /// sha256.
    Tree(fn(&[u8]) -> Result<Tree, kessel_decode::Error>),
}

/// Why an action failed with its unit not at fault.
#[derive(Debug, thiserror::Error)]
pub(crate) enum Error {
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
        let failed = |e: &dyn std::fmt::Display| format!("{} {content}: {e}", self.sig.action);
        match self.read {
            Read::Rows(read) => read(&bytes, input).map_err(|e| failed(&e)),
            Read::Tree(decode) => {
                let decoded = decode(&bytes);
                if let Ok(tree) = &decoded {
                    // A store that cannot write fails the action; the unit is not at fault.
                    for (_, blob) in tree.blobs() {
                        self.store.put(blob).map_err(|e| failed(&Error::Store(e)))?;
                    }
                }
                Ok(kessel_decode::gives_tree(
                    &self.sig.action,
                    &input["content"],
                    decoded,
                ))
            }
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
}
