//! Runs kessel-spice's scenarios from `tests/features/`: FR-KESSEL-027's byte store, FR-KESSEL-033's
//! resolution by join within a build, FR-KESSEL-040's tables without time or links across builds,
//! and FR-KESSEL-044's rev 7 migration. Every scenario's bytes and rows are written by its steps;
//! none reads game bytes.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use kessel_spice::{ByteStore, MIGRATIONS_DIR};
use rstest_bdd_macros::{given, scenarios, then, when};
use rusqlite::{Connection, OptionalExtension, params};
use sha2::{Digest, Sha256};

/// What a scenario holds between its steps.
#[derive(Default)]
struct World {
    /// The byte store's root and the store over it.
    root: PathBuf,
    store: Option<ByteStore>,
    /// The units' bytes a scenario writes, and the hashes the store gave back.
    units: Vec<Vec<u8>>,
    hashes: Vec<String>,
    /// A stored copy, read as it sits on disk.
    stored: Vec<u8>,
    /// The spice tables in a database of their own.
    db: Option<Connection>,
    /// The build a value sits in, the value, and what it should reach.
    build: String,
    value: String,
    expected: Option<String>,
    /// What the join reached.
    reached: Option<String>,
    /// Each spice table with its columns.
    tables: Vec<(String, Vec<String>)>,
    /// The database's file, for a scenario that migrates it again.
    path: PathBuf,
    /// Each spice table's columns and rows before a migration.
    before: Vec<(String, Vec<String>, Vec<String>)>,
}

#[rstest::fixture]
fn world() -> World {
    World::default()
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

/// The sha256 of `bytes` as lowercase hex.
fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .fold(String::new(), |mut hex, b| {
            let _ = write!(hex, "{b:02x}");
            hex
        })
}

/// Every file under `dir`, at any depth.
fn files(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            out.extend(files(&path));
        } else {
            out.push(path);
        }
    }
    out
}

/// Bytes of a unit, the same for the same `seed`, and compressible as unit bytes are.
fn unit_bytes(seed: &str) -> Vec<u8> {
    seed.bytes().cycle().take(4096).collect()
}

fn store(world: &World) -> &ByteStore {
    world.store.as_ref().unwrap()
}

// FR-KESSEL-027: the byte store.

#[given("two units whose bytes are identical")]
fn two_identical_units(world: &mut World) {
    world.root = fresh_dir();
    world.store = Some(ByteStore::new(&world.root));
    world.units = vec![unit_bytes("abl.jedi_knight"), unit_bytes("abl.jedi_knight")];
}

#[when("both are written to the byte store")]
fn write_both(world: &mut World) {
    world.hashes = world
        .units
        .iter()
        .map(|bytes| store(world).put(bytes).unwrap())
        .collect();
}

#[then("the byte store holds one copy of those bytes")]
fn one_copy(world: &World) {
    let held = files(&world.root);
    println!("files under the root: {held:?}");
    assert_eq!(held.len(), 1);
    assert_eq!(world.hashes[0], world.hashes[1]);
    let copy = zstd::decode_all(fs::read(&held[0]).unwrap().as_slice()).unwrap();
    assert_eq!(copy, world.units[0]);
}

#[given("a unit written to the byte store")]
fn one_unit_written(world: &mut World) {
    world.root = fresh_dir();
    world.store = Some(ByteStore::new(&world.root));
    world.units = vec![unit_bytes("itm.gen.lots.weapon")];
    world.hashes = vec![store(world).put(&world.units[0]).unwrap()];
}

#[when("its stored copy is read without decompressing it")]
fn read_raw(world: &mut World) {
    world.stored = fs::read(store(world).path(&world.hashes[0])).unwrap();
}

#[then("the stored copy is compressed and decompresses to the unit's bytes")]
fn compressed(world: &World) {
    println!(
        "unit {} bytes, stored copy {} bytes, starting {:02x?}",
        world.units[0].len(),
        world.stored.len(),
        &world.stored[..4]
    );
    assert_eq!(
        &world.stored[..4],
        [0x28, 0xB5, 0x2F, 0xFD],
        "zstd frame magic"
    );
    assert!(world.stored.len() < world.units[0].len());
    assert_eq!(
        zstd::decode_all(world.stored.as_slice()).unwrap(),
        world.units[0]
    );
}

