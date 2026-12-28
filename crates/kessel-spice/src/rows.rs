//! What becomes of the rows kessel-proc's processors send: each send is written in one
//! transaction, every row or none, and a row whose key spice already holds is ignored, so the
//! same rows sent again write nothing new.
//!
//! A processor names a tree and a value by its sha256 and a field or class by its 64-bit id. The
//! integers that stand for them in spice (FR-KESSEL-032) are made here and seen nowhere else.

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};

use rusqlite::types::Value as Column;
use rusqlite::{Connection, Transaction, TransactionBehavior, params};
use serde_json::{Map, Value};

use crate::Error;

/// Spice's database, written through one connection.
#[derive(Debug)]
pub struct Spice {
    writer: Mutex<Writer>,
}

/// The one connection, and the integers it has made or read.
#[derive(Debug)]
struct Writer {
    conn: Connection,
    numbers: Numbers,
}

impl Spice {
    /// Spice written through `conn`, a connection to a database whose spice tables are migrated.
    #[must_use]
    pub fn new(conn: Connection) -> Self {
        // One statement stays prepared for each table and set of columns written.
        conn.set_prepared_statement_cache_capacity(64);
        Self {
            writer: Mutex::new(Writer {
                conn,
                numbers: Numbers::default(),
            }),
        }
    }

    /// Writes `rows` in one transaction: every row or none. Each key is a spice table and its
    /// value one row, an object whose fields are the row's columns, or a list of rows. A row
    /// whose key spice already holds is ignored. A string is written as text, an integer as an
    /// integer, a real as a real, a bool as 0 or 1, a null as NULL, and a list or an object as
    /// its JSON text.
    ///
    /// A `spice_unit` or `spice_object` row names its `tree` by the tree's sha256 in lowercase hex,
    /// as a `spice_node` or `spice_fact` row does; a `spice_value` row its `value`, and a fact its
    /// `key` and `value`, the same way; a node its `class_id` and a fact its `field` by the 64-bit
    /// id. Each is written as its integer, made on its first use. The nodes and facts of a tree
    /// spice already holds are not written.
    ///
    /// After the commit, a write-ahead log larger than 1 GiB is checkpointed and truncated.
    ///
    /// # Errors
    /// [`Error::Row`] when a table or column name is not a plain name, a row is not an object, an
    /// integer is above `i64::MAX`, a tree or value is not named by a sha256, or a fact names a
    /// value the rows do not hold; [`Error::Sql`] when SQLite refuses a row or the transaction, and
    /// nothing is written then, or refuses the checkpoint for a reason other than a busy log, after
    /// the rows are written.
    pub fn write(&self, rows: &Map<String, Value>) -> Result<(), Error> {
        let mut writer = self.writer.lock().unwrap_or_else(PoisonError::into_inner);
        let Writer { conn, numbers } = &mut *writer;
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let written = numbers
            .write(&tx, rows)
            .and_then(|()| tx.commit().map_err(Error::from));
        if written.is_err() {
            // The integers this send made went with its rows.
            *numbers = Numbers::default();
        }
        written?;
        truncate_log(conn)
    }

