//! The graph step (FR-KESSEL-078, FR-KESSEL-079): every thing's `type` and its references in the
//! fields the edge list proves, as decoded facts, once per build, after eras and before ryll.
//!
//! The step reads the build's objects and conversations through their `spice_unit_in`,
//! `spice_unit` and `spice_object` rows, reads each unit's bytes from the byte store, and decodes
//! them with kessel-decode's `types` and `references`, resolving a reference against the build's
//! objects: an integer by their GUIDs, a text by their FQNs. It gives a `spice_named_fact` row per
//! fact, its value as JSON text, and the load's record of what it read: a `spice_check` row
//! `decode_errors` per kind of object, subject `graph <kind>`, with the objects of that kind it
//! read as expected, those it decoded as found, and those it could not as missing.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

use kessel_spice::ByteStore;
use rusqlite::{Connection, OpenFlags};
use serde_json::{Map, Value, json};

use crate::{gives, row};

/// The units a build's files hold, for `IN` against a content column; `?1` is the build.
const UNITS: &str = "(SELECT u.unit FROM spice_file f JOIN spice_unit_in u ON u.file = f.content WHERE f.build = ?1)";

/// One unit of the build: its content, its kind (`object` or `node`), its FQN and its GUID.
type Unit = (String, String, String, Option<i64>);

/// The `spice_named_fact` and `spice_check` rows of `build`'s things, read from the spice
/// database at `spice` and the byte store `store`.
pub(crate) fn graph(
    store: &ByteStore,
    spice: &Path,
    input: &Map<String, Value>,
) -> Result<Map<String, Value>, String> {
    let build = input
        .get("build")
        .and_then(Value::as_str)
        .ok_or("graph: no build")?;
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let conn = Connection::open_with_flags(spice, flags)
        .map_err(|e| format!("graph: {}: {e}", spice.display()))?;
    let failed = |e: &dyn std::fmt::Display| format!("graph {build}: {e}");
    let units: Vec<Unit> = conn
        .prepare(&format!(
            "SELECT o.content, u.kind, o.fqn, o.guid FROM spice_object o \
             JOIN spice_unit u ON u.content = o.content \
             WHERE o.content IN {UNITS} AND o.fqn IS NOT NULL ORDER BY o.fqn"
        ))
        .and_then(|mut s| {
            s.query_map([build], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
            })?
            .collect()
        })
        .map_err(|e| failed(&e))?;
    let mut guids = HashMap::new();
    let mut fqns = HashSet::new();
    for (_, _, fqn, guid) in &units {
        if let Some(guid) = guid {
            guids
                .entry(guid.cast_unsigned())
                .or_insert_with(|| fqn.clone());
        }
        fqns.insert(fqn.clone());
    }
    let mut facts = Vec::new();
    // Per kind of object: those read, and those that did not decode.
    let mut kinds: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
    for (content, kind, fqn, _) in &units {
        let bytes = store.get(content).map_err(|e| failed(&e))?;
        let types = kessel_decode::types(&bytes, kind);
        let references = kessel_decode::references(&bytes, kind, &guids, &fqns);
        let counts = kinds
            .entry(fqn.split('.').next().unwrap_or(fqn))
            .or_default();
        counts.0 += 1;
        if !matches!((&types, &references), (Ok(t), Ok(_)) if t.failed.is_empty()) {
            counts.1 += 1;
        }
        for decoded in [types, references].into_iter().flatten() {
            facts.extend(decoded.facts.into_iter().map(|fact| {
                row([
                    ("build", json!(build)),
                    ("thing", json!(fact.thing)),
                    ("name", json!(fact.name)),
                    ("value", json!(fact.value.to_string())),
                ])
            }));
        }
    }
    let checks: Vec<Value> = kinds
        .into_iter()
        .map(|(kind, (read, gone))| {
            row([
                ("build", json!(build)),
                ("check", json!("decode_errors")),
                ("subject", json!(format!("graph {kind}"))),
                ("expected", json!(read)),
                ("found", json!(read - gone)),
                ("missing", json!(gone)),
            ])
        })
        .collect();
    Ok(gives([
        ("spice_named_fact", Value::Array(facts)),
        ("spice_check", Value::Array(checks)),
    ]))
}
