//! Runs the kessel app's scenarios from `tests/features/`: FR-KESSEL-027's byte store, FR-KESSEL-028's
//! build, archive and file rows, FR-KESSEL-029's units and kinds, FR-KESSEL-030's read events,
//! delta and check event, FR-KESSEL-032's and FR-KESSEL-039's read step, FR-KESSEL-041's load
//! lanes, FR-KESSEL-043's `kessel load`, FR-KESSEL-048's rev 6 kinds kept, and FR-KESSEL-070 to
//! 072's eras: decoded in the load's flows, compared by ryll and published in the live line's
//! views file, and FR-KESSEL-077's GSF ships, components and crew, published in the same file.
//!
//! The settings are the repository's kessel.toml, its flow folder named by its full path, loaded
//! once for the process, so every scenario runs in the load lanes it names and rannoch reads the
//! app's flow documents. Every scenario runs the app's own processors, `kessel::registry`, through
//! those flow documents, on rannoch's real clock: a scenario loads an install with `kessel::load`,
//! which sends the build event, waits for its 2 and sends the read events, on a thread of its own
//! as `kessel load` runs it. One scenario, a load whose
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
//! - `27318942/` and `26759779/`, cut on 2026-12-19 from the kept live 8.0 build 27318942
//!   (~/swtor/builds/27318942/Assets, version.txt 3127.1.0 / 1079829 / 20261211021423) and live
//!   7.9 build 26759779 (~/swtor/builds/26759779/Assets, 3106.1.2 / 1078953 / 20261107163121):
//!   `swtor_main_zed_1.tor`, version.txt's entry as it is; `swtor_main_gamedata_1.tor`,
//!   stb.manifest's entry as it is; `swtor_en-us_global_1.tor`, `gui/quest.stb`'s entry as it is;
//!   and `swtor_main_global_1.tor`, one new bucket per bucket of the build that holds
//!   qstErasPrototype or a mission, condition or codex entry it names, holding those objects'
//!   bytes unchanged in their order (each followed, as the build's are, by the next object's
//!   size), filed under that bucket's key and crc32 and compressed anew: 838 objects in 567
//!   buckets for 8.0 and 828 in 563 for 7.9. The eras scenarios load them as `kessel load` does,
//!   running the build's steps after the check, `--valid` 2026-11-19 for 7.9 and 2026-12-15 for
//!   8.0.
//! - `27318942-gsf/`, cut on 2026-12-21 from the same live 8.0 build: its version.txt and
//!   stb.manifest entries as `27318942/` holds them; `swtor_main_global_1.tor`, client.gom's entry
//!   as it is and, cut as `27318942/`'s buckets are, the 1,734 GSF objects of 809 buckets: the nine
//!   GSF singletons, the 1,128 component objects (`*_scs.*`), the 406 tal.spvp.* and 131
//!   abl.spvp.* objects, the five class packages pkg.spvp.scout, striker, gunship, bomber and
//!   infiltrator, and the 55 crew members' companions; and `swtor_en-us_global_1.tor`, the en-us
//!   string tables str.spvp.ships, str.spvp.components, str.tal and str.abl as they are. The GSF
//!   scenarios load it as `kessel load` does, `--valid` 2026-12-15.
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
    /// The content hash of the unit a scenario follows.
    content: String,
    /// Rows a scenario reads before its step and compares after it.
    before: Option<Vec<Value>>,
    /// The spice tables a scenario lists.
    listed: Vec<Value>,
    /// What `kessel load` gave: its exit status, stdout and stderr.
    cli: Option<std::process::Output>,
    /// Whether the producer sent the check.
    check_sent: Option<bool>,
    /// The load lanes' settings and their sections, as read.
    lanes: Vec<(LaneSettings, Value)>,
    /// Whether the scenario's build is one whose check lists a missing prototype.
    missing: bool,
    /// Whether the scenario's loads run the build's steps after the check, as `kessel load` does.
    steps: bool,
    /// What the views step wrote in each of the scenario's loads, in order.
    written: Vec<Value>,
    /// The rows of the live line's views file's `eras` and `era_mission` before the scenario's
    /// step.
    views_before: Option<[Vec<Vec<Value>>; 2]>,
    /// The second views file a scenario writes.
    second: Option<PathBuf>,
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
        content: String::new(),
        before: None,
        listed: Vec::new(),
        cli: None,
        check_sent: None,
        lanes: Vec::new(),
        missing: false,
        steps: false,
        written: Vec::new(),
        views_before: None,
        second: None,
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
    type Output = Value;

    fn up(&self, input: Map<String, Value>, step: Uuid) -> Result<Value, String> {
        if input.get("key") == Some(&json!(key(VERSION))) {
            self.gate.wait();
        }
        self.processor.up(input, step)
    }

    fn down(&self, input: Map<String, Value>, step: Uuid) -> Result<(), String> {
        self.processor.down(input, step)
    }
}

/// A spice for one scenario: its byte store, its database, migrated as the app's build gathers
/// rannoch's tables and spice's, and the folder the views step writes the lines' views files in.
struct Spice {
    store: ByteStore,
    db: PathBuf,
    views: PathBuf,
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
        let views = dir.join("views");
        fs::create_dir_all(&views).unwrap();
        Self {
            store: ByteStore::new(dir.join("bytes")),
            db,
            views,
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
        let app = kessel::registry(assets, &self.store, &rows, &self.db, &self.views).unwrap();
        let Some(gate) = gate else {
            return app;
        };
        let named = [
            ("build", ty::BUILD),
            ("read", ty::READ),
            ("check", ty::CHECK),
            ("eras", ty::ERAS),
            ("gsf", ty::GSF),
            ("ryll", ty::RYLL),
            ("views", ty::VIEWS),
        ];
        assert_eq!(app.tys().count(), named.len());
        let mut registry = Registry::default();
        for (name, ty) in named {
            assert_eq!(app.ty(name), Some(ty), "{name}");
            let (store, db, views) = (&self.store, &self.db, &self.views);
            let processor = kessel_proc::Processor::new(name, assets, store, &rows, db, views);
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

    /// Runs rannoch over the install at `assets` with the app's processors, the read step held
    /// at `gate` when one is given, the append keeping every event so a scenario can read them.
    /// `send` runs on a thread of its own, as `kessel load` runs the producer; once it has ended,
    /// `after` runs with what `send` gave, a sender and a read connection. The run lasts until `after` has ended
    /// and every event has its 2, and gives what `send` and `after` gave.
    fn session<S, F, A, R>(
        &self,
        assets: &Path,
        gate: Option<&Arc<Gate>>,
        send: impl FnOnce(&Sender<u16, Value>) -> S + Send,
        after: A,
    ) -> (S, R)
    where
        S: Send + Clone,
        A: FnOnce(S, Sender<u16, Value>, Connection) -> F,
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
                let after_gave = after(produced.clone(), rannoch.sender(), self.conn()).await;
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
    /// read step held at `gate` when one is given; once the producer is done, runs `after` with
    /// what `kessel::load` gave, and gives the build's key and what `after` gave.
    fn load<F, A, R>(
        &self,
        assets: &Path,
        branch: Branch,
        valid: &str,
        gate: Option<&Arc<Gate>>,
        after: A,
    ) -> (String, R)
    where
        A: FnOnce((String, String, usize), Sender<u16, Value>, Connection) -> F,
        F: std::future::Future<Output = R>,
    {
        let db = &self.db;
        let ((build, _, _), after_gave) = self.session(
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
        );
        (build, after_gave)
    }
}

/// How many events `_events` holds with no 2 and no -1.
const LEFT: &str = "SELECT count(*) FROM _events e WHERE e.status = 0 AND NOT EXISTS \
    (SELECT 1 FROM _events r WHERE r.source = e.id AND r.status IN (2, -1))";

/// Loads the scenario's install into its spice, made fresh when it has none; a scenario whose
/// load sends the check runs as `kessel load` does, sending the check once the producer is done
/// and waiting for its 2, and, when it runs the build's steps, running them after the check.
fn load(world: &mut World) {
    let spice = world.spice.get_or_insert_with(Spice::new);
    world.since = spice
        .conn()
        .query_row("SELECT coalesce(max(rowid), 0) FROM _events", [], |r| {
            r.get(0)
        })
        .unwrap();
    let (check, steps) = (world.check, world.steps);
    let (_, written) = spice.load(
        &world.install,
        world.branch,
        &world.valid,
        None,
        |(build, since, reads_sent), sender, reads| async move {
            if !check {
                return None;
            }
            let checked = kessel::since();
            tokio::time::timeout(
                Duration::from_secs(600),
                kessel::send_check(&sender, &reads, &build, &since, reads_sent),
            )
            .await
            .unwrap()
            .unwrap();
            if !steps {
                return None;
            }
            let run = run_steps(&sender, &reads, &build, &checked);
            Some(
                tokio::time::timeout(Duration::from_secs(600), run)
                    .await
                    .unwrap(),
            )
        },
    );
    world.written.extend(written);
}

/// Runs the build's steps after its check, as `kessel load` does: waits for the check
/// `send_check` sent after the id `since` to have its 2, then sends each step's event,
/// `{"build"}`, once the one before has its 2; gives the result the views step's 2 carries.
async fn run_steps(
    sender: &Sender<u16, Value>,
    reads: &Connection,
    build: &str,
    since: &str,
) -> Value {
    kessel::ended(reads, since, ty::CHECK, build).await.unwrap();
    let mut written = Value::Null;
    for ty in [ty::ERAS, ty::GSF, ty::RYLL, ty::VIEWS] {
        written = send_step(sender, reads, ty, build).await;
    }
    written
}

/// Sends the build's step event of type `ty`, `{"build"}`, and waits through `kessel::ended` for
/// its 2, giving the result it carries; a -1 fails the scenario with its reason.
async fn send_step(sender: &Sender<u16, Value>, reads: &Connection, ty: u16, build: &str) -> Value {
    let since = kessel::since();
    sender
        .send(Event {
            id: clock::new_id(),
            source: None,
            ty,
            data: json!({ "build": build }),
            run_at: None,
            status: Status::Added,
        })
        .unwrap();
    kessel::ended(reads, &since, ty, build)
        .await
        .unwrap_or_else(|e| panic!("the {ty} event of {build}: {e}"))
}

fn db(world: &World) -> Connection {
    world.spice.as_ref().unwrap().conn()
}

fn store(world: &World) -> &ByteStore {
    &world.spice.as_ref().unwrap().store
}

/// Every row of `sql`, each column as JSON.
fn rows(world: &World, sql: &str) -> Vec<Vec<Value>> {
    rows_in(&db(world), sql)
}

/// Every row of `sql` on `conn`, each column as JSON.
fn rows_in(conn: &Connection, sql: &str) -> Vec<Vec<Value>> {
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
    "spice_archive records the archive with the file-table count and the file count its header gives"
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

#[then("spice holds no spice_file row for it")]
fn no_file_row(world: &mut World) {
    let held = rows(
        world,
        &format!("SELECT 1 FROM spice_file WHERE key = {}", key(&world.path)),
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

#[given("a fixture assets directory cut from the live install holding buckets.info")]
fn a_register_unit(world: &mut World) {
    small_install(world, &[]);
    // buckets.info is a register: it gives rows and no tree.
    "/resources/systemgenerated/buckets.info".clone_into(&mut world.path);
}

#[then("buckets.info's spice_unit row holds its size and no tree")]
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
    "the bucket's spice_file row, its spice_unit_in rows, its new units and their trees are all in spice"
)]
fn written_whole(world: &mut World) {
    // Everything the bucket's read step writes is there: its spice_file row, its placements,
    // its units and each one's tree.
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

#[given("a fixture assets directory cut from the live install holding version.txt")]
fn a_version_fixture(world: &mut World) {
    the_quest_fixture(world);
    VERSION.clone_into(&mut world.path);
}

#[then(
    "spice_build holds one row for the build, the one the producer sent, and version.txt's read wrote none"
)]
fn the_build_row_sent(world: &mut World) {
    let built: Vec<Value> = sent(world)
        .into_iter()
        .filter(|(ty, _)| *ty == ty::BUILD)
        .map(|(_, data)| data["spice_build"].clone())
        .collect();
    assert_eq!(built.len(), 1);
    let held = rows(
        world,
        "SELECT json_object('build', build, 'branch', branch, 'valid_ms', valid_ms, \
         'apes_version', apes_version, 'code_changelist', code_changelist, \
         'db_version', db_version, 'steam_buildid', steam_buildid) FROM spice_build",
    );
    assert_eq!(held.len(), 1);
    let held: Value = serde_json::from_str(held[0][0].as_str().unwrap()).unwrap();
    assert_eq!(held, built[0]);
    // version.txt's read ran: its file and unit rows are there, and the build row is the
    // producer's.
    let content = sha256(&entry(&world.install, VERSION).bytes());
    assert_eq!(file_content(world, VERSION), json!(content));
    let unit = rows(
        world,
        &format!("SELECT kind FROM spice_unit WHERE content = '{content}'"),
    );
    assert_eq!(unit, [[json!("version_txt")]]);
}

#[given(
    "synthetic object bytes whose field stream cannot be decoded, in a bucket of a test archive"
)]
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