    /// Writes what `build` changes in its line's things, links and positions (FR-KESSEL-078,
    /// FR-KESSEL-079, FR-KESSEL-080), each row at the build's `valid_ms` and recorded at
    /// `recorded_ms`, in one transaction. `nodes` is every thing of the build once, its name with
    /// its class and its tree, `edges` every link of the build once: the thing it goes from, the
    /// field and the thing it goes to, and `places` the world position of every placement once: its
    /// name with its x, y, z and yaw, and its volume type.
    ///
    /// All are put in temporary tables and compared with what the line held before the build. A
    /// live build is compared with live as of the build before it and written to the `ryll_`
    /// tables; a PTS build with live as of its own day, and written to the `pts_` tables. What the
    /// build begins, and a thing whose class, tree or position it changes, is a row of weight 1;
    /// what it no longer holds is a row of weight -1, with no class, tree or position. A row whose
    /// key the table holds is left as it was.
    ///
    /// After the commit, a large write-ahead log is truncated as [`Spice::write`] does.
    ///
    /// # Errors
    /// [`Error::Sql`] when spice holds no such build, `nodes`, `edges` or `places` names one twice,
    /// or SQLite refuses the transaction, and nothing is written then, or refuses the checkpoint after it.
    pub fn write_graph<'n>(
        &self,
        build: &str,
        recorded_ms: i64,
        nodes: impl IntoIterator<Item = (&'n str, Option<i64>, Option<i64>)>,
        edges: impl IntoIterator<Item = (&'n str, i64, &'n str)>,
        places: impl IntoIterator<Item = (&'n str, [f64; 4], Option<i64>)>,
    ) -> Result<(), Error> {
        let mut writer = self.writer.lock().unwrap_or_else(PoisonError::into_inner);
        let conn = &mut writer.conn;
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        // The line's tables, and the last valid_ms of live the build is compared with.
        let (line, valid_ms, before): (String, i64, i64) = tx.query_row(
            "SELECT iif(branch = 'pts', 'pts', 'ryll'), valid_ms, valid_ms - (branch <> 'pts') \
             FROM spice_build WHERE build = ?1",
            [build],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )?;
        tx.execute_batch(NOW)?;
        {
            let mut node = tx.prepare("INSERT INTO now_node VALUES (?1, ?2, ?3)")?;
            for (thing, class, tree) in nodes {
                node.execute(params![thing, class, tree])?;
            }
            let mut edge = tx.prepare("INSERT INTO now_edge VALUES (?1, ?2, ?3)")?;
            for (src, field, dst) in edges {
                edge.execute(params![src, field, dst])?;
            }
            let mut place = tx.prepare("INSERT INTO now_place VALUES (?1, ?2, ?3, ?4, ?5, ?6)")?;
            for (thing, [x, y, z, yaw], volume) in places {
                place.execute(params![thing, x, y, z, yaw, volume])?;
            }
        }
        for change in CHANGES {
            tx.execute(
                &change.replace("{line}", &line),
                params![valid_ms, recorded_ms, before],
            )?;
        }
        tx.execute_batch("DROP TABLE now_node; DROP TABLE now_edge; DROP TABLE now_place;")?;
        tx.commit()?;
        truncate_log(conn)
    }
}

/// A build's things, links and positions, while it is compared with its line.
const NOW: &str = "\
    CREATE TEMP TABLE now_node (thing TEXT PRIMARY KEY, class INTEGER, tree INTEGER) WITHOUT ROWID; \
    CREATE TEMP TABLE now_edge (src TEXT, field INTEGER, dst TEXT, PRIMARY KEY (src, field, dst)) \
    WITHOUT ROWID; \
    CREATE TEMP TABLE now_place (thing TEXT PRIMARY KEY, x REAL, y REAL, z REAL, yaw REAL, \
    volume INTEGER) \
    WITHOUT ROWID;";

/// What a build changes in the tables of its `{line}`, at the `valid_ms` `?1` and the
/// `recorded_ms` `?2`, against live as of `?3`: the things it begins or changes, those it ends,
/// the links it begins and those it ends, and the positions it begins or changes and those it ends.
const CHANGES: [&str; 6] = [
    "INSERT INTO {line}_node (thing, class, tree, valid_ms, recorded_ms, weight) \
     SELECT n.thing, n.class, n.tree, ?1, ?2, 1 FROM now_node n LEFT JOIN \
     (SELECT thing, class, tree, weight, max(valid_ms) FROM ryll_node WHERE valid_ms <= ?3 \
     GROUP BY thing) r ON r.thing = n.thing AND r.weight = 1 \
     WHERE r.thing IS NULL OR r.class IS NOT n.class OR r.tree IS NOT n.tree \
     ON CONFLICT DO NOTHING",
    "INSERT INTO {line}_node (thing, valid_ms, recorded_ms, weight) \
     SELECT r.thing, ?1, ?2, -1 FROM \
     (SELECT thing, weight, max(valid_ms) FROM ryll_node WHERE valid_ms <= ?3 GROUP BY thing) r \
     WHERE r.weight = 1 AND NOT EXISTS (SELECT 1 FROM now_node n WHERE n.thing = r.thing) \
     ON CONFLICT DO NOTHING",
    "INSERT INTO {line}_edge (src, field, dst, valid_ms, recorded_ms, weight) \
     SELECT n.src, n.field, n.dst, ?1, ?2, 1 FROM now_edge n WHERE \
     (SELECT coalesce(sum(r.weight), 0) FROM ryll_edge r WHERE r.src = n.src \
     AND r.field = n.field AND r.dst = n.dst AND r.valid_ms <= ?3) = 0 \
     ON CONFLICT DO NOTHING",
    "INSERT INTO {line}_edge (src, field, dst, valid_ms, recorded_ms, weight) \
     SELECT r.src, r.field, r.dst, ?1, ?2, -1 FROM ryll_edge r WHERE r.valid_ms <= ?3 \
     GROUP BY r.src, r.field, r.dst HAVING sum(r.weight) <> 0 AND NOT EXISTS \
     (SELECT 1 FROM now_edge n WHERE n.src = r.src AND n.field = r.field AND n.dst = r.dst) \
     ON CONFLICT DO NOTHING",
    "INSERT INTO {line}_place (thing, x, y, z, yaw, volume, valid_ms, recorded_ms, weight) \
     SELECT n.thing, n.x, n.y, n.z, n.yaw, n.volume, ?1, ?2, 1 FROM now_place n LEFT JOIN \
     (SELECT thing, x, y, z, yaw, volume, weight, max(valid_ms) FROM ryll_place WHERE valid_ms <= ?3 \
     GROUP BY thing) r ON r.thing = n.thing AND r.weight = 1 \
     WHERE r.thing IS NULL OR (r.x, r.y, r.z, r.yaw, r.volume) \
     IS NOT (n.x, n.y, n.z, n.yaw, n.volume) \
     ON CONFLICT DO NOTHING",
    "INSERT INTO {line}_place (thing, valid_ms, recorded_ms, weight) \
     SELECT r.thing, ?1, ?2, -1 FROM \
     (SELECT thing, weight, max(valid_ms) FROM ryll_place WHERE valid_ms <= ?3 GROUP BY thing) r \
     WHERE r.weight = 1 AND NOT EXISTS (SELECT 1 FROM now_place n WHERE n.thing = r.thing) \
     ON CONFLICT DO NOTHING",
];

/// The integer of each value, by its sha256, and of each field, class and label id that this
/// writer has made or read.
#[derive(Debug, Default)]
struct Numbers {
    values: HashMap<[u8; 32], i64>,
    ids: HashMap<i64, i64>,
}

/// The trees one send names, by their sha256 in hex: each one's integer, and whether the send
/// made it, so that its nodes and facts are to be written.
type Trees<'r> = HashMap<&'r str, (i64, bool)>;

const TREE: [&str; 2] = [
    "INSERT INTO spice_tree (hash) VALUES (?1) ON CONFLICT DO NOTHING",
    "SELECT tree FROM spice_tree WHERE hash = ?1",
];
const ID: [&str; 2] = [
    "INSERT INTO spice_id (id) VALUES (?1) ON CONFLICT DO NOTHING",
    "SELECT n FROM spice_id WHERE id = ?1",
];
const VALUE: [&str; 2] = [
    "INSERT INTO spice_value (hash, tag, int, real, text, x, y, z, w) \
     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9) ON CONFLICT DO NOTHING",
    "SELECT value FROM spice_value WHERE hash = ?1",
];
// Two units of one send may hold the same new tree, and send its nodes and facts twice.
const NODE: &str = "INSERT INTO spice_node (tree, node, parent, kind, class) \
    VALUES (?1, ?2, ?3, ?4, ?5) ON CONFLICT DO NOTHING";
const FACT: &str = "INSERT INTO spice_fact (tree, node, slot, field, key, value, child) \
    VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7) ON CONFLICT DO NOTHING";

impl Numbers {
    /// Writes `rows`, the values first, since a fact names a value by its integer.
    fn write(&mut self, tx: &Transaction, rows: &Map<String, Value>) -> Result<(), Error> {
        let mut trees = Trees::new();
        for row in rows.get("spice_value").map_or(&[][..], each) {
            self.value(tx, row)?;
        }
        for (table, rows) in rows {
            for row in each(rows) {
                match table.as_str() {
                    "spice_value" => {}
                    "spice_node" => self.node(tx, &mut trees, row)?,
                    "spice_fact" => self.fact(tx, &mut trees, row)?,
                    "spice_unit" | "spice_object" if row["tree"].is_string() => {
                        let mut numbered = row.clone();
                        numbered["tree"] = tree(tx, &mut trees, table, row)?.0.into();
                        insert(tx, table, &numbered)?;
                    }
                    _ => insert(tx, table, row)?,
                }
            }
        }
        Ok(())
    }

