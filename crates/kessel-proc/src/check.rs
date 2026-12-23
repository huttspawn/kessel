//! The build's check (FR-KESSEL-038, FR-KESSEL-051): what a load read, against the client's
//! registers, the branch's previous build and the kinds its units were told as, with each told
//! unit that did not decode and each kind's bytes unread, as `spice_check` rows: it counts the
//! files a load read against the units it decoded, and not the files it never read. It reads
//! spice through a read-only connection of its own; kessel-spice writes the rows it gives.

use std::collections::HashSet;
use std::path::Path;

use rusqlite::{Connection, OpenFlags, OptionalExtension};
use serde_json::{Map, Value, json};

use crate::{gives, lookup3, row};

/// The units a build's files hold, for `IN` against a content column; `?1` is the build.
const UNITS: &str = "(SELECT u.unit FROM spice_file f JOIN spice_unit_in u ON u.file = f.content WHERE f.build = ?1)";

/// The units of the build that `spice_gom_type` holds records of: its client.gom; `?1` is the
/// build. Enum references resolve against these, found once, so each lookup probes them and not
/// every unit of the build.
const GOMS: &str = "(SELECT DISTINCT gom FROM spice_gom_type WHERE gom IN \
    (SELECT u.unit FROM spice_file f JOIN spice_unit_in u ON u.file = f.content WHERE f.build = ?1))";

/// Where a listed bucket's file sits.
const BUCKETS: &str = "/resources/systemgenerated/buckets/";

/// The `spice_check` rows of `build`, read from the spice database at `spice`.
pub(crate) fn check(
    spice: &Path,
    input: &Map<String, Value>,
) -> Result<Map<String, Value>, String> {
    let build = input
        .get("build")
        .and_then(Value::as_str)
        .ok_or("check: no build")?;
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let conn = Connection::open_with_flags(spice, flags)
        .map_err(|e| format!("check: {}: {e}", spice.display()))?;
    let rows = Check {
        conn: &conn,
        build,
        rows: Vec::new(),
    }
    .run()
    .map_err(|e| format!("check {build}: {e}"))?;
    Ok(gives([("spice_check", Value::Array(rows))]))
}

struct Check<'c> {
    conn: &'c Connection,
    build: &'c str,
    rows: Vec<Value>,
}

/// A GUID as spice stores it (its bits in an i64), in decimal.
fn decimal(guid: i64) -> String {
    guid.cast_unsigned().to_string()
}