#[given("kessel's byte store root set to a directory")]
fn root_set(world: &mut World) {
    world.root = fresh_dir();
    world.store = Some(ByteStore::new(&world.root));
}

#[when("a unit is written to the byte store")]
fn write_one(world: &mut World) {
    world.units = vec![unit_bytes("npc.location.hoth")];
    world.hashes = vec![store(world).put(&world.units[0]).unwrap()];
}

#[then("its bytes are at <root>/<first two hex digits of its sha256>/<its sha256>.zst")]
fn at_its_path(world: &World) {
    let hash = sha256(&world.units[0]);
    let expected = world.root.join(&hash[..2]).join(format!("{hash}.zst"));
    println!("expected at {}", expected.display());
    assert_eq!(world.hashes[0], hash);
    assert_eq!(files(&world.root), std::slice::from_ref(&expected));
    let bytes = zstd::decode_all(fs::read(&expected).unwrap().as_slice()).unwrap();
    assert_eq!(bytes, world.units[0]);
}

// FR-KESSEL-033: resolution by join within a build.

/// A database holding the spice tables from this crate's migrations.
fn ontology() -> Connection {
    let path = fresh_dir().join("spice.db");
    migrate(&path, None);
    Connection::open(&path).unwrap()
}

/// Runs this crate's migrations on the database at `path`, up to the version `to` when given.
fn migrate(path: &Path, to: Option<u64>) {
    let migrations = migratr::load_dir(Path::new(MIGRATIONS_DIR)).unwrap();
    let mut exec = migratr::RusqliteExecutor::new(Connection::open(path).unwrap());
    migratr::up(&mut exec, &migrations, to).unwrap();
}

/// The sha256 a row's content would carry, made from a name for the test's sake.
fn hash(name: &str) -> String {
    sha256(name.as_bytes())
}

/// Puts the unit `unit`, of `kind`, in `build` as a file of its own.
fn place(conn: &Connection, build: &str, unit: &str, kind: &str) {
    conn.execute(
        "INSERT OR IGNORE INTO spice_build (build, branch, valid_ms) VALUES (?1, 'live', 0)",
        [build],
    )
    .unwrap();
    let key: i64 = conn
        .query_row("SELECT count(*) FROM spice_file", [], |r| r.get(0))
        .unwrap();
    conn.execute(
        "INSERT INTO spice_file (build, archive, key, content) VALUES (?1, 'main', ?2, ?3)",
        params![build, key, unit],
    )
    .unwrap();
    conn.execute(
        "INSERT OR IGNORE INTO spice_unit_in (file, position, unit) VALUES (?1, 0, ?1)",
        [unit],
    )
    .unwrap();
    conn.execute(
        "INSERT OR IGNORE INTO spice_unit (content, kind) VALUES (?1, ?2)",
        [unit, kind],
    )
    .unwrap();
}

/// Puts an object with `guid` in `build`, its tree holding one fact: `field` set to a value whose
/// tag is `tag` and whose int is `int`. Returns the value's key.
fn object_with_value(
    conn: &Connection,
    build: &str,
    name: &str,
    guid: i64,
    field: i64,
    tag: i64,
    int: i64,
) -> String {
    let (content, tree, value) = (
        hash(name),
        hash(&format!("{name}/tree")),
        hash(&format!("{tag}:{int}")),
    );
    place(conn, build, &content, "object");
    conn.execute(
        "INSERT INTO spice_object (content, guid, fqn, kind, tree) VALUES (?1, ?2, ?3, 'itm', ?4)",
        params![content, guid, name, tree],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO spice_node (tree, node, tag) VALUES (?1, 0, 'object')",
        [&tree],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO spice_fact (tree, node, slot, field, value) VALUES (?1, 0, ?2, ?2, ?3)",
        params![tree, field, value],
    )
    .unwrap();
    conn.execute(
        "INSERT OR IGNORE INTO spice_value (value, tag, int) VALUES (?1, ?2, ?3)",
        params![value, tag, int],
    )
    .unwrap();
    value
}

/// The units `build` holds, as a subquery over its files.
const IN_BUILD: &str = "(SELECT u.unit FROM spice_file f JOIN spice_unit_in u ON u.file = f.content \
                        WHERE f.build = ?1)";

