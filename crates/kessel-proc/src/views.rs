//! The views step (FR-KESSEL-071, FR-KESSEL-072): the line's views file, `<views_dir>/<branch>.sqlite`,
//! arranged from the decoded facts of the line's latest build, the branch's build with the
//! greatest `valid_ms`; for any other build it writes nothing.
//!
//! It opens the file with a connection of its own, creates its tables when they are missing, and
//! computes every row of the build from the build's `spice_named_fact` rows: `eras`, one row per
//! era spec, and `era_mission`, one row per mission at each position of an era, with its rank; and
//! `gsf_ships`, `gsf_components` and `gsf_crew` (FR-KESSEL-077), one row per ship, component and
//! crew member, each fact about it giving the column it is named as. An absent fact is NULL, an id
//! the build could not resolve is the text `not in the build: <raw value>`, and a fact whose value
//! is a JSON array or object is the JSON text it was recorded as. Each
//! row carries in `changed_in` the build its content last changed in: a row whose content equals
//! its content in the line's previous build keeps the file's `changed_in` when the file holds it
//! with that same content, and otherwise takes the oldest of the line's builds back from this one
//! that all give it that content; a new or changed row takes this build. A fact whose value is not
//! JSON fails the step, naming the build, the thing and the fact. In one transaction the step inserts the rows
//! the file lacks, updates those whose columns differ and deletes those the build no longer
//! holds, and gives, per table, its rows and how many it added, rewrote and removed.

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use rusqlite::types::{ToSqlOutput, Value as Sql};
use rusqlite::{Connection, OpenFlags, ToSql, Transaction};
use serde_json::{Map, Value, json};

use crate::gsf;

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

const GSF_SHIPS: Table = Table {
    name: "gsf_ships",
    create: "CREATE TABLE IF NOT EXISTS gsf_ships (ship TEXT PRIMARY KEY, name TEXT, \
             description TEXT, permission_bit INTEGER, stats_save_index INTEGER, faction TEXT, \
             class TEXT, chassis_stats TEXT NOT NULL, requisition_price INTEGER, \
             cartel_market INTEGER NOT NULL, default_loadout TEXT NOT NULL, slots TEXT NOT NULL, \
             changed_in TEXT NOT NULL)",
    columns: &[
        "ship",
        "name",
        "description",
        "permission_bit",
        "stats_save_index",
        "faction",
        "class",
        "chassis_stats",
        "requisition_price",
        "cartel_market",
        "default_loadout",
        "slots",
    ],
    key: 1,
};

const GSF_COMPONENTS: Table = Table {
    name: "gsf_components",
    create: "CREATE TABLE IF NOT EXISTS gsf_components (component TEXT PRIMARY KEY, ship TEXT, \
             name TEXT, description TEXT, type TEXT, slots TEXT NOT NULL, highest_tier INTEGER, \
             unlock_cost INTEGER, upgrades TEXT NOT NULL, ability TEXT, \
             not_in_client TEXT NOT NULL, changed_in TEXT NOT NULL)",
    columns: &[
        "component",
        "ship",
        "name",
        "description",
        "type",
        "slots",
        "highest_tier",
        "unlock_cost",
        "upgrades",
        "ability",
        "not_in_client",
    ],
    key: 1,
};

const GSF_CREW: Table = Table {
    name: "gsf_crew",
    create: "CREATE TABLE IF NOT EXISTS gsf_crew (crew TEXT PRIMARY KEY, companion TEXT, \
             faction TEXT, positions TEXT NOT NULL, passives TEXT NOT NULL, active TEXT, \
             experience_cost INTEGER, default_in TEXT NOT NULL, changed_in TEXT NOT NULL)",
    columns: &[
        "crew",
        "companion",
        "faction",
        "positions",
        "passives",
        "active",
        "experience_cost",
        "default_in",
    ],
    key: 1,
};

/// The views file's tables, in the order the step writes and reports them.
const TABLES: [&Table; 5] = [&ERAS, &ERA_MISSION, &GSF_SHIPS, &GSF_COMPONENTS, &GSF_CREW];

/// The GSF table whose rows `thing` keys, if it keys one: a ship's row name, a crew member's, or
/// a component's FQN, as the gsf step records them.
fn gsf_table(thing: &str) -> Option<&'static Table> {
    if thing.starts_with(gsf::SHIP) {
        Some(&GSF_SHIPS)
    } else if thing.starts_with(gsf::CREW) {
        Some(&GSF_CREW)
    } else if gsf::is_component(thing) {
        Some(&GSF_COMPONENTS)
    } else {
        None
    }
}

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
    rows: HashMap<String, [Rows; 5]>,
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

/// Every row of `build`, per table, from its decoded facts about era specs, ships, components and
/// crew. Fails, naming the build, the thing and the fact, on a fact whose value is not JSON.
fn rows(conn: &Connection, build: &str) -> Result<[Rows; 5], String> {
    let mut eras = Rows::new();
    let mut missions = Rows::new();
    let mut by_table: HashMap<&'static str, Rows> = HashMap::new();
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
        let table = gsf_table(&thing);
        if !thing.starts_with(ERA) && table.is_none() {
            continue;
        }
        let parsed: Value = serde_json::from_str(&value).map_err(|e| {
            format!("the fact {name} of {thing} in {build} is not JSON ({value:?}): {e}")
        })?;
        if let Some(table) = table {
            let columns = table.columns;
            let Some(at) = columns.iter().skip(1).position(|c| *c == name) else {
                continue;
            };
            let cell = match &parsed {
                Value::Array(_) => Cell::Text(value),
                Value::Object(o) if !o.contains_key("not_in_build") => Cell::Text(value),
                other => Cell::of(other),
            };
            let key = Cell::Text(thing);
            let rows = by_table.entry(table.name).or_default();
            let row = rows.entry(vec![key.clone()]).or_insert_with(|| {
                let mut row = vec![Cell::Null; columns.len()];
                row[0] = key;
                row
            });
            row[at + 1] = cell;
            continue;
        }
        let value = parsed;
        let era = Cell::Text(thing);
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
            let key = vec![era, Cell::Int(position), Cell::of(&value)];
            let mut row = key.clone();
            row.push(Cell::Int(rank));
            missions.insert(key, row);
        }
    }
    let mut gsf = |table: &Table| by_table.remove(table.name).unwrap_or_default();
    Ok([
        eras,
        missions,
        gsf(&GSF_SHIPS),
        gsf(&GSF_COMPONENTS),
        gsf(&GSF_CREW),
    ])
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
