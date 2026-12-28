//! The kessel app: its producer sends a build to rannoch as events.
//!
//! [`load`] reads every archive's file table and tells each entry's kind. It sends one build
//! event, `{"spice_build": <row>, "spice_archive": [<row>, ...]}`, holding the build's
//! `spice_build` row and one `spice_archive` row per archive, waits for that event's 2, and then
//! sends one read event per entry of a kind kessel reads, `{"build", "archive", "key", "crc32",
//! "kind"}` with `path` for a string table, naming the entry and carrying none of its bytes. An
//! entry of any other kind gets no event. Numbers above `i64::MAX` (keys) are sent as their bits
//! in an i64, as spice stores them. A build that comes out of order after those spice holds is
//! refused before its build event. The event type numbers are in [`ty`].
//!
//! Each event runs one kessel-proc processor, which [`registry`] registers under the event's type
//! and the app's flow documents, in `flows/`, name: one document per processor, named after it and
//! holding it as its one step. Rannoch reads them at start from the folder the settings' `[flow]
//! dir` names. The build event runs `build`, which writes its rows; a read event runs `read`, the
//! read step, which reads the entry from its archive and, when spice does not hold a file of its
//! sha256, cuts, decodes and keeps it in one transaction. Once spice holds a `spice_file` row of
//! the build for every read event the producer sent, [`send_check`] sends the build's check event,
//! which runs `check`. After it `labels`, then each of the build's domain events
//! (`eras`), then `graph`, `ryll` and `views` run in the default lane, each taking `{"build"}`:
//! labels names what the build holds where a hash proves the name, the domain steps record the
//! build's decoded facts, graph writes what the build changes in its line's objects, areas, rooms
//! and placements and the links between them, ryll records what changed in the facts, and the views
//! step writes the line's views file in the folder the registry is given.

mod build;
mod kinds;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use kessel_decode::Archive;
use kessel_spice::ByteStore;
use rannoch_core::{Event, Sender, Status, clock};
use rannoch_processor::Registry;
use rusqlite::{Connection, OpenFlags, OptionalExtension as _};
use serde_json::{Value, json};

/// The lanes a read event and its retries wait on, as kessel.toml names them: the read events'
/// and rannoch's scheduled lane, which holds every retry.
const READ_LANES: [&str; 2] = ["read", "scheduled"];

/// The event type numbers the producer sends.
pub mod ty {
    /// The build event: the build's `spice_build` row and its `spice_archive` rows.
    pub const BUILD: u16 = 1;
    /// A read event: one archive entry of a kind kessel reads.
    pub const READ: u16 = 2;
    /// The build's check event, `{"build"}`, sent once the load lanes have nothing left to do.
    pub const CHECK: u16 = 5;
    /// The build's labels event, `{"build"}`, sent once its check event has its 2.
    pub const LABELS: u16 = 6;
    /// The build's ryll event, `{"build"}`, sent once its graph event has its 2.
    pub const RYLL: u16 = 20;
    /// The build's views event, `{"build"}`, sent once its ryll event has its 2.
    pub const VIEWS: u16 = 21;
    /// The build's eras event, `{"build"}`, its first domain event, sent once its labels event has
    /// its 2.
    pub const ERAS: u16 = 30;
    /// The build's graph event, `{"build"}`, sent once its eras event has its 2.
    pub const GRAPH: u16 = 31;
}

/// The branch a build is loaded as.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Branch {
    /// The live game, Steam app 1286830.
    Live,
    /// The public test server, Steam app 1433120.
    Pts,
}

impl Branch {
    fn name(self) -> &'static str {
        match self {
            Self::Live => "live",
            Self::Pts => "pts",
        }
    }
}

/// One load: the install to read and where its rows and bytes go.
#[derive(Debug, Clone, Copy)]
pub struct Load<'a> {
    /// The install's assets directory, holding its .tor archives.
    pub assets: &'a Path,
    /// The branch the build is loaded as.
    pub branch: Branch,
    /// The day the build went live on its branch, as `YYYY-MM-DD`.
    pub valid: &'a str,
    /// The spice database, whose `_events` the producer reads for the build event's 2.
    pub spice: &'a Path,
}

