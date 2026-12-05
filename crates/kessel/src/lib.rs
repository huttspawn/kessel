//! The kessel app: its producers send a build's rows and units to rannoch as events.
//!
//! [`load`] reads every archive of an install and sends, one event per row, the build's
//! `spice_build` row, a `spice_archive` row per archive and a `spice_file` row per archive entry.
//! A file of a kind spice reads that a build spice holds already has (the same key, crc32 and
//! sha256) adds its row and nothing else; every other such file is cut into its units, whose bytes
//! go to the byte store, and it sends one event holding the file's `spice_unit_in` rows as a list
//! and one unit event per unit spice does not hold, carrying the unit's content, kind and size,
//! never its bytes. The event type numbers are in [`ty`].
//!
//! A row event's data is `{"row": {<column>: <value>, ...}}`, a placements event's
//! `{"spice_unit_in": [<row>, ...]}`, and a unit event's `{"content", "kind", "size"}`, with
//! `path` for a string table and `branch` for version.txt. Numbers above `i64::MAX` (keys) are
//! sent as their bits in an i64, as spice stores them. A file no kind matches has its first four
//! bytes, as lowercase hex, in its row's `head`.
//!
//! The app's flow documents, in `flows/`, decode each unit through kessel-proc's actions and
//! store every row; the build checks them and compiles them in as [`FLOWS`]. They take the rev 7
//! kinds' unit events too (types 100 to 114, in FR-KESSEL-048's tell order): each format's flow
//! stores its tree's rows and the slot labels its processor gives, and the audio kinds' (acb, bnk,
//! wem) store their `spice_unit` row and decode nothing, since audio is not decoded for now. When
//! rannoch's reports show the load lane has nothing left to run, [`send_check`] sends the build's
//! check event, whose flow runs kessel-proc's `check`.

mod bucket;
mod build;
mod kinds;
mod myp;

use std::collections::HashSet;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use tokio::time::Instant;

use kessel_spice::ByteStore;
use rannoch_core::{Event, Sender, Status, clock};
use rannoch_processor::Action;
use rusqlite::{Connection, OpenFlags, OptionalExtension as _, params};
use serde_json::{Map, Value, json};
use sha2::{Digest as _, Sha256};

use kinds::Kind;
use myp::Archive;

/// The app's flow documents, checked against kessel-proc's signatures by the build.
pub const FLOWS: &str = include_str!(concat!(env!("OUT_DIR"), "/flows.json"));

/// The lane the load's events run in, as kessel.toml names it.
const LOAD_LANE: &str = "load";