/// The client.gom of `build`, holding a field record `field` of `declared_tag` with `enum_type`.
fn client_gom(
    conn: &Connection,
    build: &str,
    field: i64,
    declared_tag: Option<i64>,
    enum_type: Option<i64>,
) -> String {
    let gom = hash(&format!("{build}/client.gom"));
    place(conn, build, &gom, "client_gom");
    conn.execute(
        "INSERT INTO spice_gom_type (gom, id, kind, declared_tag, enum_type) VALUES (?1, ?2, 'field', ?3, ?4)",
        params![gom, field, declared_tag, enum_type],
    )
    .unwrap();
    gom
}

/// Tags as the bytes carry them (RESEARCH 01a1c428's tag table): an unsigned number, an enum and a
/// class reference. A field's declared tag in client.gom matches its on-wire tag.
const UNSIGNED: i64 = 0x01;
const ENUM_TAG: i64 = 0x05;
const CLASS_REF: i64 = 0x0F;

/// A u64 as the i64 with the same bits, as spice stores every u64 above `i64::MAX`.
fn bits(u: u64) -> i64 {
    i64::from_ne_bytes(u.to_ne_bytes())
}

/// A field id of the kind client.gom names.
const FIELD: u64 = 0x4000_0002_7F6E_1C3B;

#[given("a value whose field's declared type is a string ref")]
fn a_string_ref(world: &mut World) {
    let conn = ontology();
    world.build = "live:1076125:20260403050009".into();
    // Which declared tag marks a string ref is the decoder's to prove (#436); the join reads
    // only the value's number, so the field record names none.
    client_gom(&conn, &world.build, bits(FIELD), None, None);
    // The table and an entry its key names: id2 in the high 32 bits, id1 in the low.
    let (id1, id2): (i64, i64) = (1_342_636, 1_167_452);
    let stb = hash("str.itm");
    place(&conn, &world.build, &stb, "stb");
    conn.execute(
        "INSERT INTO spice_stb (content, locale, path, table_name) VALUES (?1, 'en-us', '/resources/en-us/str/itm.stb', 'str.itm')",
        [&stb],
    )
    .unwrap();
    for (id1, id2, text) in [
        (id1, id2, "Exarch's Lightsaber"),
        (id2, id1, "the ids swapped"),
    ] {
        conn.execute(
            "INSERT INTO spice_string (content, id1, id2, kind, text) VALUES (?1, ?2, ?3, 65, ?4)",
            params![stb, id1, id2, text],
        )
        .unwrap();
    }
    world.value = object_with_value(
        &conn,
        &world.build,
        "itm.gen.lots.weapon",
        bits(0xE000_0000_23AD_D96F),
        bits(FIELD),
        UNSIGNED,
        (id2 << 32) | id1,
    );
    world.expected = Some("Exarch's Lightsaber".into());
    world.db = Some(conn);
}

#[when("it is joined to spice_string within its build")]
fn join_string(world: &mut World) {
    let sql = format!(
        "SELECT s.text FROM spice_value v JOIN spice_string s \
         ON s.id2 = v.int >> 32 AND s.id1 = v.int & 4294967295 \
         WHERE v.value = ?2 AND s.content IN {IN_BUILD}"
    );
    world.reached = world
        .db
        .as_ref()
        .unwrap()
        .query_row(&sql, params![world.build, world.value], |r| r.get(0))
        .optional()
        .unwrap();
}

#[then(
    "it reaches the entry whose id2 is the value shifted right 32 bits and whose id1 is its low 32 bits"
)]
fn reaches_string(world: &World) {
    println!("reached {:?}", world.reached);
    assert_eq!(world.reached, world.expected);
}

/// Two GUIDs of the E000 kind, above `i64::MAX`, stored by their bits.
const TARGET: u64 = 0xE000_0000_56C4_ED0B;
const HOLDER: u64 = 0xE000_0000_6B56_94AA;

/// A value naming `TARGET` in an object of build `at`; `TARGET`'s object sits in build `held_in`.
fn guid_value(world: &mut World, at: &str, held_in: &str) {
    let conn = ontology();
    world.build = at.into();
    let target = hash("npc.location.hoth.vendor");
    place(&conn, held_in, &target, "object");
    conn.execute(
        "INSERT INTO spice_object (content, guid, fqn, kind) VALUES (?1, ?2, 'npc.location.hoth.vendor', 'npc')",
        params![target, bits(TARGET)],
    )
    .unwrap();
    world.value = object_with_value(
        &conn,
        at,
        "itm.gen.lots.armor",
        bits(HOLDER),
        bits(FIELD),
        UNSIGNED,
        bits(TARGET),
    );
    world.expected = Some(target);
    world.db = Some(conn);
}

