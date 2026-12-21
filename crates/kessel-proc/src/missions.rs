//! The missions step (FR-KESSEL-070, FR-KESSEL-072): the build's missions as decoded facts, once
//! per build whether or not their units changed.
//!
//! The step reads, through the build's `spice_unit_in` and `spice_object` rows, each quest object
//! (`qst.*`), the singleton qstRewardsInfoPrototype and each conversation, from the byte store,
//! and decodes them with kessel-decode's `missions`, `mission_rewards` and
//! `mission_conversations`. It records each mission's facts under its FQN, gathering its reward
//! branches and the conversations that grant, end, progress or change it from the other two, and
//! resolves each for the build: a GUID becomes the FQN of the build's object with that GUID, a
//! name or task text (a str.qst string id) its en-us text, the difficulty the member of the
//! build's qstDifficulty its stored value names (index v - 1, FR-KESSEL-070), a reward's item
//! name the en-us str.itm text of the item's own name string (id1 0, FR-KESSEL-033), and an
//! integer stays as it is; an id the build cannot resolve is recorded as `{"not_in_build": <raw
//! value>}`. A mission no conversation names has empty roles, and one the reward map does not key
//! no reward branch. It gives a `spice_named_fact` row per fact, its value as JSON text, and the
//! load's record of the missions: a `spice_check` row `undecoded_field` per field no fact gives,
//! under `missions` and `mission reward rows`, with the objects that carry it as found, and a
//! `decode_errors` row for `missions`. A build without a quest object gives no row.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;

use kessel_decode::{Decoded, Fact, Undecoded};
use kessel_spice::ByteStore;
use rusqlite::{Connection, OpenFlags, OptionalExtension};
use serde_json::{Map, Value, json};

use crate::{gives, row};

/// The units a build's files hold, for `IN` against a content column; `?1` is the build.
const UNITS: &str = "(SELECT u.unit FROM spice_file f JOIN spice_unit_in u ON u.file = f.content WHERE f.build = ?1)";

/// The build's client.gom units that `spice_gom_type` holds records of; `?1` is the build.
const GOMS: &str = "(SELECT DISTINCT gom FROM spice_gom_type WHERE gom IN \
    (SELECT u.unit FROM spice_file f JOIN spice_unit_in u ON u.file = f.content WHERE f.build = ?1))";

/// The kind the load's record counts missions under.
const KIND: &str = "missions";

/// An en-us text is a table's entry of this kind (0x41, text).
const TEXT: i64 = 0x41;

/// qstDifficulty's field, whose enum names a mission's difficulty.
const DIFFICULTY: i64 = 0x4000_0000_b0e9_baf2;

/// The string id field of the entries of an object's localized strings (map 40000013a787ee87):
/// name is its str.itm string whose id1 is 0.
const STRING_ID: i64 = 0x4000_0011_5ce8_7488;

/// The roles a conversation takes in a mission, in the order the fact gives them.
const ROLES: [&str; 4] = ["grants", "ends", "progresses", "changes"];

