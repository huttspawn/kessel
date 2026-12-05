//! Runs the kessel app's producer scenarios from `tests/features/`: FR-KESSEL-028's build, archive
//! and file rows, FR-KESSEL-029's units and kinds, FR-KESSEL-030's delta, FR-KESSEL-048's rev 7
//! kinds and FR-KESSEL-051's files no kind matched.
//!
//! Each scenario loads an install with `kessel::load`, whose events run through a rannoch
//! Processor over test flows: each row event and each placement stores its row through
//! `unpack.store`, and each unit event stores its `spice_unit` row (content, kind and size, no
//! tree), as #438's real flows will once they decode. The rows and the events are then read
//! back from the store.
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
//! - `rev7/`, cut from the live install on 2026-12-05: the live fixtures' version.txt archive, and
//!   in archives named as the live ones holding them, these entries as they are: the smallest
//!   area.dat, Hutta's `cine_soundstage_hyperspace.dat`, `utest2.epp`, `lord_melicoste.fxe`,
//!   compilednative 14988206292365018106, `scriptdef.list`, `darkgreen.tiny.dds`, `z_giraffe.bnk`,
//!   streamed 16755947.wem, the en-us tatooine trooper .acb (two entries), the smallest .acb whose
//!   count begins 3C 00 (`cnv_alliance_masters_enigma_sc_a01_jedibiome_vign_nul.acb`, 60
//!   entries, 672,679 bytes), and kessel-proc's gr2, jba, mph, amx and clo fixtures' files; from
//!   `swtor_main_gfx_assets_1.tor` its smallest CWS movie (`galaxy_map/noise_3.swf`) and the PNG
//!   `tutorial.starfighter_hangar_cosmetics_pane3.dds`; the smaller plain UTF-8
//!   `dogfight_surface_` .fxspec; and metadata.bin and groupmanifest.bin.
//!
//! Neither install holds a zlib entry, so the zlib scenario writes one. The live install's one
//! scan that reads text as a name (a '.' at byte 70,663 of bucket 755) lies in a zstd payload,
//! and none lies in a stored one, so the printable-text scenario writes a bucket of its own. The
//! delta scenarios write a second build from the live fixtures with the entries they change. No
//! live file is told by a rev 6 rule and also matches a rev 7 one, nor matches two rev 7 kinds, so
//! those two scenarios write their files.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fmt::Write as _;
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use kessel::{Branch, Load, ty};
use kessel_spice::ByteStore;
use rannoch_core::{Config, Rannoch};
use rannoch_events::Events;
use rannoch_processor::{FlowDoc, Processor, Sig, check};
use rannoch_queue::{Queue, Settings};
use rstest_bdd_macros::{given, scenarios, then, when};
use rusqlite::Connection;
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};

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
/// The child flow a placements event fans its rows out to.
const UNIT_IN_ROW: u16 = 40;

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
    /// The `spice_check` rows the check gave.
    checked: Vec<Value>,
    /// Kept so a scenario's install directories live as long as it does.
    dirs: Vec<PathBuf>,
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
        checked: Vec::new(),
        dirs: Vec::new(),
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
    let dir = fresh_dir();
    for from in archives(&fixtures("live")) {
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

// The test flows and the spice a scenario loads into.

/// The spice tables a row event's flow stores, by the type of its events.
const TABLES: &[(u16, &str, &[&str])] = &[
    (
        ty::SPICE_BUILD,
        "spice_build",
        &[
            "build",
            "branch",
            "valid_ms",
            "apes_version",
            "code_changelist",
            "db_version",
            "steam_buildid",
        ],
    ),
    (
        ty::SPICE_ARCHIVE,
        "spice_archive",
        &["build", "archive", "file_tables", "file_count"],
    ),
    (
        ty::SPICE_FILE,
        "spice_file",
        &[
            "build",
            "archive",
            "key",
            "crc32",
            "compression",
            "packed_size",
            "size",
            "content",
            "head",
        ],
    ),
    (UNIT_IN_ROW, "spice_unit_in", &["file", "position", "unit"]),
];

/// Every unit event's type, and the extra field it carries.
const UNITS: &[(u16, Option<&str>)] = &[
    (ty::OBJECT, None),
    (ty::NODE, None),
    (ty::STB, Some("path")),
    (ty::CLIENT_GOM, None),
    (ty::PROTOTYPES_INFO, None),
    (ty::BUCKETS_INFO, None),
    (ty::VERSION_TXT, Some("branch")),
    (ty::AREA, None),
    (ty::ROOM, None),
    (ty::ACB, None),
    (ty::XML, None),
    (ty::FACEFX, None),
    (ty::SCPT, None),
    (ty::SDEF, None),
    (ty::DDS, None),
    (ty::BNK, None),
    (ty::WEM, None),
    (ty::GR2, None),
    (ty::JBA, None),
    (ty::MPH, None),
    (ty::AMX, None),
    (ty::CLO, None),
];

/// The test flows: a row flow per table, the placements' fan-out, and a flow per unit event
/// type storing its `spice_unit` row with no tree.
fn flows() -> Vec<(String, FlowDoc)> {
    let mut docs = Vec::new();
    for (ty, table, columns) in TABLES {
        let row: Map<String, Value> = columns
            .iter()
            .map(|c| ((*c).to_owned(), json!(format!("${c}"))))
            .collect();
        // A fanned-out row's item is typed string; a row event's row is an object.
        let item = if *ty == UNIT_IN_ROW { "string" } else { "any" };
        docs.push(json!({ "name": table, "ty": ty, "takes": { "row": item },
            "steps": [{ "do": "unpack.store", "with": { "store": { "table": table, "row": row } } }] }));
    }
    docs.push(
        json!({ "name": "spice_unit_in_list", "ty": ty::SPICE_UNIT_IN,
        "takes": { "spice_unit_in": "list<string>" },
        "steps": [{ "do": "emit", "next": { "ty": UNIT_IN_ROW, "each": "spice_unit_in",
            "shape": { "row": "$item" } } }] }),
    );
    for (ty, extra) in UNITS {
        let mut takes = json!({ "content": "string", "kind": "string", "size": "number" });
        if let Some(field) = extra {
            takes[*field] = json!("string");
        }
        docs.push(
            json!({ "name": format!("unit_{ty}"), "ty": ty, "takes": takes,
            "steps": [{ "do": "store", "with": { "store": { "table": "spice_unit",
                "row": { "content": "$content", "kind": "$kind", "size": "$size" } } } }] }),
        );
    }
    docs.into_iter()
        .map(|doc| {
            (
                format!("{}.json", doc["name"].as_str().unwrap()),
                serde_json::from_value(doc).unwrap(),
            )
        })
        .collect()
}

/// A spice for one scenario: its byte store and its database, migrated as the app's build
/// gathers rannoch's tables and spice's.
struct Spice {
    store: ByteStore,
    db: PathBuf,
}

impl Spice {
    fn new() -> Self {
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

    /// Loads the install at `assets` through the producer, the actions and the test flows,
    /// until every event has its 2.
    fn load(&self, assets: &Path, branch: Branch, valid: &str) {
        let docs = flows();
        let sigs: Vec<Sig> = serde_json::from_str(kessel_proc::SIGNATURES).unwrap();
        check(&docs, &sigs)
            .unwrap_or_else(|errors| panic!("the test flows: {}", errors.join("\n")));
        let flows =
            serde_json::to_string(&docs.into_iter().map(|d| d.1).collect::<Vec<_>>()).unwrap();
        let actions = kessel_proc::actions(&self.store, &self.db);
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .start_paused(true)
            .build()
            .unwrap();
        runtime.block_on(async {
            let processor =
                Arc::new(Processor::<u16, Value>::new(&flows, actions, self.conn()).unwrap());
            let (signal, wake) = tokio::sync::mpsc::unbounded_channel();
            let append = Events::new(self.conn(), signal).with_writes(processor.writes());
            let rannoch = Rannoch::<u16, Value>::open(Config {
                append: Some(Arc::new(append)),
                ..Config::default()
            })
            .unwrap();
            let settings = Settings::new(Duration::from_millis(100));
            let queue = Queue::start(self.conn(), wake, rannoch.sender(), processor, settings);
            let load = Load {
                assets,
                branch,
                valid,
                spice: &self.db,
                store: &self.store,
            };
            kessel::load(&load, &rannoch.sender()).unwrap();
            let reads = self.conn();
            let pending = "SELECT count(*) FROM _events e WHERE e.status = 0 AND NOT EXISTS \
                (SELECT 1 FROM _events r WHERE r.source = e.id AND r.status = 2)";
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
                        &format!("SELECT (SELECT count(*) FROM _events), ({pending})"),
                        [],
                        |r| Ok((r.get(0)?, r.get(1)?)),
                    )
                    .unwrap();
                if all > 0 && left == 0 {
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
        });
    }
}

/// Loads the scenario's install into its spice, made fresh when it has none.
fn load(world: &mut World) {
    let spice = world.spice.get_or_insert_with(Spice::new);
    world.since = spice
        .conn()
        .query_row("SELECT coalesce(max(rowid), 0) FROM _events", [], |r| {
            r.get(0)
        })
        .unwrap();
    spice.load(&world.install, world.branch, &world.valid);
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
    rows(
        world,
        &format!(
            "SELECT ty, data FROM _events WHERE source IS NULL AND status = 0 AND rowid > {}",
            world.since
        ),
    )
    .into_iter()
    .map(|r| {
        (
            u16::try_from(r[0].as_i64().unwrap()).unwrap(),
            serde_json::from_str(r[1].as_str().unwrap()).unwrap(),
        )
    })
    .collect()
}

/// The unit events of the last load.
fn unit_events(world: &World) -> Vec<Value> {
    sent(world)
        .into_iter()
        .filter(|(ty, _)| UNITS.iter().any(|u| u.0 == *ty))
        .map(|(_, data)| data)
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

fn bucket(n: u32) -> String {
    format!("/resources/systemgenerated/buckets/{n}.bkt")
}

fn node(guid: &str) -> String {
    format!("/resources/systemgenerated/prototypes/{guid}.node")
}

fn dialogue(locale: &str, fqn: &str) -> String {
    format!("/resources/{locale}/str/{}.stb", fqn.replace('.', "/"))
}

// FR-KESSEL-028: the build, its archives and its files.

#[given("an archive of the build")]
#[given("an archive of the live install")]
fn an_archive(world: &mut World) {
    LEG.clone_into(&mut world.archive);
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
    let (_, _, entries) = read_archive(&world.install.join(&world.archive));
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
    "spice_archive holds the archive's file table count and file count as its MYP header gives them"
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

#[given("the archive entry for /resources/en-us/str/abl.stb")]
#[given("the string table /resources/en-us/str/abl.stb")]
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
    assert_eq!(file_content(world, &world.path), Value::Null);
}

#[then("it has its spice_file row and no unit")]
#[then("it is not a unit of kind dds and gets its spice_file row and nothing more")]
#[then("metadata.bin has its spice_file row and no unit")]
#[then("groupmanifest.bin has its spice_file row and no unit")]
fn row_and_no_unit(world: &mut World) {
    assert_eq!(file_content(world, &world.path), Value::Null);
    let unit = sha256(&entry(&world.install, &world.path).bytes());
    let held = rows(
        world,
        &format!(
            "SELECT 1 FROM spice_unit WHERE content = '{unit}' UNION ALL SELECT 1 FROM spice_unit_in WHERE unit = '{unit}'"
        ),
    );
    assert!(held.is_empty(), "{} has a unit", world.path);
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
        .filter(|(ty, _)| *ty == ty::SPICE_BUILD)
        .map(|(_, data)| data)
        .collect();
    assert_eq!(builds.len(), 1);
    let row = builds[0]["row"].as_object().unwrap();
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

#[then(
    "the producer sends one event for each spice_archive row and each spice_file row of that archive"
)]
fn an_event_per_row(world: &mut World) {
    let of = |ty: u16| -> usize {
        sent(world)
            .iter()
            .filter(|(t, data)| *t == ty && data["row"]["archive"] == json!(world.archive))
            .count()
    };
    let (_, _, entries) = read_archive(&world.install.join(&world.archive));
    assert_eq!(of(ty::SPICE_ARCHIVE), 1);
    assert_eq!(of(ty::SPICE_FILE), entries.len());
    let stored = rows(
        world,
        &format!(
            "SELECT (SELECT count(*) FROM spice_archive WHERE archive = '{0}'), \
             (SELECT count(*) FROM spice_file WHERE archive = '{0}')",
            world.archive
        ),
    );
    assert_eq!(stored, [[json!(1), json!(entries.len())]]);
}

// FR-KESSEL-029: units and kinds.

/// Bucket 627 holds 686 objects (the bucket survey of 2026-12-04: 715,742 objects in all 997
/// live buckets, each cut from its header to its payload's end).
const BUCKET_627_OBJECTS: usize = 686;

#[given("a bucket file the build holds")]
#[given("an archive file whose bytes start with PBUK")]
fn a_bucket(world: &mut World) {
    world.path = bucket(627);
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
    world.path = bucket(n);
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

#[given(
    "an uncompressed payload holding printable text that does not start with a letter or digit"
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
    object.resize(object.len().next_multiple_of(8), 0);
    let mut bytes = b"PBUK\x02\0\0\0\x0c\0\0\0DBLB\x02\0\0\0\0\0\0\0\0\0\0\0".to_vec();
    bytes.extend_from_slice(b"DBLB\x02\0\0\0");
    bytes.extend_from_slice(&u32::try_from(object.len() + 8).unwrap().to_le_bytes());
    bytes.extend_from_slice(&[0; 4]);
    bytes.extend_from_slice(&object);
    bytes.extend_from_slice(&[0; 8]);
    assert_eq!(&bytes[TEXT_AT..TEXT_AT + text.len()], text.as_bytes());
    world.path = bucket(998);
    let e = Entry::zstd(kessel_proc::lookup3(&world.path), 3, &bytes);
    install(world, &[], &[("swtor_main_text_1.tor", vec![e])], false);
}

#[then("no unit is cut from that text")]
fn no_unit_from_text(world: &mut World) {
    let units = placed(world, &world.path);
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
    let paths: Vec<Value> = unit_events(world)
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
    // The .node is unchanged, so the new build sends its row and nothing else; its dialogue
    // table is still told a string table.
    let node_content = file_content(world, &world.path);
    let placements = sent(world)
        .into_iter()
        .filter(|(ty, data)| {
            *ty == ty::SPICE_UNIT_IN && data["spice_unit_in"][0]["file"] == node_content
        })
        .count();
    assert_eq!(placements, 0);
    assert!(file_content(world, &dialogue("en-us", CONVERSATION)).is_string());
}

// FR-KESSEL-030: the delta.

#[given("a build spice holds")]
fn a_build_spice_holds(world: &mut World) {
    world.install = fixtures("live");
    load(world);
}

#[given("a new build with a file whose key, crc32 and sha256 match a file of that build")]
fn an_unchanged_file(world: &mut World) {
    install(world, &[], &[], true);
    ABL.clone_into(&mut world.path);
}

#[then("that file adds its spice_file row and nothing else")]
fn only_its_row(world: &mut World) {
    let content = file_content(world, &world.path);
    assert!(content.is_string());
    for (ty, data) in sent(world) {
        if ty == ty::SPICE_UNIT_IN {
            assert_ne!(data["spice_unit_in"][0]["file"], content);
        }
        assert_ne!(data["content"], content);
    }
}

/// abl.stb's entry with the same key and crc32 and other bytes: abl.stb's with its last byte
/// changed.
fn changed_abl() -> (Entry, Vec<u8>) {
    let old = entry(&fixtures("live"), ABL);
    let mut bytes = old.bytes();
    *bytes.last_mut().unwrap() ^= 0xFF;
    (Entry::zstd(old.key, old.crc32, &bytes), bytes)
}

#[given(
    "a new build with a file whose key and crc32 match a file of that build and whose sha256 differs"
)]
#[given("a new build with a changed file")]
fn a_changed_file(world: &mut World) {
    if world.spice.is_none() {
        world.install = fixtures("live");
        load(world);
    }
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

#[then(
    "the producer sends one event holding that file's spice_unit_in rows as a list, and spice_unit_in holds a row for each unit of that file"
)]
fn placements_sent(world: &mut World) {
    let file = json!(sha256(&world.unit));
    let lists: Vec<Value> = sent(world)
        .into_iter()
        .filter(|(ty, data)| *ty == ty::SPICE_UNIT_IN && data["spice_unit_in"][0]["file"] == file)
        .map(|(_, data)| data["spice_unit_in"].clone())
        .collect();
    assert_eq!(lists.len(), 1);
    let units = placed(world, &world.path);
    assert_eq!(lists[0].as_array().unwrap().len(), units.len());
    assert_eq!(units.len(), 1);
}

