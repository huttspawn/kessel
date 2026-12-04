//! Runs kessel-proc's scenarios from `tests/features/`: FR-KESSEL-031's objects, FR-KESSEL-034's
//! string tables, FR-KESSEL-035's client.gom and FR-KESSEL-036's registers.
//!
//! Each scenario writes its unit's bytes to a byte store and sends the unit's event through a
//! rannoch Processor running the crate's actions over test flows; each row reaches a flow of its
//! own, `unpack.store`, as spice's real flows (#438) will run them. `unpack` here is a stand-in
//! for kessel-proc's own (#436). The rows are then read back from the store.
//!
//! The fixtures in `tests/fixtures/` were cut from the live install (~/swtor/Assets, version.txt
//! 3106.1.2 / 1078953 / 20261107163121) on 2026-12-04:
//! - `*.obj`: one bucket object each, from its header to its payload's end:
//!   `abl.sith_warrior.ravage` (125.bkt), `itmRatingTablePrototype` (351.bkt), `emt.cold` (82.bkt,
//!   decimal-guid), `phs.all` (354.bkt, described), `pth.space_combat.m06` (7.bkt, an empty
//!   stream), and the Republic fleet lobby `vendor_guild_registrar` (158.bkt, one glommed class id).
//! - `conversation.node`: the install's smallest prototype, 16141005784235985217.node.
//! - `version.txt`, `buckets.info`, `mount.stb`, `title.stb` and `darth_malgus.stb`
//!   (cnv/location/flashpoint/shared/ilum/multi): whole files.
//! - `abl.stb`: the first three entries of /resources/en-us/str/abl.stb, as a table of their own
//!   (texts as they are, offsets rewritten).
//! - `prototypes.info`: its header, the first three records of each flag, and D3; the count
//!   keeps its CA form, set to the nine records.
//! - `client.gom`: 'DBLB' and version, the first instance, enum, field, association and class
//!   (with up to six property refs) records with their padding, and the zero length.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use kessel_spice::ByteStore;
use rannoch_core::{Config, Event, Rannoch, Status};
use rannoch_events::Events;
use rannoch_processor::{Action, FlowDoc, Processor, Sig, check};
use rannoch_queue::{Queue, Settings};
use rstest_bdd_macros::{given, scenarios, then, when};
use rusqlite::Connection;
use serde_json::{Map, Value, json};
use uuid::Uuid;

/// What a scenario holds between its steps.
#[derive(Default)]
struct World {
    /// The unit's bytes and, for a string table, its path.
    unit: Vec<u8>,
    path: String,
    /// The store the unit's rows were written to.
    db: Option<Connection>,
}

#[rstest::fixture]
fn world() -> World {
    World::default()
}

fn fixture(name: &str) -> Vec<u8> {
    fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(name),
    )
    .unwrap()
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

/// Each spice table a test flow stores, with the `ty` of its row flow and its columns.
const TABLES: &[(u16, &str, &[&str])] = &[
    (
        20,
        "spice_object",
        &[
            "content",
            "guid",
            "fqn",
            "kind",
            "layout",
            "payload_flag",
            "template_id",
            "stream_class_id",
            "field_count",
            "guid_proved",
        ],
    ),
    (
        21,
        "spice_object_class",
        &["content", "position", "class_id"],
    ),
    (
        22,
        "spice_stb",
        &["content", "locale", "path", "table_name"],
    ),
    (
        23,
        "spice_string",
        &["content", "id1", "id2", "kind", "flags", "version", "text"],
    ),
    (
        24,
        "spice_gom_type",
        &[
            "gom",
            "id",
            "kind",
            "name_hash",
            "flags",
            "parent1",
            "parent2",
            "declared_tag",
        ],
    ),
    (
        25,
        "spice_gom_field_of",
        &["gom", "class_id", "position", "field_id"],
    ),
    (26, "spice_gom_member", &["gom", "enum_id", "index", "name"]),
    (27, "spice_prototype", &["pinf", "guid", "flag"]),
    (
        28,
        "spice_bucket_listed",
        &["pbck", "position", "bucket_name"],
    ),
];