#[then("spice holds the bucket's units, cut from the bytes its archive stores")]
fn units_from_its_archive(world: &mut World) {
    // The bytes the archive stores for the bucket, decompressed: the file spice keeps by its
    // sha256, its units the objects cut from them, each with its row.
    let bytes = entry(&world.install, &world.path).bytes();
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
    assert_eq!(units_of(world, &world.path).len(), cut.len());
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

#[when("kessel's agent loads a build holding that unit")]
fn loads_a_build_holding_it(world: &mut World) {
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

#[given("an archive of the live install whose header misstates the length of its file-table chain")]
fn a_long_chain(world: &mut World) {
    world.install = fixtures("chain");
    let (tables, _, _) = read_archive(&world.install.join(CHAIN));
    assert_ne!(tables, chain_length(&world.install.join(CHAIN)));
    CHAIN.clone_into(&mut world.archive);
}

#[then(
    "spice_file holds a row for every entry kessel reads in every table of that archive's chain"
)]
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

#[then("the build's check event is sent once, after every read event of the load has finished")]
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

#[given("a load whose last read event has not finished")]
fn a_load_left_to_do(world: &mut World) {
    small_install(world, &[0]);
}

#[when("the producer looks for work left to do")]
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
        |(build, since, reads_sent), sender, reads| async move {
            while !waiting.waiting.load(Ordering::SeqCst) {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
            // The 2s of the events before it are written at their lane's next heartbeats.
            tokio::time::sleep(Duration::from_millis(200)).await;
            let held = read_events_left(&reads);
            let read = kessel::send_check(&sender, &reads, &build, &since, reads_sent);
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
/// settings file of its own that names its own byte store root, spice database and views folder;
/// the scenario's spice is the one it wrote.
fn run_kessel_load(world: &mut World) {
    let dir = fresh_dir();
    let committed = settings_text();
    let (root, db) = (dir.join("root-from-settings"), dir.join("spice.sqlite"));
    let views = dir.join("views-from-settings");
    let settings = committed
        .replace(
            "byte_store_root = \"data/bytes\"",
            &format!("byte_store_root = \"{}\"", root.display()),
        )
        .replace(
            "spice_path = \"data/spice.sqlite\"",
            &format!("spice_path = \"{}\"", db.display()),
        )
        .replace(
            "views_dir = \"./data/views\"",
            &format!("views_dir = \"{}\"", views.display()),
        );
    assert!(settings.contains(&format!("views_dir = \"{}\"", views.display())));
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
        views,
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
    // Every line is a row of the check, or a check's count of its per-item rows, until the views
    // lines that follow the summary: `views`, the branch, a table and its four counts.
    let summary = lines
        .iter()
        .position(|l| l.starts_with("views\t"))
        .unwrap_or(lines.len());
    for line in &lines[summary..] {
        let cells: Vec<&str> = line.split('\t').collect();
        assert_eq!(cells.len(), 7, "{line:?}");
        assert_eq!(&cells[..2], ["views", "live"], "{line:?}");
        assert!(
            cells[3..].iter().all(|c| c.parse::<u64>().is_ok()),
            "{line:?}"
        );
    }
    let views: Vec<&str> = lines[summary..]
        .iter()
        .map(|l| l.split('\t').nth(2).unwrap())
        .collect();
    assert_eq!(
        views,
        [
            "eras",
            "era_mission",
            "gsf_ships",
            "gsf_components",
            "gsf_crew"
        ]
    );
    for line in &lines[..summary] {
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

// FR-KESSEL-070, 071 and 072: the eras, decoded in the load's flows, compared by ryll and
// published in the live line's views file.

/// A kept build's fixture: its folder under tests/fixtures/, the day it went live on the live line
/// as `--valid` gives it, and its spice build key.
type Kept = (&'static str, &'static str, &'static str);

/// The live 7.9 build 26759779, as Sean agreed its day on 2026-12-05.
const LIVE_79: Kept = ("26759779", "2026-11-19", "live:1078953:20261107163121");
/// The live 8.0 build 27318942, on its Steam manifest's `LastUpdated` day.
const LIVE_80: Kept = ("27318942", "2026-12-15", "live:1079829:20261211021423");

/// The row names of the era specs the scenarios name.
const JEDI_KNIGHT: &str = "qstErasPrototype#400000459584dda3#16458619158024900853";
const INTERLUDE: &str = "qstErasPrototype#400000459584dda3#16853832845285691848";
const KOTFE: &str = "qstErasPrototype#400000459584dda3#10186152478970502608";
const MOTF: &str = "qstErasPrototype#400000459584dda3#5623601407617973167";
const LOTS_IMPERIAL: &str = "qstErasPrototype#400000459584dda3#2733143729915639028";
const LOTS_REPUBLIC: &str = "qstErasPrototype#400000459584dda3#14201334780203198517";
/// The era specs whose position lists its two missions in the other order in 8.0 than in 7.9,
/// each with that position.
const SWAPPED: [(&str, i64); 3] = [
    ("qstErasPrototype#400000459584dda3#11661607608961078415", 19),
    ("qstErasPrototype#400000459584dda3#16151398470398409866", 19),
    ("qstErasPrototype#400000459584dda3#2191632653863256112", 68),
];

/// The views file's tables and their columns, in order.
const ERAS_COLUMNS: [&str; 9] = [
    "era",
    "name",
    "era_order",
    "visibility",
    "requirement",
    "recap_overview",
    "recap_in_progress",
    "recap_completed",
    "changed_in",
];
const ERA_MISSION_COLUMNS: [&str; 5] = ["era", "position", "mission", "rank", "changed_in"];

/// The scenario loads `build`'s fixture next, as `kessel load` does: the check, then the build's
/// steps.
fn kept_fixture(world: &mut World, build: Kept) {
    world.install = fixtures(build.0);
    world.branch = Branch::Live;
    build.1.clone_into(&mut world.valid);
    world.check = true;
    world.steps = true;
}

/// The live line's views file the scenario's loads wrote.
fn live_views(world: &World) -> PathBuf {
    world.spice.as_ref().unwrap().views.join("live.sqlite")
}

/// Every row of the views file `file`'s `eras` and `era_mission` tables, by key.
fn view_rows(file: &Path) -> [Vec<Vec<Value>>; 2] {
    let conn =
        Connection::open_with_flags(file, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    [
        rows_in(&conn, "SELECT * FROM eras ORDER BY era"),
        rows_in(
            &conn,
            "SELECT * FROM era_mission ORDER BY era, position, mission",
        ),
    ]
}

/// The live line's eras row `era`, its columns by name.
fn eras_row(world: &World, era: &str) -> Map<String, Value> {
    let [eras, _] = view_rows(&live_views(world));
    let row = eras
        .into_iter()
        .find(|r| r[0] == json!(era))
        .unwrap_or_else(|| panic!("no eras row {era}"));
    ERAS_COLUMNS
        .iter()
        .map(|c| (*c).to_owned())
        .zip(row)
        .collect()
}

/// The live line's `era_mission` rows of `era`, as (position, mission, rank), by position and
/// mission.
fn era_missions(world: &World, era: &str) -> Vec<(i64, String, i64)> {
    let [_, missions] = view_rows(&live_views(world));
    missions
        .into_iter()
        .filter(|r| r[0] == json!(era))
        .map(|r| {
            let text = r[2].as_str().unwrap().to_owned();
            (r[1].as_i64().unwrap(), text, r[3].as_i64().unwrap())
        })
        .collect()
}

/// The `ryll_change` rows of the 8.0 build about `thing`, by name: its change, before and after.
fn ryll_changes(world: &World, thing: &str) -> Vec<(String, String, Value, Value)> {
    rows(
        world,
        &format!(
            "SELECT name, change, before, after FROM ryll_change WHERE build = '{}' \
             AND thing = '{thing}' ORDER BY name",
            LIVE_80.2
        ),
    )
    .into_iter()
    .map(|r| {
        let (name, change) = (r[0].as_str().unwrap(), r[1].as_str().unwrap());
        (
            name.to_owned(),
            change.to_owned(),
            r[2].clone(),
            r[3].clone(),
        )
    })
    .collect()
}

#[given(
    "kessel has loaded a fixture cut from the live 7.9 build 26759779 (~/swtor/builds/26759779/Assets) holding qstErasPrototype"
)]
#[given(
    "kessel has loaded a fixture cut from the live 7.9 build 26759779 (~/swtor/builds/26759779/Assets) holding qstErasPrototype and the conditions, codex entries and missions it names"
)]
#[given(
    "kessel has written the live line's views file from a fixture cut from the live 7.9 build 26759779 (~/swtor/builds/26759779/Assets) holding qstErasPrototype and the conditions, codex entries and missions it names"
)]
fn loaded_live_79(world: &mut World) {
    kept_fixture(world, LIVE_79);
    load(world);
    world.views_before = Some(view_rows(&live_views(world)));
}