#[given("a changed file holding a unit spice already holds")]
fn a_changed_file_with_a_held_unit(world: &mut World) {
    // mount.stb's entry holding abl.stb's bytes: a changed file whose one unit spice holds.
    world.install = fixtures("live");
    load(world);
    let abl = entry(&fixtures("live"), ABL).bytes();
    let mount = entry(&fixtures("live"), MOUNT);
    install(
        world,
        &[Entry::zstd(mount.key, mount.crc32, &abl)],
        &[],
        true,
    );
    MOUNT.clone_into(&mut world.path);
    world.unit = abl;
}

#[then("no unit event is sent for that unit")]
fn no_unit_event(world: &mut World) {
    let content = sha256(&world.unit);
    assert_eq!(placed(world, &world.path)[0].1, content);
    assert!(
        unit_events(world)
            .iter()
            .all(|e| e["content"] != json!(content))
    );
}

#[given("a changed file holding a unit spice does not hold")]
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

/// The unit events of the last load for the scenario's unit.
fn events_for_unit(world: &World) -> Vec<Value> {
    let content = json!(sha256(&world.unit));
    unit_events(world)
        .into_iter()
        .filter(|e| e["content"] == content)
        .collect()
}

#[then("one event is sent for that unit, carrying its content hash, its kind and its size")]
fn one_unit_event(world: &mut World) {
    let events = events_for_unit(world);
    assert_eq!(events.len(), 1);
    assert_eq!(events[0]["kind"], json!("stb"));
    assert_eq!(events[0]["size"], json!(world.unit.len()));
}