/// A step that calls `action`, sending its row to `to` and each item of each list to its flow.
fn reader(
    name: &str,
    ty: u16,
    takes: &Value,
    action: &str,
    row: Option<&str>,
    lists: &[&str],
) -> Value {
    let to = |table: &str| TABLES.iter().find(|t| t.1 == table).unwrap().0;
    let mut steps = vec![json!({ "do": action })];
    if let Some(table) = row {
        steps[0]["next"] = json!({ "ty": to(table), "shape": { "row": format!("${table}") } });
    }
    for list in lists {
        steps.push(json!({ "do": "emit",
            "next": { "ty": to(list), "each": list, "shape": { "row": "$item" } } }));
    }
    json!({ "name": name, "ty": ty, "takes": takes.clone(), "steps": steps })
}

/// The test flows: one per reader, one per table its rows go to, and the version's.
fn flows() -> Vec<(String, FlowDoc)> {
    let content = json!({ "content": "string" });
    let mut docs = vec![
        reader(
            "object",
            1,
            &content,
            "read_header",
            Some("spice_object"),
            &["spice_object_class"],
        ),
        reader(
            "conversation",
            2,
            &content,
            "read_prot",
            Some("spice_object"),
            &[],
        ),
        reader(
            "stb",
            3,
            &json!({ "content": "string", "path": "string" }),
            "read_stb",
            Some("spice_stb"),
            &["spice_string"],
        ),
        reader(
            "client_gom",
            4,
            &content,
            "read_client_gom",
            None,
            &["spice_gom_type", "spice_gom_field_of", "spice_gom_member"],
        ),
        reader("pinf", 5, &content, "read_pinf", None, &["spice_prototype"]),
        reader(
            "pbck",
            6,
            &content,
            "read_pbck",
            None,
            &["spice_bucket_listed"],
        ),
        json!({ "name": "version", "ty": 7, "takes": { "content": "string", "branch": "string" },
            "steps": [{ "do": "read_version.store", "with": { "store": { "table": "spice_build",
                "row": { "build": { "$concat": ["$branch", ":", "$code_changelist", ":", "$db_version"] },
                    "branch": "$branch", "apes_version": "$apes_version",
                    "code_changelist": "$code_changelist", "db_version": "$db_version" } } } }] }),
    ];
    for (ty, table, columns) in TABLES {
        let row: Map<String, Value> = columns
            .iter()
            .map(|c| ((*c).to_owned(), json!(format!("${c}"))))
            .collect();
        // A reader's own row is an object (any); rannoch's shape vocabulary types a list of
        // objects as list<string>, so a fanned-out row's item is typed string.
        let item = if ["spice_object", "spice_stb"].contains(table) {
            "any"
        } else {
            "string"
        };
        docs.push(json!({ "name": table, "ty": ty, "takes": { "row": item },
            "steps": [{ "do": "unpack.store", "with": { "store": { "table": table, "row": row } } }] }));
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

/// A stand-in for kessel-proc's `unpack` (#436): gives the fields of the object in `row`, which
/// its flow takes.
struct Unpack(Sig);

impl Action for Unpack {
    fn sig(&self) -> &Sig {
        &self.0
    }

    fn run(&self, _: &Value, input: &Map<String, Value>) -> Result<Map<String, Value>, String> {
        input["row"]
            .as_object()
            .cloned()
            .ok_or_else(|| "unpack: row is not an object".to_owned())
    }
}

/// A store holding rannoch's tables and spice's, migrated as the app's build gathers them.
fn spice_db(dir: &Path) -> PathBuf {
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
    db
}

/// Writes the scenario's unit to a byte store and runs an event of `ty` for it, with `data`
/// beside its content hash, through the actions and the test flows, until every event has its 2.
fn load(world: &mut World, ty: u16, mut data: Map<String, Value>) {
    let dir = fresh_dir();
    let store = ByteStore::new(dir.join("bytes"));
    data.insert("content".to_owned(), json!(store.put(&world.unit).unwrap()));
    let db = spice_db(&dir);
    let docs = flows();
    let unpack: Sig = serde_json::from_value(json!({ "action": "unpack" })).unwrap();
    let mut sigs: Vec<Sig> = serde_json::from_str(kessel_proc::SIGNATURES).unwrap();
    sigs.push(unpack.clone());
    check(&docs, &sigs).unwrap_or_else(|errors| panic!("the test flows: {}", errors.join("\n")));
    let flows = serde_json::to_string(&docs.into_iter().map(|d| d.1).collect::<Vec<_>>()).unwrap();
    let mut actions = kessel_proc::actions(&store);
    actions.push(Arc::new(Unpack(unpack)));
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .start_paused(true)
        .build()
        .unwrap();
    runtime.block_on(async {
        let processor = Arc::new(
            Processor::<u16, Value>::new(&flows, actions, Connection::open(&db).unwrap()).unwrap(),
        );
        let (signal, wake) = tokio::sync::mpsc::unbounded_channel();
        let append =
            Events::new(Connection::open(&db).unwrap(), signal).with_writes(processor.writes());
        let rannoch = Rannoch::<u16, Value>::open(Config {
            append: Some(Arc::new(append)),
            ..Config::default()
        })
        .unwrap();
        let settings = Settings::new(Duration::from_millis(100));
        let queue = Queue::start(
            Connection::open(&db).unwrap(),
            wake,
            rannoch.sender(),
            processor,
            settings,
        );
        let event = Event {
            id: Uuid::nil(),
            source: None,
            ty,
            data: Value::Object(data),
            run_at: None,
            status: Status::Added,
        };
        rannoch.sender().send(event).unwrap();
        let reads = Connection::open(&db).unwrap();
        let pending = "SELECT count(*) FROM _events e WHERE e.status = 0 AND NOT EXISTS \
            (SELECT 1 FROM _events r WHERE r.source = e.id AND r.status = 2)";
        for _ in 0..400 {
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
    world.db = Some(Connection::open(&db).unwrap());
}

fn db(world: &World) -> &Connection {
    world.db.as_ref().unwrap()
}

/// Every row of `sql`, each column as JSON.
fn rows(world: &World, sql: &str) -> Vec<Vec<Value>> {
    let mut statement = db(world).prepare(sql).unwrap();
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

/// The one `spice_object` row's `column`.
fn object(world: &World, column: &str) -> Value {
    let got = rows(world, &format!("SELECT {column} FROM spice_object"));
    assert_eq!(got.len(), 1, "spice_object rows: {got:?}");
    got[0][0].clone()
}

fn u16_at(b: &[u8], at: usize) -> usize {
    usize::from(u16::from_le_bytes([b[at], b[at + 1]]))
}

fn u32_at(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(b[at..at + 4].try_into().unwrap())
}

fn u64_at(b: &[u8], at: usize) -> i64 {
    i64::from_le_bytes(b[at..at + 8].try_into().unwrap())
}

/// A u64 written as spice stores it: its bits in an i64.
fn bits(v: u64) -> Value {
    json!(v.cast_signed())
}

// FR-KESSEL-031: objects.

fn bucket_object(world: &mut World, name: &str) {
    world.unit = fixture(name);
}

#[given("a bucket object")]
fn a_bucket_object(world: &mut World) {
    bucket_object(world, "abl.sith_warrior.ravage.obj");
}

#[given("the bucket object abl.sith_warrior.ravage from the live install")]
fn ravage(world: &mut World) {
    bucket_object(world, "abl.sith_warrior.ravage.obj");
}

#[given("the bucket object itmRatingTablePrototype")]
fn rating_table(world: &mut World) {
    bucket_object(world, "itmRatingTablePrototype.obj");
}

#[given(
    "a bucket object from the live install whose bytes between its name's NUL and its payload start (hdr[10] - 8) are digits then 00"
)]
fn decimal_guid(world: &mut World) {
    bucket_object(world, "emt.cold.obj");
}

#[given(
    "a bucket object from the live install whose bytes between its name's NUL and its payload start (hdr[10] - 8) are text other than digits, then 00"
)]
fn described(world: &mut World) {
    bucket_object(world, "phs.all.obj");
}

#[given(
    "a bucket object from the live install whose bytes between its name's NUL and its payload start (hdr[10] - 8) are one 00"
)]
fn plain(world: &mut World) {
    bucket_object(world, "abl.sith_warrior.ravage.obj");
}

