//! Runs the kessel app's scenarios from `tests/features/`: FR-KESSEL-027's byte store, FR-KESSEL-028's
//! build, archive and file rows, FR-KESSEL-029's units and kinds, FR-KESSEL-030's read events,
//! delta and check event, FR-KESSEL-032's and FR-KESSEL-039's read step, FR-KESSEL-041's load
//! lanes, FR-KESSEL-043's `kessel load` and FR-KESSEL-048's rev 6 kinds kept.
//!
//! The settings are the repository's kessel.toml, its flow folder named by its full path, loaded
//! once for the process, so every scenario runs in the load lanes it names and rannoch reads the
//! app's flow documents. Every scenario runs the app's own processors, `kessel::registry`, through
//! those flow documents, on rannoch's real clock: a scenario loads an install with `kessel::load`,
//! which sends the build event, waits for its 2 and sends the read events, on a thread of its own
//! as `kessel load` runs it. One scenario sends a read event itself. One scenario, a load whose
//! last read event is left to do, holds the read step at a gate on version.txt's read event. The
//! append keeps every event, unlike `kessel load`'s, which trims the load lanes', so the rows and
//! the events are read back from the store. The `kessel load` scenarios run the binary with a
//! settings file of their own.
//!
//! The fixtures in `tests/fixtures/` were cut from the live install (~/swtor/Assets, version.txt
//! 3106.1.2 / 1078953 / 20261107163121) and the 8.0 PTS install (~/swtor-pts/Assets, 2676.25.0 /
//! 1079511 / 20250326000554) on 2026-12-04. Each directory is an assets directory of archives
//! holding the entries the scenarios read, with their file tables written anew:
//! - `live/swtor_main_art_dynamic_leg_1.tor`: the live archive, whole.
//! - `live/swtor_main_zed_1.tor`: /resources/version.txt, its entry as it is.
//! - `live/swtor_main_gamedata_1.tor`: /resources/gamedata/str/stb.manifest, as it is.
//! - `live/swtor_main_global_1.tor`: buckets.info and bucket 627 as they are; the .node files of
//!   `cnv.location.taris.class.trooper.ensign_vise` and `cnv.test.alex.taxi` as they are; the front
//!   of buckets 0, 5, 21, 90, 105, 495 and 528, each up to the object a scenario names (with its
//!   footer), compressed anew; and, compressed anew, the first records of prototypes.info and of
//!   client.gom (kessel-proc's fixtures) and the first 4 KB of global.dep.
//! - `live/swtor_en-us_global_1.tor`: `abl/player/mount.stb`, `abl/player/grant_codex_xp.stb` (a
//!   stored, flag 0, entry) and `ensign_vise`'s dialogue table as they are; abl.stb's first three
//!   entries as a table of their own, compressed anew.
//! - `pts/`: the PTS's version.txt, stb.manifest and abl/player/mount.stb, as they are.
//! - `chain/`, cut from the live install on 2026-12-20 (version.txt 3127.1.1 / 1079924 /
//!   20261211021423): `swtor_main_zed_1.tor` and `swtor_main_gamedata_1.tor`, its version.txt and
//!   stb.manifest entries as they are, and `swtor_en-us_global_1.tor`, the live archive's MYP
//!   header as it is (its u32 at 28 reads 2) and, of its chain of seven tables, the three that
//!   hold string tables stb.manifest lists (the first, sixth and seventh), linked in that order,
//!   each holding its two smallest such tables as they are, the file count at 24 set to the six
//!   kept.
//! - `mixed/swtor_main_global_1.tor`, cut from the live install on 2026-12-20: its version.txt,
//!   the smallest bucket (596.bkt) and the smallest file of the live `swtor_main_global_1.tor` of
//!   no kind kessel reads (a 67-byte SCPT script, key 02be38dfd718c3f6), as they are.
//! - `quest/`, cut from the live install on 2026-12-20: its version.txt, stb.manifest and the
//!   en-us string table str.gui.quest (/resources/en-us/str/gui/quest.stb), as they are, each in
//!   an archive named as the live one holding it.
//! - `codex/`, cut from the live install on 2026-12-19 (version.txt 3127.1.1 / 1079924 /
//!   20261211021423): `swtor_main_zed_1.tor`, its version.txt entry as it is, and
//!   `swtor_main_global_1.tor`, the front of 248.bkt up to the codex entry
//!   `cdx.locations.tython.jedi_temple` (its footer included), compressed anew.
//!
//! Neither install holds a zlib entry, so the zlib scenario writes one. The live install's one
//! scan that reads text as a name (a '.' at byte 70,663 of bucket 755) lies in a zstd payload,
//! and none lies in a stored one, so the printable-text scenario writes a bucket of its own, and
//! so does the failed-decode scenario, for its synthetic object. The delta scenarios write a
//! second build from the fixtures with the entries they change. No live file is told by a rev 6
//! rule and also matches a rev 7 one, so that scenario writes its file.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fmt::Write as _;
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::Duration;

use kessel::{Branch, Load, ty};
use kessel_spice::ByteStore;
use rannoch_core::{Config, Event, LaneSettings, Rannoch, Sender, Status, clock};
use rannoch_events::Events;
use rannoch_flow::Wired;
use rannoch_processor::Registry;
use rannoch_queue::{Queue, Settings};
use rstest_bdd_macros::{given, scenarios, then, when};
use rusqlite::Connection;
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use uuid::Uuid;

const LEG: &str = "swtor_main_art_dynamic_leg_1.tor";
const ABL: &str = "/resources/en-us/str/abl.stb";
const MOUNT: &str = "/resources/en-us/str/abl/player/mount.stb";
const GLOBAL_DEP: &str = "/resources/global.dep";
const VERSION: &str = "/resources/version.txt";
/// A table the live manifest lists whose entry is stored (flag 0).
const STORED: &str = "/resources/en-us/str/abl/player/grant_codex_xp.stb";
/// The conversation whose dialogue table the build holds, and the one whose table it lacks.
const CONVERSATION: &str = "cnv.location.taris.class.trooper.ensign_vise";
const NO_DIALOGUE: &str = "cnv.test.alex.taxi";
/// The day the valid-time scenarios give, and its 00:00 UTC in milliseconds.
const DAY: &str = "2026-11-12";
const DAY_MS: i64 = 1_794_441_600_000;

/// What a scenario holds between its steps.
struct World {
    install: PathBuf,
    branch: Branch,
    valid: String,
    spice: Option<Spice>,
    /// The `_events` rowid the scenario's last load started after.
    since: i64,
    /// The file a scenario looks at, by its path, and the object it names in it.
    path: String,
    object: String,
    /// The archive a scenario looks at.
    archive: String,
    /// A unit's bytes a scenario follows.
    unit: Vec<u8>,
    /// Kept so a scenario's install directories live as long as it does.
    dirs: Vec<PathBuf>,
    /// Whether the scenario's load sends the build's check, as `kessel load` does, and waits
    /// for it.
    check: bool,
    /// Read events a scenario sends itself, each with its type.
    events: Vec<(u16, Value)>,
    /// The content hash of the unit a scenario follows.
    content: String,
    /// Rows a scenario reads before its step and compares after it.
    before: Option<Vec<Value>>,
    /// The spice tables a scenario lists.
    listed: Vec<Value>,
    /// What `kessel load` gave: its exit status, stdout and stderr.
    cli: Option<std::process::Output>,
    /// Whether the producer sent the check, and how long `send_check` took to send it.
    check_sent: Option<bool>,
    check_took: Option<Duration>,
    /// The load lanes' settings and their sections, as read.
    lanes: Vec<(LaneSettings, Value)>,
    /// Whether the scenario's build is one whose check lists a missing prototype.
    missing: bool,
}

#[rstest::fixture]
fn world() -> World {
    World {
        install: fixtures("live"),
        branch: Branch::Live,
        valid: DAY.to_owned(),
        spice: None,
        since: 0,
        path: String::new(),
        object: String::new(),
        archive: String::new(),
        unit: Vec::new(),
        dirs: Vec::new(),
        check: false,
        events: Vec::new(),
        content: String::new(),
        before: None,
        listed: Vec::new(),
        cli: None,
        check_sent: None,
        check_took: None,
        lanes: Vec::new(),
        missing: false,
    }
}

fn fixtures(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

/// A fresh, empty directory for one scenario.
fn fresh_dir() -> PathBuf {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let dir =
        Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("scenario-{}-{n}", std::process::id()));
    if dir.exists() {
        fs::remove_dir_all(&dir).unwrap();
    }
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .fold(String::new(), |mut hex, b| {
            let _ = write!(hex, "{b:02x}");
            hex
        })
}

/// A path's archive key, as spice stores it.
fn key(path: &str) -> i64 {
    kessel_proc::lookup3(path).cast_signed()
}

// Archives, read and written the way the test needs them.

/// One entry of an archive: its key, crc32, flag, sizes, per-file header and packed bytes.
#[derive(Clone)]
struct Entry {
    key: u64,
    crc32: u32,
    flag: u16,
    size: u32,
    header: Vec<u8>,
    packed: Vec<u8>,
}

impl Entry {
    /// The entry's bytes, decompressed as the knowledge write-up says.
    fn bytes(&self) -> Vec<u8> {
        match self.flag {
            0 => self.packed.clone(),
            _ if self.packed.starts_with(&[0x28, 0xB5, 0x2F, 0xFD]) => {
                zstd::decode_all(self.packed.as_slice()).unwrap()
            }
            _ => {
                let mut out = Vec::new();
                std::io::Read::read_to_end(
                    &mut flate2::read::ZlibDecoder::new(self.packed.as_slice()),
                    &mut out,
                )
                .unwrap();
                out
            }
        }
    }

    /// A stored entry under `key` holding `bytes`, zstd-compressed.
    fn zstd(key: u64, crc32: u32, bytes: &[u8]) -> Self {
        Self {
            key,
            crc32,
            flag: 1,
            size: u32::try_from(bytes.len()).unwrap(),
            header: vec![0; 36],
            packed: zstd::encode_all(bytes, 3).unwrap(),
        }
    }
}

fn u32_at(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(b[at..at + 4].try_into().unwrap())
}

fn u64_at(b: &[u8], at: usize) -> u64 {
    u64::from_le_bytes(b[at..at + 8].try_into().unwrap())
}

/// The header's file table count (u32 at 28) and file count (u32 at 24), and every entry.
fn read_archive(path: &Path) -> (u32, u32, Vec<Entry>) {
    let b = fs::read(path).unwrap();
    let mut table = usize::try_from(u64_at(&b, 12)).unwrap();
    let mut entries = Vec::new();
    while table != 0 {
        let count = usize::try_from(u32_at(&b, table)).unwrap();
        for i in 0..count {
            let e = &b[table + 12 + 34 * i..table + 12 + 34 * (i + 1)];
            let position = usize::try_from(u64_at(e, 0)).unwrap();
            if position == 0 {
                continue;
            }
            let header = usize::try_from(u32_at(e, 8)).unwrap();
            let packed = usize::try_from(u32_at(e, 12)).unwrap();
            entries.push(Entry {
                key: u64_at(e, 20),
                crc32: u32_at(e, 28),
                flag: u16::from_le_bytes([e[32], e[33]]),
                size: u32_at(e, 16),
                header: b[position..position + header].to_vec(),
                packed: b[position + header..position + header + packed].to_vec(),
            });
        }
        table = usize::try_from(u64_at(&b, table + 4)).unwrap();
    }
    (u32_at(&b, 28), u32_at(&b, 24), entries)
}

/// Writes `entries` as an archive at `path`, with one file table.
fn write_archive(path: &Path, entries: &[Entry]) {
    let count = u32::try_from(entries.len()).unwrap();
    let mut data = Vec::new();
    let mut positions = Vec::new();
    for e in entries {
        positions.push(40 + data.len());
        data.extend_from_slice(&e.header);
        data.extend_from_slice(&e.packed);
    }
    let table = 40 + data.len();
    let mut b = b"MYP\0".to_vec();
    b.resize(40, 0);
    b[12..20].copy_from_slice(&(table as u64).to_le_bytes());
    b[20..24].copy_from_slice(&count.to_le_bytes());
    b[24..28].copy_from_slice(&count.to_le_bytes());
    b[28..32].copy_from_slice(&1_u32.to_le_bytes());
    b.extend_from_slice(&data);
    b.extend_from_slice(&count.to_le_bytes());
    b.extend_from_slice(&0_u64.to_le_bytes());
    for (e, position) in entries.iter().zip(positions) {
        b.extend_from_slice(&(position as u64).to_le_bytes());
        b.extend_from_slice(&u32::try_from(e.header.len()).unwrap().to_le_bytes());
        b.extend_from_slice(&u32::try_from(e.packed.len()).unwrap().to_le_bytes());
        b.extend_from_slice(&e.size.to_le_bytes());
        b.extend_from_slice(&e.key.to_le_bytes());
        b.extend_from_slice(&e.crc32.to_le_bytes());
        b.extend_from_slice(&e.flag.to_le_bytes());
    }
    fs::File::create(path).unwrap().write_all(&b).unwrap();
}

/// The fixture entry filed under `path`'s key in the install at `dir`.
fn entry(dir: &Path, path: &str) -> Entry {
    let key = kessel_proc::lookup3(path);
    archives(dir)
        .into_iter()
        .flat_map(|a| read_archive(&a).2)
        .find(|e| e.key == key)
        .unwrap_or_else(|| panic!("no fixture entry for {path}"))
}

fn archives(dir: &Path) -> Vec<PathBuf> {
    let mut paths: Vec<PathBuf> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.extension().is_some_and(|x| x == "tor"))
        .collect();
    paths.sort();
    paths
}

/// A copy of the live fixtures in which each entry `change` gives replaces the entry under its
/// key, `extra` archives are added, and the version.txt is the PTS's when `next` is set, so the
/// copy is a build of its own.
fn install(world: &mut World, change: &[Entry], extra: &[(&str, Vec<Entry>)], next: bool) {
    copy_of(world, &fixtures("live"), change, extra, next);
}

