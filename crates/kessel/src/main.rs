//! `kessel load <assets dir> --branch live|pts --valid <YYYY-MM-DD>`: loads the build in the
//! assets directory into spice as the branch given, sends its check once the load lanes have
//! nothing left to do, and prints the check's summary when the check has finished.
//!
//! The settings are one rannoch settings file: `./kessel.toml`, or the file `KESSEL_SETTINGS`
//! names. Its `[kessel]` section names the byte store's root (`byte_store_root`) and the spice
//! database (`spice_path`); its `[flow]` section the folder of the flow documents; its
//! `[lane.load]` and `[lane.read]` sections are the load lanes, the build event's and the read
//! events'. The command exits 0 when the load and its check have
//! finished, whatever the check found, and non-zero with a one-line reason on stderr when the
//! load cannot finish, as when the settings lack one of those keys or the load lane.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use kessel::{Branch, Load, ty};
use kessel_spice::{ByteStore, Spice};
use rannoch_core::{Config, Rannoch, Storage as _};
use rannoch_events::Events;
use rannoch_events_trim::Trimmed;
use rannoch_flow::Wired;
use rannoch_queue::{Queue, Settings};
use rannoch_store::{Opened, Store};
use rusqlite::{Connection, OptionalExtension as _, params};
use serde_json::Value;

const USAGE: &str = "usage: kessel load <assets dir> --branch live|pts --valid <YYYY-MM-DD>";

/// Why a load could not finish; each says so in one line.
#[derive(Debug, thiserror::Error)]
enum Fail {
    /// The command line is not `kessel load`'s.
    #[error("{0}; {USAGE}")]
    Usage(String),
    /// The settings file does not give what a load needs.
    #[error("{0}")]
    Settings(String),
    /// The spice store could not be opened or read.
    #[error("spice: {0}")]
    Store(String),
    /// Rannoch could not be started or stopped.
    #[error("rannoch: {0}")]
    Rannoch(String),
    /// The producer could not finish.
    #[error(transparent)]
    Load(#[from] kessel::Error),
    /// The check failed.
    #[error("the check: {0}")]
    Check(String),
}

impl From<rusqlite::Error> for Fail {
    fn from(e: rusqlite::Error) -> Self {
        Self::Store(e.to_string())
    }
}

/// What the command line gives.
struct Args {
    assets: PathBuf,
    branch: Branch,
    valid: String,
}

fn args() -> Result<Args, Fail> {
    let mut args = std::env::args().skip(1);
    if args.next().as_deref() != Some("load") {
        return Err(Fail::Usage("no command".to_owned()));
    }
    let (mut assets, mut branch, mut valid) = (None, None, None);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--branch" => {
                branch = Some(match args.next().as_deref() {
                    Some("live") => Branch::Live,
                    Some("pts") => Branch::Pts,
                    other => {
                        return Err(Fail::Usage(format!(
                            "--branch {}: not live or pts",
                            other.unwrap_or_default()
                        )));
                    }
                });
            }
            "--valid" => valid = args.next(),
            _ if assets.is_none() && !arg.starts_with("--") => assets = Some(PathBuf::from(arg)),
            _ => {
                return Err(Fail::Usage(format!(
                    "{arg}: not an argument of kessel load"
                )));
            }
        }
    }
    Ok(Args {
        assets: assets.ok_or_else(|| Fail::Usage("no assets directory".to_owned()))?,
        branch: branch.ok_or_else(|| Fail::Usage("no --branch".to_owned()))?,
        valid: valid.ok_or_else(|| Fail::Usage("no --valid".to_owned()))?,
    })
}

/// Every crate's migrations, as the app's build gathered them into `migrations/`.
fn migrator() -> migratr::Migrator {
    migratr::embed!("migrations")
}