#[given(
    "kessel has written the live line's views file from a fixture cut from the live 8.0 build 27318942 (~/swtor/builds/27318942/Assets) holding qstErasPrototype and what it names"
)]
fn loaded_live_80(world: &mut World) {
    kept_fixture(world, LIVE_80);
    load(world);
    world.views_before = Some(view_rows(&live_views(world)));
}

#[given(
    "a fixture cut from the live 8.0 build 27318942 (~/swtor/builds/27318942/Assets) holding qstErasPrototype"
)]
#[given(
    "a fixture cut from the live 8.0 build 27318942 (~/swtor/builds/27318942/Assets) holding qstErasPrototype and the conditions, codex entries and missions it names"
)]
#[given(
    "a fixture cut from the live 8.0 build 27318942 (~/swtor/builds/27318942/Assets) holding qstErasPrototype and the conditions and codex entries it names"
)]
#[given(
    "a fixture cut from the live 8.0 build 27318942 (~/swtor/builds/27318942/Assets) holding qstErasPrototype and the missions The Jedi Knight's Journey names"
)]
#[given(
    "a fixture cut from the live 8.0 build 27318942 (~/swtor/builds/27318942/Assets) holding qstErasPrototype and the 66 missions the Jedi Knight's era spec names"
)]
#[given(
    "a fixture cut from the live 8.0 build 27318942 (~/swtor/builds/27318942/Assets) holding qstErasPrototype and its strings"
)]
fn the_live_80_fixture(world: &mut World) {
    kept_fixture(world, LIVE_80);
}

#[when(
    "kessel loads a fixture cut from the live 8.0 build 27318942 (~/swtor/builds/27318942/Assets) holding qstErasPrototype"
)]
#[when(
    "kessel loads a fixture cut from the live 8.0 build 27318942 (~/swtor/builds/27318942/Assets) holding the same objects"
)]
#[when(
    "kessel loads a fixture cut from the live 8.0 build 27318942 (~/swtor/builds/27318942/Assets) holding the same objects, and publishes the live line's views file"
)]
#[when("kessel loads the same fixture again and publishes the views file")]
fn loads_live_80(world: &mut World) {
    kept_fixture(world, LIVE_80);
    load(world);
}

#[when("kessel loads the fixture")]
#[when("kessel loads the fixture and publishes the live line's views file")]
fn loads_and_publishes(world: &mut World) {
    load(world);
}

#[when(
    "kessel writes the 8.0 build's views in full, from the same store, into a second views file"
)]
fn writes_a_second_views_file(world: &mut World) {
    let second = fresh_dir();
    let spice = world.spice.as_ref().unwrap();
    // The same store and byte store, the views step writing in the empty folder `second`.
    let same = Spice {
        store: spice.store.clone(),
        db: spice.db.clone(),
        views: second.clone(),
    };
    let ((), written) = same.session(
        &world.install,
        None,
        |_| {},
        |(), sender, reads| async move {
            let write = send_step(&sender, &reads, ty::VIEWS, LIVE_80.2);
            tokio::time::timeout(Duration::from_secs(600), write)
                .await
                .unwrap()
        },
    );
    // A full write into an empty folder adds every row and rewrites none.
    for table in ["eras", "era_mission"] {
        assert_eq!(written[table]["added"], written[table]["rows"], "{written}");
        assert_eq!(written[table]["rewritten"], json!(0), "{written}");
    }
    world.second = Some(second.join("live.sqlite"));
}

#[then(
    "ryll records, for the 8.0 build, the era spec qstErasPrototype#400000459584dda3#5623601407617973167 as added, with its name \"Masters of the Force\" and its order 10"
)]
fn motf_added(world: &mut World) {
    let changes = ryll_changes(world, MOTF);
    assert!(!changes.is_empty());
    assert!(
        changes
            .iter()
            .all(|c| c.1 == "added" && c.2.is_null() && c.3.is_string()),
        "{changes:?}"
    );
    let after = |name: &str| {
        let change = changes.iter().find(|c| c.0 == name).unwrap();
        serde_json::from_str::<Value>(change.3.as_str().unwrap()).unwrap()
    };
    assert_eq!(after("name"), json!("Masters of the Force"));
    assert_eq!(after("order"), json!(10));
}

#[then(
    "it records the completed codex recap of qstErasPrototype#400000459584dda3#2733143729915639028 as changed from cdx.blurb.storytracker.legacy_of_the_sith.imperial.era_legacy_of_the_sith_imperial_completed to cdx.blurb.storytracker.legacy_of_the_sith.era_lots_completed"
)]
fn lots_recap_changed(world: &mut World) {
    let changes = ryll_changes(world, LOTS_IMPERIAL);
    let text = |fqn: &str| json!(json!(fqn).to_string());
    assert_eq!(
        changes,
        [(
            "recap_completed".to_owned(),
            "changed".to_owned(),
            text(
                "cdx.blurb.storytracker.legacy_of_the_sith.imperial.era_legacy_of_the_sith_imperial_completed"
            ),
            text("cdx.blurb.storytracker.legacy_of_the_sith.era_lots_completed"),
        )]
    );
}

#[then(
    "the decoded facts kessel recorded for the 8.0 build hold, under qstErasPrototype#400000459584dda3#16458619158024900853, the era's name \"The Jedi Knight's Journey\", its order 1, its visibility condition cnd.global.is_knight and its codex recaps cdx.blurb.storytracker.origin.jk.era_origin_jk_overview, era_origin_jk_inprogress and era_origin_jk_completed, each under the name of what it decodes"
)]
fn jedi_knight_facts(world: &mut World) {
    let facts: Map<String, Value> = rows(
        world,
        &format!(
            "SELECT name, value FROM spice_named_fact WHERE build = '{}' AND thing = '{JEDI_KNIGHT}' \
             AND name NOT LIKE 'position.%'",
            LIVE_80.2
        ),
    )
    .into_iter()
    .map(|r| {
        let value = serde_json::from_str(r[1].as_str().unwrap()).unwrap();
        (r[0].as_str().unwrap().to_owned(), value)
    })
    .collect();
    let recap = |end: &str| {
        json!(format!(
            "cdx.blurb.storytracker.origin.jk.era_origin_jk_{end}"
        ))
    };
    let expected: Map<String, Value> = [
        ("name", json!("The Jedi Knight's Journey")),
        ("order", json!(1)),
        ("visibility", json!("cnd.global.is_knight")),
        ("recap_overview", recap("overview")),
        ("recap_in_progress", recap("inprogress")),
        ("recap_completed", recap("completed")),
    ]
    .into_iter()
    .map(|(name, value)| (name.to_owned(), value))
    .collect();
    assert_eq!(facts, expected);
}

#[then(
    "ryll records no change for qstErasPrototype#400000459584dda3#16458619158024900853, though the singleton holding it differs between the builds, 6,864 bytes in 7.9 and 6,974 in 8.0"
)]
fn jedi_knight_unchanged(world: &mut World) {
    assert_eq!(ryll_changes(world, JEDI_KNIGHT), []);
    // Ryll compared the 8.0 build: it recorded the specs that did change.
    assert!(!ryll_changes(world, MOTF).is_empty());
    let singleton = |build: &str| {
        rows(
            world,
            &format!(
                "SELECT u.content, u.size FROM spice_object o JOIN spice_unit u ON u.content = o.content \
                 WHERE o.fqn = 'qstErasPrototype' AND o.content IN (SELECT i.unit FROM spice_file f \
                 JOIN spice_unit_in i ON i.file = f.content WHERE f.build = '{build}')"
            ),
        )
    };
    let (old, new) = (singleton(LIVE_79.2), singleton(LIVE_80.2));
    assert_eq!((old.len(), new.len()), (1, 1));
    assert_ne!(old[0][0], new[0][0]);
    assert_eq!(
        (old[0][1].clone(), new[0][1].clone()),
        (json!(6_864), json!(6_974))
    );
}

#[then(
    "the load's record of the build counts, under era specs, the fields the eras processor does not decode: 4000004596f3d6f0, 40000045a3fe9d85 and 400003d349287981 on 23 specs, 400003d349287982 on 22 and 400000459584dda8 on 9"
)]
fn undecoded_fields_counted(world: &mut World) {
    let counted = rows(
        world,
        &format!(
            "SELECT subject, expected, found, missing FROM spice_check WHERE build = '{}' \
             AND \"check\" = 'undecoded_field' ORDER BY subject",
            LIVE_80.2
        ),
    );
    let field = |id: &str, specs: i64| {
        vec![
            json!(format!("era specs {id}")),
            Value::Null,
            json!(specs),
            Value::Null,
        ]
    };
    assert_eq!(
        counted,
        [
            field("400000459584dda8", 9),
            field("4000004596f3d6f0", 23),
            field("40000045a3fe9d85", 23),
            field("400003d349287981", 23),
            field("400003d349287982", 22),
        ]
    );
    let decoded = rows(
        world,
        &format!(
            "SELECT expected, found, missing FROM spice_check WHERE build = '{}' \
             AND \"check\" = 'decode_errors' AND subject = 'era specs'",
            LIVE_80.2
        ),
    );
    assert_eq!(decoded, [[json!(23), json!(23), json!(0)]]);
}

#[then("the live line's views file holds the tables eras and era_mission")]
fn the_eras_tables(world: &mut World) {
    let conn = Connection::open(live_views(world)).unwrap();
    let tables = rows_in(
        &conn,
        "SELECT name FROM sqlite_schema WHERE type = 'table' ORDER BY name",
    );
    for table in ["era_mission", "eras"] {
        assert!(tables.contains(&vec![json!(table)]), "{tables:?}");
    }
}

/// The columns of the live line's views file's `table`, in order.
fn columns(world: &World, table: &str) -> Vec<Value> {
    let conn = Connection::open(live_views(world)).unwrap();
    rows_in(
        &conn,
        &format!("SELECT name FROM pragma_table_info('{table}') ORDER BY cid"),
    )
    .into_iter()
    .map(|r| r[0].clone())
    .collect()
}

#[then(
    "eras has a column for each fact FR-KESSEL-072 gives an era spec, and era_mission one for each fact it gives a mission at an era position"
)]
fn the_eras_columns(world: &mut World) {
    // FR-KESSEL-072: an era spec's row name, name, order, visibility and requirement conditions
    // and three codex recaps; a mission's era, stored position, FQN and rank; and FR-KESSEL-071's
    // build.
    assert_eq!(columns(world, "eras"), ERAS_COLUMNS.map(|c| json!(c)));
    assert_eq!(
        columns(world, "era_mission"),
        ERA_MISSION_COLUMNS.map(|c| json!(c))
    );
}