/// As [`install`], a copy of the install at `source`.
fn copy_of(
    world: &mut World,
    source: &Path,
    change: &[Entry],
    extra: &[(&str, Vec<Entry>)],
    next: bool,
) {
    let dir = fresh_dir();
    for from in archives(source) {
        let name = from.file_name().unwrap();
        let to = dir.join(name);
        if next && name == "swtor_main_zed_1.tor" {
            fs::copy(fixtures("pts").join("swtor_test_main_zed_1.tor"), &to).unwrap();
            continue;
        }
        let (_, _, entries) = read_archive(&from);
        if entries
            .iter()
            .any(|e| change.iter().any(|c| c.key == e.key))
        {
            let entries: Vec<Entry> = entries
                .into_iter()
                .map(|e| change.iter().find(|c| c.key == e.key).cloned().unwrap_or(e))
                .collect();
            write_archive(&to, &entries);
        } else {
            fs::copy(&from, &to).unwrap();
        }
    }
    for (name, entries) in extra {
        write_archive(&dir.join(name), entries);
    }
    world.install.clone_from(&dir);
    world.dirs.push(dir);
}

/// The buckets the live fixtures hold, whole or their front.
const BUCKETS: &[u32] = &[0, 5, 21, 90, 105, 495, 528, 627];

/// A copy of the live fixtures holding of their buckets only those `keep` names, and not the leg
/// archive: a load that decodes every object is slow in a debug build, so the scenarios that load
/// a whole install and read only some of its buckets keep it small.
fn small_install(world: &mut World, keep: &[u32]) {
    let dir = fresh_dir();
    let dropped: Vec<u64> = BUCKETS
        .iter()
        .filter(|n| !keep.contains(n))
        .map(|n| kessel_proc::lookup3(&bucket_path(*n)))
        .collect();
    for from in archives(&fixtures("live")) {
        if from.file_name().is_some_and(|name| name == LEG) {
            continue;
        }
        let to = dir.join(from.file_name().unwrap());
        let (_, _, entries) = read_archive(&from);
        if entries.iter().any(|e| dropped.contains(&e.key)) {
            let kept: Vec<Entry> = entries
                .into_iter()
                .filter(|e| !dropped.contains(&e.key))
                .collect();
            write_archive(&to, &kept);
        } else {
            fs::copy(&from, &to).unwrap();
        }
    }
    world.install.clone_from(&dir);
    world.dirs.push(dir);
}

/// A Steam library tree holding the fixtures `from` at `steamapps/common/swtor/Assets`, its
/// manifests `apps` (app id, buildid) in steamapps, and a link to its assets directory, which is
/// what the scenario loads.
fn steam(world: &mut World, from: &str, apps: &[(u32, u64)]) {
    let dir = fresh_dir();
    let steamapps = dir.join("library/steamapps");
    let assets = steamapps.join("common/swtor/Assets");
    fs::create_dir_all(&assets).unwrap();
    for archive in archives(&fixtures(from)) {
        fs::copy(&archive, assets.join(archive.file_name().unwrap())).unwrap();
    }
    for (app, buildid) in apps {
        fs::write(
            steamapps.join(format!("appmanifest_{app}.acf")),
            format!(
                "\"AppState\"\n{{\n\t\"appid\"\t\t\"{app}\"\n\t\"buildid\"\t\t\"{buildid}\"\n}}\n"
            ),
        )
        .unwrap();
    }
    let link = dir.join("Assets");
    std::os::unix::fs::symlink(&assets, &link).unwrap();
    world.install = link;
    world.dirs.push(dir);
}

// The spice a scenario loads into, run on rannoch through the app's flow documents.

/// The load lanes, as kessel.toml names them.
const LOAD_LANES: [&str; 2] = ["load", "read"];

/// The repository's settings file, with its flow folder named by its full path, loaded once for
/// the test process as `kessel load` loads it, so the scenarios run in the load lanes it names and
/// rannoch reads the app's flow documents.
fn settings() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let path = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("kessel-{}.toml", std::process::id()));
        fs::write(&path, settings_text()).unwrap();
        rannoch_settings::load(&path).unwrap();
    });
}

/// The committed kessel.toml, its flow folder named by its full path.
fn settings_text() -> String {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let committed = fs::read_to_string(manifest.join("../../kessel.toml")).unwrap();
    let flows = format!("dir = \"{}\"", manifest.join("flows").display());
    let text = committed.replace("dir = \"crates/kessel/flows\"", &flows);
    assert_ne!(text, committed);
    text
}

/// A gate a held processor waits at until the scenario opens it.
#[derive(Default)]
struct Gate {
    open: Mutex<bool>,
    opened: Condvar,
    waiting: AtomicBool,
}

impl Gate {
    fn wait(&self) {
        self.waiting.store(true, Ordering::SeqCst);
        let mut open = self.open.lock().unwrap_or_else(PoisonError::into_inner);
        while !*open {
            open = self
                .opened
                .wait(open)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }

    fn open(&self) {
        *self.open.lock().unwrap_or_else(PoisonError::into_inner) = true;
        self.opened.notify_all();
    }
}

/// The app's read step, held at a gate on version.txt's read event: that event's up waits there
/// until the scenario opens it, then runs the app's read step, as every other read event's does
/// at once.
struct Held {
    processor: kessel_proc::Processor,
    gate: Arc<Gate>,
}

impl rannoch_processor::Processor for Held {
    type Input = Map<String, Value>;
    type Output = ();

    fn up(&self, input: Map<String, Value>, step: Uuid) -> Result<(), String> {
        if input.get("key") == Some(&json!(key(VERSION))) {
            self.gate.wait();
        }
        self.processor.up(input, step)
    }

    fn down(&self, input: Map<String, Value>, step: Uuid) -> Result<(), String> {
        self.processor.down(input, step)
    }
}

/// A spice for one scenario: its byte store and its database, migrated as the app's build
/// gathers rannoch's tables and spice's.
struct Spice {
    store: ByteStore,
    db: PathBuf,
}

impl Spice {
    fn new() -> Self {
        settings();
        let dir = fresh_dir();
        let gathered = dir.join("migrations");
        fs::create_dir_all(&gathered).unwrap();
        for from in [rannoch_events::MIGRATIONS_DIR, kessel_spice::MIGRATIONS_DIR] {
            for entry in fs::read_dir(from).unwrap() {
                let path = entry.unwrap().path();
                if path.extension().is_some_and(|x| x == "json") {
                    fs::copy(&path, gathered.join(path.file_name().unwrap())).unwrap();
                }
            }
        }
        let db = dir.join("spice.sqlite");
        let conn = Connection::open(&db).unwrap();
        conn.pragma_update(None, "journal_mode", "WAL").unwrap();
        let mut exec = migratr::RusqliteExecutor::new(conn);
        migratr::up(&mut exec, &migratr::load_dir(&gathered).unwrap(), None).unwrap();
        Self {
            store: ByteStore::new(dir.join("bytes")),
            db,
        }
    }

    fn conn(&self) -> Connection {
        Connection::open(&self.db).unwrap()
    }

    /// The processors a session registers for the install at `assets`: the app's own,
    /// `kessel::registry`; with a gate, the same processors under the same names and numbers,
    /// the read step held at the gate on version.txt's read event.
    fn registry(&self, assets: &Path, gate: Option<&Arc<Gate>>) -> Registry<u16> {
        let rows = Arc::new(kessel_spice::Spice::new(self.conn()));
        let app = kessel::registry(assets, &self.store, &rows, &self.db).unwrap();
        let Some(gate) = gate else {
            return app;
        };
        let named = [
            ("build", ty::BUILD),
            ("read", ty::READ),
            ("check", ty::CHECK),
        ];
        assert_eq!(app.tys().count(), named.len());
        let mut registry = Registry::default();
        for (name, ty) in named {
            assert_eq!(app.ty(name), Some(ty), "{name}");
            let processor = kessel_proc::Processor::new(name, assets, &self.store, &rows, &self.db);
            let processor = processor.unwrap();
            if ty == ty::READ {
                let gate = Arc::clone(gate);
                registry
                    .register(name, ty, Held { processor, gate })
                    .unwrap();
            } else {
                registry.register(name, ty, processor).unwrap();
            }
        }
        registry
    }

    /// Sends `events` through the app's processors over the install at `assets`, until every
    /// event has its 2.
    fn send(&self, assets: &Path, events: &[(u16, Value)]) {
        self.session(
            assets,
            None,
            |sender| {
                for (ty, data) in events {
                    sender
                        .send(Event {
                            id: clock::new_id(),
                            source: None,
                            ty: *ty,
                            data: data.clone(),
                            run_at: None,
                            status: Status::Added,
                        })
                        .unwrap();
                }
            },
            |_, _| async {},
        );
    }

    /// Runs rannoch over the install at `assets` with the app's processors, the read step held
    /// at `gate` when one is given, the append keeping every event so a scenario can read them.
    /// `send` runs on a thread of its own, as `kessel load` runs the producer; once it has ended,
    /// `after` runs with a sender and a read connection. The run lasts until `after` has ended
    /// and every event has its 2, and gives what `send` and `after` gave.
    fn session<S, F, A, R>(
        &self,
        assets: &Path,
        gate: Option<&Arc<Gate>>,
        send: impl FnOnce(&Sender<u16, Value>) -> S + Send,
        after: A,
    ) -> (S, R)
    where
        S: Send,
        A: FnOnce(Sender<u16, Value>, Connection) -> F,
        F: std::future::Future<Output = R>,
    {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        std::thread::scope(|scope| {
            runtime.block_on(async {
                let wired = Wired::<u16, Value>::read(self.registry(assets, gate)).unwrap();
                let (signal, wake) = tokio::sync::mpsc::unbounded_channel();
                let rannoch = Rannoch::<u16, Value>::open(Config {
                    append: Some(Arc::new(Events::new(self.conn(), signal))),
                    ..Config::default()
                })
                .unwrap();
                let settings = Settings::new(Duration::from_millis(100));
                let queue = Queue::start(
                    self.conn(),
                    wake,
                    rannoch.sender(),
                    Arc::new(wired),
                    settings,
                );
                let sender = rannoch.sender();
                let thread = scope.spawn(move || send(&sender));
                while !thread.is_finished() {
                    tokio::time::sleep(Duration::from_millis(10)).await;
                }
                let produced = thread.join().unwrap();
                let after_gave = after(rannoch.sender(), self.conn()).await;
                let reads = self.conn();
                let mut quiet = 0;
                for _ in 0..4000 {
                    tokio::time::sleep(Duration::from_millis(50)).await;
                    let failed: Option<String> = reads
                        .query_row("SELECT data FROM _events WHERE status = -1", [], |r| {
                            r.get(0)
                        })
                        .ok();
                    assert!(failed.is_none(), "an event failed: {failed:?}");
                    let (all, left): (i64, i64) = reads
                        .query_row(
                            &format!("SELECT (SELECT count(*) FROM _events), ({LEFT})"),
                            [],
                            |r| Ok((r.get(0)?, r.get(1)?)),
                        )
                        .unwrap();
                    quiet = if all > 0 && left == 0 { quiet + 1 } else { 0 };
                    if quiet == 2 {
                        break;
                    }
                }
                tokio::task::spawn_blocking(move || rannoch.shutdown())
                    .await
                    .unwrap();
                tokio::task::spawn_blocking(move || queue.join())
                    .await
                    .unwrap()
                    .unwrap();
                (produced, after_gave)
            })
        })
    }