/// Why a load could not finish.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// A file of the install could not be read.
    #[error("{path}: {source}")]
    Io {
        /// The file.
        path: PathBuf,
        /// The failure.
        source: std::io::Error,
    },
    /// An archive could not be read.
    #[error(transparent)]
    Archive(#[from] kessel_decode::Error),
    /// A file of a kind spice reads could not be read as that kind.
    #[error("{0}")]
    Unit(String),
    /// The install holds no /resources/version.txt.
    #[error("the install holds no /resources/version.txt")]
    NoVersion,
    /// `--valid` is not a day.
    #[error("--valid {0}: not a YYYY-MM-DD day")]
    Valid(String),
    /// The spice database could not be read.
    #[error("spice: {0}")]
    Spice(#[from] rusqlite::Error),
    /// The build comes out of order after the builds spice holds, for the reason it gives.
    #[error("{0}")]
    Order(String),
    /// The build event ended with a -1.
    #[error("the build event: {0}")]
    Build(String),
    /// A read of a file of the load failed with no retry left: the entry and the reason.
    #[error("{0}")]
    Read(String),
    /// An event [`ended`] waits for ended with a -1, for the reason it gives.
    #[error("{0}")]
    Ended(String),
    /// An event [`ended`] waits for ended with a 2 whose result is not JSON.
    #[error("its 2 carries {0:?}, which is not JSON")]
    Result(String),
    /// Rannoch refused an event.
    #[error("rannoch: {0}")]
    Send(rannoch_core::Error),
    /// A processor could not be registered.
    #[error("rannoch: {0}")]
    Registry(String),
}

/// Each event type's processor: the name the flow documents call it by, and the type of the
/// events it runs.
const PROCESSORS: &[(&str, u16)] = &[
    ("build", ty::BUILD),
    ("read", ty::READ),
    ("check", ty::CHECK),
    ("labels", ty::LABELS),
    ("eras", ty::ERAS),
    ("graph", ty::GRAPH),
    ("ryll", ty::RYLL),
    ("views", ty::VIEWS),
];

/// The app's processors, for rannoch: each kessel-proc processor registered under its name and
/// the type of the events it runs. The read step reads the archives in `assets` and keeps units'
/// bytes in `store`, from which the eras step reads them; each sends its rows to `rows`; every step
/// but the build event's reads the spice database at `spice`; the views step writes each line's
/// views file in `views`.
///
/// # Errors
/// [`Error::Registry`] when kessel-proc has no processor of a name, or rannoch refuses one.
pub fn registry(
    assets: &Path,
    store: &ByteStore,
    rows: &Arc<kessel_spice::Spice>,
    spice: &Path,
    views: &Path,
) -> Result<Registry<u16>, Error> {
    let mut registry = Registry::default();
    for &(name, ty) in PROCESSORS {
        let processor = kessel_proc::Processor::new(name, assets, store, rows, spice, views)
            .ok_or_else(|| Error::Registry(format!("kessel-proc has no processor {name}")))?;
        registry
            .register(name, ty, processor)
            .map_err(|e| Error::Registry(e.to_string()))?;
    }
    Ok(registry)
}

/// Reads the install `load` names, sends its build event, waits for that event's 2 in the spice
/// database's `_events`, then sends one read event per entry of a kind kessel reads, all through
/// `sender`; gives the build's key (`branch:codeChangelist:dbVersion`), the id taken before the
/// build event, and the number of read events sent.
///
/// # Errors
/// [`Error`] when an archive or `_events` cannot be read, a file of a kind kessel reads does not
/// read as that kind where the producer reads it, the install has no version.txt, rannoch
/// refuses an event, or the build event ends with a -1; [`Error::Order`], with nothing sent, when
/// the build comes out of order.
pub fn load(load: &Load, sender: &Sender<u16, Value>) -> Result<(String, String, usize), Error> {
    let mut archives = archives(load.assets)?;
    let names: Vec<&str> = archives.iter().map(|a| a.name.as_str()).collect();
    let locales = kinds::locales(&names);
    let version = find(&mut archives, kinds::VERSION_TXT)?.ok_or(Error::NoVersion)?;
    let (build, row) = build::row(load, &version)?;
    let rows: Vec<Value> = archives
        .iter()
        .map(|a| {
            json!({ "build": build, "archive": a.name, "file_tables": a.file_tables,
                "file_count": a.file_count })
        })
        .collect();
    let reads = Connection::open_with_flags(load.spice, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    in_order(&reads, load, &build)?;
    let since = since();
    send(
        sender,
        ty::BUILD,
        json!({ "spice_build": row, "spice_archive": rows }),
    )?;
    let manifest = find(&mut archives, kinds::STB_MANIFEST)?.unwrap_or_default();
    let mut kinds = kinds::Kinds::new(&manifest, &locales);
    kinds.tell(&mut archives)?;
    built(&reads, &since, &build)?;
    let mut sent = 0;
    for (a, archive) in archives.iter().enumerate() {
        for (e, entry) in archive.entries.iter().enumerate() {
            let Some(kind) = kinds.of(a, e, entry.key) else {
                continue;
            };
            let mut read = json!({ "build": build, "archive": archive.name,
                "key": entry.key.cast_signed(), "crc32": entry.crc32, "kind": kind.unit() });
            if kind == kinds::Kind::Stb {
                read["path"] = kinds.path(entry.key);
            }
            send(sender, ty::READ, read)?;
            sent += 1;
        }
    }
    Ok((build, since, sent))
}

/// Checks that `build` may be loaded on `load`'s branch and day after the builds spice holds: the
/// branch holds no build of a later day and no other build of that day, and for a PTS build spice
/// holds a live build of that day or earlier.
///
/// # Errors
/// [`Error::Order`] with the reason when it may not.
fn in_order(reads: &Connection, load: &Load, build: &str) -> Result<(), Error> {
    let (branch, day) = (load.branch.name(), load.valid);
    let valid_ms = build::valid_ms(day)?;
    let held: Option<(String, bool)> = reads
        .query_row(
            IN_THE_WAY,
            rusqlite::params![branch, valid_ms, build],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    if let Some((held, newer)) = held {
        let what = if newer {
            "a newer build"
        } else {
            "another build of that day"
        };
        return Err(Error::Order(format!(
            "--valid {day}: {branch} holds {what}, {held}"
        )));
    }
    if load.branch == Branch::Pts
        && !reads.query_row(LIVE_BESIDE, [valid_ms], |r| r.get::<_, bool>(0))?
    {
        return Err(Error::Order(format!(
            "--valid {day}: no live build of that day or earlier is held"
        )));
    }
    Ok(())
}

/// The newest build of the branch `?1` whose day is after `?2`, or is `?2` when it is not the
/// build `?3`, and whether its day is after.
const IN_THE_WAY: &str = "SELECT build, valid_ms > ?2 FROM spice_build WHERE branch = ?1 \
    AND (valid_ms > ?2 OR (valid_ms = ?2 AND build <> ?3)) ORDER BY valid_ms DESC LIMIT 1";

/// Whether spice holds a live build whose day is `?1` or earlier.
const LIVE_BESIDE: &str =
    "SELECT EXISTS (SELECT 1 FROM spice_build WHERE branch = 'live' AND valid_ms <= ?1)";

/// Waits until the build event of `build`, whose id comes after `since`, has its 2:
/// its rows are in spice and it is not left to do. A trimmed lane deletes an event with its 2
/// once both are durable, so a done build event is one with a 2 or one no longer there; the
/// queue takes an event from `_events`, so once its step has written the rows it has been there.
/// Ids are `UUIDv7`, so they order by time; rowids do not, since a trimmed lane deletes rows and
/// SQLite gives a later row a rowid freed below the highest one seen.
///
/// # Errors
/// [`Error::Build`] when the build event, or a retry of it, ends with a -1.
fn built(reads: &Connection, since: &str, build: &str) -> Result<(), Error> {
    loop {
        let failed: Option<String> = reads
            .query_row(BUILD_FAILED, rusqlite::params![since, ty::BUILD], |r| {
                r.get(0)
            })
            .optional()?;
        if let Some(reason) = failed {
            return Err(Error::Build(reason));
        }
        let (written, left): (bool, bool) = reads.query_row(
            BUILD_DONE,
            rusqlite::params![since, ty::BUILD, build],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        if written && !left {
            return Ok(());
        }
        std::thread::sleep(BUSY_WAIT / 5);
    }
}

/// The reason of a -1 that ended a build event, or a retry of one, whose id comes after `?1`;
/// `?2` is the build event's type.
const BUILD_FAILED: &str = "SELECT s.data FROM _events e JOIN _events s ON s.source = e.id \
    WHERE e.id > ?1 AND e.ty = ?2 AND e.status = 0 AND s.status = -1 LIMIT 1";

/// Whether spice holds the `spice_build` row of the build `?3`, and whether a build event sent
/// with an id after `?1` is left to do; `?2` is the build event's type.
const BUILD_DONE: &str = "SELECT EXISTS (SELECT 1 FROM spice_build WHERE build = ?3), \
    EXISTS (SELECT 1 FROM _events e WHERE e.id > ?1 AND e.ty = ?2 AND e.status = 0 \
    AND NOT EXISTS (SELECT 1 FROM _events s WHERE s.source = e.id AND s.status IN (2, -1)))";

/// Waits until spice holds `reads_sent` `spice_file` rows of `build`, one for each read event
/// the producer sent, then sends the check event of `build`. A read event of the load is one of
/// type [`ty::READ`] whose id comes after `since`, the id [`load`] took before the build event. A
/// read event with a -1 and no retry, no event at 0 whose source is it, is a read that failed for
/// good once two reads of `_events`, at least two heartbeats apart, find it so: a -1 and its retry
/// are written with their own lanes' batches, in either order. The heartbeat is the longer of the
/// read lane's and the scheduled lane's.
///
/// # Errors
/// [`Error::Read`] when a read of the load failed for good, [`Error::Spice`] when spice cannot be
/// read and [`Error::Send`] when rannoch refuses the check event.
pub async fn send_check(
    sender: &Sender<u16, Value>,
    reads: &Connection,
    build: &str,
    since: &str,
    reads_sent: usize,
) -> Result<(), Error> {
    let heartbeat = rannoch_core::lane_settings()
        .iter()
        .filter(|lane| READ_LANES.contains(&lane.name.as_str()))
        .map(|lane| lane.heartbeat_ms)
        .max()
        .unwrap_or_default();
    until_read(
        reads,
        build,
        since,
        reads_sent,
        Duration::from_millis(heartbeat),
    )
    .await?;
    send(sender, ty::CHECK, json!({ "build": build }))
}

/// Waits until the event of type `ty` about `build` whose id comes after `since`, an id taken
/// at least a millisecond before that event was sent (rannoch stamps the event with a `UUIDv7` of
/// its own context, which orders after `since` only from a later millisecond), has its 2 or its
/// -1, and gives the result its 2 carries. An event
/// of the same type and build sent before `since` is not this one. Ids are `UUIDv7`, so they order
/// by time; rowids do not, since a trimmed lane deletes rows and SQLite gives a later row a rowid
/// freed below the highest one seen. [`since`] gives such an id.
///
/// # Errors
/// [`Error::Ended`] with the -1's reason when the event ends with a -1, [`Error::Result`] when
/// its 2 carries a result that is not JSON, and [`Error::Spice`] when `_events` cannot be read.
pub async fn ended(reads: &Connection, since: &str, ty: u16, build: &str) -> Result<Value, Error> {
    loop {
        tokio::time::sleep(Duration::from_millis(100)).await;
        let ended: Option<(i64, String)> = reads
            .query_row(ENDED, rusqlite::params![since, ty, build], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .optional()?;
        match ended {
            Some((2, data)) => return serde_json::from_str(&data).map_err(|_| Error::Result(data)),
            Some((_, reason)) => return Err(Error::Ended(reason)),
            None => {}
        }
    }
}

/// The status and data of the 2 or -1 of an event of type `?2` about the build `?3` whose id
/// comes after `?1`, a -1 first.
const ENDED: &str = "SELECT s.status, s.data FROM _events e JOIN _events s ON s.source = e.id \
    WHERE e.id > ?1 AND e.ty = ?2 AND e.status = 0 AND e.source IS NULL \
    AND json_extract(e.data, '$.build') = ?3 AND s.status IN (2, -1) ORDER BY s.status LIMIT 1";

/// Returns once spice holds `reads_sent` `spice_file` rows of `build`; fails once a read event of
/// the load with a -1 and no retry is found so at two reads at least two `heartbeat`s apart.
async fn until_read(
    reads: &Connection,
    build: &str,
    since: &str,
    reads_sent: usize,
    heartbeat: Duration,
) -> Result<(), Error> {
    let mut failing: Option<(String, tokio::time::Instant)> = None;
    loop {
        let files: i64 = reads.query_row(FILES, [build], |r| r.get(0))?;
        if usize::try_from(files).is_ok_and(|files| files >= reads_sent) {
            return Ok(());
        }
        let failed: Option<(String, String)> = reads
            .query_row(READ_FAILED, rusqlite::params![since, ty::READ], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .optional()?;
        failing = match (failed, failing) {
            (Some((id, why)), Some((seen, at))) if id == seen => {
                if at.elapsed() >= heartbeat * 2 {
                    return Err(Error::Read(why));
                }
                Some((seen, at))
            }
            (Some((id, _)), _) => Some((id, tokio::time::Instant::now())),
            (None, _) => None,
        };
        tokio::time::sleep(BUSY_WAIT).await;
    }
}

/// How many `spice_file` rows spice holds of the build `?1`.
const FILES: &str = "SELECT count(*) FROM spice_file WHERE build = ?1";

/// The first read event, of type `?2` and with an id after `?1`, that has a -1 and no retry (no
/// event at 0 whose source is it): its id, and its entry, the archive and key its chain's first
/// event names, with the -1's reason. A retry's data is its failed attempt's result, so the entry
/// is read from the chain's first event, whose source is none.
const READ_FAILED: &str = "WITH RECURSIVE failed AS (SELECT e.id, e.source, s.data AS why \
    FROM _events s CROSS JOIN _events e ON e.id = s.source AND +e.status = 0 \
    WHERE s.status = -1 AND e.id > ?1 AND e.ty = ?2 AND NOT EXISTS \
    (SELECT 1 FROM _events r WHERE r.source = e.id AND +r.status = 0) ORDER BY e.id LIMIT 1), \
    chain(id, source) AS (SELECT id, source FROM failed UNION ALL \
    SELECT e.id, e.source FROM _events e JOIN chain c ON e.id = c.source AND +e.status = 0) \
    SELECT f.id, printf('read %s %016x: %s', json_extract(r.data, '$.archive'), \
    json_extract(r.data, '$.key'), f.why ->> '$') \
    FROM failed f, chain c JOIN _events r ON r.id = c.id AND +r.status = 0 WHERE c.source IS NULL";

/// How long [`send_check`] waits between its reads of spice.
const BUSY_WAIT: Duration = Duration::from_millis(250);

/// The install's .tor archives, opened, in file-name order.
fn archives(assets: &Path) -> Result<Vec<Archive>, Error> {
    let io = |source| Error::Io {
        path: assets.to_owned(),
        source,
    };
    let mut paths = Vec::new();
    for entry in std::fs::read_dir(assets).map_err(io)? {
        let path = entry.map_err(io)?.path();
        if path.extension().is_some_and(|x| x == "tor") {
            paths.push(path);
        }
    }
    paths.sort();
    paths
        .iter()
        .map(|p| Archive::open(p).map_err(Error::from))
        .collect()
}

/// The decompressed bytes of the first entry filed under `path`'s key, if any archive holds one.
fn find(archives: &mut [Archive], path: &str) -> Result<Option<Vec<u8>>, Error> {
    let key = kessel_proc::lookup3(path);
    for archive in archives {
        if let Some(entry) = archive.entries.iter().find(|e| e.key == key).cloned() {
            return Ok(Some(archive.read(&entry)?));
        }
    }
    Ok(None)
}

/// An id 2 ms in the past, as text, for a wait on an event sent after it ([`ended`], and the
/// build and read events [`load`] waits for). Rannoch stamps each event it takes with a `UUIDv7`
/// of its own context, and within one millisecond two `UUIDv7`s order at random, so only an id
/// from an earlier millisecond is sure to come before the stamp of an event sent next. Its first
/// 48 bits, the Unix milliseconds, are set back by 2.
#[must_use]
pub fn since() -> String {
    let id = clock::new_id().as_u128().saturating_sub(2 << 80);
    format!(
        "{:08x}-{:04x}-{:04x}-{:04x}-{:012x}",
        id >> 96,
        (id >> 80) & 0xFFFF,
        (id >> 64) & 0xFFFF,
        (id >> 48) & 0xFFFF,
        id & 0xFFFF_FFFF_FFFF
    )
}

/// Sends one event of type `ty` holding `data`.
fn send(sender: &Sender<u16, Value>, ty: u16, data: Value) -> Result<(), Error> {
    sender
        .send(Event {
            id: clock::new_id(),
            source: None,
            ty,
            data,
            run_at: None,
            status: Status::Added,
        })
        .map(drop)
        .map_err(Error::Send)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use std::time::Duration;

    use rusqlite::Connection;
    use tokio::time::{Instant, timeout};

    use super::{Branch, Error, Load, in_order, ty, until_read};

    const BUILD: &str = "live:1:1";
    const SINCE: &str = "00000000-0000-7000-8000-000000000000";
    const HEARTBEAT: Duration = Duration::from_millis(20);

    /// A spice holding `_events` and `spice_file`, with `files` rows of the build.
    fn spice(files: i64) -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE _events (id TEXT PRIMARY KEY, source TEXT, ty INTEGER NOT NULL, \
             data TEXT NOT NULL, run_at TEXT, status INTEGER NOT NULL); \
             CREATE TABLE spice_file (build TEXT, archive TEXT, key INTEGER, \
             PRIMARY KEY (build, archive, key));",
        )
        .unwrap();
        for key in 0..files {
            file(&conn, key);
        }
        conn
    }

    fn file(conn: &Connection, key: i64) {
        conn.execute(
            "INSERT INTO spice_file VALUES (?1, 'main', ?2)",
            rusqlite::params![BUILD, key],
        )
        .unwrap();
    }

    fn event(conn: &Connection, id: &str, source: Option<&str>, data: &str, status: i64) {
        conn.execute(
            "INSERT INTO _events (id, source, ty, data, status) VALUES (?1, ?2, ?3, ?4, ?5)",
            rusqlite::params![id, source, ty::READ, data, status],
        )
        .unwrap();
    }

    /// FR-KESSEL-043, rule 01a2a4cc-2ebc-7037-8a4c-ab246e3327f5.
    #[test]
    fn another_build_of_a_day_its_branch_holds_is_refused() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE spice_build (build TEXT PRIMARY KEY, branch TEXT, valid_ms INTEGER); \
             INSERT INTO spice_build VALUES ('live:1:1', 'live', 1796342400000);",
        )
        .unwrap();
        let load = Load {
            assets: "".as_ref(),
            branch: Branch::Live,
            valid: "2026-12-04",
            spice: "".as_ref(),
        };
        let refused = in_order(&conn, &load, "live:2:2").unwrap_err().to_string();
        assert_eq!(
            refused,
            "--valid 2026-12-04: live holds another build of that day, live:1:1"
        );
        in_order(&conn, &load, BUILD).unwrap();
    }

    #[tokio::test(start_paused = true)]
    async fn the_check_waits_while_fewer_than_n_files_are_read() {
        let conn = spice(2);
        let wait = until_read(&conn, BUILD, SINCE, 3, HEARTBEAT);
        assert!(timeout(Duration::from_secs(60), wait).await.is_err());
    }

    #[tokio::test(start_paused = true)]
    async fn the_check_is_sent_once_n_files_are_read() {
        let conn = spice(2);
        let wait = until_read(&conn, BUILD, SINCE, 3, HEARTBEAT);
        assert!(timeout(Duration::from_secs(1), wait).await.is_err());
        file(&conn, 2);
        let wait = until_read(&conn, BUILD, SINCE, 3, HEARTBEAT);
        timeout(Duration::from_secs(1), wait)
            .await
            .unwrap()
            .unwrap();
    }

    #[tokio::test(start_paused = true)]
    async fn a_read_failed_with_no_retry_ends_the_wait() {
        let conn = spice(0);
        // A read event, its first attempt's -1 and its retry, and the retry's -1 with no retry.
        let (read, retry) = (
            "00000000-0000-7000-8000-000000000001",
            "00000000-0000-7000-8000-000000000003",
        );
        let entry = r#"{"build":"live:1:1","archive":"main","key":-2,"crc32":0,"kind":"bkt"}"#;
        event(&conn, read, None, entry, 0);
        let failed = "00000000-0000-7000-8000-000000000002";
        event(&conn, failed, Some(read), r#""first""#, -1);
        event(&conn, retry, Some(read), r#""first""#, 0);
        let last = "00000000-0000-7000-8000-000000000004";
        event(&conn, last, Some(retry), r#""no bytes""#, -1);
        let start = Instant::now();
        let ended = until_read(&conn, BUILD, SINCE, 1, HEARTBEAT).await;
        let Err(Error::Read(why)) = ended else {
            panic!("{ended:?}");
        };
        assert_eq!(why, "read main fffffffffffffffe: no bytes");
        // Seen so at two reads, at least two heartbeats apart.
        assert!(start.elapsed() >= HEARTBEAT * 2);
    }
}