/// A connection to the migrated store at `path`.
fn ready(path: &Path) -> Result<Connection, Fail> {
    match rannoch_store::open(path, &migrator()).map_err(|e| Fail::Store(e.to_string()))? {
        Opened::Ready(conn) => Ok(conn),
        Opened::Pending(versions) => Err(Fail::Store(format!("migrations pending: {versions:?}"))),
    }
}

/// Loads the settings file and gives the byte store's root and the spice database's path. The
/// file must give both and the load lane: there are no defaults.
fn settings() -> Result<(PathBuf, PathBuf), Fail> {
    let path =
        std::env::var_os("KESSEL_SETTINGS").map_or_else(|| "kessel.toml".into(), PathBuf::from);
    rannoch_settings::load(&path)
        .map_err(|e| Fail::Settings(format!("{}: {e}", path.display())))?;
    let kessel: HashMap<String, String> = rannoch_settings::section("kessel");
    let key = |name: &str| {
        kessel
            .get(name)
            .map(PathBuf::from)
            .ok_or_else(|| Fail::Settings(format!("{}: [kessel] has no {name}", path.display())))
    };
    let keys = (key("byte_store_root")?, key("spice_path")?);
    if !rannoch_core::lane_settings()
        .iter()
        .any(|lane| lane.name == LOAD_LANE)
    {
        let reason = format!("{}: no [lane.{LOAD_LANE}]", path.display());
        return Err(Fail::Settings(reason));
    }
    Ok(keys)
}

/// The load lane, as the settings file names it.
const LOAD_LANE: &str = "load";

#[tokio::main]
async fn main() -> ExitCode {
    match run().await {
        Ok(summary) => {
            print!("{summary}");
            ExitCode::SUCCESS
        }
        Err(fail) => {
            eprintln!("kessel load: {}", one_line(&fail.to_string()));
            ExitCode::FAILURE
        }
    }
}

/// `reason` on one line.
fn one_line(reason: &str) -> String {
    reason.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Runs the load and its check, giving the check's summary.
async fn run() -> Result<String, Fail> {
    let args = args()?;
    let (root, spice) = settings()?;
    if let Some(dir) = spice.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).map_err(|e| Fail::Store(format!("{}: {e}", dir.display())))?;
    }
    let store = Arc::new(Store::new(spice.clone(), migrator()));
    let pending = store.pending().map_err(|e| Fail::Store(e.to_string()))?;
    if pending {
        store.apply().map_err(|e| Fail::Store(e.to_string()))?;
    }
    let bytes = ByteStore::new(root);
    let rows = Arc::new(Spice::new(ready(&spice)?));
    let registry = kessel::registry(&args.assets, &bytes, &rows, &spice)?;
    let wired = Wired::<u16, Value>::read(registry).map_err(|e| Fail::Rannoch(e.to_string()))?;
    let (signal, wake) = tokio::sync::mpsc::unbounded_channel();
    let events = Events::new(ready(&spice)?, signal);
    let rannoch = Rannoch::<u16, Value>::open(Config {
        store: Some(store),
        append: Some(Arc::new(Trimmed::new(events))),
        ..Config::default()
    })
    .map_err(|e| Fail::Rannoch(e.to_string()))?;
    let settings = Settings::new(Duration::from_millis(100));
    let queue = Queue::start(
        ready(&spice)?,
        wake,
        rannoch.sender(),
        Arc::new(wired),
        settings,
    );

    let done = load_and_check(&args, &spice, &rannoch).await;
    tokio::task::spawn_blocking(move || rannoch.shutdown())
        .await
        .map_err(|e| Fail::Rannoch(e.to_string()))?;
    tokio::task::spawn_blocking(move || queue.join())
        .await
        .map_err(|e| Fail::Rannoch(e.to_string()))?
        .map_err(|e| Fail::Rannoch(e.to_string()))?;
    let build = done?;
    summary(&ready(&spice)?, &build)
}