    /// Loads the install at `assets` through the producer and the app's processors, with the
    /// read step held at `gate` when one is given; once the producer is done, runs `after`, and
    /// gives the build's key and what `after` gave.
    fn load<F, A, R>(
        &self,
        assets: &Path,
        branch: Branch,
        valid: &str,
        gate: Option<&Arc<Gate>>,
        after: A,
    ) -> (String, R)
    where
        A: FnOnce(Sender<u16, Value>, Connection) -> F,
        F: std::future::Future<Output = R>,
    {
        let db = &self.db;
        self.session(
            assets,
            gate,
            move |sender| {
                let load = Load {
                    assets,
                    branch,
                    valid,
                    spice: db,
                };
                kessel::load(&load, sender).unwrap()
            },
            after,
        )
    }
}

/// How many events `_events` holds with no 2 and no -1.
const LEFT: &str = "SELECT count(*) FROM _events e WHERE e.status = 0 AND NOT EXISTS \
    (SELECT 1 FROM _events r WHERE r.source = e.id AND r.status IN (2, -1))";

/// Loads the scenario's install into its spice, made fresh when it has none; a scenario whose
/// load sends the check runs as `kessel load` does, sending the check once the producer is done
/// and waiting for its 2.
fn load(world: &mut World) {
    let spice = world.spice.get_or_insert_with(Spice::new);
    world.since = spice
        .conn()
        .query_row("SELECT coalesce(max(rowid), 0) FROM _events", [], |r| {
            r.get(0)
        })
        .unwrap();
    let check = world.check;
    let (_, took) = spice.load(
        &world.install,
        world.branch,
        &world.valid,
        None,
        |sender, reads| async move {
            if !check {
                return None;
            }
            let build: String = reads
                .query_row(
                    "SELECT build FROM spice_build ORDER BY rowid DESC LIMIT 1",
                    [],
                    |r| r.get(0),
                )
                .unwrap();
            let started = tokio::time::Instant::now();
            tokio::time::timeout(
                Duration::from_secs(600),
                kessel::send_check(&sender, &reads, &build),
            )
            .await
            .unwrap()
            .unwrap();
            Some(started.elapsed())
        },
    );
    world.check_took = took;
}

fn db(world: &World) -> Connection {
    world.spice.as_ref().unwrap().conn()
}

fn store(world: &World) -> &ByteStore {
    &world.spice.as_ref().unwrap().store
}

/// Every row of `sql`, each column as JSON.
fn rows(world: &World, sql: &str) -> Vec<Vec<Value>> {
    let conn = db(world);
    let mut statement = conn.prepare(sql).unwrap();
    let n = statement.column_count();
    let out = statement
        .query_map([], |r| {
            (0..n)
                .map(|i| {
                    Ok(match r.get_ref(i)? {
                        rusqlite::types::ValueRef::Null => Value::Null,
                        rusqlite::types::ValueRef::Integer(v) => json!(v),
                        rusqlite::types::ValueRef::Real(v) => json!(v),
                        rusqlite::types::ValueRef::Text(t) => json!(String::from_utf8_lossy(t)),
                        rusqlite::types::ValueRef::Blob(_) => json!("<blob>"),
                    })
                })
                .collect()
        })
        .unwrap();
    out.map(Result::unwrap).collect()
}

/// The data of each event the producer sent in the scenario's last load, with its type: the
/// events with no source.
fn sent(world: &World) -> Vec<(u16, Value)> {
    sent_with_ids(world)
        .into_iter()
        .map(|(_, ty, data)| (ty, data))
        .collect()
}

/// As [`sent`], with each event's id.
fn sent_with_ids(world: &World) -> Vec<(String, u16, Value)> {
    rows(
        world,
        &format!(
            "SELECT id, ty, data FROM _events WHERE source IS NULL AND status = 0 AND rowid > {} \
             ORDER BY rowid",
            world.since
        ),
    )
    .into_iter()
    .map(|r| {
        (
            r[0].as_str().unwrap().to_owned(),
            u16::try_from(r[1].as_i64().unwrap()).unwrap(),
            serde_json::from_str(r[2].as_str().unwrap()).unwrap(),
        )
    })
    .collect()
}

/// The content of the scenario's file in the build its last load named, from `spice_file`.
fn file_content(world: &World, path: &str) -> Value {
    let got = rows(
        world,
        &format!(
            "SELECT content FROM spice_file WHERE key = {} AND build = (SELECT build FROM \
             spice_build ORDER BY rowid DESC LIMIT 1)",
            key(path)
        ),
    );
    assert_eq!(got.len(), 1, "spice_file rows for {path}: {got:?}");
    got[0][0].clone()
}

/// The units placed in the file at `path`, as (position, unit, kind, size).
fn placed(world: &World, path: &str) -> Vec<(i64, String, String, i64)> {
    let content = file_content(world, path);
    let content = content.as_str().unwrap_or_default();
    rows(
        world,
        &format!(
            "SELECT i.position, i.unit, u.kind, u.size FROM spice_unit_in i JOIN spice_unit u \
             ON u.content = i.unit WHERE i.file = '{content}' ORDER BY i.position"
        ),
    )
    .into_iter()
    .map(|r| {
        (
            r[0].as_i64().unwrap(),
            r[1].as_str().unwrap().to_owned(),
            r[2].as_str().unwrap().to_owned(),
            r[3].as_i64().unwrap(),
        )
    })
    .collect()
}

/// The kind of the file at `path`'s one unit.
fn one_unit_kind(world: &World, path: &str) -> String {
    let units = placed(world, path);
    assert_eq!(units.len(), 1, "units of {path}: {units:?}");
    assert_eq!(units[0].0, 0);
    units[0].2.clone()
}

fn bucket_path(n: u32) -> String {
    format!("/resources/systemgenerated/buckets/{n}.bkt")
}

fn node(guid: &str) -> String {
    format!("/resources/systemgenerated/prototypes/{guid}.node")
}

fn dialogue(locale: &str, fqn: &str) -> String {
    format!("/resources/{locale}/str/{}.stb", fqn.replace('.', "/"))
}

// FR-KESSEL-028: the build, its archives and its files.

/// The live fixtures' archive of buckets, registers, conversations and one file of no kind
/// kessel reads, global.dep.
const GLOBAL: &str = "swtor_main_global_1.tor";

#[given("an archive of the build")]
#[given("an archive of the live install")]
fn an_archive(world: &mut World) {
    GLOBAL.clone_into(&mut world.archive);
}

#[when("kessel's agent loads the build")]
#[when("the producer reads the entry")]
#[when("the producer cuts its units")]
#[when("the producer reads it")]
#[when("the load runs its decode flows")]
#[when("the load runs")]
#[when("kessel's agent loads the new build")]
#[when("kessel's agent loads the live build")]
#[when("the producer derives a conversation's dialogue table paths")]
#[when("the producer finds the locales the build ships")]
#[when("the producer reads the manifest")]
#[when("the producer tells its kind")]
#[when("the producer reads its archive")]
#[when("the producer reads the archive")]
fn loads(world: &mut World) {
    load(world);
}

#[when("kessel's agent loads it with --branch live")]
#[when("kessel's agent loads it")]
#[when("kessel's agent loads the build with --branch live")]
fn loads_live(world: &mut World) {
    world.branch = Branch::Live;
    load(world);
}

#[when("kessel's agent loads it as a PTS build")]
#[when("kessel's agent loads it with --branch pts")]
fn loads_pts(world: &mut World) {
    world.branch = Branch::Pts;
    load(world);
}

#[when("kessel's agent loads it with --valid naming a day")]
#[when("kessel's agent loads it with --branch live and --valid naming a day")]
fn loads_on_a_day(world: &mut World) {
    DAY.clone_into(&mut world.valid);
    load(world);
}

#[then(
    "spice_file holds one row for each entry of that archive, with its crc32, compression flag, packed size and size"
)]
fn a_row_per_entry(world: &mut World) {
    // Rows are kept only for entries of kinds kessel reads: all of the archive's but global.dep's.
    let (_, _, mut entries) = read_archive(&world.install.join(&world.archive));
    let all = entries.len();
    entries.retain(|e| e.key != kessel_proc::lookup3(GLOBAL_DEP));
    assert_eq!(entries.len(), all - 1);
    let got = rows(
        world,
        &format!(
            "SELECT key, crc32, compression, packed_size, size FROM spice_file \
             WHERE archive = '{}' ORDER BY key",
            world.archive
        ),
    );
    let mut want: Vec<Vec<Value>> = entries
        .iter()
        .map(|e| {
            vec![
                json!(e.key.cast_signed()),
                json!(e.crc32),
                json!(e.flag),
                json!(e.packed.len()),
                json!(e.size),
            ]
        })
        .collect();
    want.sort_by_key(|r| r[0].as_i64());
    assert_eq!(got, want);
}

#[then(
    "spice_archive holds as file_tables the u32 at byte 28 of the archive's MYP header, and as file count the u32 at byte 24"
)]
fn the_archive_counts(world: &mut World) {
    let (tables, files, _) = read_archive(&world.install.join(&world.archive));
    let got = rows(
        world,
        &format!(
            "SELECT file_tables, file_count FROM spice_archive WHERE archive = '{}'",
            world.archive
        ),
    );
    assert_eq!(got, [[json!(tables), json!(files)]]);
}

#[given("the 8.0 PTS install")]
#[given("the 8.0 PTS install, which holds swtor_test_en-us_*.tor archives")]
fn the_pts_install(world: &mut World) {
    world.install = fixtures("pts");
}

#[then("spice_build records the build's branch as pts")]
fn branch_pts(world: &mut World) {
    let got = rows(world, "SELECT build, branch FROM spice_build");
    assert_eq!(got, [[json!("pts:1079511:20250326000554"), json!("pts")]]);
}

#[given("the string table /resources/en-us/str/abl.stb")]
fn abl_through_the_flows(world: &mut World) {
    small_install(world, &[]);
    abl(world);
}

#[given("the archive entry for /resources/en-us/str/abl.stb")]
fn abl(world: &mut World) {
    ABL.clone_into(&mut world.path);
}

#[then("its spice_file content is the sha256 of the entry's decompressed bytes")]
fn content_is_the_sha256(world: &mut World) {
    let bytes = entry(&world.install, &world.path).bytes();
    assert_eq!(file_content(world, &world.path), json!(sha256(&bytes)));
}

#[given("the archive entry for /resources/global.dep, which no kind matches")]
fn global_dep(world: &mut World) {
    GLOBAL_DEP.clone_into(&mut world.path);
}

#[then("its spice_file row has no content")]
fn no_content(world: &mut World) {
    // A file of no kind kessel reads is not read, so no row of spice_file holds its content
    // (#438, 2026-12-20: FR-KESSEL-028's tests assert rows only for entries of kinds kessel
    // reads).
    let held = rows(
        world,
        &format!(
            "SELECT content FROM spice_file WHERE key = {} AND content IS NOT NULL",
            key(&world.path)
        ),
    );
    assert_eq!(held, Vec::<Vec<Value>>::new());
}

#[given("an archive entry with compression flag 1 whose data starts with 28 B5 2F FD")]
fn a_zstd_entry(world: &mut World) {
    let e = entry(&world.install, VERSION);
    assert_eq!(e.flag, 1);
    assert!(e.packed.starts_with(&[0x28, 0xB5, 0x2F, 0xFD]));
    VERSION.clone_into(&mut world.path);
}

#[then("the entry is decompressed as Zstandard")]
#[then("the entry is decompressed as zlib")]
#[then("the entry's bytes are its stored bytes")]
fn decompressed(world: &mut World) {
    let e = entry(&world.install, &world.path);
    let want = match e.flag {
        0 => e.packed.clone(),
        _ if e.packed.starts_with(&[0x28, 0xB5, 0x2F, 0xFD]) => {
            zstd::decode_all(e.packed.as_slice()).unwrap()
        }
        _ => {
            let mut out = Vec::new();
            std::io::Read::read_to_end(
                &mut flate2::read::ZlibDecoder::new(e.packed.as_slice()),
                &mut out,
            )
            .unwrap();
            out
        }
    };
    let content = sha256(&want);
    assert_eq!(file_content(world, &world.path), json!(content));
    assert_eq!(store(world).get(&content).unwrap(), want);
}

#[given(
    "synthetic archive entry bytes with compression flag 1 whose data is zlib and does not start with 28 B5 2F FD, because neither install holds a zlib entry"
)]
fn a_zlib_entry(world: &mut World) {
    // A table the manifest lists (abl/player/loot) holding mount.stb's bytes, zlib-compressed.
    let path = "/resources/en-us/str/abl/player/loot.stb";
    let bytes = entry(&fixtures("live"), MOUNT).bytes();
    let mut zlib = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    zlib.write_all(&bytes).unwrap();
    let e = Entry {
        key: kessel_proc::lookup3(path),
        crc32: 1,
        flag: 1,
        size: u32::try_from(bytes.len()).unwrap(),
        header: vec![0; 36],
        packed: zlib.finish().unwrap(),
    };
    assert!(!e.packed.starts_with(&[0x28, 0xB5, 0x2F, 0xFD]));
    install(world, &[], &[("swtor_en-us_zlib_1.tor", vec![e])], false);
    path.clone_into(&mut world.path);
}

#[given("an archive entry with compression flag 0")]
fn a_stored_entry(world: &mut World) {
    assert_eq!(entry(&world.install, STORED).flag, 0);
    STORED.clone_into(&mut world.path);
}

#[given(
    "the live install, whose version.txt holds apesVersion=3106.1.2, codeChangelist=1078953 and dbVersion=20261107163121"
)]
#[given("the live install")]
#[given("an install")]
fn the_live_install(world: &mut World) {
    world.install = fixtures("live");
}

#[then("spice_build records the build as live:1078953:20261107163121")]
fn build_named(world: &mut World) {
    let got = rows(
        world,
        "SELECT build, apes_version, code_changelist, db_version FROM spice_build",
    );
    assert_eq!(
        got,
        [[
            json!("live:1078953:20261107163121"),
            json!("3106.1.2"),
            json!(1_078_953),
            json!(20_261_107_163_121_i64)
        ]]
    );
}

#[then("spice_build's valid_ms is 00:00 UTC of that day")]
fn valid_ms(world: &mut World) {
    assert_eq!(
        rows(world, "SELECT valid_ms FROM spice_build"),
        [[json!(DAY_MS)]]
    );
}

#[given(
    "an assets directory whose real path's <assets>/../../../appmanifest_1286830.acf gives buildid 25812320"
)]
fn live_appmanifest(world: &mut World) {
    steam(world, "live", &[(1_286_830, 25_812_320)]);
}

#[then("spice_build records steam_buildid 25812320")]
fn steam_buildid_live(world: &mut World) {
    assert_eq!(
        rows(world, "SELECT steam_buildid FROM spice_build"),
        [[json!(25_812_320)]]
    );
}

#[given(
    "an assets directory whose real path has no appmanifest_<app>.acf at <assets>/../../../ for the branch's app"
)]
fn no_appmanifest(world: &mut World) {
    // The PTS app's manifest is there; the live app's, which a live load reads, is not.
    steam(world, "live", &[(1_433_120, 27_065_213)]);
}

#[then("spice_build records no steam_buildid")]
fn no_steam_buildid(world: &mut World) {
    assert_eq!(
        rows(world, "SELECT steam_buildid FROM spice_build"),
        [[Value::Null]]
    );
}

#[given(
    "an assets directory whose real path's <assets>/../../../appmanifest_1433120.acf gives a buildid"
)]
fn pts_appmanifest(world: &mut World) {
    steam(
        world,
        "pts",
        &[(1_433_120, 27_065_213), (1_286_830, 27_065_199)],
    );
}

#[then("spice_build records that buildid as steam_buildid")]
fn steam_buildid_pts(world: &mut World) {
    assert_eq!(
        rows(world, "SELECT steam_buildid FROM spice_build"),
        [[json!(27_065_213)]]
    );
}

#[then("spice_archive holds a row whose archive is that archive's file name")]
fn archive_named(world: &mut World) {
    let got = rows(world, "SELECT archive FROM spice_archive ORDER BY archive");
    assert!(got.contains(&vec![json!(world.archive)]), "{got:?}");
    let names: Vec<Value> = archives(&world.install)
        .iter()
        .map(|p| json!(p.file_name().unwrap().to_string_lossy()))
        .collect();
    assert_eq!(got.into_iter().flatten().collect::<Vec<_>>(), names);
}

#[then(
    "the producer sends one spice_build event holding build, branch, valid_ms, apes_version, code_changelist, db_version and steam_buildid"
)]
fn one_build_event(world: &mut World) {
    let builds: Vec<Value> = sent(world)
        .into_iter()
        .filter(|(ty, _)| *ty == ty::BUILD)
        .map(|(_, data)| data)
        .collect();
    assert_eq!(builds.len(), 1);
    let row = builds[0]["spice_build"].as_object().unwrap();
    let mut columns: Vec<&str> = row.keys().map(String::as_str).collect();
    columns.sort_unstable();
    assert_eq!(
        columns,
        [
            "apes_version",
            "branch",
            "build",
            "code_changelist",
            "db_version",
            "steam_buildid",
            "valid_ms"
        ]
    );
    assert_eq!(row["build"], json!("live:1078953:20261107163121"));
    assert_eq!(row["valid_ms"], json!(DAY_MS));
}

#[given(
    "a fixture assets directory cut from the live install holding version.txt, one bucket file and one file of no kind kessel reads"
)]
#[given(
    "a fixture assets directory cut from the live install holding a file of no kind kessel reads"
)]
fn the_mixed_fixture(world: &mut World) {
    world.install = fixtures("mixed");
    MIXED_BUCKET.clone_into(&mut world.path);
}