    /// Writes a `spice_value` row, unless spice holds its sha256, and keeps its integer.
    fn value(&mut self, tx: &Transaction, row: &Value) -> Result<(), Error> {
        let table = "spice_value";
        let hash = sha(table, &row["value"])?;
        if self.values.contains_key(&hash) {
            return Ok(());
        }
        let mut columns = vec![Column::Blob(hash.to_vec())];
        for name in ["tag", "int", "real", "text", "x", "y", "z", "w"] {
            columns.push(column(table, &row[name])?);
        }
        let (n, _) = number(tx, VALUE, &columns)?;
        self.values.insert(hash, n);
        Ok(())
    }

    /// The integer of the value a fact's `row` names in `name`, or NULL when it names none.
    fn value_of(&self, row: &Value, name: &str) -> Result<Column, Error> {
        if row[name].is_null() {
            return Ok(Column::Null);
        }
        let n = self.values.get(&sha("spice_fact", &row[name])?);
        n.map(|n| Column::Integer(*n))
            .ok_or_else(|| Error::Row(format!("spice_fact: no value {}", row[name])))
    }

    /// The integer of the 64-bit id `row` of `table` holds in `name`, or NULL when it holds none.
    fn id(
        &mut self,
        tx: &Transaction,
        table: &str,
        row: &Value,
        name: &str,
    ) -> Result<Column, Error> {
        let Column::Integer(id) = column(table, &row[name])? else {
            return Ok(Column::Null);
        };
        if let Some(n) = self.ids.get(&id) {
            return Ok(Column::Integer(*n));
        }
        let (n, _) = number(tx, ID, &[Column::Integer(id)])?;
        self.ids.insert(id, n);
        Ok(Column::Integer(n))
    }