/// The event type numbers the producer sends.
pub mod ty {
    /// A `spice_build` row.
    pub const SPICE_BUILD: u16 = 1;
    /// A `spice_archive` row.
    pub const SPICE_ARCHIVE: u16 = 2;
    /// A `spice_file` row.
    pub const SPICE_FILE: u16 = 3;
    /// A changed or new file's `spice_unit_in` rows, as a list.
    pub const SPICE_UNIT_IN: u16 = 4;
    /// The build's check event, `{"build"}`, sent once the load lane has nothing left to run.
    pub const CHECK: u16 = 5;
    /// rannoch's report, a read event the queue answers itself.
    pub const REPORT: u16 = 6;
    /// A unit of kind object: a bucket object.
    pub const OBJECT: u16 = 10;
    /// A unit of kind node: a conversation's .node file.
    pub const NODE: u16 = 11;
    /// A unit of kind stb: a string table.
    pub const STB: u16 = 12;
    /// A unit of kind `client_gom`.
    pub const CLIENT_GOM: u16 = 13;
    /// A unit of kind `prototypes_info`.
    pub const PROTOTYPES_INFO: u16 = 14;
    /// A unit of kind `buckets_info`.
    pub const BUCKETS_INFO: u16 = 15;
    /// A unit of kind `version_txt`.
    pub const VERSION_TXT: u16 = 16;
    // A rev 7 unit's type is 100 plus its kind's place in the order kinds are told.
    /// A unit of kind area.
    pub const AREA: u16 = 100;
    /// A unit of kind room.
    pub const ROOM: u16 = 101;
    /// A unit of kind acb.
    pub const ACB: u16 = 102;
    /// A unit of kind xml.
    pub const XML: u16 = 103;
    /// A unit of kind facefx.
    pub const FACEFX: u16 = 104;
    /// A unit of kind scpt.
    pub const SCPT: u16 = 105;
    /// A unit of kind sdef.
    pub const SDEF: u16 = 106;
    /// A unit of kind dds.
    pub const DDS: u16 = 107;
    /// A unit of kind bnk.
    pub const BNK: u16 = 108;
    /// A unit of kind wem.
    pub const WEM: u16 = 109;
    /// A unit of kind gr2.
    pub const GR2: u16 = 110;
    /// A unit of kind jba.
    pub const JBA: u16 = 111;
    /// A unit of kind mph.
    pub const MPH: u16 = 112;
    /// A unit of kind amx.
    pub const AMX: u16 = 113;
    /// A unit of kind clo.
    pub const CLO: u16 = 114;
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
    /// The spice database, read for the delta.
    pub spice: &'a Path,
    /// The byte store units' bytes are written to.
    pub store: &'a ByteStore,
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
    /// An archive is not what the MYP layout puts there.
    #[error("{0}: {1}")]
    Archive(PathBuf, String),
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
    /// The byte store could not be written.
    #[error(transparent)]
    Store(#[from] kessel_spice::Error),
    /// Rannoch refused an event.
    #[error("rannoch: {0}")]
    Send(rannoch_core::Error),
    /// A report's answer is not the JSON rannoch writes.
    #[error("rannoch's report: {0}")]
    Report(serde_json::Error),
}

/// Reads the install `load` names and sends its build's rows and new units through `sender`,
/// giving back the build's key (`branch:codeChangelist:dbVersion`).
///
/// # Errors
/// [`Error`] when an archive, the spice database or the byte store cannot be read or written, a
/// file of a kind spice reads does not read as that kind, the install has no version.txt, or
/// rannoch refuses an event.
pub fn load(load: &Load, sender: &Sender<u16, Value>) -> Result<String, Error> {
    let mut archives = archives(load.assets)?;
    let names: Vec<&str> = archives.iter().map(|a| a.name.as_str()).collect();
    let locales = kinds::locales(&names);
    let readers = kessel_proc::actions(load.store, load.spice);
    let version = find(&mut archives, kinds::VERSION_TXT)?.ok_or(Error::NoVersion)?;
    let (build, row) = build::row(load, &readers, &version)?;
    let emit = |ty, data| send(sender, ty, data);
    emit(ty::SPICE_BUILD, json!({ "row": row }))?;
    let manifest = find(&mut archives, kinds::STB_MANIFEST)?.unwrap_or_default();
    let mut kinds = kinds::Kinds::new(&manifest, &locales);
    kinds.tell(&mut archives, load.store, &readers)?;

    let spice = Spice::open(load.spice)?;
    let mut sent = HashSet::new();
    for (a, archive) in archives.iter_mut().enumerate() {
        emit(
            ty::SPICE_ARCHIVE,
            json!({ "row": { "build": build, "archive": archive.name,
                "file_tables": archive.file_tables, "file_count": archive.file_count } }),
        )?;
        for e in 0..archive.entries.len() {
            let entry = archive.entries[e].clone();
            let kind = kinds.of(a, e, entry.key);
            let mut row = json!({ "build": build, "archive": archive.name,
                "key": entry.key.cast_signed(), "crc32": entry.crc32,
                "compression": entry.compression, "packed_size": entry.packed_size,
                "size": entry.size, "content": null, "head": null });
            let Some(kind) = kind else {
                row["head"] = kinds.head(a, e);
                emit(ty::SPICE_FILE, json!({ "row": row }))?;
                continue;
            };
            let bytes = archive.read(&entry)?;
            let file = sha256(&bytes);
            row["content"] = json!(file);
            emit(ty::SPICE_FILE, json!({ "row": row }))?;
            if spice.holds_file(entry.key, entry.crc32, &file) {
                continue;
            }
            let units = match kind {
                Kind::Bucket => bucket::objects(&bytes)
                    .map_err(|why| Error::Unit(format!("{}: bucket: {why}", archive.name)))?,
                _ => std::iter::once(0..bytes.len()).collect(),
            };
            let mut placed = Vec::with_capacity(units.len());
            for range in units {
                let unit = &bytes[range.clone()];
                let content = load.store.put(unit)?;
                placed.push(json!({ "file": file, "position": range.start, "unit": content }));
                if spice.holds_unit(&content)? || !sent.insert(content.clone()) {
                    continue;
                }
                let mut event =
                    json!({ "content": content, "kind": kind.unit(), "size": unit.len() });
                match kind {
                    Kind::Stb => event["path"] = json!(kinds.path(entry.key)),
                    Kind::VersionTxt => event["branch"] = json!(load.branch.name()),
                    _ => {}
                }
                emit(kind.ty(), event)?;
            }
            emit(ty::SPICE_UNIT_IN, json!({ "spice_unit_in": placed }))?;
        }
    }
    Ok(build)
}

/// Sends rannoch's report until two reports in a row, at least two of the load lane's
/// heartbeats apart, show no event of the load waiting or running in the load lane and its
/// cursor and finished count unchanged between them; then sends the check event of `build`. One
/// report alone can miss events still in a lane's memory or written and not yet read. `reads`
/// reads the reports' answers from `_events`, so the report runs in a lane that is not trimmed
/// and its answers are kept; since an answer lists every event in flight, a report that shows
/// the load lane busy is followed by the next only after five seconds.
///
/// # Errors
/// [`Error::Send`] when rannoch refuses an event, [`Error::Spice`] when `_events` cannot be read
/// and [`Error::Report`] when an answer is not a report.
pub async fn send_check(
    sender: &Sender<u16, Value>,
    reads: &Connection,
    build: &str,
) -> Result<(), Error> {
    let heartbeat = rannoch_core::lane_settings()
        .into_iter()
        .find(|lane| lane.name == LOAD_LANE)
        .map_or(20, |lane| lane.heartbeat_ms);
    let mut quiet = Quiet::new(Duration::from_millis(heartbeat));
    let mut last = String::new();
    loop {
        send(sender, ty::REPORT, Value::Null)?;
        let answer = loop {
            tokio::time::sleep(Duration::from_millis(250)).await;
            let answer: Option<(String, String)> = reads
                .query_row(
                    "SELECT id, data FROM _events WHERE ty = ?1 AND status = 2 \
                     ORDER BY id DESC LIMIT 1",
                    params![ty::REPORT],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?;
            if let Some((id, data)) = answer
                && id != last
            {
                last = id;
                break data;
            }
        };
        // The append writes the report's JSON text as a JSON string.
        let text: String = serde_json::from_str(&answer).map_err(Error::Report)?;
        let report: Value = serde_json::from_str(&text).map_err(Error::Report)?;
        if quiet.read(&report, clock::elapsed()) {
            return send(sender, ty::CHECK, json!({ "build": build }));
        }
        if quiet.since.is_none() {
            tokio::time::sleep(BUSY_WAIT).await;
        }
    }
}

/// How long [`send_check`] waits after a report that shows the load lane busy before it sends
/// the next.
const BUSY_WAIT: Duration = Duration::from_secs(5);

/// What the reports have shown of the load lane: the cursor and finished count of the last
/// report in a row that showed nothing of the load waiting or running, and when it was read.
#[derive(Debug)]
pub struct Quiet {
    heartbeat: Duration,
    since: Option<(Value, Value, Instant)>,
}

impl Quiet {
    /// Nothing seen yet, for a load lane whose heartbeat is `heartbeat`.
    #[must_use]
    pub fn new(heartbeat: Duration) -> Self {
        Self {
            heartbeat,
            since: None,
        }
    }

    /// Reads the report read at `at`, and says whether the load is done: whether this report and
    /// the one before it in a row, at least two heartbeats apart, show no event waiting or
    /// running in the load lane, with the lane's cursor and finished count unchanged between
    /// them.
    pub fn read(&mut self, report: &Value, at: Instant) -> bool {
        let lane = report["lanes"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|l| l["lane"] == LOAD_LANE);
        let in_flight = |events: &Value| in_lane(events, LOAD_LANE);
        let Some(lane) = lane.filter(|l| {
            l["counts"]["waiting"] == 0
                && l["counts"]["running"] == 0
                && !in_flight(&report["events"])
        }) else {
            self.since = None;
            return false;
        };
        let (cursor, finished) = (lane["cursor"].clone(), lane["counts"]["finished"].clone());
        match &self.since {
            Some((c, f, then)) if *c == cursor && *f == finished => {
                at.saturating_duration_since(*then) >= self.heartbeat * 2
            }
            _ => {
                self.since = Some((cursor, finished, at));
                false
            }
        }
    }
}

/// Whether the report's event tree `events` holds an event of `lane`.
fn in_lane(events: &Value, lane: &str) -> bool {
    events
        .as_array()
        .into_iter()
        .flatten()
        .any(|e| e["lane"] == lane || in_lane(&e["events"], lane))
}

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
    paths.iter().map(|p| Archive::open(p)).collect()
}

/// The decompressed bytes of the first entry filed under `path`'s key, if any archive holds one.
fn find(archives: &mut [Archive], path: &str) -> Result<Option<Vec<u8>>, Error> {
    let key = kessel_proc::lookup3(path);
    for archive in archives {
        if let Some(entry) = archive.entries.iter().find(|e| e.key == key).cloned() {
            return archive.read(&entry).map(Some);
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

/// The lowercase hex sha256 of `bytes`, as spice keys content.
fn sha256(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

/// `bytes` in lowercase hex.
fn hex(bytes: &[u8]) -> String {
    bytes
        .iter()
        .fold(String::with_capacity(bytes.len() * 2), |mut hex, b| {
            let _ = write!(hex, "{b:02x}");
            hex
        })
}

/// What the producer reads of spice for the delta, through a read-only connection: every file
/// with content of every build spice holds, read once, and units looked up by content.
struct Spice {
    conn: Connection,
    files: HashSet<(i64, i64, String)>,
}

impl Spice {
    fn open(path: &Path) -> Result<Self, Error> {
        let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        let files = conn
            .prepare("SELECT key, crc32, content FROM spice_file WHERE content IS NOT NULL")?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
            .collect::<Result<_, _>>()?;
        Ok(Self { conn, files })
    }

    /// Whether a build spice holds has a file with this key, crc32 and content.
    fn holds_file(&self, key: u64, crc32: u32, content: &str) -> bool {
        self.files
            .contains(&(key.cast_signed(), i64::from(crc32), content.to_owned()))
    }

    /// Whether spice holds the unit `content`.
    fn holds_unit(&self, content: &str) -> Result<bool, Error> {
        let held = self
            .conn
            .prepare_cached("SELECT 1 FROM spice_unit WHERE content = ?1")?
            .query_row([content], |_| Ok(()))
            .optional()?;
        Ok(held.is_some())
    }
}

/// Runs kessel-proc's action `name` on `input`, giving its output fields.
fn run(readers: &[Arc<dyn Action>], name: &str, input: Value) -> Result<Map<String, Value>, Error> {
    let action = readers
        .iter()
        .find(|a| a.sig().action == name)
        .ok_or_else(|| Error::Unit(format!("kessel-proc has no {name}")))?;
    let Value::Object(input) = input else {
        return Err(Error::Unit(format!("{name}: its input is not an object")));
    };
    action.run(&Value::Null, &input).map_err(Error::Unit)
}