#[given("a GUID value in an object of a build")]
fn a_guid(world: &mut World) {
    guid_value(
        world,
        "live:1076125:20260403050009",
        "live:1076125:20260403050009",
    );
}

#[given("a GUID value whose object only another build holds")]
fn a_guid_elsewhere(world: &mut World) {
    guid_value(
        world,
        "live:1076125:20260403050009",
        "pts:1080000:20261120000000",
    );
}

fn join_object(world: &mut World) {
    let sql = format!(
        "SELECT o.content FROM spice_value v JOIN spice_object o ON o.guid = v.int \
         WHERE v.value = ?2 AND o.content IN {IN_BUILD}"
    );
    world.reached = world
        .db
        .as_ref()
        .unwrap()
        .query_row(&sql, params![world.build, world.value], |r| r.get(0))
        .optional()
        .unwrap();
}

#[when("it is joined to spice_object within that build")]
fn join_object_that_build(world: &mut World) {
    join_object(world);
}

#[when("it is joined to spice_object within its own build")]
fn join_object_own_build(world: &mut World) {
    join_object(world);
}

#[then("it reaches the object whose guid is that value")]
fn reaches_object(world: &World) {
    println!("reached {:?}", world.reached);
    assert_eq!(world.reached, world.expected);
}

#[then("it does not resolve")]
fn does_not_resolve(world: &World) {
    println!("reached {:?}", world.reached);
    assert_eq!(world.reached, None);
}

/// A class id with its top bit set, as some glommed class ids have.
const CLASS: u64 = 0x8000_0009_6745_3DBA;

#[given("a class-ref value in an object of a build")]
fn a_class_ref(world: &mut World) {
    let conn = ontology();
    world.build = "live:1076125:20260403050009".into();
    let gom = client_gom(&conn, &world.build, bits(FIELD), Some(CLASS_REF), None);
    conn.execute(
        "INSERT INTO spice_gom_type (gom, id, kind) VALUES (?1, ?2, 'class')",
        params![gom, bits(CLASS)],
    )
    .unwrap();
    // Another build's client.gom holds the same id; the join must reach this build's.
    let other = client_gom(
        &conn,
        "pts:1080000:20261120000000",
        bits(FIELD),
        Some(CLASS_REF),
        None,
    );
    conn.execute(
        "INSERT INTO spice_gom_type (gom, id, kind) VALUES (?1, ?2, 'class')",
        params![other, bits(CLASS)],
    )
    .unwrap();
    world.value = object_with_value(
        &conn,
        &world.build,
        "itm.gen.lots.relic",
        bits(HOLDER),
        bits(FIELD),
        CLASS_REF,
        bits(CLASS),
    );
    world.expected = Some(format!("{gom}:{}", bits(CLASS)));
    world.db = Some(conn);
}

#[when("it is joined to spice_gom_type within that build")]
fn join_type(world: &mut World) {
    let sql = format!(
        "SELECT t.gom || ':' || t.id FROM spice_value v JOIN spice_gom_type t ON t.id = v.int \
         WHERE v.value = ?2 AND t.gom IN {IN_BUILD}"
    );
    world.reached = world
        .db
        .as_ref()
        .unwrap()
        .query_row(&sql, params![world.build, world.value], |r| r.get(0))
        .optional()
        .unwrap();
}

#[then("it reaches the type record with that id in the build's client.gom")]
fn reaches_type(world: &World) {
    println!("reached {:?}", world.reached);
    assert_eq!(world.reached, world.expected);
}

/// An enum's type id in client.gom.
const ENUM: u64 = 0x4000_0001_2C3D_4E5F;

#[given("an enum value whose wire value is n")]
fn an_enum(world: &mut World) {
    let conn = ontology();
    world.build = "live:1076125:20260403050009".into();
    let gom = client_gom(
        &conn,
        &world.build,
        bits(FIELD),
        Some(ENUM_TAG),
        Some(bits(ENUM)),
    );
    for (index, name) in ["Inquisitor", "Warrior", "Agent", "BountyHunter"]
        .iter()
        .enumerate()
    {
        conn.execute(
            "INSERT INTO spice_gom_member (gom, enum_id, \"index\", name) VALUES (?1, ?2, ?3, ?4)",
            params![gom, bits(ENUM), i64::try_from(index).unwrap(), name],
        )
        .unwrap();
    }
    // n = 3: one-based, so the third member.
    world.value = object_with_value(
        &conn,
        &world.build,
        "npc.location.dromund_kaas",
        bits(HOLDER),
        bits(FIELD),
        ENUM_TAG,
        3,
    );
    world.expected = Some("Agent".into());
    world.db = Some(conn);
}