/// The bucket the mixed fixture holds, and its file of no kind kessel reads.
const MIXED_BUCKET: &str = "/resources/systemgenerated/buckets/596.bkt";
const MIXED_UNREAD: u64 = 0x02be_38df_d718_c3f6;

/// The read events of the last load, each with its data.
fn read_events(world: &World) -> Vec<Value> {
    sent(world)
        .into_iter()
        .filter(|(ty, _)| *ty == ty::READ)
        .map(|(_, data)| data)
        .collect()
}

/// The read events of the last load that name the entry filed under `key`.
fn read_events_of(world: &World, key: u64) -> Vec<Value> {
    read_events(world)
        .into_iter()
        .filter(|e| e["key"] == json!(key.cast_signed()))
        .collect()
}

#[then(
    "the producer sent one build event, holding the spice_build row and the archive's spice_archive row, and one read event for version.txt and one for the bucket file"
)]
fn a_build_event_and_read_events(world: &mut World) {
    let sent = sent(world);
    let builds: Vec<&Value> = sent
        .iter()
        .filter(|(ty, _)| *ty == ty::BUILD)
        .map(|(_, data)| data)
        .collect();
    assert_eq!(builds.len(), 1, "{sent:?}");
    assert_eq!(builds[0]["spice_build"]["build"], json!(the_build(world)));
    let archives = builds[0]["spice_archive"].as_array().unwrap();
    assert_eq!(archives.len(), 1);
    assert_eq!(archives[0]["archive"], json!(GLOBAL));
    let reads = read_events(world);
    assert_eq!(reads.len(), 2, "{reads:?}");
    for (path, kind) in [(VERSION, "version_txt"), (MIXED_BUCKET, "object")] {
        let of = read_events_of(world, kessel_proc::lookup3(path));
        assert_eq!(of.len(), 1, "{path}: {reads:?}");
        assert_eq!(of[0]["kind"], json!(kind));
    }
}

#[then("no event for the file of no kind kessel reads")]
fn no_event_for_the_unread_file(world: &mut World) {
    let unread = MIXED_UNREAD.cast_signed().to_string();
    let named: Vec<(u16, Value)> = sent(world)
        .into_iter()
        .filter(|(_, data)| data.to_string().contains(&unread))
        .collect();
    assert_eq!(named, Vec::new());
}

// FR-KESSEL-029: units and kinds.

/// Bucket 627 holds 686 objects (the bucket survey of 2026-12-04: 715,742 objects in all 997
/// live buckets, each cut from its header to its payload's end).
const BUCKET_627_OBJECTS: usize = 686;
/// The objects the front of bucket 0 in the fixtures holds.
const BUCKET_0_OBJECTS: usize = 7;

#[given("a bucket file the build holds")]
#[given("an archive file whose bytes start with PBUK")]
fn a_bucket(world: &mut World) {
    world.path = bucket_path(627);
    assert!(
        entry(&world.install, &world.path)
            .bytes()
            .starts_with(b"PBUK")
    );
}

#[then(
    "each object in it is a spice_unit of kind object placed by spice_unit_in at its byte offset in that file"
)]
fn objects_placed(world: &mut World) {
    let file = entry(&world.install, &world.path).bytes();
    let units = placed(world, &world.path);
    assert_eq!(units.len(), BUCKET_627_OBJECTS);
    for (position, unit, kind, size) in units {
        assert_eq!(kind, "object");
        let bytes = store(world).get(&unit).unwrap();
        let at = usize::try_from(position).unwrap();
        assert_eq!(&file[at..at + bytes.len()], bytes.as_slice());
        assert_eq!(size, i64::try_from(bytes.len()).unwrap());
        assert_whole(&bytes);
    }
}

#[then("it is cut into units of kind object")]
fn cut_into_objects(world: &mut World) {
    let units = placed(world, &world.path);
    assert!(units.len() > 1);
    assert!(units.iter().all(|u| u.2 == "object"));
}

#[then("spice_unit_in places its one unit at position 0")]
fn at_position_0(world: &mut World) {
    let units = placed(world, &world.path);
    assert_eq!(units.len(), 1);
    assert_eq!(units[0].0, 0);
}

#[then("spice_unit holds its unit once, with kind stb and the unit's size")]
fn kind_and_size(world: &mut World) {
    let bytes = entry(&world.install, &world.path).bytes();
    let got = rows(
        world,
        &format!(
            "SELECT kind, size FROM spice_unit WHERE content = '{}'",
            sha256(&bytes)
        ),
    );
    assert_eq!(got, [[json!("stb"), json!(bytes.len())]]);
}

#[given("a unit event of a kind no flow decodes")]
fn a_register_unit(world: &mut World) {
    small_install(world, &[]);
    // buckets.info is a register: it gives rows and no tree.
    "/resources/systemgenerated/buckets.info".clone_into(&mut world.path);
}

#[then("its spice_unit row holds its size and no tree")]
fn size_and_no_tree(world: &mut World) {
    let bytes = entry(&world.install, &world.path).bytes();
    let got = rows(
        world,
        &format!(
            "SELECT kind, size, tree FROM spice_unit WHERE content = '{}'",
            sha256(&bytes)
        ),
    );
    assert_eq!(
        got,
        [[json!("buckets_info"), json!(bytes.len()), Value::Null]]
    );
}

/// The unit placed in the scenario's bucket whose name is `name`, with its position.
fn named(world: &World, name: &str) -> (i64, Vec<u8>) {
    placed(world, &world.path)
        .into_iter()
        .map(|(position, unit, ..)| (position, store(world).get(&unit).unwrap()))
        .find(|(_, bytes)| name_of(bytes) == name.as_bytes())
        .unwrap_or_else(|| panic!("no unit named {name} in {}", world.path))
}

fn name_of(unit: &[u8]) -> &[u8] {
    let end = unit[42..].iter().position(|&b| b == 0).unwrap() + 42;
    &unit[42..end]
}

fn header_u16(unit: &[u8], at: usize) -> usize {
    usize::from(u16::from_le_bytes([unit[at], unit[at + 1]]))
}

/// A unit holds its whole object: from its header to its payload's end, which is the zstd
/// frame's end (one frame, nothing after it) or hdr[36] + length - 8.
fn assert_whole(unit: &[u8]) {
    let payload = header_u16(unit, 10) - 8;
    match unit[8] {
        0x0F => {
            let frame = &unit[payload..];
            let size = zstd::zstd_safe::find_frame_compressed_size(frame).unwrap();
            assert_eq!(size, frame.len(), "bytes after the frame");
            zstd::decode_all(frame).unwrap();
        }
        0x0E => {
            let length = usize::try_from(u32_at(unit, 32)).unwrap();
            assert_eq!(unit.len(), header_u16(unit, 36) + length - 8);
        }
        flag => panic!("payload flag {flag:#04x}"),
    }
}

fn object_in(world: &mut World, n: u32, name: &str) {
    world.path = bucket_path(n);
    name.clone_into(&mut world.object);
}

#[given("a bucket object whose FQN's NUL is followed by '00 00' before its payload")]
fn nul_then_00_00(world: &mut World) {
    object_in(world, 0, "ipp.class.tro.bis.rdps1.t5x1.head");
}

#[given(
    "a bucket object whose FQN is followed by its GUID in decimal, such as '16140962172503595855', before its payload"
)]
fn decimal_guid(world: &mut World) {
    object_in(
        world,
        5,
        "qst.test.location.dromund_kaas.bronze.jungle_raid",
    );
}

#[given("a bucket object with a description string between its FQN's NUL and its payload")]
fn described(world: &mut World) {
    object_in(world, 21, "class.pc.sith_warrior");
}

#[then("the object's unit holds its whole payload")]
fn whole_payload(world: &mut World) {
    let (_, unit) = named(world, &world.object);
    let nul = 42 + world.object.len();
    let between = &unit[nul + 1..header_u16(&unit, 10) - 8];
    match world.object.as_str() {
        "ipp.class.tro.bis.rdps1.t5x1.head" => assert_eq!(&unit[nul + 1..nul + 3], [0, 0]),
        "qst.test.location.dromund_kaas.bronze.jungle_raid" => {
            let (zero, digits) = between.split_last().unwrap();
            assert_eq!(*zero, 0);
            let guid: u64 = std::str::from_utf8(digits).unwrap().parse().unwrap();
            assert_eq!(guid, u64_at(&unit, 0));
        }
        _ => {
            assert!(between.len() > 1);
            assert!(!between[..between.len() - 1].iter().all(u8::is_ascii_digit));
        }
    }
    assert_whole(&unit);
}

#[given("a bucket in which the footer chain lands inside an object's preamble")]
fn chain_lands_inside(world: &mut World) {
    // The chain's footer sizes land 16 bytes into this object's header (the bucket survey).
    object_in(
        world,
        105,
        "schem.potion.adrenal.biochem_artifact_tank_grade11_reuse",
    );
}

#[then("that object's unit starts at its true start and holds its whole FQN")]
fn true_start(world: &mut World) {
    let (position, unit) = named(world, &world.object);
    assert_eq!(position, 924);
    assert_whole(&unit);
}

#[given("a bucket in which the footer chain jumps past an object")]
fn chain_jumps_past(world: &mut World) {
    object_in(world, 495, "npp.companion.trooper.tanno_vik_balmorra");
}

#[then("that object is cut as a unit")]
fn cut_as_a_unit(world: &mut World) {
    let (position, unit) = named(world, &world.object);
    assert_eq!(position, 596);
    assert_whole(&unit);
}

#[given("a bucket holding pcsSliderDataTablePrototype and the object that follows it")]
fn after_a_large_object(world: &mut World) {
    object_in(world, 90, "plc.codex.organizations.ilum.deep_miners");
}

#[then("the object that follows it is cut as a unit with its whole FQN")]
fn follows_cut_whole(world: &mut World) {
    let (large, _) = named(world, "pcsSliderDataTablePrototype");
    let (position, unit) = named(world, &world.object);
    assert!(position > large);
    assert_eq!(position, 41_924);
    assert_whole(&unit);
}

#[given("an uncompressed bucket object that carries class ids")]
fn stored_with_classes(world: &mut World) {
    object_in(
        world,
        528,
        "npc.location.open_worlds.class.jedi_knight.chapter_2.descent.leeha_narezz",
    );
}

#[then("the object's unit ends at hdr[36] + length - 8 from its header start")]
fn ends_at_its_true_end(world: &mut World) {
    let (_, unit) = named(world, &world.object);
    assert_eq!(unit[8], 0x0E);
    assert!(header_u16(&unit, 28) > 0, "no class ids");
    let length = usize::try_from(u32_at(&unit, 32)).unwrap();
    assert_eq!(unit.len(), header_u16(&unit, 36) + length - 8);
    assert_eq!(unit.len(), header_u16(&unit, 30) + length);
}

/// A stored object's header: payload flag 0x0E, its payload right after its name's NUL, and
/// `length` payload bytes; the header's offsets count from 8 bytes before it.
fn stored_header(name: &str, length: usize) -> Vec<u8> {
    let mut header = vec![0; 42];
    header[8] = 0x0E;
    let payload = u16::try_from(42 + name.len() + 1 + 8).unwrap();
    header[10..12].copy_from_slice(&payload.to_le_bytes());
    header[32..36].copy_from_slice(&u32::try_from(length).unwrap().to_le_bytes());
    header[36..38].copy_from_slice(&payload.to_le_bytes());
    header[40..42].copy_from_slice(&[0x01, 0x02]);
    header
}

/// Where the text sits in the synthetic bucket of the printable-text scenario: after the bucket's
/// 44 bytes of headers, its object's header and name (20 bytes with its NUL), 8 payload bytes
/// and the inner header.
const TEXT_AT: usize = 44 + 42 + 20 + 8 + 42;

/// A bucket file holding the one object `object`, its footer chain giving the object's size.
fn bucket_of(object: &[u8]) -> Vec<u8> {
    let mut object = object.to_vec();
    object.resize(object.len().next_multiple_of(8), 0);
    let mut bytes = b"PBUK\x02\0\0\0\x0c\0\0\0DBLB\x02\0\0\0\0\0\0\0\0\0\0\0".to_vec();
    bytes.extend_from_slice(b"DBLB\x02\0\0\0");
    bytes.extend_from_slice(&u32::try_from(object.len() + 8).unwrap().to_le_bytes());
    bytes.extend_from_slice(&[0; 4]);
    bytes.extend_from_slice(&object);
    bytes.extend_from_slice(&[0; 8]);
    bytes
}

/// A copy of the live fixtures with an archive of its own holding `bucket` as the bucket file
/// at the scenario's path.
fn with_bucket(world: &mut World, n: u32, archive: &str, bucket: &[u8]) {
    world.path = bucket_path(n);
    let e = Entry::zstd(kessel_proc::lookup3(&world.path), 3, bucket);
    install(world, &[], &[(archive, vec![e])], false);
}

#[given(
    "a synthetic stored bucket whose uncompressed payload holds printable text that does not start with a letter or digit, because no stored payload in the live install holds such text"
)]
fn text_in_a_payload(world: &mut World) {
    // One stored object, syn.text_in_payload, whose payload holds what a marker scan takes for
    // an object: a header ending 01 02, then the text '.chr.darth_kallig'.
    let text = ".chr.darth_kallig";
    let mut inner = stored_header(text, 8);
    inner.extend_from_slice(text.as_bytes());
    inner.push(0);
    inner.extend_from_slice(&[0xAA; 8]);
    let mut object = stored_header("syn.text_in_payload", 8 + inner.len());
    object.extend_from_slice(b"syn.text_in_payload\0");
    object.extend_from_slice(&[0x11; 8]);
    object.extend_from_slice(&inner);
    let bytes = bucket_of(&object);
    assert_eq!(&bytes[TEXT_AT..TEXT_AT + text.len()], text.as_bytes());
    with_bucket(world, 998, "swtor_main_text_1.tor", &bytes);
}

