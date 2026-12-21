//! The kessel app: its producer sends a build to rannoch as events.
//!
//! [`load`] reads every archive's file table and tells each entry's kind. It sends one build
//! event, `{"spice_build": <row>, "spice_archive": [<row>, ...]}`, holding the build's
//! `spice_build` row and one `spice_archive` row per archive, waits for that event's 2, and then
//! sends one read event per entry of a kind kessel reads, `{"build", "archive", "key", "crc32",
//! "kind"}` with `path` for a string table, naming the entry and carrying none of its bytes. An
//! entry of any other kind gets no event. Numbers above `i64::MAX` (keys) are sent as their bits
//! in an i64, as spice stores them. The event type numbers are in [`ty`].
//!
//! Each event runs one kessel-proc processor, which [`registry`] registers under the event's type
//! and the app's flow documents, in `flows/`, name: one document per processor, named after it and
//! holding it as its one step. Rannoch reads them at start from the folder the settings' `[flow]
//! dir` names. The build event runs `build`, which writes its rows; a read event runs `read`, the
//! read step, which reads the entry from its archive and, when spice does not hold a file of its
//! sha256, cuts, decodes and keeps it in one transaction. When two reads of `_events`, at least
//! two heartbeats apart, find no event of the load lanes left to do, [`send_check`] sends the
//! build's check event, which runs `check`. After it, each of the build's domain events
//! (`eras`), then `ryll` and then `views` run in the default lane, each taking `{"build"}`: the
//! domain steps record the build's decoded facts, ryll records what changed in them, and the views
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

/// The load lanes, as kessel.toml names them: the build event's and the read events'.
const LOAD_LANES: [&str; 2] = ["load", "read"];