    /// Writes a `spice_node` row, unless spice held its tree before this send.
    fn node<'r>(
        &mut self,
        tx: &Transaction,
        trees: &mut Trees<'r>,
        row: &'r Value,
    ) -> Result<(), Error> {
        let table = "spice_node";
        let (tree, new) = tree(tx, trees, table, row)?;
        if new {
            tx.prepare_cached(NODE)?.execute(params![
                tree,
                column(table, &row["node"])?,
                column(table, &row["parent"])?,
                column(table, &row["kind"])?,
                self.id(tx, table, row, "class_id")?,
            ])?;
        }
        Ok(())
    }

    /// Writes a `spice_fact` row, unless spice held its tree before this send.
    fn fact<'r>(
        &mut self,
        tx: &Transaction,
        trees: &mut Trees<'r>,
        row: &'r Value,
    ) -> Result<(), Error> {
        let table = "spice_fact";
        let (tree, new) = tree(tx, trees, table, row)?;
        if new {
            tx.prepare_cached(FACT)?.execute(params![
                tree,
                column(table, &row["node"])?,
                column(table, &row["slot"])?,
                self.id(tx, table, row, "field")?,
                self.value_of(row, "key")?,
                self.value_of(row, "value")?,
                column(table, &row["child"])?,
            ])?;
        }
        Ok(())
    }
}

/// The integer of the tree `row` of `table` names, and whether this send made it.
fn tree<'r>(
    tx: &Transaction,
    trees: &mut Trees<'r>,
    table: &str,
    row: &'r Value,
) -> Result<(i64, bool), Error> {
    let hash = sha(table, &row["tree"])?;
    let name = row["tree"].as_str().unwrap_or_default();
    if let Some(held) = trees.get(name) {
        return Ok(*held);
    }
    let held = number(tx, TREE, &[Column::Blob(hash.to_vec())])?;
    trees.insert(name, held);
    Ok(held)
}

/// Inserts a row of `columns` with the first of `sql`, and gives its integer and true; when the
/// row is there, gives the integer the second of `sql` finds by the first of `columns`, and false.
fn number(tx: &Transaction, sql: [&str; 2], columns: &[Column]) -> Result<(i64, bool), Error> {
    let [insert, held] = sql;
    if tx
        .prepare_cached(insert)?
        .execute(rusqlite::params_from_iter(columns))?
        == 1
    {
        return Ok((tx.last_insert_rowid(), true));
    }
    let n = tx
        .prepare_cached(held)?
        .query_row([&columns[0]], |r| r.get(0))?;
    Ok((n, false))
}

/// The 32 bytes of the sha256 `name` gives in hex, in a row of `table`.
fn sha(table: &str, name: &Value) -> Result<[u8; 32], Error> {
    let bad = || Error::Row(format!("{table}: {name} is not a sha256"));
    let text = name.as_str().filter(|t| t.len() == 64).ok_or_else(bad)?;
    let mut hash = [0; 32];
    for (i, byte) in hash.iter_mut().enumerate() {
        let two = text.get(2 * i..2 * i + 2).ok_or_else(bad)?;
        *byte = u8::from_str_radix(two, 16).map_err(|_| bad())?;
    }
    Ok(hash)
}

/// A table's rows as they are sent: a list of rows, or one row.
fn each(rows: &Value) -> &[Value] {
    match rows {
        Value::Array(list) => list,
        row => std::slice::from_ref(row),
    }
}

/// The size of the store's write-ahead log above which a send that commits starts it over.
const LOG_LIMIT: u64 = 1 << 30;