#[given("a bucket object from the live install whose hdr[32] is 0")]
fn empty_stream(world: &mut World) {
    bucket_object(world, "pth.space_combat.m06.obj");
    assert_eq!(u32_at(&world.unit, 32), 0);
}

#[given(
    "a bucket object from the live install whose header counts one glommed class id at hdr[28]"
)]
fn one_glommed(world: &mut World) {
    bucket_object(world, "vendor_guild_registrar.obj");
    assert_eq!(u16_at(&world.unit, 28), 1);
}

#[given("a vendor_guild_registrar object whose glommed class id is 0x8000000967453DBA")]
fn vendor_guild_registrar(world: &mut World) {
    bucket_object(world, "vendor_guild_registrar.obj");
}

#[given("a bucket object from the live install whose stream is not empty")]
fn stream_not_empty(world: &mut World) {
    bucket_object(world, "vendor_guild_registrar.obj");
}

#[given("a bucket object whose header byte 8 is 0x0F")]
fn zstd_object(world: &mut World) {
    bucket_object(world, "abl.sith_warrior.ravage.obj");
    assert_eq!(world.unit[8], 0x0F);
}

#[given("a bucket object whose GUID equals the fold of the FNV-1a 64 of its uppercased FQN")]
fn folding_object(world: &mut World) {
    bucket_object(world, "abl.sith_warrior.ravage.obj");
}