#[then("the event sent for that unit carries none of the unit's bytes")]
fn no_bytes(world: &mut World) {
    let events = events_for_unit(world);
    assert_eq!(events.len(), 1);
    let fields = events[0].as_object().unwrap();
    let mut names: Vec<&str> = fields.keys().map(String::as_str).collect();
    names.sort_unstable();
    assert_eq!(names, ["content", "kind", "path", "size"]);
    assert!(fields.values().all(|v| !v.is_array()));
    assert!(events[0].to_string().len() < 200);
}

#[then("the byte store holds that unit's bytes under its content hash")]
fn bytes_written(world: &mut World) {
    assert_eq!(store(world).get(&sha256(&world.unit)).unwrap(), world.unit);
}

#[given("spice holds no build")]
fn no_build(world: &mut World) {
    world.install = fixtures("live");
    assert!(world.spice.is_none());
}

#[then("an event is sent for every unit of the build")]
fn every_unit_sent(world: &mut World) {
    let mut placed: Vec<String> = rows(world, "SELECT DISTINCT unit FROM spice_unit_in")
        .into_iter()
        .map(|r| r[0].as_str().unwrap().to_owned())
        .collect();
    let mut events: Vec<String> = unit_events(world)
        .into_iter()
        .map(|e| e["content"].as_str().unwrap().to_owned())
        .collect();
    placed.sort();
    events.sort();
    assert!(placed.len() > BUCKET_627_OBJECTS);
    assert_eq!(events, placed);
}

