//! The views step (FR-KESSEL-071, FR-KESSEL-072): the line's views file, `<views_dir>/<branch>.sqlite`,
//! arranged from the decoded facts of the line's latest build, the branch's build with the
//! greatest `valid_ms`; for any other build it writes nothing.
//!
//! It opens the file with a connection of its own, creates its tables when they are missing, and
//! computes every row of the build from the build's `spice_named_fact` rows: `eras`, one row per
//! era spec, `era_mission`, one row per mission at each position of an era, with its rank, and
//! `missions`, one row per mission (a thing keyed `qst.`), its era positions arranged from the era
//! facts. An absent fact is NULL, and an id the build could not resolve is the text `not in the
//! build: <raw value>`. A mission's nested parts are JSON text, each object's keys in the order
//! FR-KESSEL-072's design gives them, an absent list `[]` and an absent role list or requirement
//! part empty. Each row carries in `changed_in` the build its content last changed in: a row
//! whose content equals its content in the line's previous build keeps the file's `changed_in`
//! when the file holds it with that same content, and otherwise takes the oldest of the line's builds back from this one
//! that all give it that content; a new or changed row takes this build. A fact whose value is not
//! JSON fails the step, naming the build, the thing and the fact. In one transaction the step inserts the rows
//! the file lacks, updates those whose columns differ and deletes those the build no longer
//! holds, and gives, per table, its rows and how many it added, rewrote and removed.

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use rusqlite::types::{ToSqlOutput, Value as Sql};
use rusqlite::{Connection, OpenFlags, ToSql, Transaction};
use serde_json::{Map, Value, json};

/// An era spec's row name begins so: the singleton's FQN and its map's field id.
const ERA: &str = "qstErasPrototype#400000459584dda3#";

/// A table of the views file: its definition, its columns but `changed_in`, the first `key` of
/// them its key.
struct Table {
    name: &'static str,
    create: &'static str,
    columns: &'static [&'static str],
    key: usize,
}

const ERAS: Table = Table {
    name: "eras",
    create: "CREATE TABLE IF NOT EXISTS eras (era TEXT PRIMARY KEY, name TEXT, era_order INTEGER, \
             visibility TEXT, requirement TEXT, recap_overview TEXT, recap_in_progress TEXT, \
             recap_completed TEXT, changed_in TEXT NOT NULL)",
    columns: &[
        "era",
        "name",
        "era_order",
        "visibility",
        "requirement",
        "recap_overview",
        "recap_in_progress",
        "recap_completed",
    ],
    key: 1,
};

const ERA_MISSION: Table = Table {
    name: "era_mission",
    create: "CREATE TABLE IF NOT EXISTS era_mission (era TEXT NOT NULL, position INTEGER NOT NULL, \
             mission TEXT NOT NULL, rank INTEGER NOT NULL, changed_in TEXT NOT NULL, \
             PRIMARY KEY (era, position, mission))",
    columns: &["era", "position", "mission", "rank"],
    key: 3,
};

const MISSIONS: Table = Table {
    name: "missions",
    create: "CREATE TABLE IF NOT EXISTS missions (mission TEXT PRIMARY KEY, name TEXT, \
             kind TEXT NOT NULL, faction TEXT, planet TEXT, icon TEXT, min_level INTEGER, \
             difficulty TEXT, command_xp INTEGER, branches TEXT NOT NULL, \
             requirements TEXT NOT NULL, bonus_missions TEXT NOT NULL, \
             conversations TEXT NOT NULL, era_positions TEXT NOT NULL, rewards TEXT NOT NULL, \
             changed_in TEXT NOT NULL)",
    columns: &[
        "mission",
        "name",
        "kind",
        "faction",
        "planet",
        "icon",
        "min_level",
        "difficulty",
        "command_xp",
        "branches",
        "requirements",
        "bonus_missions",
        "conversations",
        "era_positions",
        "rewards",
    ],
    key: 1,
};

/// The views file's tables, in the order the step writes and reports them.
const TABLES: [&Table; 3] = [&ERAS, &ERA_MISSION, &MISSIONS];