/// When the `-wal` file of the database `conn` writes is larger than [`LOG_LIMIT`], copies the
/// log back into the database, starts it over and truncates it to zero. A checkpoint that finds
/// the log busy leaves it for the next commit; a log whose size cannot be read is not over.
fn truncate_log(conn: &Connection) -> Result<(), Error> {
    let Some(db) = conn.path().filter(|p| !p.is_empty()) else {
        return Ok(());
    };
    let size = std::fs::metadata(format!("{db}-wal")).map_or(0, |m| m.len());
    if size <= LOG_LIMIT {
        return Ok(());
    }
    match conn.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(())) {
        Err(e) if e.sqlite_error_code() != Some(rusqlite::ErrorCode::DatabaseBusy) => Err(e.into()),
        _ => Ok(()),
    }
}

/// Inserts `row` into `table`, ignoring it when the table holds its key.
fn insert(tx: &Transaction, table: &str, row: &Value) -> Result<(), Error> {
    let Value::Object(row) = row else {
        return Err(Error::Row(format!("{table}: a row is not an object")));
    };
    let plain = |name: &str| {
        !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
    };
    if let Some(bad) = std::iter::once(table)
        .chain(row.keys().map(String::as_str))
        .find(|name| !plain(name))
    {
        return Err(Error::Row(format!("{table}: {bad:?} is not a plain name")));
    }
    let columns: Vec<String> = row.keys().map(|c| format!("\"{c}\"")).collect();
    let marks: Vec<String> = (1..=row.len()).map(|i| format!("?{i}")).collect();
    let sql = format!(
        "INSERT INTO \"{table}\" ({}) VALUES ({}) ON CONFLICT DO NOTHING",
        columns.join(", "),
        marks.join(", ")
    );
    let values = row
        .values()
        .map(|v| column(table, v))
        .collect::<Result<Vec<_>, _>>()?;
    tx.prepare_cached(&sql)?
        .execute(rusqlite::params_from_iter(values))?;
    Ok(())
}