#[when("it is joined to spice_gom_member within its build")]
fn join_member(world: &mut World) {
    let sql = format!(
        "SELECT m.name FROM spice_value v \
         JOIN spice_fact f ON f.value = v.value \
         JOIN spice_gom_type t ON t.id = f.field \
         JOIN spice_gom_member m ON m.gom = t.gom AND m.enum_id = t.enum_type AND m.\"index\" = v.int - 1 \
         WHERE v.value = ?2 AND t.gom IN {IN_BUILD}"
    );
    world.reached = world
        .db
        .as_ref()
        .unwrap()
        .query_row(&sql, params![world.build, world.value], |r| r.get(0))
        .optional()
        .unwrap();
}

#[then("it reaches the member at index n - 1 of the field's enum")]
fn reaches_member(world: &World) {
    println!("reached {:?}", world.reached);
    assert_eq!(world.reached, world.expected);
}

// FR-KESSEL-040: no time but the build's, nothing across builds.

#[given("the spice ontology")]
fn the_ontology(world: &mut World) {
    world.db = Some(ontology());
}

#[when("its tables are listed with their columns")]
fn list_tables(world: &mut World) {
    let conn = world.db.as_ref().unwrap();
    let mut tables = conn
        .prepare("SELECT name FROM sqlite_schema WHERE type = 'table' AND name LIKE 'spice\\_%' ESCAPE '\\' ORDER BY name")
        .unwrap();
    let names: Vec<String> = tables
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    world.tables = names
        .into_iter()
        .map(|table| {
            let mut columns = conn
                .prepare("SELECT name FROM pragma_table_info(?1)")
                .unwrap();
            let columns = columns
                .query_map([&table], |r| r.get(0))
                .unwrap()
                .collect::<Result<_, _>>()
                .unwrap();
            (table, columns)
        })
        .collect();
    println!("{} spice tables: {:?}", world.tables.len(), world.tables);
    // The 20 of the rev 6 ontology, spice_script_listed, rev 7's (FR-KESSEL-044), and
    // spice_named_fact, the decoded facts (FR-KESSEL-070).
    assert_eq!(world.tables.len(), 22);
}

/// Whether a column's name says it holds a time.
fn is_time(column: &str) -> bool {
    let parts: Vec<&str> = column.split('_').collect();
    [
        "ms",
        "at",
        "time",
        "date",
        "timestamp",
        "when",
        "day",
        "epoch",
    ]
    .iter()
    .any(|word| parts.contains(word))
}

#[then("no table other than spice_build has a time column")]
fn only_build_has_time(world: &World) {
    let times: Vec<(&str, &str)> = world
        .tables
        .iter()
        .flat_map(|(t, cs)| {
            cs.iter()
                .filter(|c| is_time(c))
                .map(move |c| (t.as_str(), c.as_str()))
        })
        .collect();
    println!("time columns: {times:?}");
    assert_eq!(times, [("spice_build", "valid_ms")]);
}