#[then(
    "eras holds 23 rows, each keyed qstErasPrototype#400000459584dda3# followed by its spec's key"
)]
fn twenty_three_eras_by_row_name(world: &mut World) {
    let [eras, _] = view_rows(&live_views(world));
    let keys: Vec<String> = eras
        .iter()
        .map(|r| r[0].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(keys.len(), 23);
    // The singleton's own spec keys, as kessel-decode reads them from its bytes in the byte store.
    let content = rows(
        world,
        "SELECT content FROM spice_object WHERE fqn = 'qstErasPrototype'",
    );
    let bytes = store(world).get(content[0][0].as_str().unwrap()).unwrap();
    let mut specs: Vec<String> = kessel_decode::eras(&bytes)
        .unwrap()
        .facts
        .into_iter()
        .map(|f| f.thing)
        .collect();
    specs.sort();
    specs.dedup();
    let mut keyed = keys.clone();
    keyed.sort();
    assert_eq!(keyed, specs);
    for key in &keys {
        let spec = key
            .strip_prefix("qstErasPrototype#400000459584dda3#")
            .unwrap();
        assert_eq!(spec.parse::<u64>().unwrap().to_string(), spec);
    }
}

#[then(
    "The Jedi Knight's Journey is keyed qstErasPrototype#400000459584dda3#16458619158024900853 and Masters of the Force qstErasPrototype#400000459584dda3#5623601407617973167"
)]
fn eras_keyed_by_name(world: &mut World) {
    assert_eq!(
        eras_row(world, JEDI_KNIGHT)["name"],
        json!("The Jedi Knight's Journey")
    );
    assert_eq!(eras_row(world, MOTF)["name"], json!("Masters of the Force"));
}

#[then(
    "era_mission holds a row keyed (qstErasPrototype#400000459584dda3#16458619158024900853, 17, qst.location.taris.class.jedi_knight.a_more_immediate_concern) and one keyed (qstErasPrototype#400000459584dda3#16458619158024900853, 17, qst.location.taris.class.jedi_knight.an_opportunity_too_good_to_pass_up)"
)]
#[then("no other row has either key")]
fn position_17_keyed(world: &mut World) {
    let [_, missions] = view_rows(&live_views(world));
    for mission in [
        "qst.location.taris.class.jedi_knight.a_more_immediate_concern",
        "qst.location.taris.class.jedi_knight.an_opportunity_too_good_to_pass_up",
    ] {
        let keyed = missions
            .iter()
            .filter(|r| r[0] == json!(JEDI_KNIGHT) && r[1] == json!(17) && r[2] == json!(mission))
            .count();
        assert_eq!(keyed, 1, "{mission}");
    }
}

#[then(
    "the eras row qstErasPrototype#400000459584dda3#5623601407617973167 and the rows qstErasPrototype#400000459584dda3#2733143729915639028 and qstErasPrototype#400000459584dda3#14201334780203198517 carry the 8.0 build as the one they last changed in"
)]
fn changed_in_80(world: &mut World) {
    for era in [MOTF, LOTS_IMPERIAL, LOTS_REPUBLIC] {
        assert_eq!(
            eras_row(world, era)["changed_in"],
            json!(LIVE_80.2),
            "{era}"
        );
    }
}

#[then("the row qstErasPrototype#400000459584dda3#16458619158024900853 carries the 7.9 build")]
fn changed_in_79(world: &mut World) {
    assert_eq!(eras_row(world, JEDI_KNIGHT)["changed_in"], json!(LIVE_79.2));
}

#[then(
    "the eras row qstErasPrototype#400000459584dda3#16458619158024900853 gives the name \"The Jedi Knight's Journey\", the en-us text of str.gui.quest#836109873447202"
)]
fn jedi_knight_named(world: &mut World) {
    let id: i64 = 836_109_873_447_202;
    let text = rows(
        world,
        &format!(
            "SELECT s.text FROM spice_string s JOIN spice_stb t ON t.content = s.content \
             WHERE t.table_name = 'str.gui.quest' AND t.locale = 'en-us' AND s.kind = 65 \
             AND s.id1 = {} AND s.id2 = {}",
            id & 0xFFFF_FFFF,
            id >> 32
        ),
    );
    assert_eq!(text, [[json!("The Jedi Knight's Journey")]]);
    assert_eq!(eras_row(world, JEDI_KNIGHT)["name"], text[0][0]);
}

#[then(
    "the row qstErasPrototype#400000459584dda3#5623601407617973167 gives the name \"Masters of the Force\""
)]
fn motf_named(world: &mut World) {
    assert_eq!(eras_row(world, MOTF)["name"], json!("Masters of the Force"));
}

#[then("every row of eras and era_mission is as it was, byte for byte, and none was rewritten")]
fn nothing_rewritten(world: &mut World) {
    assert_eq!(
        &view_rows(&live_views(world)),
        world.views_before.as_ref().unwrap()
    );
    let written = world.written.last().unwrap();
    for table in ["eras", "era_mission"] {
        for count in ["added", "rewritten", "removed"] {
            assert_eq!(
                written[table][count],
                json!(0),
                "{table} {count}: {written}"
            );
        }
    }
}

#[then(
    "eras gains the row qstErasPrototype#400000459584dda3#5623601407617973167, \"Masters of the Force\", order 10, requirement condition cnd.quests.eras.restrictions.motf, and era_mission gains its 6 rows"
)]
fn motf_gained(world: &mut World) {
    let [eras, missions] = world.views_before.as_ref().unwrap();
    assert!(!eras.iter().any(|r| r[0] == json!(MOTF)));
    assert!(!missions.iter().any(|r| r[0] == json!(MOTF)));
    let row = eras_row(world, MOTF);
    assert_eq!(row["name"], json!("Masters of the Force"));
    assert_eq!(row["era_order"], json!(10));
    assert_eq!(
        row["requirement"],
        json!("cnd.quests.eras.restrictions.motf")
    );
    assert_eq!(era_missions(world, MOTF).len(), 6);
}

#[then(
    "the rows qstErasPrototype#400000459584dda3#2733143729915639028 and qstErasPrototype#400000459584dda3#14201334780203198517 are rewritten, each giving the completed recap cdx.blurb.storytracker.legacy_of_the_sith.era_lots_completed"
)]
fn lots_rewritten(world: &mut World) {
    let [eras, _] = world.views_before.as_ref().unwrap();
    for era in [LOTS_IMPERIAL, LOTS_REPUBLIC] {
        let before = eras.iter().find(|r| r[0] == json!(era)).unwrap();
        let row = eras_row(world, era);
        let in_order: Vec<Value> = ERAS_COLUMNS.iter().map(|c| row[*c].clone()).collect();
        assert_ne!(in_order, *before, "{era}");
        assert_eq!(
            row["recap_completed"],
            json!("cdx.blurb.storytracker.legacy_of_the_sith.era_lots_completed")
        );
    }
}

#[then(
    "the era_mission rows at position 19 of qstErasPrototype#400000459584dda3#11661607608961078415 and of qstErasPrototype#400000459584dda3#16151398470398409866, and at position 68 of qstErasPrototype#400000459584dda3#2191632653863256112, are rewritten, each position's two missions with their ranks exchanged"
)]
fn ranks_exchanged(world: &mut World) {
    let [_, before] = world.views_before.as_ref().unwrap();
    for (era, position) in SWAPPED {
        let ranks = |rows: Vec<(i64, String, i64)>| {
            let mut at: Vec<(String, i64)> = rows
                .into_iter()
                .filter(|r| r.0 == position)
                .map(|r| (r.1, r.2))
                .collect();
            at.sort();
            at
        };
        let was = ranks(
            before
                .iter()
                .filter(|r| r[0] == json!(era))
                .map(|r| {
                    let mission = r[2].as_str().unwrap().to_owned();
                    (r[1].as_i64().unwrap(), mission, r[3].as_i64().unwrap())
                })
                .collect(),
        );
        let is = ranks(era_missions(world, era));
        assert_eq!(was.len(), 2, "{era}");
        let exchanged: Vec<(String, i64)> = was.iter().map(|(m, r)| (m.clone(), 3 - r)).collect();
        assert_eq!(is, exchanged, "{era} position {position}");
    }
}

#[then("every other row of eras and era_mission is left as it was, byte for byte")]
fn the_rest_unchanged(world: &mut World) {
    let [eras_before, missions_before] = world.views_before.clone().unwrap();
    let [eras, missions] = view_rows(&live_views(world));
    let touched_era = |r: &Vec<Value>| {
        [MOTF, LOTS_IMPERIAL, LOTS_REPUBLIC]
            .iter()
            .any(|e| r[0] == json!(e))
    };
    let touched_mission = |r: &Vec<Value>| {
        r[0] == json!(MOTF)
            || SWAPPED
                .iter()
                .any(|(era, position)| r[0] == json!(era) && r[1] == json!(position))
    };
    let kept = |rows: &[Vec<Value>], touched: &dyn Fn(&Vec<Value>) -> bool| {
        rows.iter()
            .filter(|r| !touched(r))
            .cloned()
            .collect::<Vec<_>>()
    };
    assert_eq!(kept(&eras, &touched_era), kept(&eras_before, &touched_era));
    assert_eq!(
        kept(&missions, &touched_mission),
        kept(&missions_before, &touched_mission)
    );
    // The views step rewrote exactly those rows and added the new ones.
    let written = world.written.last().unwrap();
    assert_eq!(
        [&written["eras"], &written["era_mission"]],
        [
            &json!({ "rows": 23, "added": 1, "rewritten": 2, "removed": 0 }),
            &json!({ "rows": 795, "added": 6, "rewritten": 6, "removed": 0 }),
        ]
    );
}

#[then("the two files' eras and era_mission tables hold the same rows, byte for byte")]
fn the_same_rows(world: &mut World) {
    let updated = view_rows(&live_views(world));
    let full = view_rows(world.second.as_ref().unwrap());
    assert_eq!(updated, full);
    assert_eq!((updated[0].len(), updated[1].len()), (23, 795));
}

#[then("eras holds 23 rows, over orders 1 to 10")]
fn eras_over_orders(world: &mut World) {
    let [eras, _] = view_rows(&live_views(world));
    assert_eq!(eras.len(), 23);
    let mut orders: Vec<i64> = eras.iter().map(|r| r[2].as_i64().unwrap()).collect();
    orders.sort_unstable();
    orders.dedup();
    assert_eq!(orders, (1..=10).collect::<Vec<i64>>());
}

/// The eras row `era` as the scenario reads it: name, order, visibility, requirement and recaps.
fn era_reads(world: &World, era: &str) -> Vec<Value> {
    let row = eras_row(world, era);
    ERAS_COLUMNS[1..8].iter().map(|c| row[*c].clone()).collect()
}