#[then("no unit is cut from that text")]
fn no_unit_from_text(world: &mut World) {
    // 998.bkt's spice_unit_in rows hold one unit, syn.text_in_payload's, and the producer sent
    // one read event for 998.bkt. read_header fails on syn.text_in_payload, which is kept with
    // its failed spice_decode row and an empty tree.
    let units = placements_of(world, &world.path);
    assert_eq!(units.len(), 1);
    assert_eq!(units[0].0, 44);
    assert!(
        units
            .iter()
            .all(|u| u.0 != i64::try_from(TEXT_AT - 42).unwrap())
    );
    let unit = store(world).get(&units[0].1).unwrap();
    assert_eq!(name_of(&unit), b"syn.text_in_payload");
    assert_whole(&unit);
    assert_eq!(
        read_events_of(world, kessel_proc::lookup3(&world.path)).len(),
        1
    );
    failed_unit(world, &units[0].1, "read_header");
}

/// Asserts the unit `content` was kept as a unit whose reader `reader` failed: its `spice_unit`
/// row's tree is the empty text, and its one `spice_decode` row names `reader`, failed.
fn failed_unit(world: &World, content: &str, reader: &str) {
    let unit = rows(
        world,
        &format!("SELECT tree FROM spice_unit WHERE content = '{content}'"),
    );
    assert_eq!(unit, [[json!("")]]);
    let decoded = rows(
        world,
        &format!(
            "SELECT decoder, status, values_read FROM spice_decode WHERE content = '{content}'"
        ),
    );
    assert_eq!(decoded, [[json!(reader), json!("failed"), json!(0)]]);
}

#[given("an archive file whose bytes start with PROT")]
fn a_prot_file(world: &mut World) {
    world.path = node(CONVERSATION_GUID);
}

#[then("it is one unit of kind node")]
fn one_node(world: &mut World) {
    assert_eq!(one_unit_kind(world, &world.path), "node");
}

#[given("an archive file whose bytes start with PINF")]
fn a_pinf_file(world: &mut World) {
    "/resources/systemgenerated/prototypes.info".clone_into(&mut world.path);
}

#[then("it is one unit of kind prototypes_info")]
fn one_pinf(world: &mut World) {
    assert_eq!(one_unit_kind(world, &world.path), "prototypes_info");
}

#[given("an archive file whose bytes start with PBCK")]
fn a_pbck_file(world: &mut World) {
    "/resources/systemgenerated/buckets.info".clone_into(&mut world.path);
}

#[then("it is one unit of kind buckets_info")]
fn one_pbck(world: &mut World) {
    assert_eq!(one_unit_kind(world, &world.path), "buckets_info");
}

#[given("the archive entry whose key is the lookup3 of /resources/systemgenerated/client.gom")]
fn client_gom(world: &mut World) {
    "/resources/systemgenerated/client.gom".clone_into(&mut world.path);
}

#[then("it is one unit of kind client_gom")]
fn one_client_gom(world: &mut World) {
    assert_eq!(one_unit_kind(world, &world.path), "client_gom");
}

#[given("the archive entry whose key is the lookup3 of /resources/version.txt")]
fn version_txt(world: &mut World) {
    VERSION.clone_into(&mut world.path);
}

#[then("it is one unit of kind version_txt")]
fn one_version_txt(world: &mut World) {
    assert_eq!(one_unit_kind(world, &world.path), "version_txt");
}

#[given(
    "a table name that the live /resources/gamedata/str/stb.manifest lists and the build holds"
)]
fn a_listed_table(world: &mut World) {
    let manifest = entry(&world.install, "/resources/gamedata/str/stb.manifest").bytes();
    let manifest = String::from_utf8(manifest).unwrap();
    assert!(manifest.contains("<file val=\"str.abl.player.mount\"/>"));
    "str.abl.player.mount".clone_into(&mut world.object);
}

#[when(
    "the producer reads the entry whose key is the lookup3 of /resources/en-us/str/<the name after str., dots as slashes>.stb"
)]
fn reads_the_listed_table(world: &mut World) {
    let rest = world.object.strip_prefix("str.").unwrap().replace('.', "/");
    world.path = format!("/resources/en-us/str/{rest}.stb");
    assert_eq!(world.path, MOUNT);
    load(world);
}

#[then("it is one unit of kind stb")]
fn one_stb(world: &mut World) {
    assert_eq!(one_unit_kind(world, &world.path), "stb");
}

/// The guid of the conversation whose dialogue table the fixtures hold, and of the one whose
/// table the build lacks.
const CONVERSATION_GUID: &str = "16140974763136757707";
const NO_DIALOGUE_GUID: &str = "16141005784235985217";

#[given(
    "a conversation's FQN and the dialogue table path derived from it for a locale the build ships"
)]
fn a_conversation(world: &mut World) {
    let prot = entry(&world.install, &node(CONVERSATION_GUID)).bytes();
    assert!(prot.starts_with(b"PROT"));
    assert_eq!(&prot[20..20 + CONVERSATION.len()], CONVERSATION.as_bytes());
    CONVERSATION.clone_into(&mut world.object);
}

#[when("the producer reads the entry whose key is that path's lookup3")]
fn reads_the_dialogue_table(world: &mut World) {
    world.path = dialogue("en-us", &world.object);
    load(world);
}

#[then(
    "the producer sent no read event for that file, and spice holds no spice_file row and no unit for it"
)]
fn the_unread_file(world: &mut World) {
    assert_eq!(read_events_of(world, MIXED_UNREAD), Vec::<Value>::new());
    let (_, _, entries) = read_archive(&world.install.join(GLOBAL));
    let unread = entries.iter().find(|e| e.key == MIXED_UNREAD).unwrap();
    let content = sha256(&unread.bytes());
    let k = MIXED_UNREAD.cast_signed();
    let held = rows(
        world,
        &format!(
            "SELECT 'file' FROM spice_file WHERE key = {k} UNION ALL \
             SELECT 'unit' FROM spice_unit WHERE content = '{content}' UNION ALL \
             SELECT 'placed' FROM spice_unit_in WHERE unit = '{content}' OR file = '{content}'"
        ),
    );
    assert_eq!(held, Vec::<Vec<Value>>::new());
    // The load read the fixture's other files.
    assert!(file_content(world, MIXED_BUCKET).is_string());
}

#[given("a build that ships en-us and fr-fr string archives")]
fn en_us_and_fr_fr(world: &mut World) {
    // An fr-fr archive holding a table under the fr-fr dialogue path of the conversation.
    let bytes = entry(&fixtures("live"), MOUNT).bytes();
    let fr = Entry::zstd(
        kessel_proc::lookup3(&dialogue("fr-fr", CONVERSATION)),
        2,
        &bytes,
    );
    install(world, &[], &[("swtor_fr-fr_global_1.tor", vec![fr])], false);
}

#[then("it derives one path for en-us and one for fr-fr")]
fn derives_both(world: &mut World) {
    for locale in ["en-us", "fr-fr"] {
        assert!(file_content(world, &dialogue(locale, CONVERSATION)).is_string());
    }
    let paths: Vec<Value> = read_events(world)
        .into_iter()
        .map(|e| e["path"].clone())
        .collect();
    assert!(
        !paths
            .iter()
            .any(|p| p.as_str().is_some_and(|p| p.contains("de-de")))
    );
}

#[given("a conversation whose derived dialogue path for a shipped locale is not in the build")]
fn no_dialogue_table(world: &mut World) {
    let prot = entry(&world.install, &node(NO_DIALOGUE_GUID)).bytes();
    assert_eq!(&prot[20..20 + NO_DIALOGUE.len()], NO_DIALOGUE.as_bytes());
    world.path = dialogue("en-us", NO_DIALOGUE);
}

#[then("no finding is recorded for that path")]
fn no_finding(world: &mut World) {
    let k = key(&world.path);
    assert!(rows(world, &format!("SELECT 1 FROM spice_file WHERE key = {k}")).is_empty());
    assert!(rows(world, "SELECT 1 FROM spice_check").is_empty());
    let events = rows(world, "SELECT data FROM _events");
    let path = world.path.clone();
    assert!(
        events
            .iter()
            .all(|r| !r[0].as_str().unwrap().contains(&path))
    );
}

#[then("en-us is a shipped locale")]
fn en_us_ships(world: &mut World) {
    // The PTS manifest's tables are told for en-us, the locale its swtor_test_en-us_* archives
    // ship.
    assert!(file_content(world, MOUNT).is_string());
    assert_eq!(one_unit_kind(world, MOUNT), "stb");
}

#[given("a str.test. name that the live stb.manifest lists and whose table the build lacks")]
fn a_listed_test_table(world: &mut World) {
    let manifest = entry(&world.install, "/resources/gamedata/str/stb.manifest").bytes();
    assert!(
        String::from_utf8(manifest)
            .unwrap()
            .contains("<file val=\"str.test.ach\"/>")
    );
    "/resources/en-us/str/test/ach.stb".clone_into(&mut world.path);
}

#[then("no row and no finding is recorded for that name")]
fn no_row_and_no_finding(world: &mut World) {
    no_finding(world);
}

#[given("a build spice holds and a new build whose .node file is unchanged")]
fn a_new_build_same_node(world: &mut World) {
    load(world);
    install(world, &[], &[], true);
    world.path = node(CONVERSATION_GUID);
}

#[then("the producer derives that conversation's dialogue table paths from its PROT header's FQN")]
fn derived_from_unchanged(world: &mut World) {
    // The .node is unchanged and spice holds it; its dialogue table is still told a string table
    // and read in the new build.
    assert!(file_content(world, &world.path).is_string());
    let table = dialogue("en-us", CONVERSATION);
    let reads = read_events_of(world, kessel_proc::lookup3(&table));
    assert_eq!(reads.len(), 1, "{reads:?}");
    assert_eq!(reads[0]["kind"], json!("stb"));
    assert!(file_content(world, &table).is_string());
}

// FR-KESSEL-030: read events and the delta.

#[given("a build spice holds")]
fn a_build_spice_holds(world: &mut World) {
    world.install = fixtures("live");
    load(world);
}

#[given("a new build with a file whose key, crc32 and sha256 match a file of that build")]
fn an_unchanged_file(world: &mut World) {
    install(world, &[], &[], true);
    ABL.clone_into(&mut world.path);
    // Spice's rows are written once, so a read step that cut and decoded the file again would add
    // nothing a scenario could see. Its unit's own row is taken out, its placement kept: a read
    // step that wrote more than the file's spice_file row would write that row again.
    let content = file_content(world, ABL);
    let unit = rows(
        world,
        &format!(
            "SELECT unit FROM spice_unit_in WHERE file = '{}'",
            content.as_str().unwrap()
        ),
    );
    assert_eq!(unit.len(), 1);
    unit[0][0].as_str().unwrap().clone_into(&mut world.content);
    db(world)
        .execute(
            "DELETE FROM spice_unit WHERE content = ?1",
            [&world.content],
        )
        .unwrap();
}

#[then("that file adds its spice_file row and nothing else")]
fn only_its_row(world: &mut World) {
    let content = file_content(world, &world.path);
    assert!(content.is_string());
    let unit = rows(
        world,
        &format!(
            "SELECT count(*) FROM spice_unit WHERE content = '{}'",
            world.content
        ),
    );
    assert_eq!(
        unit,
        [[json!(0)]],
        "the read step wrote the file's unit again"
    );
    let builds = rows(
        world,
        &format!(
            "SELECT count(DISTINCT build) FROM spice_file WHERE key = {}",
            key(ABL)
        ),
    );
    assert_eq!(builds, [[json!(2)]]);
}

/// abl.stb's entry with the same key and crc32 and other bytes: the cut table with byte 94, the
/// 'T' that starts entry 1's text ("Teleports you out of your current flashpoint."), made 'U'.
fn changed_abl() -> (Entry, Vec<u8>) {
    let old = entry(&fixtures("live"), ABL);
    let mut bytes = old.bytes();
    assert_eq!(bytes[94], b'T');
    bytes[94] = b'U';
    (Entry::zstd(old.key, old.crc32, &bytes), bytes)
}

#[given(
    "a new build with a file whose key and crc32 match a file of that build and whose sha256 differs"
)]
fn a_changed_file(world: &mut World) {
    let (changed, bytes) = changed_abl();
    install(world, &[changed], &[], true);
    ABL.clone_into(&mut world.path);
    world.unit = bytes;
}

#[then("the producer cuts that file into its units")]
fn cuts_the_changed_file(world: &mut World) {
    let units = placed(world, &world.path);
    assert_eq!(units.len(), 1);
    assert_eq!(units[0].1, sha256(&world.unit));
}

#[given("a changed file holding a unit whose bytes the byte store lacks")]
fn a_changed_file_with_a_new_unit(world: &mut World) {
    world.install = fixtures("live");
    load(world);
    let (changed, bytes) = changed_abl();
    assert!(store(world).get(&sha256(&bytes)).is_err());
    install(world, &[changed], &[], true);
    ABL.clone_into(&mut world.path);
    world.unit = bytes;
}

#[then("the byte store holds that unit's bytes under its content hash")]
fn bytes_written(world: &mut World) {
    assert_eq!(store(world).get(&sha256(&world.unit)).unwrap(), world.unit);
}

#[given("a fixture assets directory cut from the live install holding one bucket file")]
fn one_bucket(world: &mut World) {
    small_install(world, &[0]);
    world.path = bucket_path(0);
}

#[given(
    "kessel has loaded a fixture assets directory cut from the live install holding one bucket file"
)]
fn one_bucket_loaded(world: &mut World) {
    one_bucket(world);
    load(world);
}

#[when("kessel's agent loads the same bucket changed in one object")]
fn loads_the_bucket_changed(world: &mut World) {
    // The bucket with its third object's first byte, the low byte of its GUID, changed, in a build
    // of its own.
    let old = entry(&world.install, &world.path);
    let mut bytes = old.bytes();
    let objects = kessel_decode::objects(&bytes).unwrap();
    let changed = objects[2].clone();
    bytes[changed.start] ^= 0xFF;
    assert_eq!(kessel_decode::objects(&bytes).unwrap(), objects);
    world.unit = bytes[changed].to_vec();
    // Every object's decode run is taken out: a read step that decoded an object spice holds
    // would record its run again.
    world.before = Some(units_of(world, &world.path));
    db(world).execute("DELETE FROM spice_decode", []).unwrap();
    let source = world.install.clone();
    copy_of(
        world,
        &source,
        &[Entry::zstd(old.key, old.crc32, &bytes)],
        &[],
        true,
    );
    load(world);
}

