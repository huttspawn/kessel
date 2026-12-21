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

use crate::resolve::{Strings, UNITS, check, decode_errors, fqns, guid_bits, not_in_build};
use crate::{gives, row};

/// The kind the load's record counts era specs under.
const KIND: &str = "era specs";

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
    let mut checks: Vec<Value> = decoded
        .undecoded
        .iter()
        .map(|u| {
            let subject = format!("{} {:016x}", u.kind, u.field);
            check(
                build,
                "undecoded_field",
                &subject,
                [None, Some(u.objects), None],
            )
        })
        .collect();
    let with_facts = decoded
        .facts
        .iter()
        .map(|f| f.thing.as_str())
        .collect::<BTreeSet<_>>()
        .len();
    checks.push(decode_errors(build, KIND, with_facts, decoded.failed.len()));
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
    /// Reads, in `build`, the objects of the GUIDs `facts` give and the texts of their names, the
    /// en-us str.gui.quest entries.
    fn new(
        conn: &Connection,
        build: &str,
        facts: &[kessel_decode::Fact],
    ) -> rusqlite::Result<Self> {
        let guids: BTreeSet<i64> = facts
            .iter()
            .filter_map(|f| f.value.as_str())
            .filter_map(guid_bits)
            .collect();
        let fqns = fqns(conn, build, &guids)?;
        let quest = Strings::new(conn, build, "str.gui.quest")?;
        let mut texts = HashMap::new();
        for id in facts
            .iter()
            .filter(|f| f.name == "name")
            .filter_map(|f| f.value.as_i64())
        {
            if let Some(found) = quest.text(id)? {
                texts.insert(id, found);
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
        resolved.unwrap_or_else(|| not_in_build(raw))
    }

    /// The FQN of the build's object whose GUID is the 16 hexadecimal digits `guid`.
    fn fqn(&self, guid: &str) -> Option<&String> {
        self.fqns.get(&guid_bits(guid)?)
    }
}