/// The `spice_named_fact` and `spice_check` rows of `build`'s missions, read from the spice
/// database at `spice` and the byte store `store`.
pub(crate) fn missions(
    store: &ByteStore,
    spice: &Path,
    input: &Map<String, Value>,
) -> Result<Map<String, Value>, String> {
    let build = input
        .get("build")
        .and_then(Value::as_str)
        .ok_or("missions: no build")?;
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let conn = Connection::open_with_flags(spice, flags)
        .map_err(|e| format!("missions: {}: {e}", spice.display()))?;
    let failed = |e: &dyn std::fmt::Display| format!("missions {build}: {e}");
    let units = |sql: &str| -> rusqlite::Result<Vec<(String, String)>> {
        conn.prepare(&format!(
            "{sql} AND content IN {UNITS} GROUP BY fqn ORDER BY fqn"
        ))?
        .query_map([build], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect()
    };
    let quests = units("SELECT fqn, min(content) FROM spice_object WHERE kind = 'qst'")
        .map_err(|e| failed(&e))?;
    if quests.is_empty() {
        return Ok(Map::new());
    }
    let mut decoded = Decoded::default();
    let mut undecoded: BTreeMap<(String, u64), usize> = BTreeMap::new();
    let mut count = |more: Vec<Undecoded>| {
        for u in more {
            *undecoded.entry((u.kind, u.field)).or_default() += u.objects;
        }
    };
    for (_, content) in &quests {
        let bytes = store.get(content).map_err(|e| failed(&e))?;
        let one = kessel_decode::missions(&bytes).map_err(|e| failed(&e))?;
        count(one.undecoded);
        decoded.facts.extend(one.facts);
        decoded.failed.extend(one.failed);
    }
    let mut gathered: Vec<Fact> = Vec::new();
    let rewards =
        units("SELECT fqn, min(content) FROM spice_object WHERE fqn = 'qstRewardsInfoPrototype'")
            .map_err(|e| failed(&e))?;
    for (_, content) in &rewards {
        let bytes = store.get(content).map_err(|e| failed(&e))?;
        let one = kessel_decode::mission_rewards(&bytes).map_err(|e| failed(&e))?;
        count(one.undecoded);
        gathered.extend(one.facts);
    }
    let cnvs =
        units("SELECT fqn, min(content) FROM spice_object WHERE kind = 'cnv' AND layout = 'prot'")
            .map_err(|e| failed(&e))?;
    for (_, content) in &cnvs {
        let bytes = store.get(content).map_err(|e| failed(&e))?;
        let one = kessel_decode::mission_conversations(&bytes).map_err(|e| failed(&e))?;
        gathered.extend(one.facts);
    }
    let resolve = Resolve::new(&conn, build, &decoded.facts, &gathered).map_err(|e| failed(&e))?;
    let mut by_mission: HashMap<&str, Vec<&Fact>> = HashMap::new();
    for f in &gathered {
        if let Some(mission) = resolve.object(&f.thing) {
            by_mission.entry(mission).or_default().push(f);
        }
    }
    let mut facts: Vec<Value> = Vec::new();
    let mut fact = |thing: &str, name: &str, value: &Value| {
        facts.push(row([
            ("build", json!(build)),
            ("thing", json!(thing)),
            ("name", json!(name)),
            ("value", json!(value.to_string())),
        ]));
    };
    let mut things: BTreeSet<&str> = BTreeSet::new();
    for f in &decoded.facts {
        things.insert(&f.thing);
        fact(&f.thing, &f.name, &resolve.value(&f.name, &f.value));
    }
    for mission in &things {
        let named = by_mission.get(mission).map_or(&[][..], Vec::as_slice);
        fact(mission, "conversations", &conversations(named));
        fact(mission, "rewards", &resolve.rewards(named));
    }
    Ok(gives([
        ("spice_named_fact", Value::Array(facts)),
        (
            "spice_check",
            Value::Array(record(build, undecoded, things.len(), decoded.failed.len())),
        ),
    ]))
}

/// The load's record of `build`'s missions: an `undecoded_field` row per kind and field no fact
/// gives, with the objects that carry it, and the `decode_errors` row of the missions, `with_facts`
/// of them giving facts and `gone` failing.
fn record(
    build: &str,
    undecoded: BTreeMap<(String, u64), usize>,
    with_facts: usize,
    gone: usize,
) -> Vec<Value> {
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
    let mut checks: Vec<Value> = undecoded
        .into_iter()
        .map(|((kind, field), objects)| {
            let subject = format!("{kind} {field:016x}");
            check("undecoded_field", subject, [None, Some(objects), None])
        })
        .collect();
    checks.push(check(
        "decode_errors",
        KIND.to_owned(),
        [Some(with_facts + gone), Some(with_facts), Some(gone)],
    ));
    checks
}

/// The conversations that grant, end, progress and change a mission, from the conversation facts
/// `named` that name it, each list by FQN.
fn conversations(named: &[&Fact]) -> Value {
    let mut roles: BTreeMap<&str, BTreeSet<&str>> =
        ROLES.iter().map(|r| (*r, BTreeSet::new())).collect();
    for f in named {
        if let (Some(role), Some(cnv)) = (roles.get_mut(f.name.as_str()), f.value.as_str()) {
            role.insert(cnv);
        }
    }
    Value::Object(
        ROLES
            .iter()
            .map(|r| ((*r).to_owned(), json!(roles[r])))
            .collect(),
    )
}

/// What a build resolves its mission facts' ids to: the FQN of each GUID's object, the en-us text
/// of each str.qst string id, the name of each item, and the member of each difficulty.
struct Resolve {
    fqns: HashMap<i64, String>,
    texts: HashMap<i64, String>,
    items: HashMap<i64, String>,
    difficulties: HashMap<i64, String>,
}

impl Resolve {
    /// Reads, in `build`, what the facts `facts` and the gathered facts `gathered` name.
    fn new(
        conn: &Connection,
        build: &str,
        facts: &[Fact],
        gathered: &[Fact],
    ) -> rusqlite::Result<Self> {
        let mut guids = BTreeSet::new();
        let mut items = BTreeSet::new();
        for f in facts.iter().chain(gathered) {
            guids.extend(guid_bits(&f.thing));
            ids(&f.value, None, &mut guids, &mut items);
        }
        let mut fqns = HashMap::new();
        {
            let mut objects = conn.prepare(&format!(
                "SELECT o.guid, o.fqn FROM spice_object o JOIN json_each(?2) j ON o.guid = j.value \
                 WHERE o.content IN {UNITS} AND o.fqn IS NOT NULL ORDER BY o.fqn"
            ))?;
            let mut rows = objects.query(rusqlite::params![build, json!(guids).to_string()])?;
            while let Some(r) = rows.next()? {
                fqns.entry(r.get(0)?).or_insert(r.get(1)?);
            }
        }
        let mut texts = HashMap::new();
        let quest = Strings::new(conn, build, "str.qst")?;
        for f in facts {
            let mut wanted = Vec::new();
            match f.name.as_str() {
                "name" => wanted.extend(f.value.as_i64()),
                "branches" => texts_of(&f.value, &mut wanted),
                _ => {}
            }
            for id in wanted {
                if let Some(text) = quest.text(id)? {
                    texts.insert(id, text);
                }
            }
        }
        let mut names = HashMap::new();
        {
            let item = Strings::new(conn, build, "str.itm")?;
            let mut own = conn.prepare(&format!(
                "SELECT o.guid, v.int FROM spice_object o JOIN json_each(?2) j ON o.guid = j.value \
                 JOIN spice_fact f ON f.tree = o.tree JOIN spice_value v ON v.value = f.value \
                 WHERE o.content IN {UNITS} AND f.field = ?3 AND (v.int & 4294967295) = 0 \
                 ORDER BY o.guid, v.int"
            ))?;
            let mut rows = own.query(rusqlite::params![
                build,
                json!(items).to_string(),
                STRING_ID
            ])?;
            while let Some(r) = rows.next()? {
                let (guid, id): (i64, i64) = (r.get(0)?, r.get(1)?);
                if names.contains_key(&guid) {
                    continue;
                }
                if let Some(text) = item.text(id)? {
                    names.insert(guid, text);
                }
            }
        }
        let difficulties = conn
            .prepare(&format!(
                "SELECT m.\"index\" + 1, m.name FROM spice_gom_type t JOIN spice_gom_member m \
                 ON m.gom = t.gom AND m.enum_id = t.enum_type \
                 WHERE t.gom IN {GOMS} AND t.id = ?2 ORDER BY t.gom"
            ))?
            .query_map(rusqlite::params![build, DIFFICULTY], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })?
            .collect::<rusqlite::Result<HashMap<i64, String>>>()?;
        Ok(Self {
            fqns,
            texts,
            items: names,
            difficulties,
        })
    }

    /// The value the fact `name`, given `raw` by the decoder, is recorded with in the build.
    fn value(&self, name: &str, raw: &Value) -> Value {
        match name {
            "name" => self.text(raw),
            "difficulty" => raw
                .as_i64()
                .and_then(|v| self.difficulties.get(&v))
                .map_or_else(|| not_in_build(raw), |member| json!(member)),
            "branches" => self.branches(raw),
            "requirements" | "bonus_missions" => self.guids(raw),
            _ => raw.clone(),
        }
    }

    /// The en-us text of a str.qst string id, null for none.
    fn text(&self, raw: &Value) -> Value {
        match raw.as_i64() {
            None => Value::Null,
            Some(id) => self
                .texts
                .get(&id)
                .map_or_else(|| not_in_build(raw), |text| json!(text)),
        }
    }

    /// `raw` with each task's text resolved.
    fn branches(&self, raw: &Value) -> Value {
        match raw {
            Value::Object(o) => Value::Object(
                o.iter()
                    .map(|(k, v)| {
                        let v = if k == "text" {
                            self.text(v)
                        } else {
                            self.branches(v)
                        };
                        (k.clone(), v)
                    })
                    .collect(),
            ),
            Value::Array(a) => Value::Array(a.iter().map(|v| self.branches(v)).collect()),
            other => other.clone(),
        }
    }

    /// `raw` with every GUID, a string of 16 hexadecimal digits, resolved to its FQN; every
    /// other value as it is.
    fn guids(&self, raw: &Value) -> Value {
        match raw {
            Value::String(s) if guid_bits(s).is_some() => self.fqn(raw),
            Value::Object(o) => {
                Value::Object(o.iter().map(|(k, v)| (k.clone(), self.guids(v))).collect())
            }
            Value::Array(a) => Value::Array(a.iter().map(|v| self.guids(v)).collect()),
            other => other.clone(),
        }
    }

    /// The FQN of the build's object with the GUID `raw`.
    fn fqn(&self, raw: &Value) -> Value {
        raw.as_str()
            .and_then(guid_bits)
            .and_then(|g| self.fqns.get(&g))
            .map_or_else(|| not_in_build(raw), |fqn| json!(fqn))
    }

    /// The reward branches the reward map gives a mission, from the facts `named` that name it,
    /// each row's GUIDs resolved and its item's name filled; none when the map does not key it.
    fn rewards(&self, named: &[&Fact]) -> Value {
        let Some(raw) = named.iter().find(|f| f.name == "rewards") else {
            return json!([]);
        };
        let mut branches = raw.value.clone();
        for row in branches
            .as_array_mut()
            .into_iter()
            .flatten()
            .filter_map(|b| b.get_mut("sets").and_then(Value::as_array_mut))
            .flatten()
            .filter_map(|s| s.get_mut("rows").and_then(Value::as_array_mut))
            .flatten()
        {
            let item = row.get("item").and_then(Value::as_str).and_then(guid_bits);
            row["name"] = item
                .and_then(|g| self.items.get(&g))
                .map_or(Value::Null, |name| json!(name));
            for key in ["item", "classes", "condition"] {
                if let Some(v) = row.get(key) {
                    row[key] = self.guids(v);
                }
            }
        }
        branches
    }

    /// The FQN of the build's object whose GUID is the text `guid`.
    fn object(&self, guid: &str) -> Option<&str> {
        guid_bits(guid)
            .and_then(|g| self.fqns.get(&g))
            .map(String::as_str)
    }
}