#[then(
    "the row keyed qstErasPrototype#400000459584dda3#16458619158024900853 is \"The Jedi Knight's Journey\", order 1, visibility condition cnd.global.is_knight, no requirement condition, codex recaps cdx.blurb.storytracker.origin.jk.era_origin_jk_overview, cdx.blurb.storytracker.origin.jk.era_origin_jk_inprogress and cdx.blurb.storytracker.origin.jk.era_origin_jk_completed"
)]
fn jedi_knight_row(world: &mut World) {
    assert_eq!(
        era_reads(world, JEDI_KNIGHT),
        [
            json!("The Jedi Knight's Journey"),
            json!(1),
            json!("cnd.global.is_knight"),
            Value::Null,
            json!("cdx.blurb.storytracker.origin.jk.era_origin_jk_overview"),
            json!("cdx.blurb.storytracker.origin.jk.era_origin_jk_inprogress"),
            json!("cdx.blurb.storytracker.origin.jk.era_origin_jk_completed"),
        ]
    );
}

#[then(
    "the row keyed qstErasPrototype#400000459584dda3#16853832845285691848 is \"Interlude\", order 2, visibility condition cnd.global.is_rep, requirement condition cnd.quests.eras.restrictions.pre_rothc_interlude, codex recaps cdx.blurb.storytracker.interlude.republic.era_interlude_republic_overview, era_interlude_republic_inprogress and era_interlude_republic_completed"
)]
fn interlude_row(world: &mut World) {
    let recap = |end: &str| {
        json!(format!(
            "cdx.blurb.storytracker.interlude.republic.era_interlude_republic_{end}"
        ))
    };
    assert_eq!(
        era_reads(world, INTERLUDE),
        [
            json!("Interlude"),
            json!(2),
            json!("cnd.global.is_rep"),
            json!("cnd.quests.eras.restrictions.pre_rothc_interlude"),
            recap("overview"),
            recap("inprogress"),
            recap("completed"),
        ]
    );
}

#[then(
    "the row keyed qstErasPrototype#400000459584dda3#10186152478970502608 is \"Knights of the Fallen Empire\", order 5, no visibility condition, requirement condition cnd.quests.eras.restrictions.kotfe"
)]
fn kotfe_row(world: &mut World) {
    let row = era_reads(world, KOTFE);
    assert_eq!(
        row[..4],
        [
            json!("Knights of the Fallen Empire"),
            json!(5),
            Value::Null,
            json!("cnd.quests.eras.restrictions.kotfe"),
        ]
    );
}

#[then(
    "the row keyed qstErasPrototype#400000459584dda3#5623601407617973167 is \"Masters of the Force\", order 10, no visibility condition, requirement condition cnd.quests.eras.restrictions.motf"
)]
fn motf_row(world: &mut World) {
    let row = era_reads(world, MOTF);
    assert_eq!(
        row[..4],
        [
            json!("Masters of the Force"),
            json!(10),
            Value::Null,
            json!("cnd.quests.eras.restrictions.motf"),
        ]
    );
}

#[then(
    "era_mission holds 66 rows for qstErasPrototype#400000459584dda3#16458619158024900853, over positions 1 to 65"
)]
fn jedi_knight_missions(world: &mut World) {
    let missions = era_missions(world, JEDI_KNIGHT);
    assert_eq!(missions.len(), 66);
    let mut positions: Vec<i64> = missions.iter().map(|m| m.0).collect();
    positions.dedup();
    assert_eq!(positions, (1..=65).collect::<Vec<i64>>());
}

#[then(
    "positions 1, 2 and 3 hold qst.location.tython.class.jedi_knight.attack_of_the_flesh_raiders, qst.location.tython.class.jedi_knight.high_tech_savages and qst.location.tython.class.jedi_knight.enemy_force, each at rank 1"
)]
fn first_three_positions(world: &mut World) {
    let missions = era_missions(world, JEDI_KNIGHT);
    let at = |p: i64| {
        missions
            .iter()
            .filter(|m| m.0 == p)
            .cloned()
            .collect::<Vec<_>>()
    };
    let tython = |name: &str| format!("qst.location.tython.class.jedi_knight.{name}");
    assert_eq!(at(1), [(1, tython("attack_of_the_flesh_raiders"), 1)]);
    assert_eq!(at(2), [(2, tython("high_tech_savages"), 1)]);
    assert_eq!(at(3), [(3, tython("enemy_force"), 1)]);
}

#[then(
    "position 17 holds qst.location.taris.class.jedi_knight.a_more_immediate_concern at rank 1 and qst.location.taris.class.jedi_knight.an_opportunity_too_good_to_pass_up at rank 2"
)]
fn position_17(world: &mut World) {
    let mut at: Vec<(i64, String, i64)> = era_missions(world, JEDI_KNIGHT)
        .into_iter()
        .filter(|m| m.0 == 17)
        .collect();
    at.sort_by_key(|m| m.2);
    let taris = |name: &str| format!("qst.location.taris.class.jedi_knight.{name}");
    assert_eq!(
        at,
        [
            (17, taris("a_more_immediate_concern"), 1),
            (17, taris("an_opportunity_too_good_to_pass_up"), 2),
        ]
    );
}

#[then("position 65 holds qst.location.open_world.republic.act_3.jedi_knight.doomsday")]
fn position_65(world: &mut World) {
    let at: Vec<(i64, String, i64)> = era_missions(world, JEDI_KNIGHT)
        .into_iter()
        .filter(|m| m.0 == 65)
        .collect();
    assert_eq!(
        at,
        [(
            65,
            "qst.location.open_world.republic.act_3.jedi_knight.doomsday".to_owned(),
            1
        )]
    );
}

#[then(
    "eras has no column for an era's state, and the row qstErasPrototype#400000459584dda3#16458619158024900853 gives no completion state"
)]
fn no_era_state(world: &mut World) {
    // The ledger's S8: an era's state is the server's. The table's columns are exactly the facts
    // FR-KESSEL-072 gives an era spec and the build it last changed in.
    assert_eq!(columns(world, "eras"), ERAS_COLUMNS.map(|c| json!(c)));
    let row = eras_row(world, JEDI_KNIGHT);
    let named: Vec<&str> = row.keys().map(String::as_str).collect();
    let mut expected = ERAS_COLUMNS.to_vec();
    expected.sort_unstable();
    assert_eq!(named, expected);
}

// FR-KESSEL-077: GSF ships, components and crew, decoded by the load's gsf step and published in
// the live line's views file.

/// The GSF fixture: the live 8.0 build 27318942's GSF units, cut on 2026-12-21.
const GSF: &str = "27318942-gsf";

/// The row names and FQNs the GSF scenarios name.
const RYCER: &str = "scFFShipsDataPrototype#4000004cd38cb78a#7092766420252289408";
const RAPID_FIRE: &str = "pweap_imp_striker_rapid_fire_scs.imp_striker.fighter_a";
const KOIOGRAN: &str = "eng_imp_striker_koiogran_scs.imp_striker.fighter_a";
const ASHY: &str = "scffCrewPrototype#4000004193325efa#2794945964843051730";
const RISHA: &str = "scffCrewPrototype#4000004193325efa#1008447627379505762";
/// The crew package only the infiltrator ships name.
const INFILTRATOR_PACKAGE: i64 = -1_948_357_924_299_688_865;

#[given(
    "a fixture cut from the live 8.0 build 27318942 (~/swtor/builds/27318942/Assets) that holds scFFShipsDataPrototype, scFFShipCostPrototype, pkg.spvp.striker, the 30 components MasterComponentMap lists for the F-T6 Rycer, and the IL-5 Ocula"
)]
#[given(
    "a fixture cut from the live 8.0 build 27318942 (~/swtor/builds/27318942/Assets) that holds scFFShipDefaultLoadoutsPrototype, MasterComponentMap and the F-T6 Rycer's components"
)]
#[given(
    "a fixture cut from the live 8.0 build 27318942 (~/swtor/builds/27318942/Assets) that holds pweap_imp_striker_rapid_fire_scs.imp_striker.fighter_a and scFFComponentsCostPrototype"
)]
#[given(
    "a fixture cut from the live 8.0 build 27318942 (~/swtor/builds/27318942/Assets) holding pweap_imp_striker_rapid_fire_scs.imp_striker.fighter_a, scFFComponentUpgradePackagesPrototype, its tal.spvp.laser.rapid_fire_laser.* talents and scFFComponentUpgradesCostPrototype, and their strings"
)]
#[given(
    "a fixture cut from the live 8.0 build 27318942 (~/swtor/builds/27318942/Assets) holding eng_imp_striker_koiogran_scs.imp_striker.fighter_a, abl.spvp.engine.koiogran, scFFComponentUpgradePackagesPrototype, its tal.spvp.engine.koiogran_turn.* talents and both cost prototypes, and their strings"
)]
#[given(
    "a fixture cut from the live 8.0 build 27318942 (~/swtor/builds/27318942/Assets) holding eng_imp_striker_koiogran_scs.imp_striker.fighter_a and abl.spvp.engine.koiogran"
)]
#[given(
    "a fixture cut from the live 8.0 build 27318942 (~/swtor/builds/27318942/Assets) that holds the 40 ships of scFFShipDataShips, among them the six whose stat package is pkg.spvp.infiltrator (ICA-X Tormentor, ICA-2B Frostburn, ICA-3A - Sable Claw, X7-Mirage, X5-Whisper and Banshee), and all 1,128 component copies, 168 of them on those six ships, and scffCrewPrototype and scffCrewPackagesPrototype"
)]
#[given(
    "a fixture cut from the live 8.0 build 27318942 (~/swtor/builds/27318942/Assets) that holds scffCrewPrototype, scffCrewPackagesPrototype and scFFShipsDataPrototype"
)]
fn the_gsf_fixture(world: &mut World) {
    kept_fixture(world, LIVE_80);
    world.install = fixtures(GSF);
}

/// Every row of the live line's views table `table`, by its key, its columns by name; a column
/// holding a JSON array or object is given parsed.
fn gsf_rows(world: &World, table: &str) -> std::collections::BTreeMap<String, Map<String, Value>> {
    let conn = Connection::open(live_views(world)).unwrap();
    let names = columns(world, table);
    rows_in(&conn, &format!("SELECT * FROM {table}"))
        .into_iter()
        .map(|row| {
            let row: Map<String, Value> = names
                .iter()
                .map(|n| n.as_str().unwrap().to_owned())
                .zip(row)
                .map(|(name, cell)| {
                    let parsed = cell
                        .as_str()
                        .filter(|t| t.starts_with('[') || t.starts_with('{'))
                        .map(|t| serde_json::from_str(t).unwrap());
                    (name, parsed.unwrap_or(cell))
                })
                .collect();
            let key = names[0].as_str().unwrap();
            (row[key].as_str().unwrap().to_owned(), row)
        })
        .collect()
}

