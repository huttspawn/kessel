//! What the domain steps share to record a build's decoded facts: the build's units, its en-us
//! strings and the FQNs of its GUIDs, the record of an id the build cannot resolve, and the load's
//! record rows.

use std::collections::{BTreeSet, HashMap};

use rusqlite::{Connection, OptionalExtension};
use serde_json::{Value, json};

use crate::row;

/// The units a build's files hold, for `IN` against a content column; `?1` is the build.
pub(crate) const UNITS: &str = "(SELECT u.unit FROM spice_file f JOIN spice_unit_in u ON u.file = f.content WHERE f.build = ?1)";

/// An en-us text is a string table's entry of this kind (0x41, text).
pub(crate) const TEXT: i64 = 0x41;

/// The FQN of each of the objects of `build` whose GUIDs, as bits, are `guids`; of two objects
/// with one GUID, the FQN first in order.
pub(crate) fn fqns(
    conn: &Connection,
    build: &str,
    guids: &BTreeSet<i64>,
) -> rusqlite::Result<HashMap<i64, String>> {
    let mut fqns = HashMap::new();
    let mut objects = conn.prepare(&format!(
        "SELECT o.guid, o.fqn FROM spice_object o JOIN json_each(?2) j ON o.guid = j.value \
         WHERE o.content IN {UNITS} AND o.fqn IS NOT NULL ORDER BY o.fqn"
    ))?;
    let mut rows = objects.query(rusqlite::params![build, json!(guids).to_string()])?;
    while let Some(r) = rows.next()? {
        fqns.entry(r.get(0)?).or_insert(r.get(1)?);
    }
    Ok(fqns)
}

/// The bits of a GUID given as 16 hexadecimal digits.
pub(crate) fn guid_bits(text: &str) -> Option<i64> {
    (text.len() == 16)
        .then(|| u64::from_str_radix(text, 16).ok())
        .flatten()
        .map(u64::cast_signed)
}

/// The record of an id the build cannot resolve.
pub(crate) fn not_in_build(raw: &Value) -> Value {
    json!({ "not_in_build": raw })
}

/// A build's en-us string tables of one name, read by string id.
pub(crate) struct Strings<'c> {
    tables: Vec<String>,
    conn: &'c Connection,
}

impl<'c> Strings<'c> {
    /// The en-us tables named `name` among `build`'s units.
    pub(crate) fn new(conn: &'c Connection, build: &str, name: &str) -> rusqlite::Result<Self> {
        let tables = conn
            .prepare(&format!(
                "SELECT content FROM spice_stb WHERE table_name = ?2 AND locale = 'en-us' \
                 AND content IN {UNITS} ORDER BY content"
            ))?
            .query_map(rusqlite::params![build, name], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(Self { tables, conn })
    }

    /// The en-us text of string id `id` (id2 its high 32 bits, id1 its low 32 bits), from the
    /// first table that holds it.
    pub(crate) fn text(&self, id: i64) -> rusqlite::Result<Option<String>> {
        let (id1, id2) = (id & 0xFFFF_FFFF, (id >> 32) & 0xFFFF_FFFF);
        let mut text = self.conn.prepare_cached(
            "SELECT text FROM spice_string WHERE content = ?1 AND id1 = ?2 AND id2 = ?3 AND kind = ?4",
        )?;
        for table in &self.tables {
            let found: Option<String> = text
                .query_row(rusqlite::params![table, id1, id2, TEXT], |r| r.get(0))
                .optional()?;
            if found.is_some() {
                return Ok(found);
            }
        }
        Ok(None)
    }
}

/// A `spice_check` row of `build`: `check` about `subject`, with its expected, found and missing
/// counts.
pub(crate) fn check(build: &str, check: &str, subject: &str, counts: [Option<usize>; 3]) -> Value {
    row([
        ("build", json!(build)),
        ("check", json!(check)),
        ("subject", json!(subject)),
        ("expected", json!(counts[0])),
        ("found", json!(counts[1])),
        ("missing", json!(counts[2])),
    ])
}

/// The `decode_errors` row of `build`'s objects of `kind`: `with_facts` of them decoded and
/// `failed` not.
pub(crate) fn decode_errors(build: &str, kind: &str, with_facts: usize, failed: usize) -> Value {
    check(
        build,
        "decode_errors",
        kind,
        [Some(with_facts + failed), Some(with_facts), Some(failed)],
    )
}