/// The mission facts a `missions` column gives as a value, by the column's place.
const MISSION_FACTS: [(&str, usize); 8] = [
    ("name", 1),
    ("kind", 2),
    ("faction", 3),
    ("planet", 4),
    ("icon", 5),
    ("min_level", 6),
    ("difficulty", 7),
    ("command_xp", 8),
];

/// The mission facts a `missions` column gives as JSON text, by the column's place, each with
/// what the column holds when the fact is absent.
const MISSION_JSON: [(&str, usize, &str); 5] = [
    ("branches", 9, "[]"),
    ("requirements", 10, r#"{"expression":[],"conditions":[]}"#),
    ("bonus_missions", 11, "[]"),
    (
        "conversations",
        12,
        r#"{"grants":[],"ends":[],"progresses":[],"changes":[]}"#,
    ),
    ("rewards", 14, "[]"),
];

/// The place of `era_positions` among the `missions` columns.
const ERA_POSITIONS: usize = 13;

/// The order a mission's nested objects give their keys in, every shape's keys in its own order
/// (FR-KESSEL-072's design for #465); a key not listed comes last.
const KEY_ORDER: [&str; 36] = [
    "branch",
    "steps",
    "step",
    "tasks",
    "task",
    "text",
    "count",
    "hooks",
    "id",
    "item",
    "name",
    "quantity",
    "always",
    "level_min",
    "level_max",
    "classes",
    "condition",
    "difficulty",
    "map_notes",
    "expression",
    "conditions",
    "mission",
    "state",
    "slot",
    "variable",
    "grants",
    "ends",
    "progresses",
    "changes",
    "era",
    "position",
    "rank",
    "sets",
    "set",
    "rows",
    "not_in_build",
];

/// The era facts an `eras` column gives, by the column's place.
const ERA_FACTS: [(&str, usize); 7] = [
    ("name", 1),
    ("order", 2),
    ("visibility", 3),
    ("requirement", 4),
    ("recap_overview", 5),
    ("recap_in_progress", 6),
    ("recap_completed", 7),
];

/// A column's value: the views hold text, integers and NULL.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum Cell {
    Null,
    Int(i64),
    Text(String),
}

impl Cell {
    /// A recorded fact's value as its column holds it.
    fn of(value: &Value) -> Self {
        match value {
            Value::Null => Self::Null,
            Value::String(text) => Self::Text(text.clone()),
            Value::Number(n) => n
                .as_i64()
                .map_or_else(|| Self::Text(n.to_string()), Self::Int),
            Value::Object(o) if o.contains_key("not_in_build") => {
                let raw = match &o["not_in_build"] {
                    Value::String(text) => text.clone(),
                    other => other.to_string(),
                };
                Self::Text(format!("not in the build: {raw}"))
            }
            other => Self::Text(other.to_string()),
        }
    }

    fn read(value: Sql) -> Self {
        match value {
            Sql::Integer(int) => Self::Int(int),
            Sql::Text(text) => Self::Text(text),
            Sql::Null | Sql::Real(_) | Sql::Blob(_) => Self::Null,
        }
    }
}

impl ToSql for Cell {
    fn to_sql(&self) -> rusqlite::Result<ToSqlOutput<'_>> {
        Ok(match self {
            Self::Null => ToSqlOutput::Owned(Sql::Null),
            Self::Int(int) => ToSqlOutput::Owned(Sql::Integer(*int)),
            Self::Text(text) => ToSqlOutput::Borrowed(text.as_str().into()),
        })
    }
}

/// A table's rows: each row's key columns to its columns but `changed_in`.
type Rows = BTreeMap<Vec<Cell>, Vec<Cell>>;

/// A table's rows with the build each last changed in: each row's key columns to its columns but
/// `changed_in`, and `changed_in`.
type Dated = BTreeMap<Vec<Cell>, (Vec<Cell>, String)>;

/// What the step did to one table.
#[derive(Default)]
struct Written {
    rows: usize,
    added: usize,
    rewritten: usize,
    removed: usize,
}