/// The row keyed `key` of the live line's views table `table`.
fn gsf_row(world: &World, table: &str, key: &str) -> Map<String, Value> {
    gsf_rows(world, table)
        .remove(key)
        .unwrap_or_else(|| panic!("no {table} row {key}"))
}

/// The name of each published component, by FQN.
fn component_names(world: &World) -> std::collections::HashMap<String, String> {
    gsf_rows(world, "gsf_components")
        .into_iter()
        .map(|(fqn, row)| (fqn, row["name"].as_str().unwrap().to_owned()))
        .collect()
}

/// A recorded JSON column's text, as the views file holds it.
fn raw_column(world: &World, table: &str, column: &str, key: &str) -> String {
    let conn = Connection::open(live_views(world)).unwrap();
    let key_column = columns(world, table)[0].as_str().unwrap().to_owned();
    conn.query_row(
        &format!("SELECT {column} FROM {table} WHERE {key_column} = ?1"),
        [key],
        |r| r.get(0),
    )
    .unwrap()
}

/// The FQN of the build's object whose GUID is the 16 hexadecimal digits `guid`.
fn gsf_fqn(world: &World, guid: &str) -> String {
    let guid = u64::from_str_radix(guid, 16).unwrap().cast_signed();
    let fqn = rows(
        world,
        &format!(
            "SELECT o.fqn FROM spice_object o WHERE o.guid = {guid} AND o.content IN \
             (SELECT i.unit FROM spice_file f JOIN spice_unit_in i ON i.file = f.content \
             WHERE f.build = '{}')",
            LIVE_80.2
        ),
    );
    fqn[0][0].as_str().unwrap().to_owned()
}

/// The bytes of the build's unit whose FQN is `fqn`, from the scenario's byte store.
fn gsf_unit(world: &World, fqn: &str) -> Vec<u8> {
    let content = rows(
        world,
        &format!(
            "SELECT o.content FROM spice_object o WHERE o.fqn = '{fqn}' AND o.content IN \
             (SELECT i.unit FROM spice_file f JOIN spice_unit_in i ON i.file = f.content \
             WHERE f.build = '{}')",
            LIVE_80.2
        ),
    );
    store(world).get(content[0][0].as_str().unwrap()).unwrap()
}

#[then(
    "gsf_ships holds one row keyed scFFShipsDataPrototype#4000004cd38cb78a#7092766420252289408, named \"F-T6 Rycer\", whose description begins \"The ultimate Imperial dogfighter, the F-T6 Rycer (named for an ace Imperial pilot of the last war)\""
)]
fn the_rycer_row(world: &mut World) {
    let row = gsf_row(world, "gsf_ships", RYCER);
    assert_eq!(row["name"], json!("F-T6 Rycer"));
    let description = row["description"].as_str().unwrap();
    assert!(
        description.starts_with(
            "The ultimate Imperial dogfighter, the F-T6 Rycer (named for an ace Imperial pilot of the last war)"
        ),
        "{description}"
    );
}

#[then("its permission bit is 1683 and its stats save index 7")]
fn the_rycer_indexes(world: &mut World) {
    let row = gsf_row(world, "gsf_ships", RYCER);
    assert_eq!(
        (
            row["permission_bit"].clone(),
            row["stats_save_index"].clone()
        ),
        (json!(1683), json!(7))
    );
}

#[then("its faction is imp, as its components' FQNs (..._scs.imp_striker.fighter_a) name it")]
fn the_rycer_faction(world: &mut World) {
    assert_eq!(gsf_row(world, "gsf_ships", RYCER)["faction"], json!("imp"));
    // Its components, the published components of its ship, all name the Empire after _scs.
    let components: Vec<String> = gsf_rows(world, "gsf_components")
        .into_iter()
        .filter(|(_, row)| row["ship"] == json!(RYCER))
        .map(|(fqn, _)| fqn)
        .collect();
    assert!(!components.is_empty());
    assert!(
        components
            .iter()
            .all(|c| c.ends_with("_scs.imp_striker.fighter_a")),
        "{components:?}"
    );
}

#[then(
    "its class is striker, from pkg.spvp.striker, whose 44 chassis stats include STAT_cbt_health_max 1525, stat_spc_power_shields_max 4250, STAT_spc_power_shieldsregenrate 198, stat_spc_power_shields_recentlyconsumed_delay 6, stat_spc_power_blasters_max 110 and stat_spc_power_engines_max 125"
)]
fn the_rycer_chassis(world: &mut World) {
    let row = gsf_row(world, "gsf_ships", RYCER);
    assert_eq!(row["class"], json!("striker"));
    let stats = row["chassis_stats"].as_object().unwrap();
    assert_eq!(stats.len(), 44);
    for (member, value) in [
        ("STAT_cbt_health_max", 1525),
        ("stat_spc_power_shields_max", 4250),
        ("STAT_spc_power_shieldsregenrate", 198),
        ("stat_spc_power_shields_recentlyconsumed_delay", 6),
        ("stat_spc_power_blasters_max", 110),
        ("stat_spc_power_engines_max", 125),
    ] {
        assert_eq!(stats[member], json!(value), "{member}");
    }
    // Written in the STAT members' order, the shortest decimal of each f32.
    let raw = raw_column(world, "gsf_ships", "chassis_stats", RYCER);
    assert!(raw.starts_with(r#"{"STAT_cbt_health_max":1525,"#), "{raw}");
}

#[then("its price is 1,500 fleet requisition, and it is not a Cartel Market purchase")]
fn the_rycer_price(world: &mut World) {
    let row = gsf_row(world, "gsf_ships", RYCER);
    assert_eq!(
        (
            row["requisition_price"].clone(),
            row["cartel_market"].clone()
        ),
        (json!(1500), json!(0))
    );
}

#[then("the IL-5 Ocula's row says it is a Cartel Market purchase")]
fn the_ocula_is_mtx(world: &mut World) {
    let ships = gsf_rows(world, "gsf_ships");
    let ocula = ships
        .values()
        .find(|row| row["name"] == json!("IL-5 Ocula"))
        .unwrap();
    assert_eq!(ocula["cartel_market"], json!(1));
    assert_eq!(ocula["requisition_price"], Value::Null);
}

/// A loadout step's text, `in <slot> <name> at <position>[ and <name> at <position>]; ...`, as
/// (slot, name, position).
fn loadout_text(text: &str) -> Vec<(String, String, i64)> {
    let mut out = Vec::new();
    for part in text.split("; ") {
        let rest = part.trim().strip_prefix("in ").unwrap();
        let (slot, rest) = rest.split_once(' ').unwrap();
        for one in rest.split(" and ") {
            let (name, position) = one.rsplit_once(" at ").unwrap();
            let position = position.trim_start_matches("position ");
            out.push((slot.to_owned(), name.to_owned(), position.parse().unwrap()));
        }
    }
    out
}

/// A slot-map step's text, `in <slot> <name>, <name> and <name>; ...`, as (slot, names).
fn taken(text: &str) -> Vec<(String, Vec<String>)> {
    text.split("; ")
        .map(|part| {
            let rest = part.trim().strip_prefix("in ").unwrap();
            let (slot, rest) = rest.split_once(' ').unwrap();
            let names = rest
                .split(", ")
                .flat_map(|n| n.split(" and "))
                .map(str::to_owned)
                .collect();
            (slot.to_owned(), names)
        })
        .collect()
}

/// The Rycer's default loadout as (slot, component name, position), in its order.
fn rycer_loadout(world: &World) -> Vec<(String, String, i64)> {
    let names = component_names(world);
    let row = gsf_row(world, "gsf_ships", RYCER);
    row["default_loadout"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| {
            let fqn = e["component"].as_str().unwrap();
            (
                e["slot"].as_str().unwrap().to_owned(),
                names[fqn].clone(),
                e["position"].as_i64().unwrap(),
            )
        })
        .collect()
}

/// The components the Rycer can take, as (slot, component names), in its order.
fn rycer_slots(world: &World) -> Vec<(String, Vec<String>)> {
    let names = component_names(world);
    let row = gsf_row(world, "gsf_ships", RYCER);
    row["slots"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| {
            let components = e["components"]
                .as_array()
                .unwrap()
                .iter()
                .map(|c| names[c.as_str().unwrap()].clone())
                .collect();
            (e["slot"].as_str().unwrap().to_owned(), components)
        })
        .collect()
}

#[then(
    "the F-T6 Rycer's default loadout is: in conSlotEquipSCFFPrimaryWeapon Rapid-fire Laser Cannon at position 1 and Heavy Laser Cannon at 2; in conSlotEquipSCFFSecondaryWeapon Concussion Missiles at 3; in conSlotEquipSCFFShieldProjector Quick-Charge Shield at 4; in conSlotEquipSCFFEngine Koiogran Turn at 5"
)]
fn the_rycer_major_loadout(world: &mut World) {
    let expected = loadout_text(
        "in conSlotEquipSCFFPrimaryWeapon Rapid-fire Laser Cannon at position 1 and Heavy Laser Cannon at 2; in conSlotEquipSCFFSecondaryWeapon Concussion Missiles at 3; in conSlotEquipSCFFShieldProjector Quick-Charge Shield at 4; in conSlotEquipSCFFEngine Koiogran Turn at 5",
    );
    assert_eq!(rycer_loadout(world)[..5], expected[..]);
}

#[then(
    "in conSlotEquipSCFFCapacitor Range Capacitor at 1001; in conSlotEquipSCFFMagazine Regeneration Extender at 1002; in conSlotEquipSCFFReactor Turbo Reactor at 1003; in conSlotEquipSCFFThruster Power Thrusters at 1004"
)]
fn the_rycer_minor_loadout(world: &mut World) {
    let expected = loadout_text(
        "in conSlotEquipSCFFCapacitor Range Capacitor at 1001; in conSlotEquipSCFFMagazine Regeneration Extender at 1002; in conSlotEquipSCFFReactor Turbo Reactor at 1003; in conSlotEquipSCFFThruster Power Thrusters at 1004",
    );
    assert_eq!(rycer_loadout(world)[5..], expected[..]);
}

/// The Rycer's slot map holds each slot `text` names with those components, in that order.
fn takes(world: &World, text: &str) {
    let slots = rycer_slots(world);
    for (slot, names) in taken(text) {
        let held = slots.iter().find(|s| s.0 == slot).map(|s| &s.1);
        assert_eq!(held, Some(&names), "{slot}");
    }
}