#[given(
    "synthetic object header bytes whose GUID is not the fold of the FNV-1a 64 of its uppercased FQN"
)]
fn not_folding_object(world: &mut World) {
    bucket_object(world, "abl.sith_warrior.ravage.obj");
    world.unit[0] ^= 0x01;
}

#[given("a .node file under /resources/systemgenerated/prototypes/")]
#[given("a .node file from the live install under /resources/systemgenerated/prototypes/")]
fn node(world: &mut World) {
    world.unit = fixture("conversation.node");
}

#[when("read_header reads it")]
#[when("read_header reads them")]
fn read_header(world: &mut World) {
    load(world, 1, Map::new());
}

#[when("read_prot reads it")]
fn read_prot(world: &mut World) {
    load(world, 2, Map::new());
}

/// The object's name: the text from header byte 42 to its NUL.
fn fqn(unit: &[u8]) -> String {
    let len = unit[42..].iter().position(|&c| c == 0).unwrap();
    String::from_utf8(unit[42..42 + len].to_vec()).unwrap()
}

#[then(
    "spice_object holds the GUID from its header's first 8 bytes, read little-endian, and its FQN"
)]
fn guid_and_fqn(world: &World) {
    assert_eq!(object(world, "guid"), json!(u64_at(&world.unit, 0)));
    assert_eq!(object(world, "guid"), bits(0xE000_0829_44AF_A2A5));
    assert_eq!(object(world, "fqn"), json!(fqn(&world.unit)));
    assert_eq!(object(world, "fqn"), "abl.sith_warrior.ravage");
}

#[then("spice_object records its kind as abl")]
fn kind_abl(world: &World) {
    assert_eq!(object(world, "kind"), "abl");
}

#[then("spice_object records its kind as singleton")]
fn kind_singleton(world: &World) {
    assert_eq!(object(world, "fqn"), "itmRatingTablePrototype");
    assert_eq!(object(world, "kind"), "singleton");
}

#[then("spice_object records its layout as decimal-guid")]
fn layout_decimal_guid(world: &World) {
    assert_eq!(object(world, "layout"), "decimal-guid");
}

#[then("spice_object records its layout as described")]
fn layout_described(world: &World) {
    assert_eq!(object(world, "layout"), "described");
}