#[then("no table has a column that names a row of another build")]
fn no_link_across_builds(world: &World) {
    let conn = world.db.as_ref().unwrap();
    for (table, columns) in &world.tables {
        // A column naming a build: `build` or any `<x>_build`, `build_<x>`; steam_buildid is
        // Steam's number for the build, not a spice row.
        let naming: Vec<&String> = columns
            .iter()
            .filter(|c| c.split('_').any(|part| part == "build"))
            .collect();
        let keyed: Vec<String> = conn
            .prepare("SELECT name FROM pragma_table_info(?1) WHERE pk > 0")
            .unwrap()
            .query_map([table], |r| r.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        let foreign: i64 = conn
            .query_row(
                "SELECT count(*) FROM pragma_foreign_key_list(?1)",
                [table],
                |r| r.get(0),
            )
            .unwrap();
        println!("{table}: build columns {naming:?}, key {keyed:?}, foreign keys {foreign}");
        // At most one, `build`, and it is part of the row's own key: the row's own build.
        assert!(naming.len() <= 1, "{table}");
        if let Some(column) = naming.first() {
            assert_eq!(column.as_str(), "build", "{table}");
            assert!(keyed.contains(column), "{table}");
        }
        assert_eq!(foreign, 0, "{table}");
    }
}

// FR-KESSEL-044: the rev 7 migration.

/// The kinds rev 7 adds to `spice_unit`.
const REV7_KINDS: [&str; 15] = [
    "area", "room", "xml", "facefx", "scpt", "sdef", "dds", "bnk", "wem", "acb", "gr2", "jba",
    "mph", "amx", "clo",
];

/// The label id of a slot's name outside the GOM: FNV-1a 64 of "<kind>:<name>", as its bits.
fn label_id(kind: &str, name: &str) -> i64 {
    let hash = format!("{kind}:{name}")
        .bytes()
        .fold(0xCBF2_9CE4_8422_2325_u64, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01B3)
        });
    bits(hash)
}

/// Every row of `sql`, each column as SQLite quotes it.
fn quoted(conn: &Connection, sql: &str) -> Vec<String> {
    let mut statement = conn.prepare(sql).unwrap();
    let n = statement.column_count();
    statement
        .query_map([], |r| {
            Ok((0..n)
                .map(|i| format!("{:?}", r.get_ref(i).unwrap()))
                .collect::<Vec<_>>()
                .join(" | "))
        })
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

#[given("a spice database migrated to rev 7")]
fn migrated_to_rev7(world: &mut World) {
    world.db = Some(ontology());
}

#[when("a unit of each rev 7 kind is recorded")]
fn a_unit_of_each_kind(world: &mut World) {
    let conn = world.db.as_ref().unwrap();
    for kind in REV7_KINDS {
        place(conn, "live:1078953:20261107163121", &hash(kind), kind);
    }
}

#[then(
    "spice_unit holds one unit of each kind area, room, xml, facefx, scpt, sdef, dds, bnk, wem, acb, gr2, jba, mph, amx, clo"
)]
fn a_unit_of_each_kind_held(world: &World) {
    let got: Vec<(String, i64)> = world
        .db
        .as_ref()
        .unwrap()
        .prepare("SELECT kind, count(*) FROM spice_unit GROUP BY kind ORDER BY kind")
        .unwrap()
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    let mut expected: Vec<(String, i64)> =
        REV7_KINDS.iter().map(|k| ((*k).to_owned(), 1)).collect();
    expected.sort();
    assert_eq!(got, expected);
}

#[when(
    "a node with tag element, record or chunk is recorded with the label id of its name as its class id"
)]
fn rev7_nodes(world: &mut World) {
    let conn = world.db.as_ref().unwrap();
    for (node, (tag, kind, name)) in (0_i64..).zip([
        ("element", "xml", "Material"),
        ("record", "room", "instance"),
        ("chunk", "bnk", "HIRC"),
    ]) {
        conn.execute(
            "INSERT INTO spice_node (tree, node, parent, tag, class_id) VALUES (?1, ?2, NULL, ?3, ?4)",
            params![hash("tree"), node, tag, label_id(kind, name)],
        )
        .unwrap();
    }
}

#[then("spice_node holds that node with its tag and that class id")]
fn rev7_nodes_held(world: &World) {
    let conn = world.db.as_ref().unwrap();
    let got: Vec<(String, i64)> = conn
        .prepare("SELECT tag, class_id FROM spice_node ORDER BY node")
        .unwrap()
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(
        got,
        [
            ("element".to_owned(), label_id("xml", "Material")),
            ("record".to_owned(), label_id("room", "instance")),
            ("chunk".to_owned(), label_id("bnk", "HIRC")),
        ]
    );
}

#[given("a spice database migrated to rev 7 and a node with tag record")]
fn a_record(world: &mut World) {
    let conn = ontology();
    conn.execute(
        "INSERT INTO spice_node (tree, node, tag, class_id) VALUES (?1, 0, 'record', ?2)",
        params![hash("tree"), label_id("area", "asset")],
    )
    .unwrap();
    world.db = Some(conn);
}