/// `value` as a column of `table` holds it.
fn column(table: &str, value: &Value) -> Result<Column, Error> {
    Ok(match value {
        Value::Null => Column::Null,
        Value::Bool(b) => Column::Integer(i64::from(*b)),
        Value::Number(n) => match (n.as_i64(), n.as_f64()) {
            (Some(int), _) => Column::Integer(int),
            (None, Some(real)) if !n.is_u64() => Column::Real(real),
            _ => return Err(Error::Row(format!("{table}: {n} is above i64::MAX"))),
        },
        Value::String(text) => Column::Text(text.clone()),
        Value::Array(_) | Value::Object(_) => Column::Text(value.to_string()),
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use serde_json::json;

    use super::*;

    fn spice() -> Spice {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE t (k TEXT PRIMARY KEY, \"check\" INTEGER, r REAL, j TEXT NOT NULL);",
        )
        .unwrap();
        Spice::new(conn)
    }

    fn all(spice: &Spice) -> Vec<(String, Option<i64>, Option<f64>, String)> {
        let writer = spice.writer.lock().unwrap();
        let mut rows = writer
            .conn
            .prepare("SELECT k, \"check\", r, j FROM t ORDER BY k")
            .unwrap();
        rows.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap()
    }

    fn rows(value: Value) -> Map<String, Value> {
        let Value::Object(rows) = value else {
            panic!("rows are an object: {value}")
        };
        rows
    }

    #[test]
    fn a_row_and_a_list_of_rows_are_written_with_each_value_as_its_column() {
        let spice = spice();
        let sent = json!({ "t": [
            { "k": "a", "check": true, "r": 0.5, "j": [1, 2] },
            { "k": "b", "check": -7, "r": null, "j": "text" },
        ] });
        spice.write(&rows(sent)).unwrap();
        spice
            .write(&rows(json!({ "t": { "k": "c", "j": "one" } })))
            .unwrap();
        assert_eq!(
            all(&spice),
            [
                ("a".to_owned(), Some(1), Some(0.5), "[1,2]".to_owned()),
                ("b".to_owned(), Some(-7), None, "text".to_owned()),
                ("c".to_owned(), None, None, "one".to_owned()),
            ]
        );
    }

    #[test]
    fn a_row_whose_key_spice_holds_is_ignored() {
        let spice = spice();
        spice
            .write(&rows(json!({ "t": { "k": "a", "j": "first" } })))
            .unwrap();
        spice
            .write(&rows(json!({ "t": { "k": "a", "j": "second" } })))
            .unwrap();
        assert_eq!(
            all(&spice),
            [("a".to_owned(), None, None, "first".to_owned())]
        );
    }

    #[test]
    fn a_log_past_the_limit_is_truncated_after_the_next_send() {
        let dir = std::env::temp_dir().join(format!("kessel-spice-log-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let db = dir.join("spice.sqlite");
        let conn = Connection::open(&db).unwrap();
        conn.execute_batch(
            "PRAGMA journal_mode = WAL; PRAGMA wal_autocheckpoint = 0;
             CREATE TABLE t (k TEXT PRIMARY KEY, j TEXT NOT NULL);",
        )
        .unwrap();
        let spice = Spice::new(conn);
        let wal = dir.join("spice.sqlite-wal");
        // The log past the limit: its frames, then a sparse tail SQLite does not read.
        std::fs::OpenOptions::new()
            .write(true)
            .open(&wal)
            .unwrap()
            .set_len(LOG_LIMIT + 1)
            .unwrap();
        spice
            .write(&rows(json!({ "t": { "k": "a", "j": "one" } })))
            .unwrap();
        assert_eq!(std::fs::metadata(&wal).unwrap().len(), 0);
        drop(spice);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_send_is_written_whole_or_not_at_all() {
        let spice = spice();
        let refused = json!({ "t": [{ "k": "a", "j": "kept?" }, { "k": "b", "j": null }] });
        assert!(matches!(spice.write(&rows(refused)), Err(Error::Sql(_))));
        let too_big = json!({ "t": [{ "k": "a", "j": "x" }, { "k": "b", "j": u64::MAX }] });
        assert!(matches!(spice.write(&rows(too_big)), Err(Error::Row(_))));
        let named = json!({ "t": [{ "k": "a", "j": "x" }, { "k; DROP": "b", "j": "y" }] });
        assert!(matches!(spice.write(&rows(named)), Err(Error::Row(_))));
        assert_eq!(all(&spice), []);
    }

    /// A spice of this crate's migrations, in memory.
    fn migrated() -> Spice {
        let migrations = migratr::load_dir(std::path::Path::new(crate::MIGRATIONS_DIR)).unwrap();
        let mut made = migratr::RusqliteExecutor::new(Connection::open_in_memory().unwrap());
        migratr::up(&mut made, &migrations, None).unwrap();
        let tables: String = made
            .connection()
            .query_row(
                "SELECT group_concat(sql, ';') FROM sqlite_schema WHERE name LIKE 'spice%' \
                 OR name LIKE 'ryll%'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(&tables).unwrap();
        Spice::new(conn)
    }

    /// The rows of `sql`, each a JSON array of its columns.
    fn got(spice: &Spice, sql: &str) -> Vec<Value> {
        let writer = spice.writer.lock().unwrap();
        let mut rows = writer.conn.prepare(sql).unwrap();
        let columns = rows.column_count();
        rows.query_map([], |r| {
            (0..columns)
                .map(|i| {
                    Ok(match r.get(i)? {
                        Column::Null => Value::Null,
                        Column::Integer(int) => json!(int),
                        Column::Real(real) => json!(real),
                        Column::Text(text) => json!(text),
                        Column::Blob(bytes) => json!(bytes),
                    })
                })
                .collect()
        })
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
    }

    /// A sha256 of the byte `b` 32 times, in hex.
    fn hash(b: u8) -> String {
        format!("{b:02x}").repeat(32)
    }

    /// A u64 as spice stores it, its bits in an i64.
    fn bits(id: u64) -> i64 {
        id.cast_signed()
    }

    const FIELD: u64 = 0x4000_0002_7F6E_1C3B;
    const CLASS: u64 = 0x8000_0009_6745_3DBA;
    const GUID: u64 = 0xE000_0000_56C4_ED0B;

    /// The unit `content` of an object of `build` as the read step sends it, its tree one node
    /// whose `FIELD` holds `int` under `tag`, in a file of its own.
    fn object(build: &str, content: &str, tag: i64, int: i64) -> Map<String, Value> {
        let (tree, value) = (hash(1), hash(2));
        rows(json!({
            "spice_file": { "build": build, "archive": "main", "key": 1, "content": content },
            "spice_unit_in": { "file": content, "position": 0, "unit": content },
            "spice_unit": { "content": content, "kind": "object", "tree": tree },
            "spice_object": { "content": content, "guid": bits(GUID), "tree": tree },
            "spice_node": [{ "tree": tree, "node": 0, "parent": null, "kind": 1,
                "class_id": null }],
            "spice_fact": [{ "tree": tree, "node": 0, "slot": 0, "field": bits(FIELD),
                "key": null, "value": value, "child": null }],
            "spice_value": [{ "value": value, "tag": tag, "int": int }],
        }))
    }

    /// The units a build's files hold.
    const UNITS: &str = "(SELECT u.unit FROM spice_file f JOIN spice_unit_in u ON u.file = f.content \
         WHERE f.build = 'live')";

    /// FR-KESSEL-032, 9906ae760806: that the sha256 is of the root's canonical bytes is
    /// kessel-decode's to keep, and tested there.
    #[test]
    fn a_tree_is_held_once_beside_its_sha256() {
        let spice = migrated();
        spice.write(&object("live", "a", 1, 7)).unwrap();
        spice.write(&object("live", "b", 1, 7)).unwrap();
        assert_eq!(
            got(&spice, "SELECT tree, hash FROM spice_tree"),
            [json!((1, [1; 32]))]
        );
        for table in ["spice_unit", "spice_object"] {
            let trees = got(&spice, &format!("SELECT content, tree FROM {table}"));
            assert_eq!(trees, [json!(["a", 1]), json!(["b", 1])], "{table}");
        }
        for table in ["spice_node", "spice_fact"] {
            let trees = got(&spice, &format!("SELECT tree FROM {table}"));
            assert_eq!(trees, [json!([1])], "{table}");
        }
    }

    /// FR-KESSEL-032, 999c9be18b21: that the sha256 is of the value's canonical bytes is
    /// kessel-decode's to keep, and tested there.
    #[test]
    fn a_value_is_held_once_beside_its_sha256() {
        let spice = migrated();
        spice.write(&object("live", "a", 1, 7)).unwrap();
        let mut other = object("live", "b", 1, 7);
        for table in ["spice_unit", "spice_object"] {
            other[table]["tree"] = json!(hash(3));
        }
        for table in ["spice_node", "spice_fact"] {
            other[table][0]["tree"] = json!(hash(3));
        }
        spice.write(&other).unwrap();
        assert_eq!(
            got(&spice, "SELECT value, hash, tag, int FROM spice_value"),
            [json!((1, [2; 32], 1, 7))]
        );
        assert_eq!(
            got(&spice, "SELECT tree, value FROM spice_fact"),
            [json!([1, 1]), json!([2, 1])]
        );
    }

    /// FR-KESSEL-080, 96b5d4d431bf: that the volume type is the property's is kessel-proc's to
    /// keep, and tested there.
    #[test]
    fn a_build_that_changes_a_volume_type_alone_writes_a_new_position() {
        let spice = migrated();
        let at = [1.0, 2.0, 3.0, 90.0];
        for (day, volume) in [(1, None), (2, Some(3)), (3, Some(3)), (4, Some(4))] {
            let build = format!("live:{day}");
            let row = json!({ "build": build, "branch": "live", "valid_ms": day });
            spice.write(&rows(json!({ "spice_build": row }))).unwrap();
            let places = [("placement.1", at, volume)];
            spice.write_graph(&build, 9, [], [], places).unwrap();
        }
        assert_eq!(
            got(
                &spice,
                "SELECT x, y, z, yaw, volume, valid_ms, weight FROM ryll_place"
            ),
            [(None, 1), (Some(3), 2), (Some(4), 4)]
                .map(|(volume, day)| json!([1.0, 2.0, 3.0, 90.0, volume, day, 1]))
        );
    }

    /// FR-KESSEL-033, bfca10338449.
    #[test]
    fn a_guid_and_a_0x0f_reference_resolve_to_the_object_of_that_guid() {
        for tag in [0x01, 0x0F] {
            let spice = migrated();
            spice.write(&object("live", "a", tag, bits(GUID))).unwrap();
            let reached = got(
                &spice,
                &format!(
                    "SELECT o.content FROM spice_value v JOIN spice_object o ON o.guid = v.int \
                     WHERE v.tag = {tag} AND o.content IN {UNITS}"
                ),
            );
            assert_eq!(reached, [json!(["a"])], "tag {tag:#04x}");
        }
    }

    /// The kinds of unit outside the GOM.
    const KINDS: [&str; 15] = [
        "area", "room", "xml", "facefx", "scpt", "sdef", "dds", "bnk", "wem", "acb", "gr2", "jba",
        "mph", "amx", "clo",
    ];

    /// FR-KESSEL-044, 23125b67a6e9.
    #[test]
    fn a_unit_of_each_kind_outside_the_gom_is_recorded() {
        let spice = migrated();
        let units: Vec<Value> = KINDS
            .iter()
            .map(|kind| json!({ "content": format!("a {kind}"), "kind": kind }))
            .collect();
        spice.write(&rows(json!({ "spice_unit": units }))).unwrap();
        assert_eq!(
            got(&spice, "SELECT kind FROM spice_unit ORDER BY rowid"),
            KINDS.map(|kind| json!([kind]))
        );
    }

    /// FR-KESSEL-044, 23262c6b917d.
    #[test]
    fn an_elements_records_and_chunks_class_is_its_names_label_id() {
        let spice = migrated();
        let nodes = [(6, 60), (7, bits(CLASS)), (8, 80)];
        let sent: Vec<Value> = (0..)
            .zip(nodes)
            .map(|(node, (kind, label))| {
                json!({ "tree": hash(1), "node": node, "kind": kind, "class_id": label })
            })
            .collect();
        spice.write(&rows(json!({ "spice_node": sent }))).unwrap();
        assert_eq!(
            got(
                &spice,
                "SELECT n.kind, i.id FROM spice_node n JOIN spice_id i ON i.n = n.class \
                 ORDER BY n.node"
            ),
            nodes.map(|(kind, label)| json!([kind, label]))
        );
    }

    /// FR-KESSEL-044, 2338db3ffa32.
    #[test]
    fn a_fact_of_a_record_carries_its_field_as_a_label_id() {
        let spice = migrated();
        spice
            .write(&rows(json!({
                "spice_node": { "tree": hash(1), "node": 0, "kind": 7, "class_id": 70 },
                "spice_fact": { "tree": hash(1), "node": 0, "slot": 0, "field": bits(FIELD),
                    "value": hash(2) },
                "spice_value": { "value": hash(2), "tag": 0x101, "int": 1 },
            })))
            .unwrap();
        assert_eq!(
            got(
                &spice,
                "SELECT n.kind, i.id FROM spice_fact f JOIN spice_id i ON i.n = f.field \
                 JOIN spice_node n USING (tree, node)"
            ),
            [json!([7, bits(FIELD)])]
        );
    }

    /// FR-KESSEL-044, 234581063663.
    #[test]
    fn a_value_holds_w_beside_x_y_and_z() {
        let spice = migrated();
        spice
            .write(&rows(
                json!({ "spice_value": { "value": hash(2), "tag": 0x207,
                "x": 0.5, "y": -1.25, "z": 2.0, "w": 1.0 } }),
            ))
            .unwrap();
        assert_eq!(
            got(&spice, "SELECT x, y, z, w FROM spice_value"),
            [json!([0.5, -1.25, 2.0, 1.0])]
        );
    }

    /// FR-KESSEL-044, 235dc3a96db0.
    #[test]
    fn a_decode_run_records_its_bytes_unread() {
        let spice = migrated();
        spice
            .write(&rows(
                json!({ "spice_decode": { "content": "a", "decoder": "read_area",
                "status": "ok", "values_read": 12, "bytes_unread": 46 } }),
            ))
            .unwrap();
        assert_eq!(
            got(&spice, "SELECT bytes_unread FROM spice_decode"),
            [json!([46])]
        );
    }

    /// FR-KESSEL-044, 236503cfee53.
    #[test]
    fn a_script_listed_holds_its_hash_by_sdef_id_and_flag() {
        let spice = migrated();
        // One key differs from the first in each of its three parts, and the first comes again.
        let sent = [
            ("a", 1, 0, 10),
            ("b", 1, 0, 11),
            ("a", 2, 0, 12),
            ("a", 1, 1, 13),
            ("a", 1, 0, 14),
        ];
        let listed = sent.map(
            |(sdef, id, flag, hash)| json!({ "sdef": sdef, "id": id, "flag": flag, "hash": hash }),
        );
        spice
            .write(&rows(json!({ "spice_script_listed": listed })))
            .unwrap();
        assert_eq!(
            got(
                &spice,
                "SELECT sdef, id, flag, hash FROM spice_script_listed ORDER BY rowid"
            ),
            [sent[0], sent[1], sent[2], sent[3]].map(|row| json!(row))
        );
    }

    /// FR-KESSEL-044, 237d0ddc78b8.
    #[test]
    fn a_label_is_of_a_tag_a_wwise_name_or_a_kind() {
        let spice = migrated();
        let of: Vec<&str> = ["tag", "wwise"].into_iter().chain(KINDS).collect();
        let labels: Vec<Value> = of
            .iter()
            .map(|of| json!({ "id": 1, "of": of, "name": "name", "status": "kessel" }))
            .collect();
        spice
            .write(&rows(json!({ "spice_label": labels })))
            .unwrap();
        let held = got(&spice, "SELECT of FROM spice_label ORDER BY rowid");
        assert_eq!(held, of.iter().map(|of| json!([of])).collect::<Vec<_>>());
    }
}