#[then("spice_object records its layout as plain")]
fn layout_plain(world: &World) {
    assert_eq!(object(world, "layout"), "plain");
}

#[then("spice_object records it with layout prot and the GUID and FQN its PROT header gives")]
fn prot(world: &World) {
    assert_eq!(object(world, "layout"), "prot");
    assert_eq!(object(world, "guid"), json!(u64_at(&world.unit, 8)));
    assert_eq!(object(world, "fqn"), "cnv.test.alex.taxi");
    assert_eq!(object(world, "kind"), "cnv");
    assert_eq!(object(world, "guid_proved"), 1);
}

#[then(
    "spice_object records its payload flag, template id, stream class id and field count as null"
)]
fn prot_nulls(world: &World) {
    assert_eq!(object(world, "layout"), "prot");
    for column in [
        "payload_flag",
        "template_id",
        "stream_class_id",
        "field_count",
    ] {
        assert_eq!(object(world, column), Value::Null, "{column}");
    }
}

#[then("spice_object records its payload flag as 0x0F")]
fn payload_flag(world: &World) {
    assert_eq!(object(world, "payload_flag"), 0x0F);
}

#[then("spice_object records its template id from header bytes 16-23")]
fn template_id(world: &World) {
    assert_eq!(object(world, "template_id"), json!(u64_at(&world.unit, 16)));
}

#[then(
    "spice_object records as its stream class id and field count the two GOM numbers at hdr[36] - hdr[10] of its payload"
)]
fn stream_numbers(world: &World) {
    // Read from this object's payload by the scratch survey: C9 01 CB, then 14.
    assert_eq!(object(world, "stream_class_id"), 0x1CB);
    assert_eq!(object(world, "field_count"), 20);
}

#[then("spice_object records its stream class id and field count as null")]
fn stream_nulls(world: &World) {
    assert_eq!(object(world, "stream_class_id"), Value::Null);
    assert_eq!(object(world, "field_count"), Value::Null);
}

#[then("spice_object records guid_proved as true")]
fn proved(world: &World) {
    assert_eq!(object(world, "guid_proved"), 1);
}

#[then("spice_object records guid_proved as false")]
fn not_proved(world: &World) {
    assert_eq!(object(world, "guid_proved"), 0);
}

#[then("spice_object_class holds the u64 little-endian at hdr[30] - hdr[10] at its position")]
#[then("spice_object_class holds 0x8000000967453DBA")]
fn glommed(world: &World) {
    let got = rows(world, "SELECT position, class_id FROM spice_object_class");
    assert_eq!(got, [vec![json!(0), bits(0x8000_0009_6745_3DBA)]]);
}

// FR-KESSEL-034: string tables.

fn table(world: &mut World, name: &str, path: &str) {
    world.unit = fixture(name);
    path.clone_into(&mut world.path);
}

#[given("the string table /resources/en-us/str/abl.stb")]
fn abl_stb(world: &mut World) {
    table(world, "abl.stb", "/resources/en-us/str/abl.stb");
}

#[given("the string table /resources/en-us/str/abl/player/mount.stb from the live install")]
#[given("a string table holding entries")]
fn mount_stb(world: &mut World) {
    table(
        world,
        "mount.stb",
        "/resources/en-us/str/abl/player/mount.stb",
    );
}

#[given(
    "a conversation table whose key holds the spoken line 'Fear this!' and the wheel option 'Do I look afraid? [Strike him]'"
)]
fn malgus_stb(world: &mut World) {
    table(
        world,
        "darth_malgus.stb",
        "/resources/en-us/str/cnv/location/flashpoint/shared/ilum/multi/darth_malgus.stb",
    );
}

#[given("an entry of pc/title.stb whose flags' low byte is 0x46")]
fn title_stb(world: &mut World) {
    table(world, "title.stb", "/resources/en-us/str/pc/title.stb");
}

#[when("read_stb reads it")]
fn read_stb(world: &mut World) {
    let path = json!(world.path);
    load(world, 3, Map::from_iter([("path".to_owned(), path)]));
}