impl Check<'_> {
    fn run(mut self) -> rusqlite::Result<Vec<Value>> {
        self.prototypes()?;
        self.buckets()?;
        self.objects_per_kind()?;
        self.unresolved_refs()?;
        self.guid_proved()?;
        self.decode_errors()?;
        self.told_per_kind()?;
        self.told_missing()?;
        self.bytes_unread()?;
        Ok(self.rows)
    }

    fn push(&mut self, check: &str, subject: &str, counts: [Option<i64>; 3]) {
        let [expected, found, missing] = counts;
        self.rows.push(row([
            ("build", json!(self.build)),
            ("check", json!(check)),
            ("subject", json!(subject)),
            ("expected", json!(expected)),
            ("found", json!(found)),
            ("missing", json!(missing)),
        ]));
    }

    /// A row of subject 'all' for `expected` and the `missing` subjects, and one row per missing
    /// subject, expected 1, found 0, missing 1.
    fn all_and_missing(&mut self, check: &str, expected: i64, missing: &[String]) {
        let gone = i64::try_from(missing.len()).unwrap_or(i64::MAX);
        self.push(
            check,
            "all",
            [Some(expected), Some(expected - gone), Some(gone)],
        );
        for subject in missing {
            self.push(check, subject, [Some(1), Some(0), Some(1)]);
        }
    }

    fn column<T: rusqlite::types::FromSql>(&self, sql: &str) -> rusqlite::Result<Vec<T>> {
        let mut statement = self.conn.prepare(sql)?;
        let out = statement.query_map([self.build], |r| r.get(0))?;
        out.collect()
    }

    fn count(&self, sql: &str) -> rusqlite::Result<i64> {
        self.conn.query_row(sql, [self.build], |r| r.get(0))
    }

    /// Prototypes registered by the build's prototypes.info against the objects it read.
    fn prototypes(&mut self) -> rusqlite::Result<()> {
        let registered = format!("SELECT DISTINCT guid FROM spice_prototype WHERE pinf IN {UNITS}");
        let expected = self.count(&format!("SELECT count(*) FROM ({registered})"))?;
        let missing: Vec<i64> = self.column(&format!(
            "{registered} AND guid NOT IN (SELECT guid FROM spice_object \
             WHERE content IN {UNITS} AND guid IS NOT NULL) ORDER BY guid"
        ))?;
        let missing: Vec<String> = missing.into_iter().map(decimal).collect();
        self.all_and_missing("prototypes", expected, &missing);
        Ok(())
    }

    /// Buckets listed by the build's buckets.info against those read: a listed bucket is read when
    /// the build files its path's key with units in that file.
    fn buckets(&mut self) -> rusqlite::Result<()> {
        let listed: Vec<String> = self.column(&format!(
            "SELECT DISTINCT bucket_name FROM spice_bucket_listed WHERE pbck IN {UNITS} \
             ORDER BY bucket_name"
        ))?;
        // The keys of the build's files that hold units, read in one pass: spice_file's key comes
        // after its archive in the primary key, so a lookup per bucket would scan the build's files.
        let read: HashSet<i64> = self
            .column::<i64>(
                "SELECT DISTINCT f.key FROM spice_file f WHERE f.build = ?1 \
                 AND EXISTS (SELECT 1 FROM spice_unit_in u WHERE u.file = f.content)",
            )?
            .into_iter()
            .collect();
        let missing: Vec<String> = listed
            .iter()
            .filter(|name| !read.contains(&lookup3(&format!("{BUCKETS}{name}")).cast_signed()))
            .cloned()
            .collect();
        let expected = i64::try_from(listed.len()).unwrap_or(i64::MAX);
        self.all_and_missing("buckets", expected, &missing);
        Ok(())
    }

    /// Each kind's objects in `build`.
    fn kinds(&self, build: &str) -> rusqlite::Result<Vec<(String, i64)>> {
        let mut statement = self.conn.prepare(&format!(
            "SELECT kind, count(*) FROM spice_object WHERE content IN {UNITS} \
             GROUP BY kind ORDER BY kind"
        ))?;
        let out = statement.query_map([build], |r| {
            Ok((
                r.get::<_, Option<String>>(0)?.unwrap_or_default(),
                r.get(1)?,
            ))
        })?;
        out.collect()
    }

    /// Objects per kind against the branch's previous build: the one with the greatest `valid_ms`
    /// below this build's.
    fn objects_per_kind(&mut self) -> rusqlite::Result<()> {
        let previous: Option<String> = self
            .conn
            .query_row(
                "SELECT p.build FROM spice_build b JOIN spice_build p \
                 ON p.branch = b.branch AND p.valid_ms < b.valid_ms \
                 WHERE b.build = ?1 ORDER BY p.valid_ms DESC LIMIT 1",
                [self.build],
                |r| r.get(0),
            )
            .optional()?;
        let found = self.kinds(self.build)?;
        let Some(previous) = previous else {
            let total = found.iter().map(|k| k.1).sum();
            self.push(
                "objects_per_kind",
                "(no previous build)",
                [None, Some(total), None],
            );
            return Ok(());
        };
        let expected = self.kinds(&previous)?;
        let mut kinds: Vec<&String> = expected.iter().chain(&found).map(|k| &k.0).collect();
        kinds.sort();
        kinds.dedup();
        let of = |counts: &[(String, i64)], kind: &str| {
            counts.iter().find(|k| k.0 == kind).map_or(0, |k| k.1)
        };
        let counts: Vec<(String, i64, i64)> = kinds
            .into_iter()
            .map(|k| (k.clone(), of(&expected, k), of(&found, k)))
            .collect();
        for (kind, e, f) in counts {
            self.push(
                "objects_per_kind",
                &kind,
                [Some(e), Some(f), Some((e - f).max(0))],
            );
        }
        Ok(())
    }

    /// GUID, ref and enum references in the build's trees, against what they resolve to in the
    /// build. String references are not counted until a field is proven to hold one. The build's
    /// distinct (field, value) pairs are listed once, in a temporary table, a value no field names
    /// and a map's key under field 0, which is no id's integer; the three are counted from it.
    fn unresolved_refs(&mut self) -> rusqlite::Result<()> {
        let trees = format!(
            "(SELECT DISTINCT tree FROM spice_object WHERE content IN {UNITS} AND tree IS NOT NULL)"
        );
        self.conn.execute_batch(
            "CREATE TEMP TABLE held (field INTEGER, value INTEGER, PRIMARY KEY (field, value)) \
             WITHOUT ROWID",
        )?;
        for (field, value) in [("coalesce(field, 0)", "value"), ("0", "key")] {
            self.conn.execute(
                &format!(
                    "INSERT OR IGNORE INTO held SELECT {field}, {value} FROM spice_fact \
                     WHERE {value} IS NOT NULL AND tree IN {trees}"
                ),
                [self.build],
            )?;
        }
        // Non-correlated, so SQLite builds the build's GUIDs once: spice_object.guid has no index.
        let guids = format!(
            "(SELECT guid FROM spice_object WHERE content IN {UNITS} AND guid IS NOT NULL)"
        );
        let guid = format!(
            "SELECT count(*), coalesce(sum(v.int IN {guids}), 0) \
             FROM spice_value v WHERE v.value IN (SELECT value FROM held) AND v.tag = 1 \
             AND ((v.int >> 48) & 65535) = 57344"
        );
        let refs = format!(
            "SELECT count(*), coalesce(sum(v.int IN {guids}), 0) \
             FROM spice_value v WHERE v.value IN (SELECT value FROM held) AND v.tag = 15"
        );
        let enums = format!(
            "SELECT count(*), coalesce(sum(EXISTS (SELECT 1 FROM spice_gom_member m \
             WHERE m.gom = t.gom AND m.enum_id = t.enum_type AND m.\"index\" = v.int - 1)), 0) \
             FROM held h JOIN spice_value v ON v.value = h.value AND v.tag = 5 \
             JOIN spice_id i ON i.n = h.field \
             JOIN spice_gom_type t ON t.id = i.id AND t.gom IN {GOMS} AND t.declared_tag = 5"
        );
        for (subject, sql) in [("guid", guid), ("ref", refs), ("enum", enums)] {
            let (e, f): (i64, i64) = self
                .conn
                .query_row(&sql, [self.build], |r| Ok((r.get(0)?, r.get(1)?)))?;
            self.push("unresolved_refs", subject, [Some(e), Some(f), Some(e - f)]);
        }
        Ok(())
    }

    /// Objects whose GUID is the fold of their FQN's hash, and one row per GUID that is not.
    fn guid_proved(&mut self) -> rusqlite::Result<()> {
        let expected = self.count(&format!(
            "SELECT count(*) FROM spice_object WHERE content IN {UNITS}"
        ))?;
        let failed: Vec<i64> = self.column(&format!(
            "SELECT DISTINCT guid FROM spice_object WHERE content IN {UNITS} \
             AND guid_proved = 0 ORDER BY guid"
        ))?;
        let proved = self.count(&format!(
            "SELECT count(*) FROM spice_object WHERE content IN {UNITS} AND guid_proved = 1"
        ))?;
        self.push(
            "guid_proved",
            "all",
            [Some(expected), Some(proved), Some(expected - proved)],
        );
        for guid in failed {
            self.push("guid_proved", &decimal(guid), [Some(1), Some(0), Some(1)]);
        }
        Ok(())
    }

    /// Per kind, the build's object units against those `decode_stream` decoded ok and failed on.
    fn decode_errors(&mut self) -> rusqlite::Result<()> {
        let run = |status: &str| {
            format!(
                "EXISTS (SELECT 1 FROM spice_decode d WHERE d.content = o.content \
                 AND d.decoder = 'decode_stream' AND d.status = '{status}')"
            )
        };
        let mut statement = self.conn.prepare(&format!(
            "SELECT o.kind, count(*), sum({}), sum({}) FROM spice_object o \
             WHERE o.content IN {UNITS} GROUP BY o.kind ORDER BY o.kind",
            run("ok"),
            run("failed")
        ))?;
        let kinds = statement
            .query_map([self.build], |r| {
                Ok((
                    r.get::<_, Option<String>>(0)?.unwrap_or_default(),
                    [r.get(1)?, r.get(2)?, r.get(3)?],
                ))
            })?
            .collect::<rusqlite::Result<Vec<(String, [Option<i64>; 3])>>>()?;
        drop(statement);
        for (kind, counts) in kinds {
            self.push("decode_errors", &kind, counts);
        }
        Ok(())
    }

    /// Per kind, the build's files told as that kind against the units decoded: a file and its
    /// units are keyed by content, so each told unit counts once, however many entries hold it,
    /// and is found when a decoder's run on it is ok.
    fn told_per_kind(&mut self) -> rusqlite::Result<()> {
        let mut statement = self.conn.prepare(&format!(
            "SELECT u.kind, count(*), sum(EXISTS (SELECT 1 FROM spice_decode d \
             WHERE d.content = u.content AND d.status = 'ok')) \
             FROM spice_unit u WHERE u.content IN {UNITS} GROUP BY u.kind ORDER BY u.kind"
        ))?;
        let kinds = statement
            .query_map([self.build], |r| {
                Ok((
                    r.get::<_, Option<String>>(0)?.unwrap_or_default(),
                    r.get::<_, i64>(1)?,
                    r.get::<_, i64>(2)?,
                ))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        drop(statement);
        for (kind, told, decoded) in kinds {
            self.push(
                "told_per_kind",
                &kind,
                [Some(told), Some(decoded), Some(told - decoded)],
            );
        }
        Ok(())
    }

    /// Each of the build's units no decoder ran ok on, under its kind's `told_per_kind` check:
    /// subject `<kind>:<content>`, expected 1, found 0, missing 1.
    fn told_missing(&mut self) -> rusqlite::Result<()> {
        let mut statement = self.conn.prepare(&format!(
            "SELECT u.kind, u.content FROM spice_unit u WHERE u.content IN {UNITS} \
             AND NOT EXISTS (SELECT 1 FROM spice_decode d WHERE d.content = u.content \
             AND d.status = 'ok') ORDER BY u.kind, u.content"
        ))?;
        let missing = statement
            .query_map([self.build], |r| {
                let kind = r.get::<_, Option<String>>(0)?.unwrap_or_default();
                Ok(format!("{kind}:{}", r.get::<_, String>(1)?))
            })?
            .collect::<rusqlite::Result<Vec<String>>>()?;
        drop(statement);
        for subject in missing {
            self.push("told_per_kind", &subject, [Some(1), Some(0), Some(1)]);
        }
        Ok(())
    }

    /// Per kind, the bytes unread its units' ok decode runs recorded, as `missing`.
    fn bytes_unread(&mut self) -> rusqlite::Result<()> {
        let mut statement = self.conn.prepare(&format!(
            "SELECT u.kind, sum(d.bytes_unread) FROM spice_unit u JOIN spice_decode d \
             ON d.content = u.content AND d.status = 'ok' AND d.bytes_unread IS NOT NULL \
             WHERE u.content IN {UNITS} GROUP BY u.kind ORDER BY u.kind"
        ))?;
        let kinds = statement
            .query_map([self.build], |r| {
                Ok((
                    r.get::<_, Option<String>>(0)?.unwrap_or_default(),
                    r.get::<_, i64>(1)?,
                ))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        drop(statement);
        for (kind, unread) in kinds {
            self.push("bytes_unread", &kind, [None, None, Some(unread)]);
        }
        Ok(())
    }
}