/// The `spice_unit` rows of the units placed in the file at `path`, in its latest build.
fn units_of(world: &World, path: &str) -> Vec<Value> {
    let file = file_content(world, path);
    rows(
        world,
        &format!(
            "SELECT json_array(u.content, u.kind, u.size, u.tree) FROM spice_unit_in i \
             JOIN spice_unit u ON u.content = i.unit WHERE i.file = '{}' ORDER BY i.position",
            file.as_str().unwrap()
        ),
    )
    .into_iter()
    .map(|r| serde_json::from_str(r[0].as_str().unwrap()).unwrap())
    .collect()
}

#[then(
    "only the changed object is decoded; the bucket's other objects keep their spice_unit rows as they were"
)]
fn only_the_changed_object_decoded(world: &mut World) {
    let changed = sha256(&world.unit);
    let decoded = rows(world, "SELECT DISTINCT content FROM spice_decode");
    assert_eq!(decoded, [[json!(changed)]]);
    let before = world.before.clone().unwrap();
    let after = units_of(world, &world.path);
    assert_eq!(after.len(), before.len());
    let changed_at: Vec<usize> = (0..after.len())
        .filter(|&i| after[i] != before[i])
        .collect();
    assert_eq!(changed_at, [2]);
    assert_eq!(after[2][0], json!(changed));
}

#[when("kessel's agent loads the fixture")]
fn loads_the_fixture(world: &mut World) {
    load(world);
}

#[then(
    "spice holds one spice_unit_in row for every unit the bucket places, written by the bucket's read step"
)]
fn a_row_per_placement(world: &mut World) {
    let bytes = entry(&world.install, &world.path).bytes();
    let file = sha256(&bytes);
    let want: Vec<Vec<Value>> = kessel_decode::objects(&bytes)
        .unwrap()
        .into_iter()
        .map(|r| vec![json!(r.start), json!(sha256(&bytes[r]))])
        .collect();
    let held = rows(
        world,
        &format!(
            "SELECT position, unit FROM spice_unit_in WHERE file = '{file}' ORDER BY position"
        ),
    );
    assert_eq!(held.len(), BUCKET_0_OBJECTS);
    assert_eq!(held, want);
    the_bucket_s_read_step_ran(world);
}

/// Asserts the bucket's read event is the one event of the load that names the bucket, and
/// that its one step ran: the events whose source it is are its 1, as the queue took it, and its
/// 2, which ended its flow, with no event sent on.
fn the_bucket_s_read_step_ran(world: &World) {
    let k = key(&world.path);
    let named: Vec<(String, u16, Value)> = sent_with_ids(world)
        .into_iter()
        .filter(|(_, _, data)| data["key"] == json!(k))
        .collect();
    assert_eq!(named.len(), 1, "{named:?}");
    let (id, ty, _) = &named[0];
    assert_eq!(*ty, ty::READ);
    let steps = rows(
        world,
        &format!("SELECT ty, status FROM _events WHERE source = '{id}' ORDER BY status"),
    );
    let read = json!(ty::READ);
    assert_eq!(steps, [[read.clone(), json!(1)], [read, json!(2)]]);
}

#[then(
    "the producer sent exactly one read event for the bucket, naming the build, the archive, the entry's key and crc32, and the kind object"
)]
fn one_read_event(world: &mut World) {
    let e = entry(&world.install, &world.path);
    let reads = read_events_of(world, e.key);
    assert_eq!(reads.len(), 1, "{reads:?}");
    assert_eq!(reads[0]["build"], json!(the_build(world)));
    assert_eq!(reads[0]["archive"], json!(GLOBAL));
    assert_eq!(reads[0]["key"], json!(e.key.cast_signed()));
    assert_eq!(reads[0]["crc32"], json!(e.crc32));
    assert_eq!(reads[0]["kind"], json!("object"));
}

#[then("the bucket's read event holds none of the bucket's bytes")]
fn no_bytes(world: &mut World) {
    let reads = read_events_of(world, kessel_proc::lookup3(&world.path));
    assert_eq!(reads.len(), 1);
    let fields = reads[0].as_object().unwrap();
    let mut names: Vec<&str> = fields.keys().map(String::as_str).collect();
    names.sort_unstable();
    assert_eq!(names, ["archive", "build", "crc32", "key", "kind"]);
    assert!(fields.values().all(|v| !v.is_array() && !v.is_object()));
    assert!(reads[0].to_string().len() < 200);
}

#[given("an empty spice and a fixture assets directory cut from the live install")]
fn an_empty_spice(world: &mut World) {
    assert!(world.spice.is_none());
    small_install(world, &[0]);
}

#[then("every file of a kind kessel reads is cut, and every unit holds its tree")]
fn everything_decoded(world: &mut World) {
    // Each read event's file has its spice_file row with its content, and its units placed.
    let reads = read_events(world);
    assert!(reads.len() > 5, "{reads:?}");
    let build = the_build(world);
    for read in &reads {
        let file = rows(
            world,
            &format!(
                "SELECT content FROM spice_file WHERE build = '{build}' AND archive = '{}' \
                 AND key = {}",
                read["archive"].as_str().unwrap(),
                read["key"]
            ),
        );
        let content = file[0][0].as_str().unwrap();
        let placed = rows(
            world,
            &format!("SELECT count(*) FROM spice_unit_in WHERE file = '{content}'"),
        );
        assert!(placed[0][0].as_i64().unwrap() > 0, "{read}");
    }
    let files = rows(world, "SELECT count(*) FROM spice_file");
    assert_eq!(files, [[json!(reads.len())]]);
    // Every object and conversation holds its tree; every unit of the build has its row.
    let units = rows(
        world,
        "SELECT u.kind, u.tree FROM spice_unit_in i LEFT JOIN spice_unit u ON u.content = i.unit",
    );
    for unit in &units {
        assert!(unit[0].is_string(), "a placed unit with no row");
        if unit[0] == json!("object") || unit[0] == json!("node") {
            assert_eq!(unit[1].as_str().map(str::len), Some(64), "{unit:?}");
        }
    }
    assert!(units.iter().any(|u| u[0] == json!("node")));
}

#[given(
    "a fixture assets directory cut from the live install holding the en-us string table str.gui.quest"
)]
fn the_quest_fixture(world: &mut World) {
    world.install = fixtures("quest");
    "/resources/en-us/str/gui/quest.stb".clone_into(&mut world.path);
}

#[then("the table's read event carries its path, /resources/en-us/str/gui/quest.stb")]
fn carries_its_path(world: &mut World) {
    let reads = read_events_of(world, kessel_proc::lookup3(&world.path));
    assert_eq!(reads.len(), 1, "{reads:?}");
    assert_eq!(reads[0]["kind"], json!("stb"));
    assert_eq!(
        reads[0]["path"],
        json!("/resources/en-us/str/gui/quest.stb")
    );
}

#[then(
    "the bucket's spice_file row, its spice_unit_in rows, its new units and their trees are written in one transaction by its read step"
)]
fn written_whole(world: &mut World) {
    // Everything the bucket's read step writes is there: its spice_file row, its placements,
    // its units and each one's tree; its read event's one step wrote them, and kessel-spice writes
    // a step's rows in one transaction.
    let bytes = entry(&world.install, &world.path).bytes();
    let file = sha256(&bytes);
    assert_eq!(file_content(world, &world.path), json!(file));
    let units = units_of(world, &world.path);
    assert_eq!(units.len(), BUCKET_0_OBJECTS);
    for unit in &units {
        let tree = unit[3].as_str().unwrap();
        assert_eq!(tree.len(), 64, "{unit}");
        let nodes = rows(
            world,
            &format!("SELECT count(*) FROM spice_node WHERE tree = '{tree}'"),
        );
        assert!(nodes[0][0].as_i64().unwrap() > 0);
    }
    the_bucket_s_read_step_ran(world);
}

#[given("the kessel app crate")]
fn the_crate(world: &mut World) {
    small_install(world, &[0]);
}

#[when("its public items are listed")]
fn public_items(world: &mut World) {
    load(world);
}

#[then("the event type numbers the producer sends are among them as constants")]
fn tys_are_public(world: &mut World) {
    let public = [ty::BUILD, ty::READ, ty::CHECK];
    let sent: std::collections::BTreeSet<u16> = sent(world).into_iter().map(|e| e.0).collect();
    assert_eq!(sent.into_iter().collect::<Vec<_>>(), [ty::BUILD, ty::READ]);
    assert_eq!(public, [1, 2, 5]);
}

// FR-KESSEL-048: a rev 6 kind kept.

#[given("a file the rev 6 rules tell as a kind")]
fn a_rev6_file(world: &mut World) {
    // A string table the manifest lists, its bytes an XML start: rev 6 tells it by its path.
    let table = entry(&fixtures("live"), MOUNT);
    install(
        world,
        &[Entry::zstd(table.key, table.crc32, b"<stb/>")],
        &[],
        false,
    );
    MOUNT.clone_into(&mut world.path);
}

#[then("it keeps that rev 6 kind")]
fn keeps_rev6(world: &mut World) {
    // The producer sent one read event for mount.stb, carrying kind stb, and no event of the load
    // carries a rev 7 kind. read_stb fails on mount.stb's <stb/>, which is kept as a unit of kind
    // stb with its failed spice_decode row; the file's other rows are written.
    let reads = read_events_of(world, kessel_proc::lookup3(MOUNT));
    assert_eq!(reads.len(), 1, "{reads:?}");
    assert_eq!(reads[0]["kind"], json!("stb"));
    assert_eq!(reads[0]["path"], json!(MOUNT));
    const REV7: &[&str] = &[
        "area", "room", "acb", "xml", "facefx", "scpt", "sdef", "dds", "bnk", "wem", "gr2", "jba",
        "mph", "amx", "clo",
    ];
    assert!(
        read_events(world)
            .iter()
            .all(|e| !REV7.iter().any(|k| e["kind"] == json!(k)))
    );
    let units = placements_of(world, &world.path);
    assert_eq!(units.len(), 1, "{units:?}");
    assert_eq!(units[0], (0, sha256(b"<stb/>")));
    let kind = rows(
        world,
        &format!(
            "SELECT kind FROM spice_unit WHERE content = '{}'",
            units[0].1
        ),
    );
    assert_eq!(kind, [[json!("stb")]]);
    failed_unit(world, &units[0].1, "read_stb");
}

/// The units the file at `path` places, as (position, unit), from its `spice_unit_in` rows.
fn placements_of(world: &World, path: &str) -> Vec<(i64, String)> {
    let file = file_content(world, path);
    rows(
        world,
        &format!(
            "SELECT position, unit FROM spice_unit_in WHERE file = '{}' ORDER BY position",
            file.as_str().unwrap()
        ),
    )
    .into_iter()
    .map(|r| (r[0].as_i64().unwrap(), r[1].as_str().unwrap().to_owned()))
    .collect()
}

// FR-KESSEL-028's build row, FR-KESSEL-032's failed decode and FR-KESSEL-039's read step.

#[given("a unit event of kind version_txt")]
fn a_version_event(world: &mut World) {
    // version.txt's read event, which the scenario sends with no build event before it.
    let e = entry(&world.install, VERSION);
    let data = json!({ "build": "live:1078953:20261107163121", "archive": "swtor_main_zed_1.tor",
        "key": e.key.cast_signed(), "crc32": e.crc32, "kind": "version_txt" });
    world.unit = e.bytes();
    world.events.push((ty::READ, data));
}

#[when("its flow runs")]
fn its_flow_runs(world: &mut World) {
    let events = std::mem::take(&mut world.events);
    let spice = world.spice.get_or_insert_with(Spice::new);
    spice.send(&world.install, &events);
}

#[then("no spice_build row is stored by that flow")]
fn no_build_row(world: &mut World) {
    assert_eq!(
        rows(world, "SELECT count(*) FROM spice_build"),
        [[json!(0)]]
    );
    // The flow ran: the file's row and its unit's are there.
    let content = sha256(&world.unit);
    let unit = rows(
        world,
        &format!("SELECT kind FROM spice_unit WHERE content = '{content}'"),
    );
    assert_eq!(unit, [[json!("version_txt")]]);
    let file = rows(
        world,
        &format!(
            "SELECT content FROM spice_file WHERE key = {}",
            key(VERSION)
        ),
    );
    assert_eq!(file, [[json!(content)]]);
}

#[given("synthetic object bytes whose field stream cannot be decoded")]
fn an_undecodable_object(world: &mut World) {
    // A stored object, dec.synthetic, of class 1 holding one field of tag 0x0A, which the
    // grammar does not have, alone in a synthetic bucket in an archive of its own: its header,
    // its name and one 00, then the stream.
    let stream = [0x01, 0x01, 0x05, 0x0A, 0x01];
    let fqn = b"dec.synthetic";
    let start = 42 + fqn.len() + 1 + 1;
    let mut object = vec![0; 42];
    object[8] = 0x0E;
    let h10 = u16::try_from(start + 8).unwrap().to_le_bytes();
    object[10..12].copy_from_slice(&h10);
    object[30..32].copy_from_slice(&h10);
    object[32..36].copy_from_slice(&u32::try_from(stream.len()).unwrap().to_le_bytes());
    object[36..38].copy_from_slice(&h10);
    object.extend_from_slice(fqn);
    object.extend_from_slice(&[0, 0]);
    object.extend_from_slice(&stream);
    world.unit.clone_from(&object);
    with_bucket(
        world,
        999,
        "swtor_main_undecodable_1.tor",
        &bucket_of(&object),
    );
}

#[when("the object flow stores the decode")]
fn the_object_flow_stores_the_decode(world: &mut World) {
    load(world);
}

#[then("its spice_unit and spice_object rows hold tree as the empty text")]
fn no_tree(world: &mut World) {
    let units = placements_of(world, &world.path);
    assert_eq!(units, [(44, sha256(&world.unit))]);
    let got = rows(
        world,
        &format!(
            "SELECT u.tree, o.tree, o.fqn FROM spice_unit u JOIN spice_object o \
             ON o.content = u.content WHERE u.content = '{}'",
            units[0].1
        ),
    );
    assert_eq!(got, [[json!(""), json!(""), json!("dec.synthetic")]]);
    let decoded = rows(
        world,
        &format!(
            "SELECT decoder, status FROM spice_decode WHERE content = '{}'",
            units[0].1
        ),
    );
    assert_eq!(decoded, [[json!("decode_stream"), json!("failed")]]);
}