fn stb(world: &World, column: &str) -> Value {
    let got = rows(world, &format!("SELECT {column} FROM spice_stb"));
    assert_eq!(got.len(), 1);
    got[0][0].clone()
}

#[then("spice_stb records its locale as en-us and its table name as str.abl")]
fn abl_names(world: &World) {
    assert_eq!(stb(world, "locale"), "en-us");
    assert_eq!(stb(world, "table_name"), "str.abl");
}

#[then("spice_stb records its table name as str.abl.player.mount")]
fn mount_name(world: &World) {
    assert_eq!(stb(world, "table_name"), "str.abl.player.mount");
}

#[then("spice_stb records its path as abl/player/mount")]
fn mount_path(world: &World) {
    assert_eq!(stb(world, "path"), "abl/player/mount");
}

#[then("spice_string holds one row per entry with its id1, id2, flags, version and text")]
fn every_entry(world: &World) {
    let b = &world.unit;
    let mut expected: Vec<Vec<Value>> = (0..u32_at(b, 3) as usize)
        .map(|i| {
            let at = 7 + 26 * i;
            let (len, offset) = (u32_at(b, at + 14) as usize, u32_at(b, at + 18) as usize);
            let text = String::from_utf8(b[offset..offset + len].to_vec()).unwrap();
            vec![
                json!(u32_at(b, at)),
                json!(u32_at(b, at + 4)),
                json!(u16_at(b, at + 8)),
                json!(u32_at(b, at + 10)),
                json!(text.trim_end_matches('\0')),
            ]
        })
        .collect();
    expected.sort_by_key(|r| (r[0].as_i64(), r[1].as_i64(), r[2].as_i64()));
    let got = rows(
        world,
        "SELECT id1, id2, flags, version, text FROM spice_string ORDER BY id1, id2, flags",
    );
    assert!(!got.is_empty());
    assert_eq!(got, expected);
}

#[then("spice_string holds both entries under that key, with kinds 0x41 and 0x50")]
fn both_entries(world: &World) {
    let got = rows(
        world,
        "SELECT kind, text FROM spice_string WHERE id1 = 199222 AND id2 = 17 ORDER BY kind",
    );
    assert_eq!(
        got,
        [
            vec![json!(0x41), json!("Fear this!")],
            vec![json!(0x50), json!("Do I look afraid? [Strike him]")]
        ]
    );
}

#[then("spice_string records its kind as 0x46")]
fn female_variant(world: &World) {
    let got = rows(
        world,
        "SELECT id1, flags, text FROM spice_string WHERE id2 = 469654 AND kind = 70 ORDER BY id1",
    );
    assert_eq!(got[0], [json!(14), json!(0x146), json!("Lord <<1>>")]);
    assert_eq!(got.len(), 3);
}

// FR-KESSEL-035: client.gom.

/// The fixture's records, each with its padding cut.
fn records(b: &[u8]) -> Vec<&[u8]> {
    let (mut at, mut out) = (8, Vec::new());
    while u32_at(b, at) != 0 {
        let len = u32_at(b, at) as usize;
        out.push(&b[at..at + len]);
        at += len.next_multiple_of(8);
    }
    out
}

fn kind_of(r: &[u8]) -> usize {
    (u16_at(r, 0x10) >> 3) & 0xF
}

#[given("the build's client.gom")]
#[given("a client.gom record whose flags give (flags >> 3) & 0xF = 3")]
#[given("a class record of client.gom")]
#[given("a class record of client.gom with property refs")]
#[given("an enum record of the live install's client.gom")]
fn client_gom(world: &mut World) {
    world.unit = fixture("client.gom");
    let kinds: Vec<usize> = records(&world.unit).iter().map(|r| kind_of(r)).collect();
    assert_eq!(kinds.len(), 5);
    assert!((1..=5).all(|k| kinds.contains(&k)));
}

#[when("read_client_gom reads it")]
fn read_client_gom(world: &mut World) {
    load(world, 4, Map::new());
}