/// Brings the views file of `build`'s line, in `dir`, to `build` when it is the line's latest
/// build, reading the spice database at `spice`; gives, per table, its rows and how many the step
/// added, rewrote and removed, or nothing for a build that is not the latest.
pub(crate) fn views(spice: &Path, dir: &Path, input: &Map<String, Value>) -> Result<Value, String> {
    let build = input
        .get("build")
        .and_then(Value::as_str)
        .ok_or("views: no build")?;
    let failed = |e: &dyn std::fmt::Display| format!("views {build}: {e}");
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let conn = Connection::open_with_flags(spice, flags)
        .map_err(|e| format!("views: {}: {e}", spice.display()))?;
    let branch: String = conn
        .query_row(
            "SELECT branch FROM spice_build WHERE build = ?1",
            [build],
            |r| r.get(0),
        )
        .map_err(|e| failed(&e))?;
    // The line's builds, the latest first.
    let line: Vec<String> = conn
        .prepare("SELECT build FROM spice_build WHERE branch = ?1 ORDER BY valid_ms DESC")
        .and_then(|mut s| s.query_map([&branch], |r| r.get(0))?.collect())
        .map_err(|e| failed(&e))?;
    if line.first().map(String::as_str) != Some(build) {
        return Ok(json!({}));
    }
    let mut builds = Builds {
        conn: &conn,
        rows: HashMap::new(),
    };
    let path = dir.join(format!("{branch}.sqlite"));
    let mut out = Connection::open(&path).map_err(|e| format!("views: {}: {e}", path.display()))?;
    let mut report = Map::new();
    let tx = out.transaction().map_err(|e| failed(&e))?;
    for (n, table) in TABLES.iter().enumerate() {
        tx.execute_batch(table.create).map_err(|e| failed(&e))?;
        let file = held(&tx, table).map_err(|e| failed(&e))?;
        let now = builds.rows(build, n).map_err(|e| failed(&e))?.clone();
        let mut rows = Dated::new();
        for (key, row) in &now {
            let changed_in = builds
                .changed_in(&line, n, key, row, &file)
                .map_err(|e| failed(&e))?;
            rows.insert(key.clone(), (row.clone(), changed_in));
        }
        let written = write(&tx, table, &rows, &file).map_err(|e| failed(&e))?;
        report.insert(
            table.name.to_owned(),
            json!({ "rows": written.rows, "added": written.added,
                "rewritten": written.rewritten, "removed": written.removed }),
        );
    }
    tx.commit().map_err(|e| failed(&e))?;
    Ok(Value::Object(report))
}

/// The line's builds' rows, computed once each from their decoded facts.
struct Builds<'c> {
    conn: &'c Connection,
    rows: HashMap<String, [Rows; 3]>,
}

impl Builds<'_> {
    /// The rows of table `n` of `build`.
    fn rows(&mut self, build: &str, n: usize) -> Result<&Rows, String> {
        if !self.rows.contains_key(build) {
            let computed = rows(self.conn, build)?;
            self.rows.insert(build.to_owned(), computed);
        }
        Ok(&self.rows[build][n])
    }

    /// The build in which the row `key`, holding `row`, of table `n` of the line's latest build
    /// (`line` holding the line's builds, the latest first) last changed.
    fn changed_in(
        &mut self,
        line: &[String],
        n: usize,
        key: &[Cell],
        row: &[Cell],
        file: &Dated,
    ) -> Result<String, String> {
        let Some(previous) = line.get(1) else {
            return Ok(line[0].clone());
        };
        if self.rows(previous, n)?.get(key).map(Vec::as_slice) != Some(row) {
            return Ok(line[0].clone());
        }
        if let Some((had, changed_in)) = file.get(key)
            && had.as_slice() == row
        {
            return Ok(changed_in.clone());
        }
        let mut since = previous.clone();
        for older in &line[2..] {
            if self.rows(older, n)?.get(key).map(Vec::as_slice) != Some(row) {
                break;
            }
            since.clone_from(older);
        }
        Ok(since)
    }
}