#[given("a changed string table /resources/en-us/str/abl.stb whose unit spice does not hold")]
fn abl_not_held(world: &mut World) {
    world.install = fixtures("live");
    ABL.clone_into(&mut world.path);
    world.unit = entry(&world.install, ABL).bytes();
}

#[then("its unit event carries /resources/en-us/str/abl.stb as its path")]
fn carries_its_path(world: &mut World) {
    let events = events_for_unit(world);
    assert_eq!(events.len(), 1);
    assert_eq!(events[0]["path"], json!(ABL));
}

#[given("a version.txt unit spice does not hold")]
fn version_not_held(world: &mut World) {
    world.install = fixtures("live");
    world.unit = entry(&world.install, VERSION).bytes();
}

#[then("its unit event carries the branch live")]
fn carries_the_branch(world: &mut World) {
    let events = events_for_unit(world);
    assert_eq!(events.len(), 1);
    assert_eq!(events[0]["kind"], json!("version_txt"));
    assert_eq!(events[0]["branch"], json!("live"));
}

#[given("a changed bucket file holding several objects")]
fn a_new_bucket(world: &mut World) {
    world.install = fixtures("live");
    world.path = bucket(627);
}

#[then("its spice_unit_in event fans out one child event per row")]
fn fans_out(world: &mut World) {
    let file = file_content(world, &world.path);
    let parent = rows(
        world,
        &format!(
            "SELECT id, json_array_length(data, '$.spice_unit_in') FROM _events \
             WHERE ty = {} AND source IS NULL AND json_extract(data, '$.spice_unit_in[0].file') = {file}",
            ty::SPICE_UNIT_IN
        ),
    );
    assert_eq!(parent.len(), 1);
    let (id, n) = (
        parent[0][0].as_str().unwrap(),
        parent[0][1].as_i64().unwrap(),
    );
    let children = rows(
        world,
        &format!(
            "SELECT count(*) FROM _events WHERE source = '{id}' AND ty = {UNIT_IN_ROW} AND status = 0"
        ),
    );
    assert_eq!(n, i64::try_from(BUCKET_627_OBJECTS).unwrap());
    assert_eq!(children, [[json!(n)]]);
}

