//! Ryll's comparison (FR-KESSEL-070; Sean's ruling, reflection 01a21c12): what changed in a
//! build's decoded facts since the line's build before it, the same branch's build with the
//! greatest `valid_ms` below its own, as FR-KESSEL-038 defines the previous build.
//!
//! A thing new in the build gives one `added` row per fact, and a thing gone from it one `removed`
//! row per fact it had; a thing in both gives one `changed` row per name whose value differs, with
//! no value on the side where the fact is absent. A line's first build adds everything, and a
//! build where nothing changed gives no row. Each row carries the time of the step's id, a
//! `UUIDv7`, as `recorded_ms`; kessel-spice keeps the first row written under a key.
//!
//! In the same step it writes ryll's graph by change (FR-KESSEL-078, FR-KESSEL-079), at the
//! build's `valid_ms`: a `ryll_node` row per thing and its `type` fact's value, and a `ryll_edge`
//! row per reference of a fact named on kessel-decode's edge list, from the thing to the
//! reference, named by the fact's name; weight 1 for one the build holds and the build before it
//! did not, and -1 for one the build before it held and the build does not. A type that changes
//! ends the old node row and writes the new one; one both builds hold writes nothing.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use rusqlite::{Connection, OpenFlags, OptionalExtension};
use serde_json::{Map, Value, json};
use uuid::Uuid;

use crate::{gives, row};

/// Each thing's facts in a build: its names and their values as JSON text.
type Facts = BTreeMap<String, BTreeMap<String, String>>;

/// The `ryll_change` rows of `build` against the line's build before it, read from the spice
/// database at `spice`, recorded at the time of `step`.
pub(crate) fn ryll(
    spice: &Path,
    input: &Map<String, Value>,
    step: Uuid,
) -> Result<Map<String, Value>, String> {
    let build = input
        .get("build")
        .and_then(Value::as_str)
        .ok_or("ryll: no build")?;
    let recorded_ms =
        recorded_ms(step).ok_or_else(|| format!("ryll {build}: {step} is no UUIDv7"))?;
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let conn = Connection::open_with_flags(spice, flags)
        .map_err(|e| format!("ryll: {}: {e}", spice.display()))?;
    let failed = |e: rusqlite::Error| format!("ryll {build}: {e}");
    let previous: Option<String> = conn
        .query_row(
            "SELECT p.build FROM spice_build b JOIN spice_build p \
             ON p.branch = b.branch AND p.valid_ms < b.valid_ms \
             WHERE b.build = ?1 ORDER BY p.valid_ms DESC LIMIT 1",
            [build],
            |r| r.get(0),
        )
        .optional()
        .map_err(failed)?;
    let now = facts(&conn, build).map_err(failed)?;
    let before = match &previous {
        Some(previous) => facts(&conn, previous).map_err(failed)?,
        None => Facts::new(),
    };
    let change =
        |thing: &str, name: &str, change: &str, was: Option<&String>, is: Option<&String>| {
            row([
                ("build", json!(build)),
                ("thing", json!(thing)),
                ("name", json!(name)),
                ("change", json!(change)),
                ("before", json!(was)),
                ("after", json!(is)),
                ("recorded_ms", json!(recorded_ms)),
            ])
        };
    let mut rows = Vec::new();
    let things: BTreeSet<&String> = now.keys().chain(before.keys()).collect();
    for thing in things {
        match (before.get(thing), now.get(thing)) {
            (None, Some(is)) => {
                for (name, value) in is {
                    rows.push(change(thing, name, "added", None, Some(value)));
                }
            }
            (Some(was), None) => {
                for (name, value) in was {
                    rows.push(change(thing, name, "removed", Some(value), None));
                }
            }
            (Some(was), Some(is)) => {
                let names: BTreeSet<&String> = was.keys().chain(is.keys()).collect();
                for name in names {
                    let (old, new) = (was.get(name), is.get(name));
                    if old != new {
                        rows.push(change(thing, name, "changed", old, new));
                    }
                }
            }
            (None, None) => {}
        }
    }
    let valid_ms: i64 = conn
        .query_row(
            "SELECT valid_ms FROM spice_build WHERE build = ?1",
            [build],
            |r| r.get(0),
        )
        .map_err(failed)?;
    let nodes = by_change(&nodes(&before), &nodes(&now), |(thing, ty), weight| {
        row([
            ("thing", json!(thing)),
            ("type", json!(ty)),
            ("valid_ms", json!(valid_ms)),
            ("weight", json!(weight)),
        ])
    });
    let edges = by_change(&edges(&before), &edges(&now), |(src, dst, name), weight| {
        row([
            ("src", json!(src)),
            ("dst", json!(dst)),
            ("name", json!(name)),
            ("valid_ms", json!(valid_ms)),
            ("weight", json!(weight)),
        ])
    });
    Ok(gives([
        ("ryll_change", Value::Array(rows)),
        ("ryll_node", Value::Array(nodes)),
        ("ryll_edge", Value::Array(edges)),
    ]))
}