/// The event type numbers the producer sends.
pub mod ty {
    /// The build event: the build's `spice_build` row and its `spice_archive` rows.
    pub const BUILD: u16 = 1;
    /// A read event: one archive entry of a kind kessel reads.
    pub const READ: u16 = 2;
    /// The build's check event, `{"build"}`, sent once the load lanes have nothing left to do.
    pub const CHECK: u16 = 5;
    /// The build's ryll event, `{"build"}`, sent once its domain events have their 2.
    pub const RYLL: u16 = 20;
    /// The build's views event, `{"build"}`, sent once its ryll event has its 2.
    pub const VIEWS: u16 = 21;
    /// The build's eras event, `{"build"}`, its first domain event, sent once the check has its 2.
    pub const ERAS: u16 = 30;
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
    /// The build event ended with a -1.
    #[error("the build event: {0}")]
    Build(String),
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
    ("eras", ty::ERAS),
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
/// `sender`; gives the build's key (`branch:codeChangelist:dbVersion`).
///
/// # Errors
/// [`Error`] when an archive or `_events` cannot be read, a file of a kind kessel reads does not
/// read as that kind where the producer reads it, the install has no version.txt, rannoch
/// refuses an event, or the build event ends with a -1.
pub fn load(load: &Load, sender: &Sender<u16, Value>) -> Result<String, Error> {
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
    let since = rannoch_core::clock::new_id().to_string();
    send(
        sender,
        ty::BUILD,
        json!({ "spice_build": row, "spice_archive": rows }),
    )?;
    let manifest = find(&mut archives, kinds::STB_MANIFEST)?.unwrap_or_default();
    let mut kinds = kinds::Kinds::new(&manifest, &locales);
    kinds.tell(&mut archives)?;
    built(&reads, &since, &build)?;
    for (a, archive) in archives.iter().enumerate() {
        for (e, entry) in archive.entries.iter().enumerate() {
            let Some(kind) = kinds.of(a, e, entry.key).filter(|k| k.read()) else {
                continue;
            };
            let mut read = json!({ "build": build, "archive": archive.name,
                "key": entry.key.cast_signed(), "crc32": entry.crc32, "kind": kind.unit() });
            if kind == kinds::Kind::Stb {
                read["path"] = kinds.path(entry.key);
            }
            send(sender, ty::READ, read)?;
        }
    }
    Ok(build)
}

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

/// Reads `_events` until two reads, at least two of the load lanes' heartbeats apart, find no
/// event of the load lanes left to do, then sends the check event of `build`. An event is left to
/// do while it has no 2 and no -1, and an event of the load lanes is one whose type a load lane
/// lists, wherever it waits: a retry waits on the scheduled lane. One read alone can miss events
/// still on a lane's heap, which the lane hands to the append when its heartbeat passes.
///
/// # Errors
/// [`Error::Spice`] when `_events` cannot be read and [`Error::Send`] when rannoch refuses the
/// check event.
pub async fn send_check(
    sender: &Sender<u16, Value>,
    reads: &Connection,
    build: &str,
) -> Result<(), Error> {
    let lanes: Vec<_> = rannoch_core::lane_settings()
        .into_iter()
        .filter(|lane| LOAD_LANES.contains(&lane.name.as_str()))
        .collect();
    let tys: Vec<u16> = lanes
        .iter()
        .flat_map(|lane| lane.tys.iter().copied())
        .collect();
    let tys = json!(tys).to_string();
    let heartbeat = lanes
        .iter()
        .map(|lane| lane.heartbeat_ms)
        .max()
        .unwrap_or_default();
    let left = || reads.query_row(LEFT_TO_DO, [&tys], |r| r.get::<_, bool>(0));
    until_quiet(Duration::from_millis(heartbeat), left).await?;
    send(sender, ty::CHECK, json!({ "build": build }))
}

/// Waits until the event of type `ty` about `build` whose id comes after `since`, an id taken
/// before that event was sent, has its 2 or its -1, and gives the result its 2 carries. An event
/// of the same type and build sent before `since` is not this one. Ids are `UUIDv7`, so they order
/// by time; rowids do not, since a trimmed lane deletes rows and SQLite gives a later row a rowid
/// freed below the highest one seen.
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

/// Returns once two calls of `left`, at least two heartbeats apart, find nothing left to do.
async fn until_quiet(
    heartbeat: Duration,
    left: impl Fn() -> rusqlite::Result<bool>,
) -> Result<(), Error> {
    loop {
        if !left()? {
            tokio::time::sleep(heartbeat * 2).await;
            if !left()? {
                return Ok(());
            }
        }
        tokio::time::sleep(BUSY_WAIT).await;
    }
}

/// Whether `_events` holds an event whose type the JSON list `?1` holds and that has no 2 and no
/// -1.
const LEFT_TO_DO: &str = "SELECT EXISTS (SELECT 1 FROM _events e WHERE e.status = 0 \
    AND e.ty IN (SELECT value FROM json_each(?1)) AND NOT EXISTS \
    (SELECT 1 FROM _events s WHERE s.source = e.id AND s.status IN (2, -1)))";

/// How long [`send_check`] waits after a read that found an event of the load left to do.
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
    use std::cell::RefCell;
    use std::time::Duration;

    use tokio::time::Instant;

    use super::until_quiet;

    /// Runs `until_quiet` with a 20 ms heartbeat over reads that find work left as `answers`
    /// says, in turn, and nothing after them; gives the time of each read.
    async fn reads(answers: &[bool]) -> Vec<Duration> {
        let start = Instant::now();
        let times = RefCell::new(Vec::new());
        let left = || {
            let mut times = times.borrow_mut();
            let answer = answers.get(times.len()).copied().unwrap_or(false);
            times.push(start.elapsed());
            Ok(answer)
        };
        until_quiet(Duration::from_millis(20), left).await.unwrap();
        times.into_inner()
    }

    #[tokio::test(start_paused = true)]
    async fn the_check_waits_for_two_quiet_reads_two_heartbeats_apart() {
        let times = reads(&[]).await;
        assert_eq!(times.len(), 2);
        assert!(
            times[1].checked_sub(times[0]).unwrap() >= Duration::from_millis(40),
            "{times:?}"
        );
    }

    #[tokio::test(start_paused = true)]
    async fn work_found_between_two_reads_starts_the_wait_again() {
        // Quiet, then work on the second read: the next two reads that find nothing end it.
        let times = reads(&[false, true, true]).await;
        assert_eq!(times.len(), 5);
        assert!(
            times[4].checked_sub(times[3]).unwrap() >= Duration::from_millis(40),
            "{times:?}"
        );
    }
}