#[given("the kessel app crate")]
fn the_crate(world: &mut World) {
    world.install = fixtures("live");
}

#[when("its public items are listed")]
fn public_items(world: &mut World) {
    load(world);
}

#[then("the event type numbers the producer sends are among them as constants")]
fn tys_are_public(world: &mut World) {
    let rows = [
        ty::SPICE_BUILD,
        ty::SPICE_ARCHIVE,
        ty::SPICE_FILE,
        ty::SPICE_UNIT_IN,
    ];
    let public: Vec<u16> = rows.into_iter().chain(UNITS.iter().map(|u| u.0)).collect();
    let sent: std::collections::BTreeSet<u16> = sent(world).into_iter().map(|e| e.0).collect();
    // The live fixtures hold every rev 6 kind, and some of the rev 7 ones.
    let rev6 = UNITS[..7].iter().map(|u| u.0);
    assert!(
        rows.into_iter().chain(rev6).all(|t| sent.contains(&t)),
        "sent {sent:?}"
    );
    assert!(sent.iter().all(|t| public.contains(t)));
}

// FR-KESSEL-048: the rev 7 kinds, told by their bytes.

const AREA_DAT: &str = "/resources/world/areas/4611686334870800048/area.dat";
const ROOM_DAT: &str = "/resources/world/areas/4611686019802841877/cine_soundstage_hyperspace.dat";
const EPP: &str = "/resources/gamedata/epp/test/jwalker/utest2.epp";
const FXE: &str =
    "/resources/en-us/fxe/cnv/location/belsavis/class/sith_warrior/lord_melicoste.fxe";