#[then(
    "it can take in conSlotEquipSCFFPrimaryWeapon Rapid-fire Laser Cannon, Ion Cannon, Quad Laser Cannon and Heavy Laser Cannon; in conSlotEquipSCFFSecondaryWeapon Proton Torpedoes, Cluster Missiles and Concussion Missiles; in conSlotEquipSCFFEngine Retro Thrusters, Koiogran Turn, Weapon Power Converter and Barrel Roll; in conSlotEquipSCFFAuxSystem Primary Weapon Swap"
)]
fn the_rycer_takes_major(world: &mut World) {
    takes(
        world,
        "in conSlotEquipSCFFPrimaryWeapon Rapid-fire Laser Cannon, Ion Cannon, Quad Laser Cannon and Heavy Laser Cannon; in conSlotEquipSCFFSecondaryWeapon Proton Torpedoes, Cluster Missiles and Concussion Missiles; in conSlotEquipSCFFEngine Retro Thrusters, Koiogran Turn, Weapon Power Converter and Barrel Roll; in conSlotEquipSCFFAuxSystem Primary Weapon Swap",
    );
    // Slots come in conSlot member order: the primary weapon's first.
    assert_eq!(rycer_slots(world)[0].0, "conSlotEquipSCFFPrimaryWeapon");
}

#[then(
    "in conSlotEquipSCFFShieldProjector Charged Plating, Quick-Charge Shield, Directional Shield and Feedback Shield; in conSlotEquipSCFFReactor Turbo Reactor, Large Reactor and Regeneration Reactor; in conSlotEquipSCFFThruster Power Thrusters, Turning Thrusters, Speed Thrusters and Regeneration Thrusters"
)]
fn the_rycer_takes_defence(world: &mut World) {
    takes(
        world,
        "in conSlotEquipSCFFShieldProjector Charged Plating, Quick-Charge Shield, Directional Shield and Feedback Shield; in conSlotEquipSCFFReactor Turbo Reactor, Large Reactor and Regeneration Reactor; in conSlotEquipSCFFThruster Power Thrusters, Turning Thrusters, Speed Thrusters and Regeneration Thrusters",
    );
}

#[then(
    "in conSlotEquipSCFFCapacitor Damage Capacitor, Frequency Capacitor and Range Capacitor; in conSlotEquipSCFFMagazine Power Pool Extender, Munitions Capacity Extender, Efficient Targeting and Regeneration Extender"
)]
fn the_rycer_takes_minor(world: &mut World) {
    takes(
        world,
        "in conSlotEquipSCFFCapacitor Damage Capacitor, Frequency Capacitor and Range Capacitor; in conSlotEquipSCFFMagazine Power Pool Extender, Munitions Capacity Extender, Efficient Targeting and Regeneration Extender",
    );
}

#[then(
    "gsf_components holds one row keyed pweap_imp_striker_rapid_fire_scs.imp_striker.fighter_a, for the F-T6 Rycer, named \"Rapid-fire Laser Cannon\", whose description begins \"BlasTech's Spitfire rapid-fire laser cannon\""
)]
fn the_rapid_fire_row(world: &mut World) {
    let row = gsf_row(world, "gsf_components", RAPID_FIRE);
    assert_eq!(row["ship"], json!(RYCER));
    assert_eq!(row["name"], json!("Rapid-fire Laser Cannon"));
    let description = row["description"].as_str().unwrap();
    assert!(
        description.starts_with("BlasTech's Spitfire rapid-fire laser cannon"),
        "{description}"
    );
}

#[then("its type is scFFComponentPrimaryWeapon and its slot conSlotEquipSCFFPrimaryWeapon")]
fn the_rapid_fire_type(world: &mut World) {
    let row = gsf_row(world, "gsf_components", RAPID_FIRE);
    assert_eq!(row["type"], json!("scFFComponentPrimaryWeapon"));
    assert_eq!(row["slots"], json!(["conSlotEquipSCFFPrimaryWeapon"]));
}

#[then("its highest tier is 5 and it unlocks for 1,000 ship requisition")]
fn the_rapid_fire_tier_and_unlock(world: &mut World) {
    let row = gsf_row(world, "gsf_components", RAPID_FIRE);
    assert_eq!(
        (row["highest_tier"].clone(), row["unlock_cost"].clone()),
        (json!(5), json!(1000))
    );
}

#[then(
    "its base damage, firing arc and accuracy are each given as not in the client, citing P2 claim 64"
)]
fn the_rapid_fire_not_in_client(world: &mut World) {
    let raw = raw_column(world, "gsf_components", "not_in_client", RAPID_FIRE);
    assert_eq!(
        raw,
        r#"{"base_damage":"P2 claim 64","firing_arc":"P2 claim 64","accuracy":"P2 claim 64"}"#
    );
}

/// The tier `tier` of the component `fqn`'s upgrade tree.
fn tier(world: &World, fqn: &str, tier: i64) -> Value {
    let row = gsf_row(world, "gsf_components", fqn);
    row["upgrades"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["tier"] == json!(tier))
        .unwrap_or_else(|| panic!("{fqn} has no tier {tier}"))
        .clone()
}

/// The tier's cost and its choices as (choice, talent, name, stats).
fn choices(tier: &Value) -> (Value, Vec<(i64, Value, Value, Value)>) {
    let choices = tier["choices"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| {
            (
                c["choice"].as_i64().unwrap(),
                c["talent"].clone(),
                c["name"].clone(),
                c["stats"].clone(),
            )
        })
        .collect();
    (tier["cost"].clone(), choices)
}

const RAPID_TALENTS: &str = "tal.spvp.laser.rapid_fire_laser.";

#[then(
    "its tier 1 is tal.spvp.laser.rapid_fire_laser.tier_1, \"Increased Damage\", with stat_spc_damage 0.05, for 500 ship requisition"
)]
fn rapid_fire_tier_1(world: &mut World) {
    let talent = |end: &str| json!(format!("{RAPID_TALENTS}{end}"));
    assert_eq!(
        choices(&tier(world, RAPID_FIRE, 1)),
        (
            json!(500),
            vec![(
                1,
                talent("tier_1"),
                json!("Increased Damage"),
                json!({"stat_spc_damage": 0.05})
            )]
        )
    );
    // The stat is written as the shortest decimal of its f32.
    let raw = raw_column(world, "gsf_components", "upgrades", RAPID_FIRE);
    assert!(raw.contains(r#""stats":{"stat_spc_damage":0.05}"#), "{raw}");
    assert!(
        raw.starts_with(r#"[{"tier":1,"cost":500,"choices":[{"choice":1,"talent":"#),
        "{raw}"
    );
}

#[then(
    "tier 2 is tier_2, \"Reduced Power Cost\", with stat_spc_weapon_power_draw -0.1, for 1,250; and tier 3 is tier_3, \"Ignore Armor\", with stat_spc_armor_penetration 1.0, for 2,500"
)]
fn rapid_fire_tiers_2_3(world: &mut World) {
    let talent = |end: &str| json!(format!("{RAPID_TALENTS}{end}"));
    assert_eq!(
        choices(&tier(world, RAPID_FIRE, 2)),
        (
            json!(1250),
            vec![(
                1,
                talent("tier_2"),
                json!("Reduced Power Cost"),
                json!({"stat_spc_weapon_power_draw": -0.1})
            )]
        )
    );
    assert_eq!(
        choices(&tier(world, RAPID_FIRE, 3)),
        (
            json!(2500),
            vec![(
                1,
                talent("tier_3"),
                json!("Ignore Armor"),
                json!({"stat_spc_armor_penetration": 1})
            )]
        )
    );
}

#[then(
    "tier 4, for 5,000, offers choice 1, tier_4a, \"Increased Critical Hit Chance\", with STAT_spc_crit_chance 0.08, and choice 2, tier_4b, \"Improved Firing Arc and Tracking\", with stat_spc_firing_arc 1.0 and stat_spc_weapon_tracking_bonus 0.05"
)]
fn rapid_fire_tier_4(world: &mut World) {
    let talent = |end: &str| json!(format!("{RAPID_TALENTS}{end}"));
    assert_eq!(
        choices(&tier(world, RAPID_FIRE, 4)),
        (
            json!(5000),
            vec![
                (
                    1,
                    talent("tier_4a"),
                    json!("Increased Critical Hit Chance"),
                    json!({"STAT_spc_crit_chance": 0.08})
                ),
                (
                    2,
                    talent("tier_4b"),
                    json!("Improved Firing Arc and Tracking"),
                    json!({"stat_spc_firing_arc": 1, "stat_spc_weapon_tracking_bonus": 0.05})
                ),
            ]
        )
    );
}

#[then(
    "tier 5, for 7,500, offers choice 1, tier_5a, \"Increased Hull Damage\", with stat_spc_hull_efficiency 0.16, and choice 2, tier_5b, \"Increased Shield Damage\", with stat_spc_shield_efficiency 0.18"
)]
fn rapid_fire_tier_5(world: &mut World) {
    let talent = |end: &str| json!(format!("{RAPID_TALENTS}{end}"));
    assert_eq!(
        choices(&tier(world, RAPID_FIRE, 5)),
        (
            json!(7500),
            vec![
                (
                    1,
                    talent("tier_5a"),
                    json!("Increased Hull Damage"),
                    json!({"stat_spc_hull_efficiency": 0.16})
                ),
                (
                    2,
                    talent("tier_5b"),
                    json!("Increased Shield Damage"),
                    json!({"stat_spc_shield_efficiency": 0.18})
                ),
            ]
        )
    );
}

#[then(
    "gsf_components holds one row keyed eng_imp_striker_koiogran_scs.imp_striker.fighter_a, named \"Koiogran Turn\", of type scFFComponentEngine in slot conSlotEquipSCFFEngine, highest tier 3, unlocking for 750 ship requisition"
)]
fn the_koiogran_row(world: &mut World) {
    let row = gsf_row(world, "gsf_components", KOIOGRAN);
    assert_eq!(row["name"], json!("Koiogran Turn"));
    assert_eq!(row["type"], json!("scFFComponentEngine"));
    assert_eq!(row["slots"], json!(["conSlotEquipSCFFEngine"]));
    assert_eq!(row["highest_tier"], json!(3));
    assert_eq!(row["unlock_cost"], json!(750));
}

#[then(
    "its tier 0 is the ability abl.spvp.engine.koiogran, \"Koiogran Turn\", with cooldown_seconds 20"
)]
fn the_koiogran_ability(world: &mut World) {
    let row = gsf_row(world, "gsf_components", KOIOGRAN);
    let ability = &row["ability"];
    assert_eq!(ability["ability"], json!("abl.spvp.engine.koiogran"));
    assert_eq!(ability["name"], json!("Koiogran Turn"));
    let stats = ability["stats"].as_array().unwrap();
    assert!(
        stats.contains(&json!({"stat": "cooldown_seconds", "value": 20, "unlabelled": false})),
        "{stats:?}"
    );
    // The upgrade tree gives tier 0 too, its cost null, its choice the same ability.
    let zero = tier(world, KOIOGRAN, 0);
    assert_eq!(zero["cost"], Value::Null);
    assert_eq!(
        zero["choices"][0]["ability"],
        json!("abl.spvp.engine.koiogran")
    );
    assert_eq!(zero["choices"][0]["talent"], Value::Null);
}