/// A row of weight 1 for each of `now` that `before` lacks, and of weight -1 for each of
/// `before` that `now` lacks.
fn by_change<T: Ord>(
    before: &BTreeSet<T>,
    now: &BTreeSet<T>,
    row: impl Fn(&T, i64) -> Value,
) -> Vec<Value> {
    let added = now.difference(before).map(|t| row(t, 1));
    added
        .chain(before.difference(now).map(|t| row(t, -1)))
        .collect()
}

/// Each thing with a `type` fact, and that type.
fn nodes(facts: &Facts) -> BTreeSet<(&str, String)> {
    facts
        .iter()
        .filter_map(|(thing, names)| {
            let ty = serde_json::from_str::<Value>(names.get("type")?).ok()?;
            Some((thing.as_str(), ty.as_str()?.to_owned()))
        })
        .collect()
}

/// Each reference of a fact named on the edge list: the thing, the thing it names, and the
/// fact's name.
fn edges(facts: &Facts) -> BTreeSet<(&str, String, &str)> {
    let mut out = BTreeSet::new();
    for (thing, names) in facts {
        for (name, value) in names {
            if !kessel_decode::on_edge_list(name) {
                continue;
            }
            let Ok(Value::Array(refs)) = serde_json::from_str::<Value>(value) else {
                continue;
            };
            for target in refs.iter().filter_map(|r| r.get("ref")?.as_str()) {
                out.insert((thing.as_str(), target.to_owned(), name.as_str()));
            }
        }
    }
    out
}

/// Every decoded fact of `build`, by thing and name.
fn facts(conn: &Connection, build: &str) -> rusqlite::Result<Facts> {
    let mut out = Facts::new();
    let mut statement =
        conn.prepare("SELECT thing, name, value FROM spice_named_fact WHERE build = ?1")?;
    let mut rows = statement.query([build])?;
    while let Some(r) = rows.next()? {
        out.entry(r.get(0)?)
            .or_default()
            .insert(r.get(1)?, r.get(2)?);
    }
    Ok(out)
}

/// The Unix time in milliseconds a `UUIDv7` holds.
fn recorded_ms(step: Uuid) -> Option<i64> {
    if step.get_version_num() != 7 {
        return None;
    }
    let (seconds, nanos) = step.get_timestamp()?.to_unix();
    i64::try_from(seconds * 1000 + u64::from(nanos / 1_000_000)).ok()
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_uuidv7_gives_its_milliseconds() {
        let step = Uuid::parse_str("01a29027-6d84-7971-ad62-c559d2281f3c").unwrap();
        assert_eq!(recorded_ms(step), Some(0x01a2_9027_6d84));
        assert_eq!(recorded_ms(Uuid::nil()), None);
    }

    fn facts(rows: &[(&str, &str, &str)]) -> Facts {
        let mut out = Facts::new();
        for (thing, name, value) in rows {
            out.entry((*thing).to_owned())
                .or_default()
                .insert((*name).to_owned(), (*value).to_owned());
        }
        out
    }

    #[test]
    fn a_type_and_a_listed_facts_references_are_a_node_and_its_edges() {
        let refs = r#"[{"ref":"mpn.a"},{"ref":"mpn.b"}]"#;
        let built = facts(&[
            ("qst.x", "type", r#""qstQuestDefinition""#),
            ("qst.x", "qstTaskMapNoteList", refs),
            ("qst.x", "order", "1"),
            ("qst.y", "name", r#""no type""#),
        ]);
        assert_eq!(
            nodes(&built).into_iter().collect::<Vec<_>>(),
            [("qst.x", "qstQuestDefinition".to_owned())]
        );
        assert_eq!(
            edges(&built).into_iter().collect::<Vec<_>>(),
            [
                ("qst.x", "mpn.a".to_owned(), "qstTaskMapNoteList"),
                ("qst.x", "mpn.b".to_owned(), "qstTaskMapNoteList"),
            ]
        );
    }

    #[test]
    fn a_change_is_weight_1_for_what_is_added_and_minus_1_for_what_ends() {
        let before: BTreeSet<&str> = ["held", "ended"].into();
        let now: BTreeSet<&str> = ["held", "added"].into();
        let rows = by_change(&before, &now, |t, w| json!([t, w]));
        assert_eq!(rows, [json!(["added", 1]), json!(["ended", -1])]);
        assert_eq!(
            by_change(&now, &now, |t, w| json!([t, w])),
            Vec::<Value>::new()
        );
    }
}