const SCPT: &str = "/resources/systemgenerated/compilednative/14988206292365018106";
const SDEF: &str = "/resources/systemgenerated/scriptdef.list";
const DDS: &str = "/resources/art/defaultassets/darkgreen.tiny.dds";
const BNK: &str = "/resources/bnk2/z_giraffe.bnk";
const WEM: &str = "/resources/bnk2/streamed/16755947.wem";
const ACB: &str = "/resources/en-us/bnk2/cnv_location_tatooine_class_trooper_republic_trooper.acb";
/// The live install's smallest .acb whose u64 count begins 3C 00.
const ACB_3C: &str =
    "/resources/en-us/bnk2/cnv_alliance_masters_enigma_sc_a01_jedibiome_vign_nul.acb";
const GR2: &str = "/resources/art/dynamic/face/model/face_gemask38_bmn_archetype.gr2";
const JBA: &str = "/resources/anim/placeable/envraidsoaplatform/ad_offset_down_up.jba";
const MPH: &str = "/resources/anim/placeable/taxi_neu_ship_small_02/anim_library.mph";
const AMX: &str = "/resources/anim/creature/banthaboss/creature_loco_cnv.mph.amx";
const CLO: &str = "/resources/art/dynamic/creature/model/acklay_swampacklay_a01.clo";
const MOVIE: &str = "/resources/gfx/placeables/galaxy_map/noise_3.swf";
const PNG: &str = "/resources/gfx/tutorials/tutorial.starfighter_hangar_cosmetics_pane3.dds";
const FXSPEC: &str =
    "/resources/art/fx/fxspec/environments/manaan_main/dogfight_surface_1v1_rep_chase_imp.fxspec";
/// The written file whose bytes match two rev 7 kinds.
const TWO_KINDS: &str = "/resources/two_kinds.bin";

/// Looks at the rev 7 fixtures' file `path`, whose bytes start `start`, and gives its bytes.
fn rev7_file(world: &mut World, path: &str, start: &[u8]) -> Vec<u8> {
    world.install = fixtures("rev7");
    path.clone_into(&mut world.path);
    let bytes = entry(&world.install, path).bytes();
    assert!(
        bytes.starts_with(start),
        "{path} starts {:02x?}",
        &bytes[..8]
    );
    bytes
}

/// Asserts the scenario's file is one unit of `kind`, placed at position 0.
fn one_of(world: &World, kind: &str) {
    assert_eq!(one_unit_kind(world, &world.path), kind);
}

#[given(
    "an area.dat file from the live install, whose decompressed bytes start 18 00 00 00 and carry AREA_DAT_BINARY_FORMAT_ from byte 4"
)]
fn given_area(world: &mut World) {
    rev7_file(world, AREA_DAT, b"\x18\0\0\0AREA_DAT_BINARY_FORMAT_");
}

#[then("it is one unit of kind area")]
fn one_area(world: &mut World) {
    one_of(world, "area");
}

#[given(
    "a room .dat file from the live install, whose decompressed bytes start 18 00 00 00 and carry ROOM_DAT_BINARY_FORMAT_ from byte 4"
)]
fn given_room(world: &mut World) {
    rev7_file(world, ROOM_DAT, b"\x18\0\0\0ROOM_DAT_BINARY_FORMAT_");
}