#[then("spice_gom_type holds each record under the u64 at its offset 0x08")]
fn ids(world: &World) {
    let mut expected: Vec<Vec<Value>> = records(&world.unit)
        .iter()
        .map(|r| vec![json!(u64_at(r, 8))])
        .collect();
    expected.sort_by_key(|r| r[0].as_i64());
    assert_eq!(
        rows(world, "SELECT id FROM spice_gom_type ORDER BY id"),
        expected
    );
    assert!(expected.contains(&vec![json!(0x7532)]));
}

#[then("spice_gom_type records each record's name hash as the u32 at its offset 0x04")]
fn name_hashes(world: &World) {
    for r in records(&world.unit) {
        let got = rows(
            world,
            &format!(
                "SELECT name_hash FROM spice_gom_type WHERE id = {}",
                u64_at(r, 8)
            ),
        );
        assert_eq!(got, [vec![json!(u32_at(r, 4))]]);
    }
    let field = rows(
        world,
        "SELECT name_hash FROM spice_gom_type WHERE id = 30002",
    );
    assert_eq!(field, [vec![json!(0x09CA_3029)]]);
}

#[then("spice_gom_type records its kind as field")]
fn field_kind(world: &World) {
    let field = records(&world.unit)
        .into_iter()
        .find(|r| kind_of(r) == 3)
        .unwrap();
    let got = rows(
        world,
        &format!(
            "SELECT kind, declared_tag FROM spice_gom_type WHERE id = {}",
            u64_at(field, 8)
        ),
    );
    assert_eq!(got, [vec![json!("field"), json!(field[0x20])]]);
}

fn class_record(world: &World) -> &[u8] {
    records(&world.unit)
        .into_iter()
        .find(|r| kind_of(r) == 4)
        .unwrap()
}

#[then("spice_gom_type records the parent ids at its offsets 0x18 and 0x20")]
fn parents(world: &World) {
    let class = class_record(world);
    let got = rows(
        world,
        &format!(
            "SELECT parent1, parent2 FROM spice_gom_type WHERE id = {}",
            u64_at(class, 8)
        ),
    );
    assert_eq!(
        got,
        [vec![json!(u64_at(class, 0x18)), json!(u64_at(class, 0x20))]]
    );
    assert_eq!(got[0][0], bits(0xD000_CE58_058D_99F3));
}

#[then("spice_gom_field_of holds each property ref's field id at its position")]
fn field_of(world: &World) {
    let class = class_record(world);
    let expected: Vec<Vec<Value>> = (0..u16_at(class, 0x2E))
        .map(|i| {
            vec![
                json!(u64_at(class, 8)),
                json!(i),
                json!(u64_at(class, 0x38 + 8 * i)),
            ]
        })
        .collect();
    assert_eq!(expected.len(), 3);
    assert_eq!(
        rows(
            world,
            "SELECT class_id, position, field_id FROM spice_gom_field_of ORDER BY position"
        ),
        expected
    );
}

#[then(
    "spice_gom_member holds as many member names as the u16 at the record's 0x18 counts, each read through the name-offset table at the u16 offset at 0x1A, at its index"
)]
fn members(world: &World) {
    let e = records(&world.unit)
        .into_iter()
        .find(|r| kind_of(r) == 2)
        .unwrap();
    let table = u16_at(e, 0x1A);
    let expected: Vec<Vec<Value>> = (0..u16_at(e, 0x18))
        .map(|i| {
            let at = u16_at(e, table + 2 * i);
            let len = e[at..].iter().position(|&c| c == 0).unwrap();
            vec![
                json!(i),
                json!(String::from_utf8(e[at..at + len].to_vec()).unwrap()),
            ]
        })
        .collect();
    let got = rows(
        world,
        "SELECT \"index\", name FROM spice_gom_member ORDER BY \"index\"",
    );
    assert_eq!(got, expected);
    let names: Vec<&str> = got.iter().map(|r| r[1].as_str().unwrap()).collect();
    assert_eq!(names, ["NONE", "TOP", "BOTTOM", "LEFT", "RIGHT", "FILL"]);
}

// FR-KESSEL-036: the registers.