/// What the kessel-decode reader `name` gives for the unit the scenario's byte store holds under
/// `content`, read as a unit of `kind`.
fn read(world: &World, name: &str, content: &str, kind: &str) -> Map<String, Value> {
    let bytes = store(world).get(content).unwrap();
    let input = json!({ "content": content, "kind": kind });
    let input = input.as_object().unwrap();
    let read = match name {
        "decode_stream" => kessel_decode::decode_stream(&bytes, input),
        "read_header" => kessel_decode::read_header(&bytes, input),
        _ => unreachable!("no reader {name}"),
    };
    read.unwrap()
}

#[then(
    "the bucket's read step read the bucket's bytes from its archive, at the entry's offset, and decompressed them"
)]
fn read_from_its_archive(world: &mut World) {
    // The archive's bytes at the entry's offset, past its per-file header, for its packed size,
    // decompressed: the file the read step kept, by its sha256, and cut into the units it placed.
    let archive = fs::read(world.install.join(GLOBAL)).unwrap();
    let k = kessel_proc::lookup3(&world.path);
    let table = read_archive(&world.install.join(GLOBAL)).2;
    let e = table.iter().find(|e| e.key == k).unwrap();
    let at = find_subslice(&archive, &e.packed).unwrap();
    assert_eq!(&archive[at - e.header.len()..at], e.header.as_slice());
    let bytes = zstd::decode_all(&archive[at..at + e.packed.len()]).unwrap();
    assert_eq!(file_content(world, &world.path), json!(sha256(&bytes)));
    let placed: Vec<String> = placements_of(world, &world.path)
        .into_iter()
        .map(|p| p.1)
        .collect();
    let cut: Vec<String> = kessel_decode::objects(&bytes)
        .unwrap()
        .into_iter()
        .map(|r| sha256(&bytes[r]))
        .collect();
    assert_eq!(placed, cut);
    the_bucket_s_read_step_ran(world);
}

/// Where `needle` first sits in `hay`.
fn find_subslice(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

/// The codex entry the codex fixture holds.
const CODEX: &str = "cdx.locations.tython.jedi_temple";

#[given(
    "a fixture assets directory cut from the live install holding the codex entry cdx.locations.tython.jedi_temple"
)]
fn the_codex_fixture(world: &mut World) {
    world.install = fixtures("codex");
}

/// The content of the codex entry's unit, cut from the codex fixture's bucket.
fn codex_unit(world: &World) -> String {
    let bucket = entry(&world.install, &bucket_path(248)).bytes();
    let unit = kessel_decode::objects(&bucket)
        .unwrap()
        .into_iter()
        .map(|r| bucket[r].to_vec())
        .find(|u| name_of(u) == CODEX.as_bytes())
        .unwrap();
    sha256(&unit)
}

#[then(
    "spice_object, spice_decode and, for each glommed class id, spice_object_class hold rows for that object"
)]
fn object_rows(world: &mut World) {
    world.content = codex_unit(world);
    let classes = read(world, "read_header", &world.content, "object")["spice_object_class"]
        .as_array()
        .unwrap()
        .len();
    let count = |table: &str| {
        rows(
            world,
            &format!(
                "SELECT count(*) FROM {table} WHERE content = '{}'",
                world.content
            ),
        )[0][0]
            .clone()
    };
    assert_eq!(count("spice_object"), json!(1));
    assert_eq!(count("spice_decode"), json!(1));
    assert_eq!(count("spice_object_class"), json!(classes));
    let fqn = rows(
        world,
        &format!(
            "SELECT fqn FROM spice_object WHERE content = '{}'",
            world.content
        ),
    );
    assert_eq!(fqn, [[json!(CODEX)]]);
}

#[then(
    "spice_object holds one row for cdx.locations.tython.jedi_temple, naming the tree decode_stream gives for its unit"
)]
fn the_codex_row(world: &mut World) {
    let got = rows(
        world,
        &format!("SELECT content, tree FROM spice_object WHERE fqn = '{CODEX}'"),
    );
    assert_eq!(got.len(), 1, "{got:?}");
    got[0][0].as_str().unwrap().clone_into(&mut world.content);
    // The unit is the codex entry's 321 bytes, from its header to its zstd frame's end.
    let unit = store(world).get(&world.content).unwrap();
    assert_eq!(unit.len(), 321);
    let decoded = read(world, "decode_stream", &world.content, "object");
    assert_eq!(got[0][1], decoded["tree"]);
    assert_eq!(decoded["tree"].as_str().unwrap().len(), 64);
    let unit_tree = rows(
        world,
        &format!(
            "SELECT tree FROM spice_unit WHERE content = '{}'",
            world.content
        ),
    );
    assert_eq!(unit_tree, [[decoded["tree"].clone()]]);
}

#[then("spice holds that tree's node, fact and value rows")]
fn the_codex_tree(world: &mut World) {
    let decoded = read(world, "decode_stream", &world.content, "object");
    let tree = decoded["tree"].as_str().unwrap();
    let gave = |list: &str, columns: &[&str]| {
        let mut rows: Vec<Vec<Value>> = decoded[list]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| columns.iter().map(|c| r[*c].clone()).collect())
            .collect();
        rows.sort_by_key(|r| r.iter().map(ToString::to_string).collect::<Vec<_>>());
        rows
    };
    let held = |sql: &str| {
        let mut held = rows(world, sql);
        held.sort_by_key(|r| r.iter().map(ToString::to_string).collect::<Vec<_>>());
        held
    };
    let nodes = gave("spice_node", &["tree", "node", "parent", "tag", "class_id"]);
    assert!(!nodes.is_empty());
    assert_eq!(
        held(&format!(
            "SELECT tree, node, parent, tag, class_id FROM spice_node WHERE tree = '{tree}'"
        )),
        nodes
    );
    let facts = gave(
        "spice_fact",
        &["tree", "node", "slot", "field", "value", "key", "child"],
    );
    assert!(!facts.is_empty());
    assert_eq!(
        held(&format!(
            "SELECT tree, node, slot, field, value, key, child FROM spice_fact WHERE tree = '{tree}'"
        )),
        facts
    );
    let values = gave("spice_value", &["value", "tag"]);
    assert!(!values.is_empty());
    let keys: Vec<String> = values
        .iter()
        .map(|v| format!("'{}'", v[0].as_str().unwrap()))
        .collect();
    assert_eq!(
        held(&format!(
            "SELECT value, tag FROM spice_value WHERE value IN ({})",
            keys.join(", ")
        )),
        values
    );
}

#[given("a spice holding a spice_object row for a unit")]
fn an_object_held(world: &mut World) {
    // The codex entry's unit, its spice_object row written before the load.
    the_codex_fixture(world);
    world.content = codex_unit(world);
    let spice = world.spice.get_or_insert_with(Spice::new);
    spice
        .conn()
        .execute(
            "INSERT INTO spice_object (content, fqn, kind, tree) VALUES (?1, 'first', 'abl', 'x')",
            [&world.content],
        )
        .unwrap();
    world.before = Some(object_row(world));
}

/// The scenario's unit's `spice_object` row.
fn object_row(world: &World) -> Vec<Value> {
    let got = rows(
        world,
        &format!(
            "SELECT * FROM spice_object WHERE content = '{}'",
            world.content
        ),
    );
    assert_eq!(got.len(), 1, "{got:?}");
    got[0].clone()
}

#[when("the object flow stores a row for the same unit again")]
fn stores_the_same_unit_again(world: &mut World) {
    load(world);
}

#[then("spice_object still holds the first row, unchanged")]
fn first_row_kept(world: &mut World) {
    assert_eq!(object_row(world), world.before.clone().unwrap());
    // The read step ran on the unit: its unit's row is there, with the tree it decoded.
    let unit = rows(
        world,
        &format!(
            "SELECT length(tree) FROM spice_unit WHERE content = '{}'",
            world.content
        ),
    );
    assert_eq!(unit, [[json!(64)]]);
}

// FR-KESSEL-028 and 029: archives and kinds, as rev 12 and rev 10 add them.

/// The fixture archive whose MYP header's u32 at 28 is 2 and whose table chain is 3 long, each
/// table holding two string tables stb.manifest lists.
const CHAIN: &str = "swtor_en-us_global_1.tor";

/// How many tables the chain of the archive at `path` holds.
fn chain_length(path: &Path) -> u32 {
    let b = fs::read(path).unwrap();
    let mut table = usize::try_from(u64_at(&b, 12)).unwrap();
    let mut n = 0;
    while table != 0 {
        n += 1;
        table = usize::try_from(u64_at(&b, table + 4)).unwrap();
    }
    n
}

#[given(
    "an archive of the live install whose MYP header's u32 at byte 28 is not the length of its file-table chain"
)]
fn a_long_chain(world: &mut World) {
    world.install = fixtures("chain");
    let (tables, _, _) = read_archive(&world.install.join(CHAIN));
    assert_ne!(tables, chain_length(&world.install.join(CHAIN)));
    CHAIN.clone_into(&mut world.archive);
}

#[then("spice_file holds a row for every entry of every table in that archive's chain")]
fn every_table_read(world: &mut World) {
    let (_, _, entries) = read_archive(&world.install.join(&world.archive));
    let mut want: Vec<Vec<Value>> = entries
        .iter()
        .map(|e| vec![json!(e.key.cast_signed())])
        .collect();
    want.sort_by_key(|r| r[0].as_i64());
    assert_eq!(want.len(), 6);
    let got = rows(
        world,
        &format!(
            "SELECT key FROM spice_file WHERE archive = '{}' ORDER BY key",
            world.archive
        ),
    );
    assert_eq!(got, want);
}

#[given(
    "a build that holds no /resources/gamedata/str/stb.manifest and holds a conversation whose derived dialogue table path for a shipped locale is in the build"
)]
fn no_manifest(world: &mut World) {
    let manifest = kessel_proc::lookup3("/resources/gamedata/str/stb.manifest");
    let dir = fresh_dir();
    for from in archives(&fixtures("live")) {
        let (_, _, entries) = read_archive(&from);
        if entries.iter().any(|e| e.key == manifest) {
            assert_eq!(entries.len(), 1);
            continue;
        }
        fs::copy(&from, dir.join(from.file_name().unwrap())).unwrap();
    }
    world.install.clone_from(&dir);
    world.dirs.push(dir);
    world.path = dialogue("en-us", CONVERSATION);
}

#[then("the entry at that dialogue table path is one unit of kind stb")]
fn the_dialogue_table_is_stb(world: &mut World) {
    assert_eq!(one_unit_kind(world, &world.path), "stb");
}

// FR-KESSEL-030: the check event.

/// The load lanes' settings, as the settings file gives them.
fn load_lanes() -> Vec<LaneSettings> {
    settings();
    let lanes: Vec<LaneSettings> = rannoch_core::lane_settings()
        .into_iter()
        .filter(|l| LOAD_LANES.contains(&l.name.as_str()))
        .collect();
    assert_eq!(lanes.len(), LOAD_LANES.len());
    lanes
}

/// Every event type the load lanes list, as a JSON list.
fn load_tys() -> String {
    let tys: Vec<u16> = load_lanes().iter().flat_map(|l| l.tys.clone()).collect();
    json!(tys).to_string()
}

/// The build the scenario's spice holds.
fn the_build(world: &World) -> String {
    let build = rows(world, "SELECT build FROM spice_build");
    assert_eq!(build.len(), 1, "{build:?}");
    build[0][0].as_str().unwrap().to_owned()
}

#[given("a fixture assets directory cut from the live install")]
fn a_live_cut(world: &mut World) {
    small_install(world, &[0]);
    world.check = true;
}

#[then(
    "the build's check event is sent once, after two reads of _events at least two heartbeats apart found no event of the load lanes left to do"
)]
fn check_sent_once(world: &mut World) {
    let build = the_build(world);
    let checks = rows(
        world,
        &format!(
            "SELECT rowid, json_extract(data, '$.build') FROM _events \
             WHERE ty = {} AND source IS NULL AND status = 0",
            ty::CHECK
        ),
    );
    assert_eq!(checks.len(), 1, "{checks:?}");
    assert_eq!(checks[0][1], json!(build));
    // When the check event was written, every event of the load lanes had its 2 before it: the
    // load lanes held events, and none was left to do.
    let tys = load_tys();
    let load_events = format!(
        "SELECT e.id FROM _events e WHERE e.status = 0 AND e.ty IN (SELECT value FROM json_each('{tys}'))"
    );
    let all = rows(world, &format!("SELECT count(*) FROM ({load_events})"));
    assert!(all[0][0].as_i64().unwrap() > 0);
    let done_before = rows(
        world,
        &format!(
            "SELECT count(*) FROM ({load_events}) l WHERE EXISTS (SELECT 1 FROM _events s \
             WHERE s.source = l.id AND s.status = 2 AND s.rowid < {})",
            checks[0][0]
        ),
    );
    assert_eq!(done_before, all);
    // send_check sends only on a second read, two heartbeats after the first.
    let took = world.check_took.unwrap();
    let heartbeat = load_lanes().iter().map(|l| l.heartbeat_ms).max().unwrap();
    assert!(took >= Duration::from_millis(2 * heartbeat), "{took:?}");
}

#[then("spice_check holds the build's rows")]
fn check_rows(world: &mut World) {
    let build = the_build(world);
    let held = rows(
        world,
        &format!("SELECT DISTINCT build FROM spice_check WHERE build = '{build}'"),
    );
    assert_eq!(held, [[json!(build)]]);
    let all = rows(
        world,
        &format!(
            "SELECT \"check\" FROM spice_check WHERE build = '{build}' AND subject = 'all' \
             AND \"check\" IN ('prototypes', 'buckets')"
        ),
    );
    assert_eq!(all.len(), 2, "{all:?}");
    // The check event's step ran: it has its 2.
    let ended = rows(
        world,
        &format!(
            "SELECT s.status FROM _events e JOIN _events s ON s.source = e.id \
             WHERE e.ty = {} AND e.source IS NULL AND s.status IN (2, -1)",
            ty::CHECK
        ),
    );
    assert_eq!(ended, [[json!(2)]]);
}

#[given("a load whose last read event in the load lanes has no 2 and no -1")]
fn a_load_left_to_do(world: &mut World) {
    small_install(world, &[0]);
}