/// Runs the producer, which sends the build event, waits for its 2 and sends the read events;
/// sends the check when the load lanes are done, and waits for the check; gives the build's key.
async fn load_and_check(
    args: &Args,
    spice: &Path,
    rannoch: &Rannoch<u16, Value>,
) -> Result<String, Fail> {
    let sender = rannoch.sender();
    let (assets, branch, valid) = (args.assets.clone(), args.branch, args.valid.clone());
    let (path, producer) = (spice.to_owned(), rannoch.sender());
    let (build, loaded, reads_sent) = tokio::task::spawn_blocking(move || {
        let load = Load {
            assets: &assets,
            branch,
            valid: &valid,
            spice: &path,
        };
        kessel::load(&load, &producer)
    })
    .await
    .map_err(|e| Fail::Rannoch(e.to_string()))??;
    let reads = ready(spice)?;
    let since = rannoch_core::clock::new_id().to_string();
    kessel::send_check(&sender, &reads, &build, &loaded, reads_sent).await?;
    checked(&reads, &since, &build).await?;
    Ok(build)
}

/// Waits until the build's check event whose id comes after `since` has its 2, by which its rows
/// are written; fails on a -1 about it. An earlier run's check event of the same build is not
/// this one. Ids are `UUIDv7`, so they order by time; rowids do not, since a trimmed lane deletes
/// rows and SQLite gives a later row a rowid freed below the highest one seen.
async fn checked(reads: &Connection, since: &str, build: &str) -> Result<(), Fail> {
    loop {
        tokio::time::sleep(Duration::from_millis(100)).await;
        let ended: Option<(i64, String)> = reads
            .query_row(
                "SELECT s.status, s.data FROM _events e JOIN _events s ON s.source = e.id \
                 WHERE e.id > ?3 AND e.ty = ?1 AND e.status = 0 AND e.source IS NULL \
                 AND json_extract(e.data, '$.build') = ?2 AND s.status IN (2, -1) \
                 ORDER BY s.status LIMIT 1",
                params![ty::CHECK, build, since],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        match ended {
            Some((2, _)) => return Ok(()),
            Some((_, reason)) => return Err(Fail::Check(reason)),
            None => {}
        }
    }
}

/// The checks whose rows name one item each beyond their `all` row.
const PER_ITEM: &[&str] = &["prototypes", "buckets", "guid_proved"];

/// The check's summary: one tab-separated line per `spice_check` row of the build whose subject
/// is `all`, a kind or a reference type (check, subject, expected, found, missing), then one
/// line per check giving the count of its per-item rows (check, `items`, count).
fn summary(conn: &Connection, build: &str) -> Result<String, Fail> {
    let cell = |r: &rusqlite::Row, i| -> rusqlite::Result<String> {
        Ok(r.get::<_, Option<i64>>(i)?
            .map(|n| n.to_string())
            .unwrap_or_default())
    };
    let mut out = String::new();
    let mut rows = conn.prepare(
        "SELECT \"check\", subject, expected, found, missing FROM spice_check WHERE build = ?1 \
         ORDER BY \"check\", subject",
    )?;
    let mut counts: Vec<(String, usize)> = Vec::new();
    let mut each = rows.query([build])?;
    while let Some(r) = each.next()? {
        let (check, subject): (String, String) = (r.get(0)?, r.get(1)?);
        if counts.last().is_none_or(|c| c.0 != check) {
            counts.push((check.clone(), 0));
        }
        if subject != "all" && PER_ITEM.contains(&check.as_str()) {
            if let Some(last) = counts.last_mut() {
                last.1 += 1;
            }
            continue;
        }
        let (expected, found, missing) = (cell(r, 2)?, cell(r, 3)?, cell(r, 4)?);
        let _ = writeln!(out, "{check}\t{subject}\t{expected}\t{found}\t{missing}");
    }
    for (check, n) in counts {
        let _ = writeln!(out, "{check}\titems\t{n}");
    }
    Ok(out)
}
