//! What becomes of the rows kessel-proc's processors send: each send is written in one
//! transaction, every row or none, and a row whose key spice already holds is ignored, so the
//! same rows sent again write nothing new.

use std::sync::{Mutex, PoisonError};

use rusqlite::types::Value as Column;
use rusqlite::{Connection, Transaction, TransactionBehavior};
use serde_json::{Map, Value};

use crate::Error;

/// Spice's database, written through one connection.
#[derive(Debug)]
pub struct Spice {
    conn: Mutex<Connection>,
}

impl Spice {
    /// Spice written through `conn`, a connection to a database whose spice tables are migrated.
    #[must_use]
    pub fn new(conn: Connection) -> Self {
        // One statement stays prepared for each table and set of columns written.
        conn.set_prepared_statement_cache_capacity(64);
        Self {
            conn: Mutex::new(conn),
        }
    }

    /// Writes `rows` in one transaction: every row or none. Each key is a spice table and its
    /// value one row, an object whose fields are the row's columns, or a list of rows. A row
    /// whose key spice already holds is ignored. A string is written as text, an integer as an
    /// integer, a real as a real, a bool as 0 or 1, a null as NULL, and a list or an object as
    /// its JSON text. After the commit, a write-ahead log larger than 1 GiB is checkpointed and
    /// truncated.
    ///
    /// # Errors
    /// [`Error::Row`] when a table or column name is not a plain name, a row is not an object, or
    /// an integer is above `i64::MAX`; [`Error::Sql`] when SQLite refuses a row or the
    /// transaction, and nothing is written then, or refuses the checkpoint for a reason other
    /// than a busy log, after the rows are written.
    pub fn write(&self, rows: &Map<String, Value>) -> Result<(), Error> {
        let mut conn = self.conn.lock().unwrap_or_else(PoisonError::into_inner);
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        for (table, rows) in rows {
            match rows {
                Value::Array(list) => {
                    for row in list {
                        insert(&tx, table, row)?;
                    }
                }
                row => insert(&tx, table, row)?,
            }
        }
        tx.commit()?;
        truncate_log(&conn)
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
        let conn = spice.conn.lock().unwrap();
        let mut rows = conn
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
}