#[then(
    "its tiers 1 and 2 are tal.spvp.engine.koiogran_turn.tier1 and tier2, for 500 and 1,250 ship requisition, and tier 3, for 5,000, offers tier3a, with stat_spc_engine_speed_multiplier 0.1, and tier3b, with stat_spc_turn_rate_modifier 0.1"
)]
fn the_koiogran_tiers(world: &mut World) {
    let talent = |end: &str| json!(format!("tal.spvp.engine.koiogran_turn.{end}"));
    for (t, end, cost) in [(1, "tier1", 500), (2, "tier2", 1250)] {
        let (paid, offered) = choices(&tier(world, KOIOGRAN, t));
        assert_eq!(paid, json!(cost));
        assert_eq!(offered.len(), 1);
        assert_eq!(offered[0].1, talent(end));
    }
    let (paid, offered) = choices(&tier(world, KOIOGRAN, 3));
    assert_eq!(paid, json!(5000));
    let offered: Vec<(i64, Value, Value)> = offered.into_iter().map(|c| (c.0, c.1, c.3)).collect();
    assert_eq!(
        offered,
        [
            (
                1,
                talent("tier3a"),
                json!({"stat_spc_engine_speed_multiplier": 0.1})
            ),
            (
                2,
                talent("tier3b"),
                json!({"stat_spc_turn_rate_modifier": 0.1})
            ),
        ]
    );
}

#[then(
    "the ability of eng_imp_striker_koiogran_scs.imp_striker.fighter_a gives its stat 0x0403, 1.0, by its id, marked unlabelled"
)]
fn the_koiogran_unlabelled_stat(world: &mut World) {
    let row = gsf_row(world, "gsf_components", KOIOGRAN);
    let stats = row["ability"]["stats"].as_array().unwrap().clone();
    assert!(
        stats.contains(&json!({"stat": "0x0403", "value": 1, "unlabelled": true})),
        "{stats:?}"
    );
    let raw = raw_column(world, "gsf_components", "ability", KOIOGRAN);
    assert!(
        raw.contains(r#"{"stat":"0x0403","value":1,"unlabelled":true}"#),
        "{raw}"
    );
}

#[then("gsf_ships holds 34 rows and none for the six infiltrator ships")]
fn thirty_four_ships(world: &mut World) {
    let ships = gsf_rows(world, "gsf_ships");
    assert_eq!(ships.len(), 34);
    for name in [
        "ICA-X Tormentor",
        "ICA-2B Frostburn",
        "ICA-3A - Sable Claw",
        "X7-Mirage",
        "X5-Whisper",
        "Banshee",
    ] {
        assert!(
            ships.values().all(|row| row["name"] != json!(name)),
            "{name}"
        );
    }
    assert!(
        ships
            .values()
            .all(|row| row["class"] != json!("infiltrator"))
    );
}

#[then(
    "gsf_components holds 960 rows and none for a component of ship code disabler_a, ambusher_b or combat_c, such as pweap_rep_infiltrator_burst_laser_scs.rep_infiltrator.disabler_a"
)]
fn nine_hundred_sixty_components(world: &mut World) {
    let components = gsf_rows(world, "gsf_components");
    assert_eq!(components.len(), 960);
    assert!(components.keys().all(|c| !c.ends_with(".disabler_a")
        && !c.ends_with(".ambusher_b")
        && !c.ends_with(".combat_c")));
    assert!(
        !components
            .contains_key("pweap_rep_infiltrator_burst_laser_scs.rep_infiltrator.disabler_a")
    );
}

#[then(
    "no gsf_crew row names the crew package -1948357924299688865, which only those six ships name, although that package lists npc.companion.spvp.republic.ashy among the Republic's defaults"
)]
fn no_infiltrator_package(world: &mut World) {
    let package = format!(
        "scffCrewPackagesPrototype#4000004d3f98ef2a#{}",
        INFILTRATOR_PACKAGE.cast_unsigned()
    );
    for row in gsf_rows(world, "gsf_crew").values() {
        for entry in row["default_in"].as_array().unwrap() {
            assert_ne!(entry["package"], json!(package));
        }
    }
    // Only the infiltrator ships name it: every ship naming it has stat package
    // pkg.spvp.infiltrator.
    let ships = kessel_decode::gsf::ships(&gsf_unit(world, "scFFShipsDataPrototype")).unwrap();
    let naming: Vec<&str> = ships
        .facts
        .iter()
        .filter(|f| f.name == "crew_package" && f.value == json!(INFILTRATOR_PACKAGE))
        .map(|f| f.thing.as_str())
        .collect();
    assert_eq!(naming.len(), 6, "{naming:?}");
    for ship in naming {
        let package = ships
            .facts
            .iter()
            .find(|f| f.thing == ship && f.name == "stat_package")
            .unwrap();
        assert_eq!(
            gsf_fqn(world, package.value.as_str().unwrap()),
            "pkg.spvp.infiltrator",
            "{ship}"
        );
    }
    // The package does list Ashy among the Republic's defaults, as the singleton holds it.
    let packages = kessel_decode::gsf::crew(&gsf_unit(world, "scffCrewPackagesPrototype")).unwrap();
    let ashy_key = json!(2_794_945_964_843_051_730_i64);
    assert!(packages.facts.iter().any(|f| f.thing == package
        && f.name.starts_with("default.1086966210362573345.")
        && f.value == ashy_key));
    assert_eq!(
        gsf_row(world, "gsf_crew", ASHY)["companion"],
        json!("npc.companion.spvp.republic.ashy")
    );
}

#[then(
    "gsf_crew holds one row keyed scffCrewPrototype#4000004193325efa#2794945964843051730 whose companion is npc.companion.spvp.republic.ashy and whose faction is rep, the faction of the 20 ships whose scFFShipFaction, 1086966210362573345, keys the by-faction list that holds it"
)]
fn the_ashy_row(world: &mut World) {
    let row = gsf_row(world, "gsf_crew", ASHY);
    assert_eq!(row["companion"], json!("npc.companion.spvp.republic.ashy"));
    assert_eq!(row["faction"], json!("rep"));
    // The by-faction row keyed 1086966210362573345 lists Ashy.
    let crew = kessel_decode::gsf::crew(&gsf_unit(world, "scffCrewPrototype")).unwrap();
    let list = "scffCrewPrototype#4000004199290345#1086966210362573345";
    assert!(crew.facts.iter().any(|f| f.thing == list
        && f.name.starts_with("member.")
        && f.value == json!(2_794_945_964_843_051_730_i64)));
    // The 20 ships with that scFFShipFaction give rep: those published, in their rows.
    let ships = kessel_decode::gsf::ships(&gsf_unit(world, "scFFShipsDataPrototype")).unwrap();
    let of_faction: Vec<&str> = ships
        .facts
        .iter()
        .filter(|f| f.name == "faction" && f.value == json!(1_086_966_210_362_573_345_i64))
        .map(|f| f.thing.as_str())
        .collect();
    assert_eq!(of_faction.len(), 20);
    let published = gsf_rows(world, "gsf_ships");
    let rows: Vec<&Map<String, Value>> = of_faction
        .iter()
        .filter_map(|ship| published.get(*ship))
        .collect();
    assert!(!rows.is_empty());
    assert!(
        rows.iter().all(|row| row["faction"] == json!("rep")),
        "{rows:?}"
    );
}

#[then(
    "its positions are scffCrewPosition_Engineering and scffCrewPosition_CoPilot, its passives tal.spvp.crew.engineering.weapon_power_pool and tal.spvp.crew.engineering.engine_power_efficiency, its active ability abl.spvp.crew.active.slicers_loop, and its experience cost 600"
)]
fn the_ashy_abilities(world: &mut World) {
    let row = gsf_row(world, "gsf_crew", ASHY);
    assert_eq!(
        row["positions"],
        json!(["scffCrewPosition_Engineering", "scffCrewPosition_CoPilot"])
    );
    assert_eq!(
        row["passives"],
        json!([
            "tal.spvp.crew.engineering.weapon_power_pool",
            "tal.spvp.crew.engineering.engine_power_efficiency"
        ])
    );
    assert_eq!(row["active"], json!("abl.spvp.crew.active.slicers_loop"));
    assert_eq!(row["experience_cost"], json!(600));
}

#[then(
    "it is the Republic's default Engineering crew member in the crew packages of the scouts, strike fighters, gunships and bombers, and their default CoPilot in the scouts' and strike fighters' packages"
)]
fn the_ashy_defaults(world: &mut World) {
    // Each crew package's class: that of the published ships naming it.
    let ships = kessel_decode::gsf::ships(&gsf_unit(world, "scFFShipsDataPrototype")).unwrap();
    let published = gsf_rows(world, "gsf_ships");
    let mut class_of = std::collections::HashMap::new();
    for fact in ships.facts.iter().filter(|f| f.name == "crew_package") {
        if let Some(row) = published.get(&fact.thing) {
            let package = format!(
                "scffCrewPackagesPrototype#4000004d3f98ef2a#{}",
                fact.value.as_i64().unwrap().cast_unsigned()
            );
            class_of.insert(package, row["class"].as_str().unwrap().to_owned());
        }
    }
    let mut defaults: Vec<(String, String)> = gsf_row(world, "gsf_crew", ASHY)["default_in"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| {
            (
                class_of[e["package"].as_str().unwrap()].clone(),
                e["position"].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    defaults.sort();
    let entry =
        |class: &str, position: &str| (class.to_owned(), format!("scffCrewPosition_{position}"));
    let mut expected = vec![
        entry("scout", "Engineering"),
        entry("striker", "Engineering"),
        entry("gunship", "Engineering"),
        entry("bomber", "Engineering"),
        entry("scout", "CoPilot"),
        entry("striker", "CoPilot"),
    ];
    expected.sort();
    assert_eq!(defaults, expected);
}

#[then(
    "the row keyed scffCrewPrototype#4000004193325efa#1008447627379505762 gives companion npc.companion.smuggler.risha, positions scffCrewPosition_Engineering and scffCrewPosition_CoPilot, passives tal.spvp.crew.engineering.engine_power_pool and tal.spvp.crew.engineering.weapon_power_pool, active ability abl.spvp.crew.active.servo_jammer, experience cost 600, and no crew package in which it is a default"
)]
fn the_risha_row(world: &mut World) {
    let row = gsf_row(world, "gsf_crew", RISHA);
    assert_eq!(row["companion"], json!("npc.companion.smuggler.risha"));
    assert_eq!(
        row["positions"],
        json!(["scffCrewPosition_Engineering", "scffCrewPosition_CoPilot"])
    );
    assert_eq!(
        row["passives"],
        json!([
            "tal.spvp.crew.engineering.engine_power_pool",
            "tal.spvp.crew.engineering.weapon_power_pool"
        ])
    );
    assert_eq!(row["active"], json!("abl.spvp.crew.active.servo_jammer"));
    assert_eq!(row["experience_cost"], json!(600));
    assert_eq!(row["default_in"], json!([]));
}

scenarios!("tests/features", fixtures = [world: World]);