/// Every row of `build`, per table, from its decoded facts about era specs and missions. Fails,
/// naming the build, the thing and the fact, on a fact whose value is not JSON.
fn rows(conn: &Connection, build: &str) -> Result<[Rows; 3], String> {
    let mut eras = Rows::new();
    let mut era_missions = Rows::new();
    // Each mission's facts by name, and each era position a mission holds.
    let mut missions: BTreeMap<String, BTreeMap<String, Value>> = BTreeMap::new();
    let mut positions: BTreeMap<String, Vec<(String, i64, i64)>> = BTreeMap::new();
    let sql = |e: rusqlite::Error| e.to_string();
    let mut statement = conn
        .prepare("SELECT thing, name, value FROM spice_named_fact WHERE build = ?1")
        .map_err(sql)?;
    let mut facts = statement.query([build]).map_err(sql)?;
    while let Some(r) = facts.next().map_err(sql)? {
        let (thing, name, value): (String, String, String) = (
            r.get(0).map_err(sql)?,
            r.get(1).map_err(sql)?,
            r.get(2).map_err(sql)?,
        );
        let value: Value = serde_json::from_str(&value).map_err(|e| {
            format!("the fact {name} of {thing} in {build} is not JSON ({value:?}): {e}")
        })?;
        if !thing.starts_with(ERA) {
            missions.entry(thing).or_default().insert(name, value);
            continue;
        }
        let era = Cell::Text(thing.clone());
        let row = eras.entry(vec![era.clone()]).or_insert_with(|| {
            let mut row = vec![Cell::Null; ERAS.columns.len()];
            row[0] = era.clone();
            row
        });
        if let Some(&(_, at)) = ERA_FACTS.iter().find(|f| f.0 == name) {
            row[at] = Cell::of(&value);
        } else if let Some((position, rank)) = name
            .strip_prefix("position.")
            .and_then(|rest| rest.split_once('.'))
            .and_then(|(p, r)| Some((p.parse::<i64>().ok()?, r.parse::<i64>().ok()?)))
        {
            if let Some(mission) = value.as_str() {
                positions
                    .entry(mission.to_owned())
                    .or_default()
                    .push((thing, position, rank));
            }
            let key = vec![era, Cell::Int(position), Cell::of(&value)];
            let mut row = key.clone();
            row.push(Cell::Int(rank));
            era_missions.insert(key, row);
        }
    }
    let mut mission_rows = Rows::new();
    for (mission, facts) in &missions {
        if !mission.starts_with("qst.") {
            continue;
        }
        let mut row = vec![Cell::Null; MISSIONS.columns.len()];
        row[0] = Cell::Text(mission.clone());
        for &(name, at) in &MISSION_FACTS {
            if let Some(value) = facts.get(name) {
                row[at] = Cell::of(value);
            }
        }
        for &(name, at, absent) in &MISSION_JSON {
            row[at] = Cell::Text(facts.get(name).map_or_else(|| absent.to_owned(), ordered));
        }
        let mut held = positions.get(mission).cloned().unwrap_or_default();
        held.sort();
        let held: Vec<Value> = held
            .into_iter()
            .map(|(era, position, rank)| json!({ "era": era, "position": position, "rank": rank }))
            .collect();
        row[ERA_POSITIONS] = Cell::Text(ordered(&Value::Array(held)));
        mission_rows.insert(vec![row[0].clone()], row);
    }
    Ok([eras, era_missions, mission_rows])
}

/// `value` as JSON text, each object's keys in [`KEY_ORDER`].
fn ordered(value: &Value) -> String {
    let mut out = String::new();
    write_ordered(value, &mut out);
    out
}

fn write_ordered(value: &Value, out: &mut String) {
    match value {
        Value::Array(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_ordered(item, out);
            }
            out.push(']');
        }
        Value::Object(o) => {
            let rank = |k: &str| {
                KEY_ORDER
                    .iter()
                    .position(|o| *o == k)
                    .unwrap_or(KEY_ORDER.len())
            };
            let mut keys: Vec<&String> = o.keys().collect();
            keys.sort_by(|a, b| rank(a).cmp(&rank(b)).then_with(|| a.cmp(b)));
            out.push('{');
            for (i, key) in keys.into_iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                out.push_str(&Value::String(key.clone()).to_string());
                out.push(':');
                write_ordered(&o[key], out);
            }
            out.push('}');
        }
        scalar => out.push_str(&scalar.to_string()),
    }
}