#[when("a fact of that node is recorded with a label id as its field")]
fn a_record_fact(world: &mut World) {
    world
        .db
        .as_ref()
        .unwrap()
        .execute(
            "INSERT INTO spice_fact (tree, node, slot, field, value) VALUES (?1, 0, 0, ?2, ?3)",
            params![hash("tree"), label_id("area", "path"), hash("value")],
        )
        .unwrap();
}

#[then("spice_fact holds that fact with that field")]
fn a_record_fact_held(world: &World) {
    let field: i64 = world
        .db
        .as_ref()
        .unwrap()
        .query_row(
            "SELECT f.field FROM spice_fact f JOIN spice_node n ON n.tree = f.tree AND n.node = f.node \
             WHERE n.tag = 'record'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(field, label_id("area", "path"));
}

#[when("a value with x, y, z and w is recorded")]
fn a_vec4(world: &mut World) {
    world.db.as_ref().unwrap()
        .execute(
            "INSERT INTO spice_value (value, tag, x, y, z, w) VALUES (?1, 519, 0.5, -1.25, 2.0, 1.0)",
            [hash("vec4")],
        )
        .unwrap();
}

#[then("spice_value holds its x, y, z and w")]
fn a_vec4_held(world: &World) {
    let got: (f64, f64, f64, f64) = world
        .db
        .as_ref()
        .unwrap()
        .query_row("SELECT x, y, z, w FROM spice_value", [], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
        })
        .unwrap();
    assert_eq!(got, (0.5, -1.25, 2.0, 1.0));
}

#[when("a decode run is recorded with a number of bytes unread")]
fn a_decode_run(world: &mut World) {
    world
        .db
        .as_ref()
        .unwrap()
        .execute(
            "INSERT INTO spice_decode (content, decoder, status, values_read, bytes_unread) \
             VALUES (?1, 'read_area', 'ok', 12, 46)",
            [hash("area.dat")],
        )
        .unwrap();
}