#[given("the build's prototypes.info")]
#[given("the live install's prototypes.info")]
fn pinf(world: &mut World) {
    world.unit = fixture("prototypes.info");
}

#[given("the build's buckets.info")]
#[given("the live install's buckets.info, whose count is C9 03 E5")]
fn pbck(world: &mut World) {
    world.unit = fixture("buckets.info");
    assert_eq!(world.unit[8..11], [0xC9, 0x03, 0xE5]);
}

#[given(
    "the live install's version.txt, holding apesVersion=3106.1.2, codeChangelist=1078953 and dbVersion=20261107163121"
)]
fn version(world: &mut World) {
    world.unit = fixture("version.txt");
}

#[when("read_pinf reads it")]
fn read_pinf(world: &mut World) {
    load(world, 5, Map::new());
}

#[when("read_pbck reads it")]
fn read_pbck(world: &mut World) {
    load(world, 6, Map::new());
}

#[when("read_version reads it")]
fn read_version(world: &mut World) {
    load(
        world,
        7,
        Map::from_iter([("branch".to_owned(), json!("live"))]),
    );
}

#[then("spice_prototype holds each record's GUID, read big-endian, with its flag")]
fn prototypes(world: &World) {
    let b = &world.unit;
    let mut expected: Vec<Vec<Value>> = (12..b.len() - 1)
        .step_by(10)
        .map(|at| {
            assert_eq!(b[at], 0xCF);
            vec![
                json!(i64::from_be_bytes(b[at + 1..at + 9].try_into().unwrap())),
                json!(b[at + 9]),
            ]
        })
        .collect();
    expected.sort_by_key(|r| r[0].as_i64());
    assert_eq!(
        rows(
            world,
            "SELECT guid, flag FROM spice_prototype ORDER BY guid"
        ),
        expected
    );
    assert_eq!(expected[0][0], bits(0xE000_0000_0208_C02E));
}

#[then("spice_prototype holds as many records as the GOM-number count after its header gives")]
fn prototype_count(world: &World) {
    // CA and three big-endian bytes.
    let count = u32::from_be_bytes([0, world.unit[9], world.unit[10], world.unit[11]]);
    assert_eq!(world.unit[8], 0xCA);
    assert_eq!(
        rows(world, "SELECT count(*) FROM spice_prototype"),
        [vec![json!(count)]]
    );
    let flags = rows(
        world,
        "SELECT flag, count(*) FROM spice_prototype GROUP BY flag ORDER BY flag",
    );
    assert_eq!(
        flags,
        [
            [json!(1), json!(3)],
            [json!(2), json!(3)],
            [json!(3), json!(3)]
        ]
    );
}

#[then("spice_bucket_listed holds each bucket name at its position")]
fn buckets(world: &World) {
    let (b, mut at, mut expected) = (&world.unit, 11, Vec::new());
    while b[at] != 0xD3 {
        let len = usize::from(b[at]);
        let name = String::from_utf8(b[at + 1..at + 1 + len].to_vec()).unwrap();
        expected.push(vec![json!(expected.len()), json!(name)]);
        at += 1 + len;
    }
    assert_eq!(
        rows(
            world,
            "SELECT position, bucket_name FROM spice_bucket_listed ORDER BY position"
        ),
        expected
    );
    assert_eq!(expected[0][1], "0.bkt");
}

#[then("spice_bucket_listed holds 997 names")]
fn bucket_count(world: &World) {
    assert_eq!(
        rows(world, "SELECT count(*) FROM spice_bucket_listed"),
        [vec![json!(997)]]
    );
}

#[then(
    "spice_build records apes_version 3106.1.2, code_changelist 1078953 and db_version 20261107163121"
)]
fn build_version(world: &World) {
    let got = rows(
        world,
        "SELECT build, apes_version, code_changelist, db_version FROM spice_build",
    );
    assert_eq!(
        got,
        [vec![
            json!("live:1078953:20261107163121"),
            json!("3106.1.2"),
            json!(1_078_953),
            json!(20_261_107_163_121_i64)
        ]]
    );
}

scenarios!("tests/features", fixtures = [world: World]);