/// A build's en-us string tables of one name, read by string id.
struct Strings<'c> {
    tables: Vec<String>,
    conn: &'c Connection,
}

impl<'c> Strings<'c> {
    fn new(conn: &'c Connection, build: &str, name: &str) -> rusqlite::Result<Self> {
        let tables = conn
            .prepare(&format!(
                "SELECT content FROM spice_stb WHERE table_name = ?2 AND locale = 'en-us' \
                 AND content IN {UNITS} ORDER BY content"
            ))?
            .query_map(rusqlite::params![build, name], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(Self { tables, conn })
    }

    /// The en-us text of string id `id` (id2 its high 32 bits, id1 its low 32 bits).
    fn text(&self, id: i64) -> rusqlite::Result<Option<String>> {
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

/// The text ids of a `branches` value's tasks.
fn texts_of(value: &Value, out: &mut Vec<i64>) {
    match value {
        Value::Object(o) => {
            for (k, v) in o {
                if k == "text" {
                    out.extend(v.as_i64());
                } else {
                    texts_of(v, out);
                }
            }
        }
        Value::Array(a) => a.iter().for_each(|v| texts_of(v, out)),
        _ => {}
    }
}

/// Every GUID a raw value holds, as bits, and the items among them (those under `item`).
fn ids(value: &Value, key: Option<&str>, guids: &mut BTreeSet<i64>, items: &mut BTreeSet<i64>) {
    match value {
        Value::String(s) => {
            if let Some(g) = guid_bits(s) {
                guids.insert(g);
                if key == Some("item") {
                    items.insert(g);
                }
            }
        }
        Value::Object(o) => o.iter().for_each(|(k, v)| ids(v, Some(k), guids, items)),
        Value::Array(a) => a.iter().for_each(|v| ids(v, key, guids, items)),
        _ => {}
    }
}

/// The bits of a GUID given as 16 upper-case hexadecimal digits.
fn guid_bits(text: &str) -> Option<i64> {
    (text.len() == 16)
        .then(|| u64::from_str_radix(text, 16).ok())
        .flatten()
        .map(u64::cast_signed)
}

/// The record of an id the build cannot resolve.
fn not_in_build(raw: &Value) -> Value {
    json!({ "not_in_build": raw })
}