#[then("spice_decode holds that run's bytes unread")]
fn a_decode_run_held(world: &World) {
    let unread: i64 = world
        .db
        .as_ref()
        .unwrap()
        .query_row(
            "SELECT bytes_unread FROM spice_decode WHERE content = ?1 AND decoder = 'read_area'",
            [hash("area.dat")],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(unread, 46);
}

#[when("a scriptdef.list record is recorded with its sdef content, id, flag and hash")]
fn a_script_listed(world: &mut World) {
    world
        .db
        .as_ref()
        .unwrap()
        .execute(
            "INSERT INTO spice_script_listed (sdef, id, flag, hash) VALUES (?1, ?2, 1, ?3)",
            params![
                hash("scriptdef.list"),
                bits(0xE000_0000_1234_5678),
                0x7F6E_1C3B_i64
            ],
        )
        .unwrap();
}

#[then("spice_script_listed holds that hash under that sdef content, id and flag")]
fn a_script_listed_held(world: &World) {
    let conn = world.db.as_ref().unwrap();
    let got: i64 = conn
        .query_row(
            "SELECT hash FROM spice_script_listed WHERE sdef = ?1 AND id = ?2 AND flag = 1",
            params![hash("scriptdef.list"), bits(0xE000_0000_1234_5678)],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(got, 0x7F6E_1C3B);
    let keyed: Vec<(String, i64)> = conn
        .prepare("SELECT name, pk FROM pragma_table_info('spice_script_listed') ORDER BY cid")
        .unwrap()
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    let expected: Vec<(String, i64)> = [("sdef", 1), ("id", 2), ("flag", 3), ("hash", 0)]
        .map(|(c, pk)| (c.to_owned(), pk))
        .to_vec();
    assert_eq!(keyed, expected);
}

/// The labels the scenario records: a tag's, a Wwise name's, and one per rev 7 kind.
fn rev7_labels() -> Vec<(i64, String, String)> {
    let mut labels = vec![
        (0x101, "tag".to_owned(), "unsigned".to_owned()),
        (0x82C1_4ED4, "wwise".to_owned(), "play_music".to_owned()),
    ];
    labels.extend(REV7_KINDS.iter().map(|kind| {
        (
            label_id(kind, "name"),
            (*kind).to_owned(),
            "name".to_owned(),
        )
    }));
    labels
}

#[when("labels of tag, of wwise and of each rev 7 kind are recorded")]
fn rev7_labels_recorded(world: &mut World) {
    let conn = world.db.as_ref().unwrap();
    for (id, of, name) in rev7_labels() {
        conn.execute(
            "INSERT INTO spice_label (id, of, name, status) VALUES (?1, ?2, ?3, 'kessel')",
            params![id, of, name],
        )
        .unwrap();
    }
}

#[then("spice_label holds each of them")]
fn rev7_labels_held(world: &World) {
    let got: Vec<(i64, String, String)> = world
        .db
        .as_ref()
        .unwrap()
        .prepare("SELECT id, of, name FROM spice_label ORDER BY rowid")
        .unwrap()
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(got, rev7_labels());
}

/// The rev 6 ontology's version: its one migration's.
const REV6: u64 = 20_261_204_000_001;

/// A table's column names, in order.
fn column_names(conn: &Connection, table: &str) -> Vec<String> {
    conn.prepare("SELECT name FROM pragma_table_info(?1) ORDER BY cid")
        .unwrap()
        .query_map([table], |r| r.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

/// `table`'s rows over its first `n` columns, sorted.
fn table_rows(conn: &Connection, table: &str, n: usize) -> Vec<String> {
    let list = column_names(conn, table)[..n]
        .iter()
        .map(|c| format!("\"{c}\""))
        .collect::<Vec<_>>()
        .join(", ");
    quoted(conn, &format!("SELECT {list} FROM {table} ORDER BY {list}"))
}

/// Each spice table with its columns (name, type, not null, key) and its rows.
fn snapshot(conn: &Connection) -> Vec<(String, Vec<String>, Vec<String>)> {
    let tables: Vec<String> = conn
        .prepare("SELECT name FROM sqlite_schema WHERE type = 'table' AND name LIKE 'spice\\_%' ESCAPE '\\' ORDER BY name")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    tables
        .into_iter()
        .map(|table| {
            let columns = quoted(
                conn,
                &format!("SELECT name, type, \"notnull\", pk FROM pragma_table_info('{table}') ORDER BY cid"),
            );
            let rows = table_rows(conn, &table, columns.len());
            (table, columns, rows)
        })
        .collect()
}

#[given("a spice database at the rev 6 ontology holding a loaded build")]
fn a_rev6_build(world: &mut World) {
    world.path = fresh_dir().join("spice.db");
    migrate(&world.path, Some(REV6));
    let conn = Connection::open(&world.path).unwrap();
    let build = "live:1078953:20261107163121";
    client_gom(&conn, build, bits(FIELD), Some(ENUM_TAG), Some(7));
    object_with_value(
        &conn,
        build,
        "abl.sith_warrior.ravage",
        bits(0xE000_0829_44AF_A2A5),
        bits(FIELD),
        UNSIGNED,
        3,
    );
    conn.execute(
        "INSERT INTO spice_decode (content, decoder, status, values_read) VALUES (?1, 'decode_stream', 'ok', 1)",
        [hash("abl.sith_warrior.ravage")],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO spice_value (value, tag, x, y, z) VALUES (?1, 18, 1.5, 2.5, -3.0)",
        [hash("vector")],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO spice_label (id, of, name, status) VALUES (?1, 'field', 'ablDescription', 'client')",
        [bits(FIELD)],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO spice_check (build, \"check\", subject, expected, found, missing) VALUES (?1, 'guid_proved', 'all', 1, 1, 0)",
        [build],
    )
    .unwrap();
    world.before = snapshot(&conn);
    assert_eq!(world.before.len(), 20);
    world.db = Some(conn);
}

#[when("the rev 7 migration runs")]
fn rev7_runs(world: &mut World) {
    migrate(&world.path, None);
}

#[then("every table, column and row it held before is unchanged")]
fn rev6_unchanged(world: &World) {
    let conn = Connection::open(&world.path).unwrap();
    let after = snapshot(&conn);
    for (table, columns, rows) in &world.before {
        let (_, now, _) = after.iter().find(|t| &t.0 == table).unwrap();
        assert_eq!(&now[..columns.len()], columns.as_slice(), "{table}");
        assert_eq!(&table_rows(&conn, table, columns.len()), rows, "{table}");
        println!(
            "{table}: {} columns, {} rows unchanged",
            columns.len(),
            rows.len()
        );
    }
    assert!(world.before.iter().map(|t| t.2.len()).sum::<usize>() > 0);
    // Rev 7's spice_script_listed, and spice_named_fact, which a later migration adds.
    assert_eq!(after.len(), 22);
}

scenarios!("tests/features", fixtures = [world: World]);