#[then("it is one unit of kind room")]
fn one_room(world: &mut World) {
    one_of(world, "room");
}

#[given("an .epp file from the live install, whose decompressed bytes start FF FE 3C 00")]
fn given_xml(world: &mut World) {
    rev7_file(world, EPP, &[0xFF, 0xFE, 0x3C, 0x00]);
}

#[then("it is one unit of kind xml")]
fn one_xml(world: &mut World) {
    one_of(world, "xml");
}

#[given("an .fxe file from the live install, whose decompressed bytes start FACE")]
fn given_facefx(world: &mut World) {
    rev7_file(world, FXE, b"FACE");
}

#[then("it is one unit of kind facefx")]
fn one_facefx(world: &mut World) {
    one_of(world, "facefx");
}

#[given("a compilednative script from the live install, whose decompressed bytes start SCPT")]
fn given_scpt(world: &mut World) {
    rev7_file(world, SCPT, b"SCPT");
}

#[then("it is one unit of kind scpt")]
fn one_scpt(world: &mut World) {
    one_of(world, "scpt");
}

#[given("scriptdef.list from the live install, whose decompressed bytes start SDEF")]
fn given_sdef(world: &mut World) {
    rev7_file(world, SDEF, b"SDEF");
}

#[then("it is one unit of kind sdef")]
fn one_sdef(world: &mut World) {
    one_of(world, "sdef");
}

#[given("a .dds texture from the live install, whose decompressed bytes start 'DDS '")]
fn given_dds(world: &mut World) {
    rev7_file(world, DDS, b"DDS ");
}

#[then("it is one unit of kind dds")]
fn one_dds(world: &mut World) {
    one_of(world, "dds");
}

#[given("a .bnk Wwise bank from the live install, whose decompressed bytes start BKHD")]
fn given_bnk(world: &mut World) {
    rev7_file(world, BNK, b"BKHD");
}

#[then("it is one unit of kind bnk")]
fn one_bnk(world: &mut World) {
    one_of(world, "bnk");
}

#[given(
    "a streamed .wem from the live install, whose decompressed bytes start RIFF and carry WAVE at byte 8"
)]
fn given_wem(world: &mut World) {
    let bytes = rev7_file(world, WEM, b"RIFF");
    assert_eq!(&bytes[8..12], b"WAVE");
}

#[then("it is one unit of kind wem")]
fn one_wem(world: &mut World) {
    one_of(world, "wem");
}

#[given("a .gr2 model from the live install, whose decompressed bytes start GAWB")]
fn given_gr2(world: &mut World) {
    rev7_file(world, GR2, b"GAWB");
}

#[then("it is one unit of kind gr2")]
fn one_gr2(world: &mut World) {
    one_of(world, "gr2");
}

#[given("a .jba animation from the live install, whose decompressed bytes start JAWB")]
fn given_jba(world: &mut World) {
    rev7_file(world, JBA, b"JAWB");
}

#[then("it is one unit of kind jba")]
fn one_jba(world: &mut World) {
    one_of(world, "jba");
}

#[given("a .mph rig from the live install, whose decompressed bytes start MAWB")]
fn given_mph(world: &mut World) {
    rev7_file(world, MPH, b"MAWB");
}

#[then("it is one unit of kind mph")]
fn one_mph(world: &mut World) {
    one_of(world, "mph");
}

#[given("an .amx file from the live install, whose decompressed bytes start 'AMX '")]
fn given_amx(world: &mut World) {
    rev7_file(world, AMX, b"AMX ");
}

#[then("it is one unit of kind amx")]
fn one_amx(world: &mut World) {
    one_of(world, "amx");
}

#[given("a .clo cloth file from the live install, whose decompressed bytes start OLCB")]
fn given_clo(world: &mut World) {
    rev7_file(world, CLO, b"OLCB");
}

#[then("it is one unit of kind clo")]
fn one_clo(world: &mut World) {
    one_of(world, "clo");
}

#[given(
    "a voice-over .acb from the live install, whose decompressed bytes are a u64 count whose records of name, NUL, u64 size and u64 offset tile the file exactly, each record's offset at RIFF"
)]
fn given_acb(world: &mut World) {
    rev7_file(world, ACB, &[2, 0, 0, 0, 0, 0, 0, 0]);
}

#[given("a voice-over .acb from the live install whose u64 record count begins 3C 00")]
fn given_acb_3c(world: &mut World) {
    rev7_file(world, ACB_3C, &[0x3C, 0, 0, 0, 0, 0, 0, 0]);
}

