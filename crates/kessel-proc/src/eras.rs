//! The eras step (FR-KESSEL-070, FR-KESSEL-072): the build's era specs as decoded facts, once per
//! build whether or not its singleton changed.
//!
//! The step finds the build's qstErasPrototype through its `spice_unit_in` and `spice_object`
//! rows, reads that unit's bytes from the byte store, and decodes them with kessel-decode's
//! `eras`. Each fact is resolved for the build: a GUID becomes the FQN of the build's object with
//! that GUID, a name (a str.gui.quest string id) its en-us text, the 0x41 entry of the build's
//! en-us str.gui.quest table, and an integer stays as it is; an id the build cannot resolve is
//! recorded as `{"not_in_build": <raw value>}`. It gives a `spice_named_fact` row per fact, its
//! value as JSON text, and the load's record of the specs: a `spice_check` row `undecoded_field`
//! per field no fact gives, subject `era specs <field id>`, with the specs that carry it as found,
//! and a `decode_errors` row for `era specs`. A build without qstErasPrototype gives no row.

use std::collections::{BTreeSet, HashMap};
use std::path::Path;

use kessel_spice::ByteStore;
use rusqlite::{Connection, OpenFlags, OptionalExtension};
use serde_json::{Map, Value, json};

use crate::{gives, row};

/// The units a build's files hold, for `IN` against a content column; `?1` is the build.
const UNITS: &str = "(SELECT u.unit FROM spice_file f JOIN spice_unit_in u ON u.file = f.content WHERE f.build = ?1)";

/// The kind the load's record counts era specs under.
const KIND: &str = "era specs";

/// The en-us text of a str.gui.quest string id is the table's entry of this kind (0x41, text).
const TEXT: i64 = 0x41;

/// The `spice_named_fact` and `spice_check` rows of `build`'s era specs, read from the spice
/// database at `spice` and the byte store `store`.
pub(crate) fn eras(
    store: &ByteStore,
    spice: &Path,
    input: &Map<String, Value>,
) -> Result<Map<String, Value>, String> {
    let build = input
        .get("build")
        .and_then(Value::as_str)
        .ok_or("eras: no build")?;
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let conn = Connection::open_with_flags(spice, flags)
        .map_err(|e| format!("eras: {}: {e}", spice.display()))?;
    let failed = |e: &dyn std::fmt::Display| format!("eras {build}: {e}");
    let singleton: Option<String> = conn
        .query_row(
            &format!(
                "SELECT content FROM spice_object WHERE fqn = 'qstErasPrototype' \
                 AND content IN {UNITS}"
            ),
            [build],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| failed(&e))?;
    let Some(singleton) = singleton else {
        return Ok(Map::new());
    };
    let bytes = store.get(&singleton).map_err(|e| failed(&e))?;
    let decoded = kessel_decode::eras(&bytes).map_err(|e| failed(&e))?;
    let resolve = Resolve::new(&conn, build, &decoded.facts).map_err(|e| failed(&e))?;
    let facts: Vec<Value> = decoded
        .facts
        .iter()
        .map(|fact| {
            row([
                ("build", json!(build)),
                ("thing", json!(fact.thing)),
                ("name", json!(fact.name)),
                (
                    "value",
                    json!(resolve.value(&fact.name, &fact.value).to_string()),
                ),
            ])
        })
        .collect();
    let check = |check: &str, subject: String, counts: [Option<usize>; 3]| {
        row([
            ("build", json!(build)),
            ("check", json!(check)),
            ("subject", json!(subject)),
            ("expected", json!(counts[0])),
            ("found", json!(counts[1])),
            ("missing", json!(counts[2])),
        ])
    };
    let mut checks: Vec<Value> = decoded
        .undecoded
        .iter()
        .map(|u| {
            let subject = format!("{} {:016x}", u.kind, u.field);
            check("undecoded_field", subject, [None, Some(u.objects), None])
        })
        .collect();
    let with_facts = decoded
        .facts
        .iter()
        .map(|f| f.thing.as_str())
        .collect::<BTreeSet<_>>()
        .len();
    let gone = decoded.failed.len();
    checks.push(check(
        "decode_errors",
        KIND.to_owned(),
        [Some(with_facts + gone), Some(with_facts), Some(gone)],
    ));
    Ok(gives([
        ("spice_named_fact", Value::Array(facts)),
        ("spice_check", Value::Array(checks)),
    ]))
}

/// What a build resolves its era facts' ids to: the FQN of each GUID's object and the en-us text
/// of each name.
struct Resolve {
    fqns: HashMap<i64, String>,
    texts: HashMap<i64, String>,
}

impl Resolve {
    /// Reads, in `build`, the objects of the GUIDs `facts` give and the texts of their names.
    fn new(
        conn: &Connection,
        build: &str,
        facts: &[kessel_decode::Fact],
    ) -> rusqlite::Result<Self> {
        let guids: BTreeSet<i64> = facts
            .iter()
            .filter_map(|f| f.value.as_str())
            .filter_map(|g| u64::from_str_radix(g, 16).ok())
            .map(u64::cast_signed)
            .collect();
        let mut fqns = HashMap::new();
        {
            let mut objects = conn.prepare(&format!(
                "SELECT o.guid, o.fqn FROM spice_object o JOIN json_each(?2) j ON o.guid = j.value \
                 WHERE o.content IN {UNITS} AND o.fqn IS NOT NULL"
            ))?;
            let mut rows = objects.query(rusqlite::params![build, json!(guids).to_string()])?;
            while let Some(r) = rows.next()? {
                fqns.entry(r.get(0)?).or_insert(r.get(1)?);
            }
        }
        let tables: Vec<String> = conn
            .prepare(&format!(
                "SELECT content FROM spice_stb WHERE table_name = 'str.gui.quest' \
                 AND locale = 'en-us' AND content IN {UNITS} ORDER BY content"
            ))?
            .query_map([build], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        let mut texts = HashMap::new();
        let mut text = conn.prepare(
            "SELECT text FROM spice_string WHERE content = ?1 AND id1 = ?2 AND id2 = ?3 AND kind = ?4",
        )?;
        for id in facts
            .iter()
            .filter(|f| f.name == "name")
            .filter_map(|f| f.value.as_i64())
        {
            let (id1, id2) = (id & 0xFFFF_FFFF, (id >> 32) & 0xFFFF_FFFF);
            for table in &tables {
                let found: Option<String> = text
                    .query_row(rusqlite::params![table, id1, id2, TEXT], |r| r.get(0))
                    .optional()?;
                if let Some(found) = found {
                    texts.insert(id, found);
                    break;
                }
            }
        }
        Ok(Self { fqns, texts })
    }

    /// The value the fact `name`, given `raw` by the decoder, is recorded with in the build.
    fn value(&self, name: &str, raw: &Value) -> Value {
        let resolved = match raw {
            Value::String(guid) => self.fqn(guid).map(|fqn| json!(fqn)),
            Value::Number(id) if name == "name" => id
                .as_i64()
                .and_then(|id| self.texts.get(&id))
                .map(|text| json!(text)),
            other => return other.clone(),
        };
        resolved.unwrap_or_else(|| json!({ "not_in_build": raw }))
    }

    /// The FQN of the build's object whose GUID is the 16 hexadecimal digits `guid`.
    fn fqn(&self, guid: &str) -> Option<&String> {
        let guid = u64::from_str_radix(guid, 16).ok()?;
        self.fqns.get(&guid.cast_signed())
    }
}