/// Every row the file's `table` holds, by key, with its `changed_in`.
fn held(tx: &Transaction, table: &Table) -> rusqlite::Result<Dated> {
    let columns = table.columns.join(", ");
    let mut statement = tx.prepare(&format!("SELECT {columns}, changed_in FROM {}", table.name))?;
    let width = table.columns.len();
    let mut out = BTreeMap::new();
    let mut rows = statement.query([])?;
    while let Some(r) = rows.next()? {
        let row = (0..width)
            .map(|i| r.get::<_, Sql>(i).map(Cell::read))
            .collect::<rusqlite::Result<Vec<Cell>>>()?;
        out.insert(row[..table.key].to_vec(), (row, r.get(width)?));
    }
    Ok(out)
}

/// Brings the file's `table` to `rows`: inserts the rows it lacks, updates those whose columns
/// differ, deletes those `rows` does not hold.
fn write(tx: &Transaction, table: &Table, rows: &Dated, file: &Dated) -> rusqlite::Result<Written> {
    let names = table.columns.join(", ");
    let marks: Vec<String> = (1..=table.columns.len() + 1)
        .map(|i| format!("?{i}"))
        .collect();
    let keyed = |from: usize| {
        table.columns[..table.key]
            .iter()
            .enumerate()
            .map(|(i, c)| format!("{c} = ?{}", from + i))
            .collect::<Vec<_>>()
            .join(" AND ")
    };
    let sets: Vec<String> = table.columns[table.key..]
        .iter()
        .chain(&["changed_in"])
        .enumerate()
        .map(|(i, c)| format!("{c} = ?{}", i + 1))
        .collect();
    let mut insert = tx.prepare(&format!(
        "INSERT INTO {} ({names}, changed_in) VALUES ({})",
        table.name,
        marks.join(", ")
    ))?;
    let mut update = tx.prepare(&format!(
        "UPDATE {} SET {} WHERE {}",
        table.name,
        sets.join(", "),
        keyed(sets.len() + 1)
    ))?;
    let mut delete = tx.prepare(&format!("DELETE FROM {} WHERE {}", table.name, keyed(1)))?;
    let mut written = Written {
        rows: rows.len(),
        ..Written::default()
    };
    for (key, (row, changed_in)) in rows {
        let mut values: Vec<&dyn ToSql> = row.iter().map(|c| c as &dyn ToSql).collect();
        values.push(changed_in);
        match file.get(key) {
            None => {
                insert.execute(values.as_slice())?;
                written.added += 1;
            }
            Some((had, since)) if had != row || since != changed_in => {
                let mut values: Vec<&dyn ToSql> =
                    row[table.key..].iter().map(|c| c as &dyn ToSql).collect();
                values.push(changed_in);
                values.extend(key.iter().map(|c| c as &dyn ToSql));
                update.execute(values.as_slice())?;
                written.rewritten += 1;
            }
            Some(_) => {}
        }
    }
    for key in file.keys().filter(|key| !rows.contains_key(*key)) {
        let values: Vec<&dyn ToSql> = key.iter().map(|c| c as &dyn ToSql).collect();
        delete.execute(values.as_slice())?;
        written.removed += 1;
    }
    Ok(written)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missions_column_gives_each_object_s_keys_in_the_design_s_order() {
        let row = json!({ "difficulty": 1, "name": "Tech Fragments", "item": "itm.a",
            "always": true, "condition": null, "classes": [], "level_max": 85, "level_min": 1,
            "quantity": 30 });
        assert_eq!(
            ordered(&json!([{ "sets": [{ "rows": [row], "set": -1 }], "branch": 0 }])),
            r#"[{"branch":0,"sets":[{"set":-1,"rows":[{"item":"itm.a","name":"Tech Fragments","quantity":30,"always":true,"level_min":1,"level_max":85,"classes":[],"condition":null,"difficulty":1}]}]}]"#
        );
        assert_eq!(
            ordered(&json!({ "changes": [], "progresses": [], "ends": [], "grants": ["c"] })),
            r#"{"grants":["c"],"ends":[],"progresses":[],"changes":[]}"#
        );
        assert_eq!(
            ordered(
                &json!([{ "map_notes": [], "hooks": [{ "name": "ON END", "id": 1 }],
                "count": null, "text": "t", "task": 0 }])
            ),
            r#"[{"task":0,"text":"t","count":null,"hooks":[{"id":1,"name":"ON END"}],"map_notes":[]}]"#
        );
    }
}