#[when("the producer reads _events twice, two heartbeats apart")]
fn reads_events_twice(world: &mut World) {
    let spice = world.spice.get_or_insert_with(Spice::new);
    // The read step of the load's last read event, version.txt's (its archive's name sorts last),
    // waits at a gate until the producer has read _events, then runs.
    let gate = Arc::new(Gate::default());
    let waiting = Arc::clone(&gate);
    let (build, (sent, held)) = spice.load(
        &world.install,
        Branch::Live,
        &world.valid,
        Some(&gate),
        |sender, reads| async move {
            while !waiting.waiting.load(Ordering::SeqCst) {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
            // The 2s of the events before it are written at their lane's next heartbeats.
            tokio::time::sleep(Duration::from_millis(200)).await;
            let held = read_events_left(&reads);
            let build: String = reads
                .query_row("SELECT build FROM spice_build", [], |r| r.get(0))
                .unwrap();
            let read = kessel::send_check(&sender, &reads, &build);
            let sent = tokio::time::timeout(Duration::from_secs(1), read)
                .await
                .is_ok();
            waiting.open();
            (sent, held)
        },
    );
    // The load's last read event was the one left to do of the load's events.
    let reads = read_events(world);
    let last = reads.last().unwrap();
    assert_eq!(last["key"], json!(key(VERSION)));
    assert_eq!(held, [(ty::READ, last["key"].clone())]);
    assert_eq!(build, the_build(world));
    world.check_sent = Some(sent);
}

/// The events of the load lanes that `_events` holds with no 2 and no -1, each with its type and
/// the key it names.
fn read_events_left(reads: &Connection) -> Vec<(u16, Value)> {
    let mut statement = reads
        .prepare(&format!(
            "SELECT e.ty, json_extract(e.data, '$.key') FROM _events e WHERE e.status = 0 \
             AND e.ty IN (SELECT value FROM json_each('{}')) AND NOT EXISTS \
             (SELECT 1 FROM _events s WHERE s.source = e.id AND s.status IN (2, -1))",
            load_tys()
        ))
        .unwrap();
    statement
        .query_map([], |r| Ok((r.get(0)?, json!(r.get::<_, i64>(1)?))))
        .unwrap()
        .map(Result::unwrap)
        .collect()
}

#[then("the producer does not send the build's check event")]
fn check_not_sent(world: &mut World) {
    assert_eq!(world.check_sent, Some(false));
    let checks = rows(
        world,
        &format!("SELECT count(*) FROM _events WHERE ty = {}", ty::CHECK),
    );
    assert_eq!(checks, [[json!(0)]]);
}

// FR-KESSEL-041: the load lanes.

#[given("kessel's load lanes")]
fn the_load_lanes(world: &mut World) {
    settings();
    world.lanes.clear();
}

#[when("their configuration is read")]
fn lanes_read(world: &mut World) {
    let sections: std::collections::BTreeMap<String, Value> = rannoch_settings::section("lane");
    world.lanes = load_lanes()
        .into_iter()
        .map(|lane| {
            let section = sections[&lane.name].clone();
            (lane, section)
        })
        .collect();
}

#[then("they run with 8 MB and 20 ms, rannoch's shipped lane settings")]
fn shipped_settings(world: &mut World) {
    let shipped = LaneSettings::default();
    for (lane, _) in &world.lanes {
        assert_eq!(lane.memory_limit_bytes, 8 * 1024 * 1024, "{}", lane.name);
        assert_eq!(lane.heartbeat_ms, 20, "{}", lane.name);
        assert_eq!(lane.memory_limit_bytes, shipped.memory_limit_bytes);
        assert_eq!(lane.heartbeat_ms, shipped.heartbeat_ms);
    }
    // The load lane carries the build event, the read lane the read events on its 8 workers, and
    // neither the check event.
    let carried: Vec<(&str, &[u16], usize)> = world
        .lanes
        .iter()
        .map(|(l, _)| (l.name.as_str(), l.tys.as_slice(), l.workers))
        .collect();
    assert_eq!(
        carried,
        [("load", &[ty::BUILD][..], 1), ("read", &[ty::READ][..], 8)]
    );
}

#[then("events_trim is on")]
fn trim_on(world: &mut World) {
    assert_eq!(world.lanes.len(), 2);
    for (_, section) in &world.lanes {
        assert_eq!(section["events_trim"], json!(true));
    }
}

#[then("events_log is off")]
fn log_off(world: &mut World) {
    assert_eq!(world.lanes.len(), 2);
    for (_, section) in &world.lanes {
        assert_eq!(section["events_log"], json!(false));
    }
}

// FR-KESSEL-027 and 043: kessel load, as kessel's agent runs it.

/// Runs `kessel load` on the scenario's install as the live branch on the scenario's day, with a
/// settings file of its own that names its own byte store root and spice database; the
/// scenario's spice is the one it wrote.
fn run_kessel_load(world: &mut World) {
    let dir = fresh_dir();
    let committed = settings_text();
    let (root, db) = (dir.join("root-from-settings"), dir.join("spice.sqlite"));
    let settings = committed
        .replace(
            "byte_store_root = \"data/bytes\"",
            &format!("byte_store_root = \"{}\"", root.display()),
        )
        .replace(
            "spice_path = \"data/spice.sqlite\"",
            &format!("spice_path = \"{}\"", db.display()),
        );
    assert_ne!(settings, committed);
    fs::write(dir.join("settings.toml"), settings).unwrap();
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_kessel"))
        .arg("load")
        .arg(&world.install)
        .args(["--branch", "live", "--valid", &world.valid])
        .env("KESSEL_SETTINGS", dir.join("settings.toml"))
        .current_dir(&dir)
        .output()
        .unwrap();
    world.spice = Some(Spice {
        store: ByteStore::new(root),
        db,
    });
    world.cli = Some(out);
}

fn cli(world: &World) -> &std::process::Output {
    world.cli.as_ref().unwrap()
}

/// `kessel load` refuses settings that have no `[lane.load]`, as it refuses a missing key: there
/// are no defaults (#438, the answers of 2026-12-04 and 2026-12-19).
#[test]
fn kessel_load_refuses_settings_without_the_load_lane() {
    let dir = fresh_dir();
    let committed = settings_text();
    let lane = committed.find("[lane.load]").unwrap();
    let (bytes, db) = (dir.join("bytes"), dir.join("spice.sqlite"));
    let settings = committed[..lane]
        .replace(
            "byte_store_root = \"data/bytes\"",
            &format!("byte_store_root = \"{}\"", bytes.display()),
        )
        .replace(
            "spice_path = \"data/spice.sqlite\"",
            &format!("spice_path = \"{}\"", db.display()),
        );
    assert!(!settings.contains("[lane."));
    fs::write(dir.join("settings.toml"), settings).unwrap();
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_kessel"))
        .arg("load")
        .arg(fixtures("live"))
        .args(["--branch", "live", "--valid", DAY])
        .env("KESSEL_SETTINGS", dir.join("settings.toml"))
        .current_dir(&dir)
        .output()
        .unwrap();
    assert_ne!(out.status.code(), Some(0), "{out:?}");
    let err = String::from_utf8(out.stderr).unwrap();
    assert_eq!(err.lines().count(), 1, "{err:?}");
    assert!(err.starts_with("kessel load: "), "{err:?}");
    assert!(err.contains("no [lane.load]"), "{err:?}");
    // It stopped before the load: no spice database and no byte store were made.
    assert!(!db.exists() && !bytes.exists());
}

#[given("an assets directory holding a build")]
fn an_assets_directory(world: &mut World) {
    small_install(world, &[0]);
}

#[given("an assets directory holding a build whose check will list a missing prototype")]
fn a_build_missing_a_prototype(world: &mut World) {
    // prototypes.info registers every prototype of the build, and the cut install holds the
    // front of one bucket.
    small_install(world, &[0]);
    world.missing = true;
}

#[given("a load that cannot finish")]
fn a_load_that_cannot_finish(world: &mut World) {
    // An assets directory holding no archive, so no /resources/version.txt.
    world.install = fresh_dir();
}

#[given("a build kessel's agent has loaded")]
fn a_build_kessel_load_loaded(world: &mut World) {
    small_install(world, &[0]);
    run_kessel_load(world);
    assert!(cli(world).status.success(), "{cli:?}", cli = cli(world));
}

#[when("kessel's agent runs kessel load on it with --branch live and --valid naming a day")]
#[when("kessel's agent runs kessel load on it and the load and its check finish")]
#[when("kessel's agent runs kessel load")]
fn runs_kessel_load(world: &mut World) {
    run_kessel_load(world);
}

#[then("spice_build holds the build with branch live")]
fn built_as_live(world: &mut World) {
    assert!(cli(world).status.success(), "{:?}", cli(world));
    let got = rows(world, "SELECT build, branch, valid_ms FROM spice_build");
    assert_eq!(
        got,
        [[
            json!("live:1078953:20261107163121"),
            json!("live"),
            json!(DAY_MS)
        ]]
    );
}

#[then("the command exits 0")]
fn exits_0(world: &mut World) {
    assert_eq!(cli(world).status.code(), Some(0), "{:?}", cli(world));
    if world.missing {
        let missing = rows(
            world,
            "SELECT missing FROM spice_check WHERE \"check\" = 'prototypes' AND subject = 'all'",
        );
        assert!(missing[0][0].as_i64().unwrap() > 0, "{missing:?}");
    }
}

#[then("the command prints the summary of the build's check")]
fn prints_the_summary(world: &mut World) {
    let out = String::from_utf8(cli(world).stdout.clone()).unwrap();
    let checks = rows(
        world,
        "SELECT \"check\", subject, expected, found, missing FROM spice_check",
    );
    let cell = |v: &Value| v.as_i64().map(|n| n.to_string()).unwrap_or_default();
    let lines: Vec<&str> = out.lines().collect();
    // One line per row of the build's check whose subject is 'all'.
    for row in checks.iter().filter(|r| r[1] == json!("all")) {
        let line = format!(
            "{}\t{}\t{}\t{}\t{}",
            row[0].as_str().unwrap(),
            "all",
            cell(&row[2]),
            cell(&row[3]),
            cell(&row[4])
        );
        assert!(lines.contains(&line.as_str()), "{line:?} not in {out}");
    }
    // Every line is a row of the check, or a check's count of its per-item rows.
    for line in &lines {
        let cells: Vec<&str> = line.split('\t').collect();
        let is_row = checks.iter().any(|r| {
            cells
                == [
                    r[0].as_str().unwrap(),
                    r[1].as_str().unwrap(),
                    &cell(&r[2]),
                    &cell(&r[3]),
                    &cell(&r[4]),
                ]
        });
        let is_count = cells.len() == 3 && cells[1] == "items" && cells[2].parse::<u64>().is_ok();
        assert!(is_row || is_count, "{line:?}");
    }
    assert!(lines.iter().any(|l| l.starts_with("prototypes\titems\t")));
}

#[then("the command exits non-zero")]
fn exits_non_zero(world: &mut World) {
    assert!(!cli(world).status.success());
    assert_ne!(cli(world).status.code(), Some(0));
}

#[then("stderr holds a one-line reason")]
fn a_one_line_reason(world: &mut World) {
    let err = String::from_utf8(cli(world).stderr.clone()).unwrap();
    assert_eq!(err.lines().count(), 1, "{err:?}");
    assert!(err.starts_with("kessel load: "), "{err:?}");
    assert!(err.trim_end().len() > "kessel load: ".len());
}

#[when("a unit spice decoded is looked up in the byte store by its content hash")]
fn looked_up(world: &mut World) {
    let decoded = rows(
        world,
        "SELECT content FROM spice_unit WHERE tree IS NOT NULL AND tree != '' LIMIT 1",
    );
    decoded[0][0]
        .as_str()
        .unwrap()
        .clone_into(&mut world.content);
    world.unit = store(world).get(&world.content).unwrap();
}

#[then("the byte store returns bytes whose sha256 is that hash")]
fn bytes_by_hash(world: &mut World) {
    assert_eq!(sha256(&world.unit), world.content);
    // The byte store is the one the settings file's byte_store_root names.
    let path = store(world).path(&world.content);
    assert!(
        path.starts_with(
            world
                .spice
                .as_ref()
                .unwrap()
                .db
                .with_file_name("root-from-settings")
        )
    );
    assert!(path.exists());
}

#[when("the spice tables are read")]
fn tables_read(world: &mut World) {
    world.listed = rows(
        world,
        "SELECT name FROM sqlite_master WHERE type = 'table' AND name LIKE 'spice\\_%' ESCAPE '\\'",
    )
    .into_iter()
    .map(|r| r[0].clone())
    .collect();
    assert!(world.listed.len() > 10);
}

#[then("no row holds a unit's raw bytes")]
fn no_raw_bytes(world: &mut World) {
    let units: Vec<Vec<u8>> = rows(world, "SELECT content FROM spice_unit")
        .iter()
        .map(|r| store(world).get(r[0].as_str().unwrap()).unwrap())
        .collect();
    let conn = db(world);
    for table in &world.listed {
        let table = table.as_str().unwrap();
        let mut statement = conn.prepare(&format!("SELECT * FROM \"{table}\"")).unwrap();
        let n = statement.column_count();
        let mut each = statement.query([]).unwrap();
        while let Some(row) = each.next().unwrap() {
            for i in 0..n {
                let (rusqlite::types::ValueRef::Blob(held) | rusqlite::types::ValueRef::Text(held)) =
                    row.get_ref(i).unwrap()
                else {
                    continue;
                };
                assert!(
                    !units.iter().any(|u| u.as_slice() == held),
                    "{table} holds a unit's bytes"
                );
            }
        }
    }
}

#[given("the build's archives are no longer present")]
fn archives_gone(world: &mut World) {
    fs::remove_dir_all(&world.install).unwrap();
    assert!(!world.install.exists());
}

#[when("one of its units is decoded again")]
fn decoded_again(world: &mut World) {
    let unit = rows(
        world,
        "SELECT content, tree FROM spice_unit WHERE kind = 'object' AND tree != '' LIMIT 1",
    );
    unit[0][0].as_str().unwrap().clone_into(&mut world.content);
    world.before = Some(unit[0].clone());
    let out = read(world, "decode_stream", &world.content, "object");
    world.unit = out["tree"].as_str().unwrap().as_bytes().to_vec();
}

#[then("it decodes from the bytes the byte store holds")]
fn decodes_from_the_store(world: &mut World) {
    let tree = world.before.as_ref().unwrap()[1].as_str().unwrap();
    assert_eq!(world.unit, tree.as_bytes());
}

scenarios!("tests/features", fixtures = [world: World]);