#[then("it is one unit of kind acb")]
fn one_acb(world: &mut World) {
    one_of(world, "acb");
}

#[given(
    "an environments/manaan_main/dogfight_surface_ .fxspec from the live install, shipped as plain UTF-8"
)]
fn given_fxspec(world: &mut World) {
    let bytes = rev7_file(world, FXSPEC, b"<");
    assert!(String::from_utf8(bytes).is_ok());
}

#[given(
    "a Scaleform movie in swtor_main_gfx_assets_1.tor from the live install, whose decompressed bytes start CWS"
)]
fn given_movie(world: &mut World) {
    rev7_file(world, MOVIE, b"CWS");
    let gfx = fixtures("rev7").join("swtor_main_gfx_assets_1.tor");
    assert!(
        read_archive(&gfx)
            .2
            .iter()
            .any(|e| e.key == kessel_proc::lookup3(MOVIE))
    );
}

#[given(
    "gfx/tutorials/tutorial.starfighter_hangar_cosmetics_pane3.dds from the live install, whose bytes are a PNG"
)]
fn given_png(world: &mut World) {
    rev7_file(world, PNG, b"\x89PNG\r\n\x1a\n");
}

#[given("an archive of the live install holding metadata.bin")]
fn given_metadata(world: &mut World) {
    rev7_file(world, "metadata.bin", b"");
}

#[given("an archive of the live install holding groupmanifest.bin")]
fn given_groupmanifest(world: &mut World) {
    rev7_file(world, "groupmanifest.bin", b"");
}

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
    one_of(world, "stb");
}

#[given("a file whose bytes match two rev 7 kinds")]
fn two_kinds(world: &mut World) {
    // A container of 60 entries, each an 8-byte RIFF: acb's tiling, and xml's 3C 00.
    let count = 60_u64;
    let records = 8 + count * 18;
    let mut bytes = count.to_le_bytes().to_vec();
    for i in 0..count {
        bytes.extend_from_slice(b"a\0");
        bytes.extend_from_slice(&8_u64.to_le_bytes());
        bytes.extend_from_slice(&(records + 8 * i).to_le_bytes());
    }
    for _ in 0..count {
        bytes.extend_from_slice(b"RIFF\0\0\0\0");
    }
    assert!(bytes.starts_with(&[0x3C, 0x00]));
    let file = Entry::zstd(kessel_proc::lookup3(TWO_KINDS), 0, &bytes);
    install(
        world,
        &[],
        &[("swtor_main_two_kinds_1.tor", vec![file])],
        false,
    );
    TWO_KINDS.clone_into(&mut world.path);
}

#[then(
    "it takes the kind that comes first in the order area, room, acb, xml, facefx, scpt, sdef, dds, bnk, wem, gr2, jba, mph, amx, clo"
)]
fn takes_the_first(world: &mut World) {
    one_of(world, "acb");
}

// FR-KESSEL-051: the files no kind matched, in the check.

#[given("a loaded build holding /resources/global.dep, which no kind matches")]
fn a_loaded_build(world: &mut World) {
    GLOBAL_DEP.clone_into(&mut world.path);
    load(world);
}

#[when("the check runs")]
fn the_check_runs(world: &mut World) {
    let spice = world.spice.as_ref().unwrap();
    let build = rows(
        world,
        "SELECT build FROM spice_build ORDER BY rowid DESC LIMIT 1",
    );
    let input = json!({ "build": build[0][0] });
    let actions = kessel_proc::actions(&spice.store, &spice.db);
    let check = actions.iter().find(|a| a.sig().action == "check").unwrap();
    let gave = check.run(&Value::Null, input.as_object().unwrap()).unwrap();
    world
        .checked
        .clone_from(gave["spice_check"].as_array().unwrap());
}

#[then("spice_check counts it under its first four bytes")]
fn counted_by_head(world: &mut World) {
    let bytes = entry(&world.install, &world.path).bytes();
    let head = format!("{:08x}", u32::from_be_bytes(bytes[..4].try_into().unwrap()));
    let files = rows(
        world,
        &format!("SELECT count(*) FROM spice_file WHERE head = '{head}'"),
    );
    let row = world
        .checked
        .iter()
        .find(|r| r["check"] == "unmatched" && r["subject"] == head.as_str())
        .unwrap_or_else(|| panic!("no unmatched row for {head}: {:?}", world.checked));
    assert_eq!(row["found"], files[0][0]);
    assert_eq!(
        (&row["expected"], &row["missing"]),
        (&Value::Null, &Value::Null)
    );
}

scenarios!("tests/features", fixtures = [world: World]);
