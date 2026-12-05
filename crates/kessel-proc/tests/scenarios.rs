//! Runs kessel-proc's scenarios from `tests/features/`: FR-KESSEL-031's objects and decode runs,
//! FR-KESSEL-032's trees, FR-KESSEL-033's string refs, FR-KESSEL-034's string tables,
//! FR-KESSEL-035's client.gom, FR-KESSEL-036's registers, FR-KESSEL-038's check,
//! FR-KESSEL-039's unpack and object flow, rev 7's area, room, xml, scpt, dds, bnk, wem and acb
//! processors (FR-KESSEL-045, 046, 047, 050, 054, 055, 056, 058, 060, 061, 062 and 063), its sdef
//! register (FR-KESSEL-059), its model and animation processors (FR-KESSEL-046, 047, 057, 064,
//! 065, 066, 067 and 068), and FR-KESSEL-051's per-kind counts, told units that did not decode and
//! bytes unread.
//!
//! Each scenario writes its units' bytes to a byte store and sends their events through a rannoch
//! Processor running the crate's actions over test flows; each fanned-out row reaches a flow of
//! its own, `unpack.store`, as spice's real flows (#438) will run them. The rows are then read back
//! from the store. The check's scenarios set their builds up from rows the test writes (decided by
//! kessel on #436, 2026-12-04).
//!
//! The fixtures in `tests/fixtures/` were cut from the live install (~/swtor/Assets, version.txt
//! 3106.1.2 / 1078953 / 20261107163121) on 2026-12-04:
//! - `*.obj`: one bucket object each, from its header to its payload's end:
//!   `abl.sith_warrior.ravage` (125.bkt), `itmRatingTablePrototype` (351.bkt), `emt.cold` (82.bkt,
//!   decimal-guid), `phs.all` (354.bkt, described), `pth.space_combat.m06` (7.bkt, an empty
//!   stream), the Republic fleet lobby `vendor_guild_registrar` (158.bkt, one glommed class id),
//!   `lgcVentures_Prototype` (408.bkt, tuples), `itmBudgetedAttributesPrototype` (24.bkt, the
//!   singleton of 3,780,778 stream bytes) and `npc.blueprints.creature.cat.krakjya_a01.strong`
//!   (`npc.krakjya_a01.strong.obj`, a locTextRetrieverMap string ref and a list).
//! - `conversation.node`: the install's smallest prototype, 16141005784235985217.node.
//! - `version.txt`, `buckets.info`, `mount.stb`, `title.stb` and `darth_malgus.stb`
//!   (cnv/location/flashpoint/shared/ilum/multi): whole files.
//! - `abl.stb`: the first three entries of /resources/en-us/str/abl.stb, as a table of their own
//!   (texts as they are, offsets rewritten).
//! - `prototypes.info`: its header, the first three records of each flag, and D3; the count
//!   keeps its CA form, set to the nine records.
//! - `client.gom`: 'DBLB' and version, the first instance, enum, field, association and class
//!   (with up to six property refs) records, and the first field record declaring tag 0x05, with
//!   their padding, in file order, and the zero length.
//! - `area.dat`, `cine_soundstage_hyperspace.dat` and `terrain_jigunna_buffer.dat`: whole files
//!   of Hutta (/resources/world/areas/4611686019802841877/): its area.dat, its smallest room
//!   holding a position property (686 bytes, two instances), and its smallest room holding a
//!   terrain heightmap blob (key a3ab26ae).
//! - `dog_horranth_a01_v01_d.tex`, `sky_dro_skydome.mat`, `utest2.epp` and
//!   `dogfight_surface_1v1_rep_chase_imp.fxspec`: whole files, each the smallest of its kind for its
//!   scenario: a .tex rooted at `TextureObject` (plain UTF-8), a .mat (EF BB BF, a declaration, child
//!   elements and text), an .epp (FF FE 3C 00, attributes)
//!   and the smaller of the two `environments/manaan_main/dogfight_surface_` .fxspec shipped as plain
//!   UTF-8.
//! - `compilednative_14988206292365018106` (/resources/systemgenerated/compilednative/
//!   14988206292365018106, archive key 4527b9cb7a1d5624) and `scriptdef.list`: whole files; the
//!   script is the smallest whose body holds a whole x86-64 function.
//! - `darkgreen.tiny.dds` (DXT5), `white_tile_01.tiny.dds` (DXT1) and
//!   `arena_phase_1_minimaps_r.dds` (BC7 with a DX10 header): whole files, the smallest of each
//!   format with more than one mip: `/resources/art/defaultassets/darkgreen.tiny.dds`,
//!   `/resources/art/fx/texture/glow/white_tile_01.tiny.dds` and
//!   `/resources/world/areas/4611686313826084003/minimaps/arena_phase_1_minimaps_r.dds`.
//! - `z_giraffe.bnk` (`/resources/bnk2/z_giraffe.bnk`), `16755947.wem`
//!   (`/resources/bnk2/streamed/16755947.wem`) and
//!   `cnv_location_tatooine_class_trooper_republic_trooper.acb`
//!   (`/resources/en-us/bnk2/`): whole files, each the smallest of its kind for its scenarios: a bank
//!   holding every section but STMG and ENVS, with an Event, a Play action and a Sound; a streamed
//!   wem of fmt tag 0xFFFF; and a voice-over container of two entries.
//! - Whole files, the smallest of their kind for their scenarios: `face_gemask38_bmn_archetype.gr2`
//!   (/resources/art/dynamic/face/model/, a skinned model of one mesh, one material and two bones,
//!   no BNRY blob), `man_arch_ext_floor_16m_curve_small.gr2` (/resources/art/static/area/
//!   `man_manaan/arch/`, a `generated_collision` mesh and its BNRY blob), `ad_offset_down_up.jba`
//!   (/resources/anim/placeable/envraidsoaplatform/, one block, five tracks, a bone-name table),
//!   `taxi_neu_ship_small_02.anim_library.mph` (`/resources/anim/placeable/taxi_neu_ship_small_02/
//!   anim_library.mph`, a rig of four bones), `creature_loco_cnv.mph.amx` (/resources/anim/creature/
//!   banthaboss/), `acklay_swampacklay_a01.clo` (version 3) and `cat_vrake_a01.clo` (version 1)
//!   (/resources/art/dynamic/creature/model/), `lord_melicoste.fxe` (/resources/en-us/fxe/cnv/
//!   `location/belsavis/class/sith_warrior/`, read to its last byte) and `wampa_base.fxa`
//!   (/resources/server/facefx/, the smallest whose first animation's name index is past its
//!   names).
//!
//! No object of the live install holds a tag 0x11 timer (all 715,742 bucket objects and 10,752
//! conversations decoded, and the 747,155 of the 8.0 PTS), so the timer scenarios read synthetic
//! bytes in the layout claim 31 of 01a1c428 gives.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::fs;
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::time::Duration;

use kessel_spice::ByteStore;
use rannoch_core::{Config, Event, Rannoch, Status};
use rannoch_events::Events;
use rannoch_processor::{FlowDoc, Processor, Sig, check};
use rannoch_queue::{Queue, Settings};
use rstest_bdd_macros::{given, scenarios, then, when};
use rusqlite::{Connection, params};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use uuid::Uuid;

/// What a scenario holds between its steps.
#[derive(Default)]
struct World {
    /// The unit's bytes and, for a string table, its path; for a unit decoded, its kind.
    unit: Vec<u8>,
    path: String,
    kind: String,
    /// Further units a scenario decodes beside `unit`.
    others: Vec<Vec<u8>>,
    /// The spice a scenario's units were loaded into.
    spice: Option<Spice>,
    /// Rows counted before a second load.
    before: Option<Vec<Value>>,
    /// `decode_stream`'s output, when a scenario calls it outside a flow.
    decoded: Option<Map<String, Value>>,
    /// The value a number scenario expects, and the build a check scenario checks.
    expected: Option<i64>,
    build: String,
    /// What a scenario read back from the byte store.
    read_back: Vec<Vec<u8>>,
    /// The rows a scenario's query answered.
    answered: Vec<Vec<Value>>,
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
            "default",
            "enum_type",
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
    (
        30,
        "spice_decode",
        &[
            "content",
            "decoder",
            "status",
            "error",
            "values_read",
            "bytes_unread",
        ],
    ),
    (
        31,
        "spice_node",
        &["tree", "node", "parent", "tag", "class_id"],
    ),
    (
        32,
        "spice_fact",
        &["tree", "node", "slot", "field", "value", "key", "child"],
    ),
    (
        33,
        "spice_value",
        &["value", "tag", "int", "real", "text", "x", "y", "z", "w"],
    ),
    (
        34,
        "spice_check",
        &["build", "check", "subject", "expected", "found", "missing"],
    ),
    (35, "spice_label", &["id", "of", "name", "status"]),
    (36, "spice_script_listed", &["sdef", "id", "flag", "hash"]),
];

/// The flows of rev 7's area, room and xml units.
const AREA: u16 = 40;
const ROOM: u16 = 41;
const XML: u16 = 42;
const SCPT: u16 = 43;
/// The flow of scriptdef.list, a register: its rows, and its unit's row with no tree.
const SDEF: u16 = 44;
/// The flow of rev 7's dds units.
const DDS: u16 = 45;
const BNK: u16 = 46;
const WEM: u16 = 47;
const ACB: u16 = 48;
/// The flows of the model and animation units.
const GR2: u16 = 49;
const JBA: u16 = 50;
const MPH: u16 = 51;
const AMX: u16 = 52;
const CLO: u16 = 53;
const FACEFX: u16 = 54;

/// The `ty` of `table`'s row flow.
fn to(table: &str) -> u16 {
    TABLES.iter().find(|t| t.1 == table).unwrap().0
}

/// A step that calls `action`, sending its row to its table's flow and each item of each list to
/// its own.
fn reader(
    name: &str,
    ty: u16,
    takes: &Value,
    action: &str,
    row: Option<&str>,
    lists: &[&str],
) -> Value {
    let mut steps = vec![json!({ "do": action })];
    if let Some(table) = row {
        steps[0]["next"] = json!({ "ty": to(table), "shape": { "row": format!("${table}") } });
    }
    steps.extend(lists.iter().map(|list| each(list)));
    json!({ "name": name, "ty": ty, "takes": takes.clone(), "steps": steps })
}

/// A step that fans each item of `list` out to its table's flow.
fn each(list: &str) -> Value {
    json!({ "do": "emit", "next": { "ty": to(list), "each": list, "shape": { "row": "$item" } } })
}

/// A flow that reads a unit with `read` and decodes it with `decode_stream`: the object's row is
/// stored with its tree, and the unit's row, decode run and tree rows after it.
fn decoding(name: &str, ty: u16, read: &str, lists: &[&str]) -> Value {
    let mut steps = vec![json!({ "do": format!("{read}.decode_stream"),
        "next": { "ty": to("spice_object"),
            "shape": { "row": "$spice_object", "tree": "$tree" } } })];
    steps.extend(lists.iter().map(|list| each(list)));
    steps.push(json!({ "do": "emit",
        "next": { "ty": to("spice_decode"), "shape": { "row": "$spice_decode" } } }));
    steps.extend(["spice_node", "spice_fact", "spice_value"].map(each));
    steps.push(
        json!({ "do": "store", "with": { "store": { "table": "spice_unit",
        "row": { "content": "$content", "kind": "$kind", "tree": "$tree" } } } }),
    );
    json!({ "name": name, "ty": ty, "takes": { "content": "string", "kind": "string" },
        "steps": steps })
}

/// A flow that decodes a unit with the rev 7 processor `action`: its decode run, its tree's rows
/// and its slots' labels each to their table's flow, and the unit's row with its tree.
fn tree_flow(name: &str, ty: u16, action: &str) -> Value {
    let mut steps = vec![json!({ "do": action,
        "next": { "ty": to("spice_decode"), "shape": { "row": "$spice_decode" } } })];
    steps.extend(["spice_node", "spice_fact", "spice_value", "spice_label"].map(each));
    steps.push(
        json!({ "do": "store", "with": { "store": { "table": "spice_unit",
        "row": { "content": "$content", "kind": "$kind", "tree": "$tree" } } } }),
    );
    json!({ "name": name, "ty": ty, "takes": { "content": "string", "kind": "string" },
        "steps": steps })
}

/// The test flows: one per reader, one per table its rows go to, and the version's.
fn flows() -> Vec<(String, FlowDoc)> {
    let content = json!({ "content": "string" });
    let mut docs = vec![
        decoding("object", 1, "read_header", &["spice_object_class"]),
        decoding("conversation", 2, "read_prot", &[]),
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
        tree_flow("area", AREA, "read_area"),
        tree_flow("room", ROOM, "read_room"),
        tree_flow("xml", XML, "read_xml"),
        tree_flow("scpt", SCPT, "read_scpt"),
        tree_flow("dds", DDS, "read_dds"),
        tree_flow("bnk", BNK, "read_bnk"),
        tree_flow("wem", WEM, "read_wem"),
        tree_flow("acb", ACB, "read_acb"),
        tree_flow("gr2", GR2, "read_gr2"),
        tree_flow("jba", JBA, "read_jba"),
        tree_flow("mph", MPH, "read_mph"),
        tree_flow("amx", AMX, "read_amx"),
        tree_flow("clo", CLO, "read_clo"),
        tree_flow("facefx", FACEFX, "read_facefx"),
        json!({ "name": "sdef", "ty": SDEF, "takes": { "content": "string", "kind": "string" },
            "steps": [{ "do": "read_sdef" }, each("spice_script_listed"),
                { "do": "store", "with": { "store": { "table": "spice_unit",
                    "row": { "content": "$content", "kind": "$kind" } } } }] }),
        reader(
            "check",
            9,
            &json!({ "build": "string" }),
            "check",
            None,
            &["spice_check"],
        ),
    ];
    for (ty, table, columns) in TABLES {
        let mut row: Map<String, Value> = columns
            .iter()
            .map(|c| ((*c).to_owned(), json!(format!("${c}"))))
            .collect();
        // A reader's own row is an object (any); rannoch's shape vocabulary types a list of
        // objects as list<string>, so a fanned-out row's item is typed string.
        let item = if ["spice_object", "spice_stb", "spice_decode"].contains(table) {
            "any"
        } else {
            "string"
        };
        let mut takes = json!({ "row": item });
        // An object's row is stored with the tree decode_stream gave it.
        if *table == "spice_object" {
            takes["tree"] = json!("string");
            row.insert("tree".to_owned(), json!("$tree"));
        }
        docs.push(json!({ "name": table, "ty": ty, "takes": takes,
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

    /// Runs `events`, each a `ty` and its data, through the actions and the test flows, until
    /// every event has its 2.
    fn run(&self, events: Vec<(u16, Map<String, Value>)>) {
        static NEXT: AtomicU64 = AtomicU64::new(1);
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
            for (ty, data) in events {
                let event = Event {
                    id: Uuid::from_u128(u128::from(NEXT.fetch_add(1, Ordering::Relaxed))),
                    source: None,
                    ty,
                    data: Value::Object(data),
                    run_at: None,
                    status: Status::Added,
                };
                rannoch.sender().send(event).unwrap();
            }
            let reads = self.conn();
            let pending = "SELECT count(*) FROM _events e WHERE e.status = 0 AND NOT EXISTS \
                (SELECT 1 FROM _events r WHERE r.source = e.id AND r.status = 2)";
            for _ in 0..2000 {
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

    /// Stores `unit`'s bytes and gives the event data that names it, with `data`.
    fn unit(&self, unit: &[u8], mut data: Map<String, Value>) -> Map<String, Value> {
        data.insert("content".to_owned(), json!(self.store.put(unit).unwrap()));
        data
    }
}

/// Loads the scenario's unit through the flow of `ty`, with `data` beside its content hash.
fn load(world: &mut World, ty: u16, data: Map<String, Value>) {
    let spice = Spice::new();
    let event = spice.unit(&world.unit, data);
    spice.run(vec![(ty, event)]);
    world.spice = Some(spice);
}

/// The data of an event of the decoding flows: a unit of `kind`.
fn of_kind(kind: &str) -> Map<String, Value> {
    Map::from_iter([("kind".to_owned(), json!(kind))])
}

fn db(world: &World) -> Connection {
    world.spice.as_ref().unwrap().conn()
}

/// Every row of `sql`, each column as JSON.
fn rows(world: &World, sql: &str) -> Vec<Vec<Value>> {
    query(&db(world), sql)
}

fn query(conn: &Connection, sql: &str) -> Vec<Vec<Value>> {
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
    load(world, 1, of_kind("object"));
}

#[when("read_prot reads it")]
fn read_prot(world: &mut World) {
    load(world, 2, of_kind("node"));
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
#[given("a field record of the live install's client.gom")]
#[given("a field record of the live install's client.gom whose declared tag is 0x05")]
fn client_gom(world: &mut World) {
    world.unit = fixture("client.gom");
    let kinds: Vec<usize> = records(&world.unit).iter().map(|r| kind_of(r)).collect();
    assert_eq!(kinds.len(), 6);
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

#[then(
    "spice_gom_type records the raw byte at the record's offset 0x20 as its declared tag and records its default as null"
)]
fn declared_tag_no_default(world: &World) {
    let fields: Vec<&[u8]> = records(&world.unit)
        .into_iter()
        .filter(|r| kind_of(r) == 3)
        .collect();
    assert_eq!(fields.len(), 2);
    for field in fields {
        let got = rows(
            world,
            &format!(
                "SELECT declared_tag, \"default\" FROM spice_gom_type WHERE id = {}",
                u64_at(field, 8)
            ),
        );
        assert_eq!(got, [vec![json!(field[0x20]), Value::Null]]);
    }
    let defaults = rows(
        world,
        "SELECT count(*) FROM spice_gom_type WHERE \"default\" IS NOT NULL",
    );
    assert_eq!(defaults, [vec![json!(0)]]);
}

#[then(
    "spice_gom_type records the u64 little-endian at the record's offset 0x21 as the field's enum type"
)]
fn enum_type(world: &World) {
    let field = records(&world.unit)
        .into_iter()
        .find(|r| kind_of(r) == 3 && r[0x20] == 0x05)
        .unwrap();
    let got = rows(
        world,
        &format!(
            "SELECT enum_type FROM spice_gom_type WHERE id = {}",
            u64_at(field, 8)
        ),
    );
    assert_eq!(got, [vec![json!(u64_at(field, 0x21))]]);
    assert_eq!(got[0][0], bits(0xE101_EDF7));
    let others = rows(
        world,
        "SELECT count(*) FROM spice_gom_type WHERE enum_type IS NOT NULL",
    );
    assert_eq!(others, [vec![json!(1)]]);
}

// FR-KESSEL-031's decode runs and FR-KESSEL-032's trees.

/// A 0x0E (stored) object named `dec.synthetic` whose payload is `stream`, its stream starting
/// the payload: header, name, one 00, then the stream.
fn stored(stream: &[u8]) -> Vec<u8> {
    let fqn = b"dec.synthetic";
    let start = 42 + fqn.len() + 1 + 1;
    let mut b = vec![0; 42];
    b[8] = 0x0E;
    let h10 = u16::try_from(start + 8).unwrap();
    b[10..12].copy_from_slice(&h10.to_le_bytes());
    b[30..32].copy_from_slice(&h10.to_le_bytes());
    b[32..36].copy_from_slice(&u32::try_from(stream.len()).unwrap().to_le_bytes());
    b[36..38].copy_from_slice(&h10.to_le_bytes());
    b.extend_from_slice(fqn);
    b.extend_from_slice(&[0, 0]);
    b.extend_from_slice(stream);
    b
}

/// An object of class 1 holding one field, id 5, of `tag` with `value`'s bytes.
fn one_field(tag: u8, value: &[u8]) -> Vec<u8> {
    let mut stream = vec![0x01, 0x01, 0x05, tag];
    stream.extend_from_slice(value);
    stored(&stream)
}

/// `unit` re-stored: its zstd payload decompressed and written as a 0x0E object, so its bytes
/// differ and its stream does not.
fn restored(unit: &[u8]) -> Vec<u8> {
    assert_eq!(unit[8], 0x0F);
    let start = u16_at(unit, 10) - 8;
    let mut payload = Vec::new();
    zstd::stream::read::Decoder::new(&unit[start..])
        .unwrap()
        .single_frame()
        .read_to_end(&mut payload)
        .unwrap();
    let mut b = unit[..start].to_vec();
    b[8] = 0x0E;
    b.extend_from_slice(&payload);
    assert_eq!(b.len(), u16_at(unit, 36) - 8 + u32_at(unit, 32) as usize);
    b
}

#[given("an object unit")]
#[given("an object unit from the live install")]
#[given("a unit event of kind object from the live install")]
fn an_object_unit(world: &mut World) {
    world.unit = fixture("abl.sith_warrior.ravage.obj");
    "object".clone_into(&mut world.kind);
}

#[given("an object unit whose field stream cannot be decoded")]
#[given("synthetic object bytes whose field stream cannot be decoded")]
fn undecodable(world: &mut World) {
    // A field of tag 0x0A, which the grammar does not have.
    world.unit = one_field(0x0A, &[1]);
    "object".clone_into(&mut world.kind);
}

#[given("an object whose field holds a list")]
fn holds_a_list(world: &mut World) {
    world.unit = one_field(0x07, &[0x01, 2, 2, 0, 10, 1, 20]);
    "object".clone_into(&mut world.kind);
}

#[given("an embedded object whose second field's id delta is 1")]
fn delta_one(world: &mut World) {
    world.unit = stored(&[0x01, 0x02, 0x10, 0x01, 7, 0x01, 0x01, 8]);
    "object".clone_into(&mut world.kind);
}

#[given("a list")]
fn a_list(world: &mut World) {
    // Two elements whose wire indices are 3 and 7.
    world.unit = one_field(0x07, &[0x01, 2, 2, 3, 30, 7, 70]);
    "object".clone_into(&mut world.kind);
}

#[given("a map whose second entry has key 7")]
fn map_key_seven(world: &mut World) {
    world.unit = one_field(0x08, &[0x01, 0x01, 2, 2, 3, 30, 7, 70]);
    "object".clone_into(&mut world.kind);
}

#[given("a tag 0x18 tuple of three elements in lgcVentures_Prototype")]
fn ventures(world: &mut World) {
    world.unit = fixture("lgcVentures_Prototype.obj");
    "object".clone_into(&mut world.kind);
}

#[given("a field of tag 0x12")]
fn vector(world: &mut World) {
    let mut v = Vec::new();
    for f in [1.0_f32, -2.5, 3.25] {
        v.extend_from_slice(&f.to_le_bytes());
    }
    world.unit = one_field(0x12, &v);
    "object".clone_into(&mut world.kind);
}

#[given("a field of tag 0x01 whose value bytes are C9 03 E8")]
fn thousand(world: &mut World) {
    world.unit = one_field(0x01, &[0xC9, 0x03, 0xE8]);
    "object".clone_into(&mut world.kind);
}

#[given("a field of tag 0x06")]
fn string_field(world: &mut World) {
    world.unit = one_field(0x06, b"\x05hello");
    "object".clone_into(&mut world.kind);
}

#[given("a map whose key tag is 0x00")]
fn signed_keys(world: &mut World) {
    // Keys -5 (C0 05) and 300 (C9 01 2C), each mapping to an unsigned number.
    world.unit = one_field(
        0x08,
        &[0x00, 0x01, 2, 2, 0xC0, 0x05, 1, 0xC9, 0x01, 0x2C, 2],
    );
    "object".clone_into(&mut world.kind);
}

#[given("a conversation whose field stream is empty")]
#[given("a unit of kind node from the live install")]
fn conversation(world: &mut World) {
    world.unit = fixture("conversation.node");
    "node".clone_into(&mut world.kind);
}

#[given("an object whose header gives a field stream length of 0")]
fn no_stream(world: &mut World) {
    world.unit = fixture("pth.space_combat.m06.obj");
    "object".clone_into(&mut world.kind);
    assert_eq!(u32_at(&world.unit, 32), 0);
}

#[given("the singleton itmBudgetedAttributesPrototype from the live install")]
fn budgeted(world: &mut World) {
    world.unit = fixture("itmBudgetedAttributesPrototype.obj");
    "object".clone_into(&mut world.kind);
}

/// A timer in claim 31's layout: state since 0, state 1, real-time flag 1, start, stop, last
/// fired, fire rate and elapsed 0, marker 0xDEADBEEF (CB DE AD BE EF), script 0, then the tick
/// count 7 and elapsed ticks -8 the marker brings.
const TIMER: &[u8] = &[
    0, 1, 1, 0, 0, 0, 0, 0, 0xCB, 0xDE, 0xAD, 0xBE, 0xEF, 0, 7, 0xC0, 8,
];

#[given("a field of tag 0x11")]
#[given(
    "synthetic 0x11 timer bytes in the HeroTimer layout of 01a1c428-0cc8 claim 31 (state-since, state, a one-byte real-time flag, start, stop, last-fired, fire-rate, elapsed, marker and script), because no object in the live or PTS install holds a timer"
)]
fn timer(world: &mut World) {
    // No object of the live install holds a tag 0x11 field: see this file's header.
    world.unit = one_field(0x11, TIMER);
    "object".clone_into(&mut world.kind);
}

#[given("a number whose first byte is 0xD0 in a field read as {read}")]
fn d0(world: &mut World, read: String) {
    let (tag, bytes, expected): (u8, &[u8], i64) = match read.as_str() {
        "unsigned" => (0x01, &[0xD0, 0xF0], 0xF0),
        "signed" => (0x02, &[0xD0], 0),
        other => panic!("no read {other}"),
    };
    // A second field follows, id 6, the number 9: it decodes only if the read continues where
    // the scenario says.
    let mut stream = vec![0x01, 0x02, 0x05, tag];
    stream.extend_from_slice(bytes);
    stream.extend_from_slice(&[0x01, 0x01, 9]);
    world.unit = stored(&stream);
    "object".clone_into(&mut world.kind);
    world.expected = Some(expected);
}

#[given("a number whose first byte is 0xD2 in a field read as {read}")]
fn d2(world: &mut World, read: String) {
    let (tag, bytes, expected): (u8, &[u8], i64) = match read.as_str() {
        "unsigned" => (0x01, &[0xD2, 0xC9, 0x03, 0xE8], 1000),
        "signed" => (0x02, &[0xD2, 0x03, b'1', b'2', b'3'], 123),
        other => panic!("no read {other}"),
    };
    world.unit = one_field(tag, bytes);
    "object".clone_into(&mut world.kind);
    world.expected = Some(expected);
}

#[given("an object from the live install whose field holds a list")]
#[given("an object holding a string ref")]
fn krakjya(world: &mut World) {
    world.unit = fixture("npc.krakjya_a01.strong.obj");
    "object".clone_into(&mut world.kind);
}

#[given("two trees with the same facts whose root nodes differ in class id")]
fn two_classes(world: &mut World) {
    world.unit = stored(&[0x01, 0x01, 0x05, 0x01, 9]);
    world.others = vec![stored(&[0x02, 0x01, 0x05, 0x01, 9])];
    "object".clone_into(&mut world.kind);
}

#[given("two object units whose bytes differ and whose canonical decodings are the same")]
fn two_encodings(world: &mut World) {
    world.unit = fixture("abl.sith_warrior.ravage.obj");
    world.others = vec![restored(&world.unit)];
    "object".clone_into(&mut world.kind);
    assert_ne!(world.unit, world.others[0]);
}

#[given("two objects from the live install holding the same tag and value")]
fn two_objects(world: &mut World) {
    world.unit = fixture("abl.sith_warrior.ravage.obj");
    world.others = vec![fixture("vendor_guild_registrar.obj")];
    "object".clone_into(&mut world.kind);
}

/// The flow of a decoded unit of `kind`.
fn ty_of(kind: &str) -> u16 {
    if kind == "node" { 2 } else { 1 }
}

/// Decodes the scenario's unit and its others through their flow, in one spice.
fn decode_all(world: &mut World) {
    let spice = Spice::new();
    let kind = world.kind.clone();
    let events = std::iter::once(&world.unit)
        .chain(&world.others)
        .map(|unit| (ty_of(&kind), spice.unit(unit, of_kind(&kind))))
        .collect();
    spice.run(events);
    world.spice = Some(spice);
}

/// Calls `decode_stream` on the scenario's unit outside any flow, with a byte store and no spice.
fn decode_alone(world: &mut World) {
    let dir = fresh_dir();
    let store = ByteStore::new(dir.join("bytes"));
    let spice = dir.join("no-spice.sqlite");
    let content = store.put(&world.unit).unwrap();
    let actions = kessel_proc::actions(&store, &spice);
    let decode = actions
        .iter()
        .find(|a| a.sig().action == "decode_stream")
        .unwrap();
    let input = Map::from_iter([
        ("content".to_owned(), json!(content)),
        ("kind".to_owned(), json!(world.kind)),
    ]);
    world.decoded = Some(decode.run(&Value::Null, &input).unwrap());
    assert!(!spice.exists(), "decode_stream opened spice");
}

#[when("decode_stream decodes it")]
#[when("decode_stream decodes them")]
#[when("the object flow stores the decode")]
#[when("decode_stream decodes both")]
#[when("it is decoded")]
#[when("decode_stream decodes the inner object")]
#[when("their hashes are computed")]
#[when("the object flow runs")]
fn decode_stream(world: &mut World) {
    if world.spice.is_none() && world.kind == "object" && world.path == "no spice" {
        decode_alone(world);
    } else {
        decode_all(world);
    }
}

#[when("decode_stream decodes it from hdr[36] - hdr[10] of its decompressed payload")]
#[when("decode_stream is given its content and kind node")]
fn decode_stream_alone(world: &mut World) {
    decode_alone(world);
}

/// The trees of spice's objects, in content order.
fn trees(world: &World) -> Vec<String> {
    rows(world, "SELECT tree FROM spice_object ORDER BY content")
        .into_iter()
        .map(|r| r[0].as_str().unwrap().to_owned())
        .collect()
}

/// A `spice_fact` row as stored: slot, field, key, value and child.
type StoredFact = (
    i64,
    Option<i64>,
    Option<String>,
    Option<String>,
    Option<i64>,
);

/// The canonical bytes of `tree`'s node `node`, rebuilt from spice's rows.
fn node_bytes(conn: &Connection, tree: &str, node: i64, out: &mut Vec<u8>) {
    let (tag, class_id): (String, Option<i64>) = conn
        .query_row(
            "SELECT tag, class_id FROM spice_node WHERE tree = ?1 AND node = ?2",
            params![tree, node],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    let code = [
        "object", "list", "map", "tuple", "timer", "element", "record",
    ]
    .iter()
    .position(|t| *t == tag)
    .unwrap();
    out.push(u8::try_from(code + 1).unwrap());
    out.extend_from_slice(&class_id.unwrap_or(0).to_le_bytes());
    let mut facts = conn
        .prepare(
            "SELECT slot, field, key, value, child FROM spice_fact WHERE tree = ?1 AND node = ?2",
        )
        .unwrap();
    let mut facts: Vec<StoredFact> = facts
        .query_map(params![tree, node], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
        })
        .unwrap()
        .map(Result::unwrap)
        .collect();
    // Slot order, the slot read as the u64 it is.
    facts.sort_by_key(|f| f.0.cast_unsigned());
    out.extend_from_slice(&u32::try_from(facts.len()).unwrap().to_le_bytes());
    let hash = |h: &str| -> Vec<u8> {
        (0..32)
            .map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap())
            .collect()
    };
    for (slot, field, key, value, child) in facts {
        out.extend_from_slice(&slot.to_le_bytes());
        out.extend_from_slice(&field.unwrap_or(0).to_le_bytes());
        out.extend(key.map_or(vec![0; 32], |k| hash(&k)));
        match (value, child) {
            (Some(v), None) => {
                out.push(0);
                out.extend(hash(&v));
            }
            (None, Some(c)) => {
                out.push(1);
                node_bytes(conn, tree, c, out);
            }
            other => panic!("a fact holds {other:?}"),
        }
    }
}

/// sha256 as lowercase hex.
fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .fold(String::new(), |mut out, b| {
            use std::fmt::Write as _;
            write!(out, "{b:02x}").unwrap();
            out
        })
}

/// Each `spice_value` row's key, and the sha256 of its canonical bytes rebuilt from its columns.
fn value_keys(world: &World) -> Vec<(String, String)> {
    let conn = db(world);
    let mut statement = conn
        .prepare("SELECT value, tag, int, real, text, x, y, z FROM spice_value")
        .unwrap();
    statement
        .query_map([], |r| {
            let mut bytes = u16::try_from(r.get::<_, i64>(1)?)
                .unwrap()
                .to_le_bytes()
                .to_vec();
            if let Some(int) = r.get::<_, Option<i64>>(2)? {
                bytes.extend_from_slice(&int.to_le_bytes());
            }
            if let Some(real) = r.get::<_, Option<f64>>(3)? {
                bytes.extend_from_slice(&real.to_le_bytes());
            }
            if let Some(text) = r.get::<_, Option<String>>(4)? {
                bytes.extend_from_slice(&u32::try_from(text.len()).unwrap().to_le_bytes());
                bytes.extend_from_slice(text.as_bytes());
            }
            for i in 5..8 {
                if let Some(v) = r.get::<_, Option<f64>>(i)? {
                    bytes.extend_from_slice(&v.to_le_bytes());
                }
            }
            Ok((r.get(0)?, sha256(&bytes)))
        })
        .unwrap()
        .map(Result::unwrap)
        .collect()
}

#[then("its tree key is the sha256 of its root node's canonical bytes")]
fn tree_key(world: &World) {
    let [tree] = trees(world).try_into().unwrap();
    let mut bytes = Vec::new();
    node_bytes(&db(world), &tree, 0, &mut bytes);
    assert_eq!(sha256(&bytes), tree);
    let values = value_keys(world);
    assert!(!values.is_empty());
    for (key, rebuilt) in values {
        assert_eq!(key, rebuilt);
    }
}

#[then("both units name the same tree")]
fn same_tree(world: &World) {
    let got = rows(world, "SELECT content, tree FROM spice_unit");
    assert_eq!(got.len(), 2);
    assert_eq!(got[0][1], got[1][1]);
    assert_eq!(got[0][1].as_str().unwrap().len(), 64);
}

/// Counts of `spice_node`, `spice_fact` and `spice_value` rows.
fn tree_rows(world: &World) -> Vec<Value> {
    rows(
        world,
        "SELECT (SELECT count(*) FROM spice_node), (SELECT count(*) FROM spice_fact), \
         (SELECT count(*) FROM spice_value)",
    )
    .remove(0)
}

#[given("a tree spice already holds")]
fn a_tree_held(world: &mut World) {
    let spice = Spice::new();
    world.unit = fixture("abl.sith_warrior.ravage.obj");
    "object".clone_into(&mut world.kind);
    spice.run(vec![(1, spice.unit(&world.unit, of_kind("object")))]);
    world.spice = Some(spice);
    world.before = Some(tree_rows(world));
}

#[when("decode_stream decodes another unit with that canonical decoding")]
fn decode_another(world: &mut World) {
    let spice = world.spice.as_ref().unwrap();
    let other = restored(&world.unit);
    spice.run(vec![(1, spice.unit(&other, of_kind("object")))]);
}

#[then("no spice_node, spice_fact or spice_value row is added")]
fn nothing_added(world: &World) {
    let before = world.before.as_ref().unwrap();
    assert!(before.iter().all(|n| n.as_i64().unwrap() > 0));
    assert_eq!(&tree_rows(world), before);
    let units = rows(
        world,
        "SELECT count(DISTINCT tree), count(*) FROM spice_unit",
    );
    assert_eq!(units, [vec![json!(1), json!(2)]]);
}

/// The one tree's nodes, as (node, parent, tag, class id), in node order.
fn nodes(world: &World) -> Vec<Vec<Value>> {
    rows(
        world,
        "SELECT node, parent, tag, class_id FROM spice_node ORDER BY node",
    )
}

/// The facts of nodes of `tag`, as (node, slot, field, key, value, child).
fn facts_of(world: &World, tag: &str) -> Vec<Vec<Value>> {
    rows(
        world,
        &format!(
            "SELECT f.node, f.slot, f.field, f.key, f.value, f.child FROM spice_fact f \
             JOIN spice_node n ON n.tree = f.tree AND n.node = f.node \
             WHERE n.tag = '{tag}' ORDER BY f.node, f.slot"
        ),
    )
}

/// The `spice_value` row `key` names, as (tag, int, real, text, x, y, z).
fn value(world: &World, key: &Value) -> Vec<Value> {
    let got = rows(
        world,
        &format!(
            "SELECT tag, int, real, text, x, y, z FROM spice_value WHERE value = '{}'",
            key.as_str().unwrap()
        ),
    );
    assert_eq!(got.len(), 1, "{key}");
    got[0].clone()
}

#[then("spice_node holds a node with tag list whose parent is the root object node")]
fn list_under_root(world: &World) {
    assert_eq!(
        nodes(world),
        [
            vec![json!(0), Value::Null, json!("object"), json!(1)],
            vec![json!(1), json!(0), json!("list"), Value::Null],
        ]
    );
    let root = facts_of(world, "object");
    assert_eq!(root[0][5], json!(1));
}

#[then("spice_fact holds its second field under the first field's id plus 1")]
fn second_field(world: &World) {
    let facts = facts_of(world, "object");
    let slots: Vec<(Value, Value)> = facts.iter().map(|f| (f[1].clone(), f[2].clone())).collect();
    assert_eq!(
        slots,
        [(json!(0x10), json!(0x10)), (json!(0x11), json!(0x11))]
    );
    assert_eq!(value(world, &facts[1][4])[1], json!(8));
}

#[then("spice_fact holds each element under the index the wire carries for it")]
fn wire_indices(world: &World) {
    let facts = facts_of(world, "list");
    let got: Vec<(Value, Value)> = facts
        .iter()
        .map(|f| (f[1].clone(), value(world, &f[4])[1].clone()))
        .collect();
    assert_eq!(got, [(json!(3), json!(30)), (json!(7), json!(70))]);
    assert!(facts.iter().all(|f| f[2].is_null()));
}

#[then("spice_fact holds that entry at slot 1 with its key the spice_value of 7")]
fn map_entry(world: &World) {
    let facts = facts_of(world, "map");
    assert_eq!(facts.len(), 2);
    assert_eq!(facts[1][1], json!(1));
    assert_eq!(value(world, &facts[1][3])[..2], [json!(1), json!(7)]);
    assert_eq!(value(world, &facts[1][4])[1], json!(70));
    assert_eq!(value(world, &facts[0][3])[1], json!(3));
}

#[then("spice_fact holds its elements under slots 1, 2 and 3 of a node with tag tuple")]
fn tuple_slots(world: &World) {
    let tuples = rows(
        world,
        "SELECT n.node, n.class_id, group_concat(f.slot) FROM spice_node n \
         JOIN spice_fact f ON f.tree = n.tree AND f.node = n.node \
         WHERE n.tag = 'tuple' GROUP BY n.node HAVING count(*) = 3",
    );
    assert!(!tuples.is_empty());
    for t in &tuples {
        assert_eq!(t[1], Value::Null);
        assert_eq!(t[2], json!("1,2,3"));
    }
}

#[then("its spice_unit row and its spice_object row name the tree it decoded to")]
fn names_its_tree(world: &World) {
    let got = rows(
        world,
        "SELECT u.tree, o.tree, (SELECT count(*) FROM spice_node n WHERE n.tree = u.tree) \
         FROM spice_unit u JOIN spice_object o ON o.content = u.content",
    );
    assert_eq!(got.len(), 1);
    assert_eq!(got[0][0], got[0][1]);
    assert!(got[0][2].as_i64().unwrap() > 0);
}

#[then(
    "spice_value holds one row for that tag and value, keyed by the sha256 of its canonical bytes"
)]
fn one_value(world: &World) {
    let [a, b] = trees(world).try_into().unwrap();
    let shared = rows(
        world,
        &format!(
            "SELECT DISTINCT value FROM spice_fact WHERE tree = '{a}' AND value IS NOT NULL \
             INTERSECT SELECT value FROM spice_fact WHERE tree = '{b}'"
        ),
    );
    assert!(!shared.is_empty());
    let keys = value_keys(world);
    for key in shared {
        let v = value(world, &key[0]);
        let same = rows(
            world,
            &format!(
                "SELECT count(*) FROM spice_value WHERE tag = {} AND int IS {} AND real IS {} \
                 AND text IS {}",
                v[0],
                v[1],
                v[2],
                v[3].as_str()
                    .map_or("NULL".to_owned(), |t| format!("'{t}'"))
            ),
        );
        assert_eq!(same, [vec![json!(1)]]);
        let key = key[0].as_str().unwrap();
        assert!(keys.iter().any(|(k, rebuilt)| k == key && rebuilt == key));
    }
}

/// The value of the field of id 5 of the root object.
fn field_five(world: &World) -> Vec<Value> {
    let facts = facts_of(world, "object");
    let fact = facts.iter().find(|f| f[1] == json!(5)).unwrap();
    value(world, &fact[4])
}

#[then("its spice_value holds the three little-endian floats as x, y and z")]
fn xyz(world: &World) {
    assert_eq!(
        field_five(world),
        [
            json!(0x12),
            Value::Null,
            Value::Null,
            Value::Null,
            json!(1.0),
            json!(-2.5),
            json!(3.25)
        ]
    );
}

#[then("its spice_value holds the int 1000")]
fn int_thousand(world: &World) {
    assert_eq!(field_five(world)[..2], [json!(1), json!(1000)]);
}

#[then("its spice_value holds as text the bytes its length number counts")]
fn text(world: &World) {
    assert_eq!(
        field_five(world)[..4],
        [json!(6), Value::Null, Value::Null, json!("hello")]
    );
}

#[then("each key is read as a signed number")]
fn signed_keys_read(world: &World) {
    let facts = facts_of(world, "map");
    let keys: Vec<Vec<Value>> = facts
        .iter()
        .map(|f| value(world, &f[3])[..2].to_vec())
        .collect();
    assert_eq!(keys, [[json!(0), json!(-5)], [json!(0), json!(300)]]);
}

#[then("its tree holds the GOM object that starts at byte 33 of its content region")]
#[then(
    "it decodes the inner object that starts at byte 33 of the region after the empty field stream"
)]
fn inner_object(world: &World) {
    // The region follows the PROT header's name, whose length (NUL included) is at byte 16.
    let region = &world.unit[20 + u32_at(&world.unit, 16) as usize..];
    // C9 or a literal: this object's class id is one byte, 0x19, and its field count 4.
    assert_eq!(region[33..35], [0x19, 0x04]);
    let (root, facts) = if let Some(out) = &world.decoded {
        assert_eq!(out["spice_decode"]["status"], "ok");
        let root = out["spice_node"][0].clone();
        let facts = out["spice_fact"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|f| f["node"] == 0)
            .count();
        (
            vec![
                root["node"].clone(),
                root["tag"].clone(),
                root["class_id"].clone(),
            ],
            facts,
        )
    } else {
        let root = rows(
            world,
            "SELECT node, tag, class_id FROM spice_node WHERE parent IS NULL",
        );
        let facts = rows(world, "SELECT count(*) FROM spice_fact WHERE node = 0");
        (
            root[0].clone(),
            usize::try_from(facts[0][0].as_i64().unwrap()).unwrap(),
        )
    };
    assert_eq!(root, [json!(0), json!("object"), json!(0x19)]);
    assert_eq!(facts, 4);
}

#[then("its decode succeeds with a tree that holds no facts")]
fn no_facts(world: &World) {
    let got = rows(
        world,
        "SELECT d.status, d.values_read, (SELECT count(*) FROM spice_fact), \
         (SELECT count(*) FROM spice_node), u.tree FROM spice_decode d \
         JOIN spice_unit u ON u.content = d.content",
    );
    assert_eq!(got[0][..4], [json!("ok"), json!(0), json!(0), json!(1)]);
    assert_eq!(got[0][4].as_str().unwrap().len(), 64);
}

#[then("it reads one embedded object and the decode ends at its payload's last byte")]
fn singleton_whole(world: &World) {
    let out = world.decoded.as_ref().unwrap();
    // A decode that stops short of the payload's last byte fails ("bytes after the object").
    assert_eq!(
        out["spice_decode"]["status"], "ok",
        "{}",
        out["spice_decode"]
    );
    let roots: Vec<&Value> = out["spice_node"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|n| n["parent"].is_null())
        .collect();
    assert_eq!(roots.len(), 1);
    assert_eq!(roots[0]["tag"], "object");
    assert_eq!(out["spice_decode"]["values_read"], json!(800_805));
}

/// The facts of the timer node, as (slot, value's tag, value's int).
fn timer_facts(world: &World) -> Vec<(i64, i64, i64)> {
    facts_of(world, "timer")
        .iter()
        .map(|f| {
            let v = value(world, &f[4]);
            (
                f[1].as_i64().unwrap(),
                v[0].as_i64().unwrap(),
                v[1].as_i64().unwrap(),
            )
        })
        .collect()
}

#[then(
    "spice_node holds a node with tag timer whose first number is the spice_fact at slot 1 and each next number at the next slot"
)]
fn timer_slots(world: &World) {
    let got: Vec<(i64, i64)> = timer_facts(world).iter().map(|f| (f.0, f.2)).collect();
    let expected: Vec<(i64, i64)> = (1..)
        .zip([0, 1, 1, 0, 0, 0, 0, 0, 0xDEAD_BEEF, 0, 7, -8])
        .collect();
    assert_eq!(got, expected);
    assert_eq!(nodes(world)[1][2], "timer");
}

#[then("each of the timer's signed numbers is a spice_value with tag 0x102")]
fn timer_signed(world: &World) {
    let facts = timer_facts(world);
    assert_eq!(facts.len(), 12);
    assert!(facts.iter().filter(|f| f.0 != 3).all(|f| f.1 == 0x102));
}

#[then("the timer's one-byte real-time flag is a spice_value with tag 0x101")]
fn timer_flag(world: &World) {
    let facts = timer_facts(world);
    assert_eq!(
        facts.iter().find(|f| f.0 == 3).map(|f| (f.1, f.2)),
        Some((0x101, 1))
    );
}

#[then("its value is {value}")]
fn number_value(world: &World, value: String) {
    assert!(!value.is_empty());
    assert_eq!(field_five(world)[1], json!(world.expected.unwrap()));
}

#[then("its value is {value} and the read continues {after}")]
fn number_and_next(world: &World, value: String, after: String) {
    number_value(world, value);
    assert!(!after.is_empty());
    let facts = facts_of(world, "object");
    let next = facts.iter().find(|f| f[1] == json!(6)).unwrap();
    assert_eq!(crate::value(world, &next[4])[..2], [json!(1), json!(9)]);
}

#[given("a field of tag 0x03 from the live install")]
fn a_bool(world: &mut World) {
    // abl.sith_warrior.ravage holds three tag 0x03 fields, each of raw byte 01.
    an_object_unit(world);
}

#[then("its spice_value holds the field's raw byte in int")]
fn raw_bool(world: &World) {
    let got = rows(
        world,
        "SELECT f.field, v.int FROM spice_fact f JOIN spice_value v ON v.value = f.value \
         WHERE v.tag = 3 ORDER BY f.field",
    );
    let fields = [
        0x4000_0000_8E6E_2740_i64,
        0x4000_0001_1D6E_804C,
        0x4000_0001_97D6_D791,
    ];
    let expected: Vec<Vec<Value>> = fields.iter().map(|f| vec![json!(f), json!(1)]).collect();
    assert_eq!(got, expected);
}

#[given("synthetic object bytes holding a field of tag 0x06 whose bytes are not UTF-8")]
fn not_utf8(world: &mut World) {
    world.unit = one_field(0x06, &[0x02, 0xC3, 0x28]);
    "object".clone_into(&mut world.kind);
}

#[then("the decode fails")]
fn decode_fails(world: &World) {
    let got = rows(world, "SELECT status, error FROM spice_decode");
    assert_eq!(got.len(), 1);
    assert_eq!(got[0][0], json!("failed"));
    assert!(
        got[0][1].as_str().unwrap().contains("UTF-8"),
        "{:?}",
        got[0][1]
    );
}

#[then("spice_decode holds a row with status failed, the error and values read 0")]
fn failed_with_zero(world: &World) {
    let got = rows(
        world,
        "SELECT decoder, status, error, values_read FROM spice_decode",
    );
    assert_eq!(got.len(), 1);
    assert_eq!(got[0][..2], [json!("decode_stream"), json!("failed")]);
    assert!(
        got[0][2].as_str().unwrap().contains("no tag 0x0a"),
        "{:?}",
        got[0][2]
    );
    assert_eq!(got[0][3], json!(0));
}

#[then("its spice_unit and spice_object rows hold tree as the empty text")]
fn empty_tree(world: &World) {
    let got = rows(
        world,
        "SELECT u.tree, o.tree FROM spice_unit u JOIN spice_object o ON o.content = u.content",
    );
    assert_eq!(got, [vec![json!(""), json!("")]]);
    assert_eq!(
        rows(world, "SELECT count(*) FROM spice_node"),
        [vec![json!(0)]]
    );
}

#[then(
    "the root node is numbered 0 and the list's node is numbered after every node the stream reaches before it"
)]
fn pre_order(world: &World) {
    let conn = db(world);
    let [tree] = trees(world).try_into().unwrap();
    // Walk the tree from its root, children in slot order (the stream's order): pre-order
    // visits the nodes as 0, 1, 2, ...
    fn visit(conn: &Connection, tree: &str, node: i64, seen: &mut Vec<i64>) {
        seen.push(node);
        let mut children = conn
            .prepare(
                "SELECT child FROM spice_fact WHERE tree = ?1 AND node = ?2 \
                 AND child IS NOT NULL ORDER BY slot",
            )
            .unwrap();
        let children: Vec<i64> = children
            .query_map(params![tree, node], |r| r.get(0))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        for child in children {
            visit(conn, tree, child, seen);
        }
    }
    let mut seen = Vec::new();
    visit(&conn, &tree, 0, &mut seen);
    let count = nodes(world).len();
    assert_eq!(seen, (0..i64::try_from(count).unwrap()).collect::<Vec<_>>());
    let lists = rows(world, "SELECT node FROM spice_node WHERE tag = 'list'");
    assert!(!lists.is_empty());
}

#[then("the two hashes differ")]
fn hashes_differ(world: &World) {
    let trees = trees(world);
    assert_eq!(trees.len(), 2);
    assert_ne!(trees[0], trees[1]);
    let facts = rows(
        world,
        "SELECT count(DISTINCT value), count(*) FROM spice_fact",
    );
    assert_eq!(facts, [vec![json!(1), json!(2)]]);
}

#[then(
    "spice_decode holds a row for that unit and decoder with its status and the number of values read"
)]
#[then(
    "spice_decode holds a row with decoder decode_stream, status ok, and values read equal to the number of facts read"
)]
fn decode_run(world: &World) {
    let got = rows(
        world,
        "SELECT d.content, d.decoder, d.status, d.error, d.values_read, \
         (SELECT count(*) FROM spice_fact f WHERE f.tree = u.tree) \
         FROM spice_decode d JOIN spice_unit u ON u.content = d.content",
    );
    assert_eq!(got.len(), 1);
    let content = world
        .spice
        .as_ref()
        .unwrap()
        .store
        .put(&world.unit)
        .unwrap();
    assert_eq!(
        got[0][..4],
        [
            json!(content),
            json!("decode_stream"),
            json!("ok"),
            Value::Null
        ]
    );
    assert_eq!(got[0][4], got[0][5]);
    assert!(got[0][4].as_i64().unwrap() > 0);
}

#[then("spice_decode holds a row for that unit and decoder with a failed status and its error")]
fn failed_run(world: &World) {
    let got = rows(world, "SELECT decoder, status, error FROM spice_decode");
    assert_eq!(got.len(), 1);
    assert_eq!(got[0][..2], [json!("decode_stream"), json!("failed")]);
    assert!(
        got[0][2].as_str().unwrap().contains("no tag 0x0a"),
        "{:?}",
        got[0][2]
    );
    assert_eq!(
        rows(world, "SELECT count(*) FROM spice_node"),
        [vec![json!(0)]]
    );
}

// FR-KESSEL-033: text is never copied.

#[then("its spice_value holds the ref's number and not the text it names")]
fn string_ref(world: &World) {
    // locTextRetrieverMap's packed string ref, field 0x400000115CE87488 (01a1c428 claim 70).
    let got = rows(
        world,
        &format!(
            "SELECT v.tag, v.int, v.real, v.text FROM spice_fact f \
             JOIN spice_value v ON v.value = f.value WHERE f.field = {}",
            0x4000_0011_5CE8_7488_i64
        ),
    );
    assert!(!got.is_empty());
    for v in got {
        assert_eq!(v[0], json!(2));
        let int = v[1].as_i64().unwrap();
        assert!(int >> 32 > 0, "id2 is in the high 32 bits: {int:#x}");
        assert_eq!(v[2..], [Value::Null, Value::Null]);
    }
}

// FR-KESSEL-039: unpack and the object flow.

#[given("a fanned-out row that reaches its child flow as one field holding an object")]
fn fanned_out(world: &mut World) {
    mount_stb(world);
}

#[when("unpack.store runs")]
fn unpack_store(world: &mut World) {
    read_stb(world);
}

#[then("the stored row holds that object's fields as its columns")]
fn unpacked(world: &World) {
    let got = rows(
        world,
        "SELECT count(*), count(DISTINCT id1), min(content = (SELECT content FROM spice_stb)) \
         FROM spice_string",
    );
    assert_eq!(got[0][0], json!(u32_at(&world.unit, 3)));
    assert_eq!(got[0][2], json!(1));
}

#[then("its spice_object row is stored once, after decode_stream, naming its tree")]
fn object_with_tree(world: &World) {
    let got = rows(
        world,
        "SELECT o.fqn, o.tree = u.tree, length(o.tree) FROM spice_object o \
         JOIN spice_unit u ON u.content = o.content",
    );
    assert_eq!(
        got,
        [vec![json!("abl.sith_warrior.ravage"), json!(1), json!(64)]]
    );
}

#[given("a unit of kind object in the byte store and no spice database open")]
fn no_spice(world: &mut World) {
    an_object_unit(world);
    "no spice".clone_into(&mut world.path);
}

#[then("it gives its tree without reading spice")]
fn tree_without_spice(world: &World) {
    let out = world.decoded.as_ref().unwrap();
    assert_eq!(out["spice_decode"]["status"], "ok");
    assert_eq!(out["tree"].as_str().unwrap().len(), 64);
    assert_eq!(out["spice_node"][0]["tree"], out["tree"]);
}

#[given("a spice holding a spice_object row for a unit")]
fn object_held(world: &mut World) {
    an_object_unit(world);
    let spice = Spice::new();
    let content = spice.store.put(&world.unit).unwrap();
    spice
        .conn()
        .execute(
            "INSERT INTO spice_object (content, fqn, kind, tree) VALUES (?1, 'first', 'abl', 'x')",
            [content],
        )
        .unwrap();
    world.spice = Some(spice);
    world.before = Some(rows(world, "SELECT * FROM spice_object").remove(0));
}

#[when("the object flow stores a row for the same unit again")]
fn store_again(world: &mut World) {
    let spice = world.spice.as_ref().unwrap();
    spice.run(vec![(1, spice.unit(&world.unit, of_kind("object")))]);
}

#[then("spice_object still holds the first row, unchanged")]
fn first_row(world: &World) {
    let got = rows(world, "SELECT * FROM spice_object");
    assert_eq!(got, [world.before.clone().unwrap()]);
    // The flow ran: its unit row is there, with the tree it decoded.
    let unit = rows(world, "SELECT length(tree) FROM spice_unit");
    assert_eq!(unit, [vec![json!(64)]]);
}

// FR-KESSEL-038: the check.

/// The builds a check scenario writes, and the GUIDs and names its rows use.
const BUILD: &str = "live:1078953:20261107163121";
const G1: u64 = 0xE000_0829_44AF_A2A5;
const G2: u64 = 0xE000_0000_6B56_94AA;
const G3: u64 = 0xE000_0000_56C4_ED0B;
const G4: u64 = 0xE000_5F3D_F6E9_4941;
const UNRESOLVED: u64 = 0xE000_0000_DEAD_0001;
const CLASS: u64 = 0x4000_0009_6745_3DBA;
const NO_CLASS: u64 = 0x4000_0009_0000_0001;
const FIELD: u64 = 0x4000_0002_7F6E_1C3B;
const ENUM: u64 = 0x4000_0001_2C3D_4E5F;

/// Rows a check scenario writes into its spice.
struct Rows<'c> {
    conn: &'c Connection,
    build: String,
}

impl Rows<'_> {
    fn new<'c>(conn: &'c Connection, build: &str, branch: &str, valid_ms: i64) -> Rows<'c> {
        conn.execute(
            "INSERT INTO spice_build (build, branch, valid_ms) VALUES (?1, ?2, ?3)",
            params![build, branch, valid_ms],
        )
        .unwrap();
        Rows {
            conn,
            build: build.to_owned(),
        }
    }

    /// A file of the build under `key`, holding `content` as its one unit.
    fn file(&self, key: i64, content: &str) {
        self.conn
            .execute(
                "INSERT INTO spice_file (build, archive, key, content) VALUES (?1, 'main', ?2, ?3)",
                params![self.build, key, content],
            )
            .unwrap();
        self.conn
            .execute(
                "INSERT OR IGNORE INTO spice_unit_in (file, position, unit) VALUES (?1, 0, ?1)",
                [content],
            )
            .unwrap();
    }

    /// A file under a key of its own.
    fn unit(&self, content: &str) {
        let key: i64 = self
            .conn
            .query_row("SELECT count(*) + 1 FROM spice_file", [], |r| r.get(0))
            .unwrap();
        self.file(key, content);
    }

    /// An object of `kind` with `guid`, read by the build, its decode run `status`, and its tree
    /// holding `values` (tag, int, field) when it has any.
    fn object(
        &self,
        name: &str,
        guid: u64,
        proved: bool,
        status: &str,
        values: &[(i64, u64, u64)],
    ) {
        let content = format!("{}/{name}", self.build);
        self.unit(&content);
        let kind = name.split_once('.').map_or("singleton", |k| k.0);
        let tree = format!("{content}/tree");
        self.conn
            .execute(
                "INSERT INTO spice_object (content, guid, fqn, kind, guid_proved, tree) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![content, guid.cast_signed(), name, kind, proved, tree],
            )
            .unwrap();
        self.conn
            .execute(
                "INSERT INTO spice_decode (content, decoder, status) VALUES (?1, 'decode_stream', ?2)",
                [&content, status],
            )
            .unwrap();
        for (slot, (tag, int, field)) in (0_i64..).zip(values) {
            let value = format!("{tag}:{int}");
            self.conn
                .execute(
                    "INSERT OR IGNORE INTO spice_value (value, tag, int) VALUES (?1, ?2, ?3)",
                    params![value, tag, int.cast_signed()],
                )
                .unwrap();
            self.conn
                .execute(
                    "INSERT INTO spice_fact (tree, node, slot, field, value) VALUES (?1, 0, ?2, ?3, ?4)",
                    params![tree, slot, field.cast_signed(), value],
                )
                .unwrap();
        }
    }

    fn pinf(&self, guids: &[u64]) {
        let pinf = format!("{}/prototypes.info", self.build);
        self.unit(&pinf);
        for guid in guids {
            self.conn
                .execute(
                    "INSERT INTO spice_prototype (pinf, guid, flag) VALUES (?1, ?2, 3)",
                    params![pinf, guid.cast_signed()],
                )
                .unwrap();
        }
    }

    /// buckets.info listing `listed`, and the files of those in `read`.
    fn buckets(&self, listed: &[&str], read: &[&str]) {
        let pbck = format!("{}/buckets.info", self.build);
        self.unit(&pbck);
        for (position, name) in (0_i64..).zip(listed) {
            self.conn
                .execute(
                    "INSERT INTO spice_bucket_listed (pbck, position, bucket_name) VALUES (?1, ?2, ?3)",
                    params![pbck, position, name],
                )
                .unwrap();
        }
        for name in read {
            let key = kessel_proc::lookup3(&format!("/resources/systemgenerated/buckets/{name}"));
            self.file(key.cast_signed(), &format!("{}/{name}", self.build));
        }
    }

    /// The build's client.gom: class `CLASS`, field `FIELD` declared 0x05 of enum `ENUM`, whose
    /// members are indices 0 and 1.
    fn gom(&self) {
        let gom = format!("{}/client.gom", self.build);
        self.unit(&gom);
        self.conn
            .execute(
                "INSERT INTO spice_gom_type (gom, id, kind) VALUES (?1, ?2, 'class')",
                params![gom, CLASS.cast_signed()],
            )
            .unwrap();
        self.conn
            .execute(
                "INSERT INTO spice_gom_type (gom, id, kind, declared_tag, enum_type) \
                 VALUES (?1, ?2, 'field', 5, ?3)",
                params![gom, FIELD.cast_signed(), ENUM.cast_signed()],
            )
            .unwrap();
        for (index, name) in [(0, "Inquisitor"), (1, "Warrior")] {
            self.conn
                .execute(
                    "INSERT INTO spice_gom_member (gom, enum_id, \"index\", name) VALUES (?1, ?2, ?3, ?4)",
                    params![gom, ENUM.cast_signed(), index, name],
                )
                .unwrap();
        }
    }
}

/// The loaded build every check scenario starts from:
/// - prototypes.info registers G1, G2 and G3; the build read objects of G1, G2 and G4;
/// - buckets.info lists 0.bkt, 1.bkt and 2.bkt; the build filed 0.bkt and 1.bkt;
/// - abl.a (G1, proved, decoded) holds a GUID ref to G2 and one to nothing, a class ref to CLASS
///   and one to nothing, and enum values 2 and 5 in FIELD (members 0 and 1);
/// - npc.b (G2, proved, decoded) and npc.c (G4, not proved, its decode failed).
fn loaded_build(conn: &Connection, build: &str, valid_ms: i64) {
    let b = Rows::new(conn, build, "live", valid_ms);
    b.pinf(&[G1, G2, G3]);
    b.buckets(&["0.bkt", "1.bkt", "2.bkt"], &["0.bkt", "1.bkt"]);
    b.gom();
    b.object(
        "abl.a",
        G1,
        true,
        "ok",
        &[
            (0x01, G2, 1),
            (0x01, UNRESOLVED, 1),
            (0x0F, CLASS, 2),
            (0x0F, NO_CLASS, 2),
            (0x05, 2, FIELD),
            (0x05, 5, FIELD),
            // A string ref (a signed number) is not counted.
            (0x02, (0x0011_D05C << 32) | 0x0014_7CAC, 3),
        ],
    );
    b.object("npc.b", G2, true, "ok", &[]);
    b.object("npc.c", G4, false, "failed", &[]);
}

/// A previous build of the branch, holding `abl` abl objects and `npc` npc objects.
fn earlier_build(
    conn: &Connection,
    build: &str,
    branch: &str,
    valid_ms: i64,
    abl: usize,
    npc: usize,
) {
    let b = Rows::new(conn, build, branch, valid_ms);
    for i in 0..abl {
        b.object(&format!("abl.{i}"), G1, true, "ok", &[]);
    }
    for i in 0..npc {
        b.object(&format!("npc.{i}"), G2, true, "ok", &[]);
    }
}

fn check_spice(world: &mut World, setup: impl FnOnce(&Connection)) {
    let spice = Spice::new();
    setup(&spice.conn());
    world.spice = Some(spice);
    BUILD.clone_into(&mut world.build);
}

#[given("a build whose prototypes.info registers a GUID whose object the load did not read")]
#[given("a loaded build")]
#[given("a build whose buckets.info lists a bucket the load did not read")]
#[given(
    "a loaded build holding a 0x01 value whose top 16 bits are 0xE000 and which no spice_object of the build holds as its guid"
)]
#[given("a loaded build holding an object whose guid_proved is false")]
#[given("a loaded build holding an object whose decode failed")]
#[given("the first build loaded on a branch")]
#[given(
    "a build whose spice_file holds the lookup3 key of /resources/systemgenerated/buckets/<name> for a listed bucket, with spice_unit_in rows for that file's content"
)]
#[given(
    "a loaded build holding a 0x0f value that no spice_gom_type of the build's client.gom holds"
)]
#[given(
    "a loaded build holding a 0x05 value, in a field whose declared tag is 0x05, with no spice_gom_member at value - 1"
)]
fn a_loaded_build(world: &mut World) {
    check_spice(world, |conn| loaded_build(conn, BUILD, 1_000));
}

#[given("a build loaded after another build of the same branch")]
fn after_another(world: &mut World) {
    check_spice(world, |conn| {
        earlier_build(conn, "live:1:1", "live", 500, 2, 1);
        loaded_build(conn, BUILD, 1_000);
    });
}

#[given("three builds of one branch with valid_ms in increasing order")]
fn three_builds(world: &mut World) {
    check_spice(world, |conn| {
        earlier_build(conn, "live:1:1", "live", 100, 1, 1);
        earlier_build(conn, "live:2:2", "live", 200, 3, 1);
        // Another branch's build between them is not the previous build.
        earlier_build(conn, "pts:9:9", "pts", 900, 7, 7);
        loaded_build(conn, BUILD, 1_000);
    });
}

#[when("the build's check runs")]
#[when("the third build's check runs")]
#[when("the check runs")]
fn check_runs(world: &mut World) {
    let spice = world.spice.as_ref().unwrap();
    let data = Map::from_iter([("build".to_owned(), json!(world.build))]);
    spice.run(vec![(9, data)]);
}

/// The build's `spice_check` rows of `check`, as (subject, expected, found, missing).
fn checked(world: &World, check: &str) -> Vec<Vec<Value>> {
    rows(
        world,
        &format!(
            "SELECT subject, expected, found, missing FROM spice_check \
             WHERE build = '{BUILD}' AND \"check\" = '{check}' ORDER BY subject"
        ),
    )
}

fn row_of(subject: impl Into<Value>, counts: [Option<i64>; 3]) -> Vec<Value> {
    let mut row = vec![subject.into()];
    row.extend(counts.map(|c| json!(c)));
    row
}

#[then(
    "spice_check holds a prototypes row whose subject is that GUID in decimal, with expected 1, found 0 and missing 1"
)]
fn missing_prototype(world: &World) {
    let got = checked(world, "prototypes");
    assert!(
        got.contains(&row_of(G3.to_string(), [Some(1), Some(0), Some(1)])),
        "{got:?}"
    );
    assert_eq!(got.len(), 2);
}

#[then(
    "spice_check's prototypes row of subject 'all' holds the registered count as expected, the read count as found and their difference as missing"
)]
fn prototypes_all(world: &World) {
    let got = checked(world, "prototypes");
    assert_eq!(got[1], row_of("all", [Some(3), Some(2), Some(1)]));
}

#[then(
    "spice_check holds a buckets row whose subject is that bucket's name, with expected 1, found 0 and missing 1"
)]
fn missing_bucket(world: &World) {
    let got = checked(world, "buckets");
    assert_eq!(
        got,
        [
            row_of("2.bkt", [Some(1), Some(0), Some(1)]),
            row_of("all", [Some(3), Some(2), Some(1)])
        ]
    );
}

#[then(
    "spice_check's buckets row of subject 'all' holds the listed count as expected, the read count as found and their difference as missing"
)]
fn buckets_all(world: &World) {
    let got = checked(world, "buckets");
    assert!(
        got.contains(&row_of("all", [Some(3), Some(2), Some(1)])),
        "{got:?}"
    );
}

#[then("that bucket is not listed as missing")]
fn bucket_read(world: &World) {
    let subjects: Vec<Value> = checked(world, "buckets")
        .into_iter()
        .map(|r| r[0].clone())
        .collect();
    assert!(!subjects.contains(&json!("0.bkt")));
    assert!(!subjects.contains(&json!("1.bkt")));
    assert!(subjects.contains(&json!("2.bkt")));
}

#[then(
    "spice_check holds, for each kind as subject, the previous build's object count as expected, this build's as found, and max(0, expected - found) as missing"
)]
fn per_kind(world: &World) {
    assert_eq!(
        checked(world, "objects_per_kind"),
        [
            row_of("abl", [Some(2), Some(1), Some(1)]),
            row_of("npc", [Some(1), Some(2), Some(0)])
        ]
    );
}

#[then("its objects-per-kind expected counts are the second build's")]
fn second_builds(world: &World) {
    assert_eq!(
        checked(world, "objects_per_kind"),
        [
            row_of("abl", [Some(3), Some(1), Some(2)]),
            row_of("npc", [Some(1), Some(2), Some(0)])
        ]
    );
}

#[then(
    "spice_check holds one objects-per-kind row, subject '(no previous build)', with found its object total and expected and missing null"
)]
fn first_build(world: &World) {
    assert_eq!(
        checked(world, "objects_per_kind"),
        [row_of("(no previous build)", [None, Some(3), None])]
    );
}

#[then("spice_check's unresolved_refs row of subject guid counts it as missing")]
#[then("spice_check's unresolved_refs row of subject class counts it as missing")]
#[then("spice_check's unresolved_refs row of subject enum counts it as missing")]
fn unresolved(world: &World) {
    assert_eq!(
        checked(world, "unresolved_refs"),
        [
            row_of("class", [Some(2), Some(1), Some(1)]),
            row_of("enum", [Some(2), Some(1), Some(1)]),
            row_of("guid", [Some(2), Some(1), Some(1)])
        ]
    );
}

#[then("spice_check holds no unresolved_refs row of subject string")]
fn no_string_refs(world: &World) {
    let subjects: Vec<Value> = checked(world, "unresolved_refs")
        .into_iter()
        .map(|r| r[0].clone())
        .collect();
    assert_eq!(subjects, [json!("class"), json!("enum"), json!("guid")]);
}

#[then("spice_check holds a guid_proved row whose subject is that object's GUID in decimal")]
#[then(
    "spice_check's guid_proved row of subject 'all' holds the object count as expected, the proved count as found and the rest as missing"
)]
fn guid_proved(world: &World) {
    assert_eq!(
        checked(world, "guid_proved"),
        [
            row_of(G4.to_string(), [Some(1), Some(0), Some(1)]),
            row_of("all", [Some(3), Some(2), Some(1)])
        ]
    );
}

#[then(
    "spice_check's decode_errors row for its kind counts it as missing, with the kind's units as expected and those decoded ok as found"
)]
fn decode_errors(world: &World) {
    assert_eq!(
        checked(world, "decode_errors"),
        [
            row_of("abl", [Some(1), Some(1), Some(0)]),
            row_of("npc", [Some(2), Some(1), Some(1)])
        ]
    );
}

// Rev 7: the area and room processors (FR-KESSEL-045, 046, 047, 050, 054, 055).

/// The label id of a slot outside the GOM: FNV-1a 64 of "<kind>:<name>", as spice stores it.
fn label(kind: &str, name: &str) -> i64 {
    format!("{kind}:{name}")
        .bytes()
        .fold(0xCBF2_9CE4_8422_2325_u64, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01B3)
        })
        .cast_signed()
}

/// One instance of a room .dat as the test reads it, apart from `read_room`.
#[derive(Debug)]
struct Placed {
    u8s: [i64; 3],
    id: i64,
    asset: i64,
    count: u32,
    length: u32,
    /// Each property's type, key and value bytes.
    properties: Vec<(u8, u32, Vec<u8>)>,
}

/// A room .dat's instance table offset, its instances, and where the last instance ends.
fn placed(b: &[u8]) -> (usize, Vec<Placed>, usize) {
    let table = u32_at(b, 28) as usize;
    let mut at = table + 4;
    let mut out = Vec::new();
    for _ in 0..u32_at(b, table) {
        assert_eq!(b[at..at + 4], [0x34, 0x12, 0xcd, 0xab]);
        let mut instance = Placed {
            u8s: [b[at + 4], b[at + 21], b[at + 30]].map(i64::from),
            id: u64_at(b, at + 5),
            asset: u64_at(b, at + 13),
            count: u32_at(b, at + 22),
            length: u32_at(b, at + 26),
            properties: Vec::new(),
        };
        at += 31;
        for _ in 0..instance.count {
            let (kind, key) = (b[at], u32_at(b, at + 1));
            at += 5;
            let len = match kind {
                0 => 1,
                1..=4 => 4,
                5 => 8,
                6 => 12,
                7 => 16,
                8 | 9 => {
                    at += 4;
                    u32_at(b, at - 4) as usize
                }
                other => panic!("property type {other}"),
            };
            instance
                .properties
                .push((kind, key, b[at..at + len].to_vec()));
            at += len;
        }
        out.push(instance);
    }
    (table, out, at)
}

/// An area.dat's room names, its assets as (id, path), and where its asset table ends.
fn listed(b: &[u8]) -> (Vec<String>, Vec<(i64, String)>, usize) {
    let text = |at: usize| {
        let len = u32_at(b, at) as usize;
        let s = String::from_utf8(b[at + 4..at + 4 + len].to_vec()).unwrap();
        (s.trim_end_matches('\0').to_owned(), at + 4 + len)
    };
    let mut at = 0x56 + 4;
    let mut rooms = Vec::new();
    for _ in 0..u32_at(b, 0x56) {
        let (room, next) = text(at);
        rooms.push(room);
        at = next;
    }
    let mut assets = Vec::new();
    let count = u32_at(b, at);
    at += 4;
    for _ in 0..count {
        let (path, next) = text(at + 8);
        assets.push((u64_at(b, at), path));
        at = next;
    }
    (rooms, assets, at)
}

fn rev7(world: &mut World, fixture_name: &str, kind: &str) {
    world.unit = fixture(fixture_name);
    kind.clone_into(&mut world.kind);
}

/// Decodes `units` through the flow of the scenario's kind, in the scenario's spice or a new one.
fn decode_rev7(world: &mut World, units: &[Vec<u8>]) {
    let spice = world.spice.take().unwrap_or_else(Spice::new);
    let ty = match world.kind.as_str() {
        "area" => AREA,
        "xml" => XML,
        "scpt" => SCPT,
        "sdef" => SDEF,
        "dds" => DDS,
        "bnk" => BNK,
        "wem" => WEM,
        "acb" => ACB,
        "gr2" => GR2,
        "jba" => JBA,
        "mph" => MPH,
        "amx" => AMX,
        "clo" => CLO,
        "facefx" => FACEFX,
        _ => ROOM,
    };
    let events = units
        .iter()
        .map(|unit| (ty, spice.unit(unit, of_kind(&world.kind))))
        .collect();
    spice.run(events);
    world.spice = Some(spice);
}

/// The record nodes named `name` of a unit of `kind`, in node order.
fn records_named(world: &World, kind: &str, name: &str) -> Vec<i64> {
    rows(
        world,
        &format!(
            "SELECT node FROM spice_node WHERE tag = 'record' AND class_id = {} ORDER BY node",
            label(kind, name)
        ),
    )
    .into_iter()
    .map(|r| r[0].as_i64().unwrap())
    .collect()
}

/// The values node `node` holds in slots of `field`, in slot order, each as its tag, int, real,
/// text, x, y, z and w.
fn held(world: &World, node: i64, field: i64) -> Vec<Vec<Value>> {
    rows(
        world,
        &format!(
            "SELECT v.tag, v.int, v.real, v.text, v.x, v.y, v.z, v.w FROM spice_fact f \
             JOIN spice_value v ON v.value = f.value WHERE f.node = {node} AND f.field = {field} \
             ORDER BY f.slot"
        ),
    )
}

/// The one int node `node` holds in its slot `name`, checking its tag is 0x101.
fn unsigned_in(world: &World, node: i64, name: &str) -> i64 {
    let got = held(world, node, label("room", name));
    assert_eq!(got.len(), 1, "{name} of node {node}: {got:?}");
    assert_eq!(got[0][0], 0x101, "{name}'s tag");
    got[0][1].as_i64().unwrap()
}

/// The room's instances as the test reads them, beside spice's instance records.
fn instances(world: &World) -> Vec<(Placed, i64)> {
    let (_, placed, _) = placed(&world.unit);
    let nodes = records_named(world, "room", "instance");
    assert_eq!(placed.len(), nodes.len());
    assert_ne!(nodes.len(), 0);
    placed.into_iter().zip(nodes).collect()
}

/// The room fixture with a byte changed where no proven layout reads: in the room's own path,
/// between the instance table offset and the table.
fn restated_room(unit: &[u8]) -> Vec<u8> {
    let mut other = unit.to_vec();
    assert_eq!(other[0x41], b'4');
    other[0x41] = b'5';
    other
}

#[given("two units of one rev 7 kind whose bytes differ and whose canonical decoding is the same")]
fn two_rooms(world: &mut World) {
    rev7(world, "cine_soundstage_hyperspace.dat", "room");
    world.others = vec![restated_room(&world.unit)];
    assert_ne!(world.unit, world.others[0]);
}

#[when("both are decoded")]
fn both_decoded(world: &mut World) {
    let units = [world.unit.clone(), world.others[0].clone()];
    decode_rev7(world, &units);
}

#[then("their spice_unit.tree names the same tree")]
fn their_tree(world: &World) {
    same_tree(world);
    let ok = rows(
        world,
        "SELECT count(*) FROM spice_decode WHERE status = 'ok'",
    );
    assert_eq!(ok, [vec![json!(2)]]);
}

#[given("a spice that holds the tree of a unit of a rev 7 kind")]
fn a_room_held(world: &mut World) {
    rev7(world, "cine_soundstage_hyperspace.dat", "room");
    let unit = world.unit.clone();
    decode_rev7(world, &[unit]);
    world.before = Some(tree_rows(world));
}

#[when("another unit with that canonical decoding is decoded")]
fn another_room(world: &mut World) {
    let other = restated_room(&world.unit);
    decode_rev7(world, &[other]);
}

#[given("a unit of a rev 7 kind some of whose bytes no proven layout covers")]
#[given("a unit of a rev 7 kind in the byte store")]
#[given(
    "a unit of a rev 7 kind whose bytes are in the byte store and whose archive is not present"
)]
#[given("a room .dat from Hutta on the live install")]
fn a_room(world: &mut World) {
    rev7(world, "cine_soundstage_hyperspace.dat", "room");
}

#[given("a room .dat from Hutta on the live install holding an instance with a position property")]
#[given(
    "a room .dat from Hutta on the live install holding an instance with a position property (type 6, vec3)"
)]
fn a_room_with_a_position(world: &mut World) {
    a_room(world);
    let (_, placed, _) = placed(&world.unit);
    assert!(
        placed
            .iter()
            .any(|i| i.properties.iter().any(|p| (p.0, p.1) == (6, 0x4f77_e269)))
    );
}

#[given(
    "a room .dat from the live install holding a terrain heightmap instance, whose heightmap property (key a3ab26ae) is a blob"
)]
fn a_heightmap_room(world: &mut World) {
    rev7(world, "terrain_jigunna_buffer.dat", "room");
    assert!(!heightmaps(&world.unit).is_empty());
}

/// The heightmap blobs (type 9, key a3ab26ae) of a room's instances.
fn heightmaps(unit: &[u8]) -> Vec<Vec<u8>> {
    let (_, placed, _) = placed(unit);
    placed
        .into_iter()
        .flat_map(|i| i.properties)
        .filter(|p| (p.0, p.1) == (9, 0xa3ab_26ae))
        .map(|p| p.2)
        .collect()
}

#[given("a decoded room .dat from the live install holding a terrain heightmap blob")]
fn a_decoded_heightmap_room(world: &mut World) {
    a_heightmap_room(world);
    read_room(world);
}

#[when("its read action decodes it")]
#[when("read_room decodes it")]
#[when("read_area decodes it")]
fn read_room(world: &mut World) {
    let unit = world.unit.clone();
    decode_rev7(world, &[unit]);
}

#[then("spice_decode records the number of those bytes as its bytes unread")]
fn bytes_unread(world: &World) {
    let (table, _, end) = placed(&world.unit);
    let unread = (table - 32) + (world.unit.len() - end);
    assert!(table > 32 && end < world.unit.len());
    let got = rows(
        world,
        "SELECT bytes_unread FROM spice_decode WHERE decoder = 'read_room'",
    );
    assert_eq!(got, [vec![json!(unread)]]);
}

#[then("spice_decode holds a row for the unit's content and that decoder, with its status")]
fn rev7_decode_run(world: &World) {
    let got = rows(world, "SELECT content, decoder, status FROM spice_decode");
    assert_eq!(
        got,
        [vec![
            json!(sha256(&world.unit)),
            json!("read_room"),
            json!("ok")
        ]]
    );
}

#[then("it decodes from the byte store's bytes alone")]
fn from_the_store(world: &World) {
    // Nothing under the scenario's directory is an archive: only its database, its migrations
    // and its byte store.
    fn archives(dir: &Path) -> usize {
        fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().path())
            .map(|p| {
                if p.is_dir() {
                    archives(&p)
                } else {
                    usize::from(p.extension().is_some_and(|x| x == "tor"))
                }
            })
            .sum()
    }
    let spice = world.spice.as_ref().unwrap();
    assert_eq!(archives(spice.db.parent().unwrap()), 0);
    let got = rows(
        world,
        "SELECT d.status, u.tree FROM spice_decode d JOIN spice_unit u ON u.content = d.content",
    );
    assert_eq!(got.len(), 1);
    assert_eq!(got[0][0], "ok");
    assert_eq!(got[0][1].as_str().unwrap().len(), 64);
}

#[then("each instance record's u8_a is a spice_value with tag 0x101")]
fn u8_a(world: &World) {
    for (placed, node) in instances(world) {
        assert_eq!(unsigned_in(world, node, "u8_a"), placed.u8s[0]);
    }
}

#[then(
    "each instance record holds the u8 after its magic as u8_a, the u8 after its asset id as u8_b and the u8 after its property byte length as u8_c, each a spice_value with tag 0x101"
)]
fn three_u8s(world: &World) {
    for (placed, node) in instances(world) {
        let got = ["u8_a", "u8_b", "u8_c"].map(|name| unsigned_in(world, node, name));
        assert_eq!(got, placed.u8s);
        // In file order: u8_a first, u8_b after the two ids, u8_c after the property byte length.
        let slots: Vec<i64> = ["u8_a", "instance_id", "asset_id", "u8_b", "property_count"]
            .iter()
            .chain(&["property_byte_length", "u8_c"])
            .map(|name| {
                rows(
                    world,
                    &format!(
                        "SELECT slot FROM spice_fact WHERE node = {node} AND field = {}",
                        label("room", name)
                    ),
                )[0][0]
                    .as_i64()
                    .unwrap()
            })
            .collect();
        assert_eq!(slots, (0..7).collect::<Vec<_>>());
    }
}

#[then("its tree holds one record per instance, each with its u64 instance id and u64 asset id")]
fn instance_ids(world: &World) {
    for (placed, node) in instances(world) {
        assert_eq!(unsigned_in(world, node, "instance_id"), placed.id);
        assert_eq!(unsigned_in(world, node, "asset_id"), placed.asset);
    }
    // Each instance record hangs from the room's root record.
    let parents = rows(
        world,
        &format!(
            "SELECT DISTINCT p.tag, p.class_id FROM spice_node n JOIN spice_node p \
             ON p.tree = n.tree AND p.node = n.parent WHERE n.class_id = {}",
            label("room", "instance")
        ),
    );
    assert_eq!(
        parents,
        [vec![json!("record"), json!(label("room", "room"))]]
    );
}

#[then("each instance record holds its u32 property count and its u32 property byte length")]
fn property_count_and_length(world: &World) {
    for (placed, node) in instances(world) {
        assert_eq!(
            unsigned_in(world, node, "property_count"),
            i64::from(placed.count)
        );
        assert_eq!(
            unsigned_in(world, node, "property_byte_length"),
            i64::from(placed.length)
        );
    }
}

/// The position properties of the room's instances: each instance record's node and the vec3.
fn positions(world: &World) -> Vec<(i64, [f64; 3])> {
    instances(world)
        .into_iter()
        .flat_map(|(placed, node)| {
            placed
                .properties
                .into_iter()
                .filter(|p| (p.0, p.1) == (6, 0x4f77_e269))
                .map(move |p| {
                    let f =
                        |i: usize| f64::from(f32::from_le_bytes(p.2[i..i + 4].try_into().unwrap()));
                    (node, [f(0), f(4), f(8)])
                })
        })
        .collect()
}

#[then("the position property is a fact of that instance's record whose field is 4f77e269")]
fn position_key(world: &World) {
    let positions = positions(world);
    assert!(!positions.is_empty());
    for (node, _) in positions {
        assert_eq!(held(world, node, 0x4f77_e269).len(), 1);
        assert_eq!(held(world, node, 0x69e2_774f).len(), 0);
    }
}

#[then("the position property's value is a spice_value with tag 0x206")]
fn position_value(world: &World) {
    for (node, [x, y, z]) in positions(world) {
        let got = held(world, node, 0x4f77_e269);
        assert_eq!(got.len(), 1);
        assert_eq!(got[0][0], 0x206);
        assert_eq!(got[0][4..7], [json!(x), json!(y), json!(z)]);
        assert_eq!(got[0][7], Value::Null);
    }
}

/// The heightmap properties' values, each as its tag and text, in slot order of node order.
fn heightmap_values(world: &World) -> Vec<(Value, String)> {
    rows(
        world,
        "SELECT v.tag, v.text FROM spice_fact f JOIN spice_value v ON v.value = f.value \
         WHERE f.field = 2745902766 ORDER BY f.node, f.slot",
    )
    .into_iter()
    .map(|r| (r[0].clone(), r[1].as_str().unwrap().to_owned()))
    .collect()
}

#[then(
    "the heightmap property's value is a spice_value with tag 0x209 whose text is the sha256 of the blob"
)]
fn heightmap_hash(world: &World) {
    let expected: Vec<(Value, String)> = heightmaps(&world.unit)
        .iter()
        .map(|blob| (json!(0x209), sha256(blob)))
        .collect();
    assert_eq!(heightmap_values(world), expected);
}

#[when("the agent reads the byte store at the sha256 the blob's 0x209 value holds in text")]
fn read_the_blob(world: &mut World) {
    let store = &world.spice.as_ref().unwrap().store;
    world.read_back = heightmap_values(world)
        .into_iter()
        .map(|(tag, text)| {
            assert_eq!(tag, 0x209);
            store.get(&text).unwrap()
        })
        .collect();
}

#[then("the byte store gives the blob's bytes")]
fn the_blob(world: &World) {
    let blobs = heightmaps(&world.unit);
    assert!(blobs.iter().all(|b| !b.is_empty()));
    assert_eq!(world.read_back, blobs);
}

#[given(
    "Hutta's area.dat (/resources/world/areas/4611686019802841877/area.dat) from the live install"
)]
#[given("Hutta's area.dat from the live install")]
fn hutta_area(world: &mut World) {
    rev7(world, "area.dat", "area");
}

/// The area's root record: node 0.
fn area_root(world: &World) -> i64 {
    let root = records_named(world, "area", "area");
    assert_eq!(root, [0]);
    root[0]
}

#[then("its tree is a record holding each room name the file lists at 0x56, in file order")]
fn area_rooms(world: &World) {
    let (rooms, _, _) = listed(&world.unit);
    assert!(rooms.len() > 1);
    let got: Vec<Vec<Value>> = held(world, area_root(world), label("area", "room"))
        .into_iter()
        .map(|v| vec![v[0].clone(), v[3].clone()])
        .collect();
    let expected: Vec<Vec<Value>> = rooms.iter().map(|r| vec![json!(0x100), json!(r)]).collect();
    assert_eq!(got, expected);
}

#[then("each asset in its asset table is a record of its asset id and its path")]
fn area_assets(world: &World) {
    let (_, assets, _) = listed(&world.unit);
    let nodes = records_named(world, "area", "asset");
    assert_eq!(nodes.len(), assets.len());
    for (node, (id, path)) in nodes.into_iter().zip(assets) {
        let got_id = held(world, node, label("area", "id"));
        let got_path = held(world, node, label("area", "path"));
        assert_eq!(
            (got_id[0][0].clone(), got_id[0][1].clone()),
            (json!(0x101), json!(id))
        );
        assert_eq!(
            (got_path[0][0].clone(), got_path[0][3].clone()),
            (json!(0x100), json!(path))
        );
    }
}

#[then("the last asset ends at the offset the u32 at 0x24 gives")]
fn area_end(world: &World) {
    let (_, assets, end) = listed(&world.unit);
    assert_eq!(end, u32_at(&world.unit, 0x24) as usize);
    // read_area decoded it, which it does only when its asset table ends there, and holds every
    // asset; the bytes from that offset on are unread, with the 46 between 0x28 and 0x56.
    let got = rows(world, "SELECT status, bytes_unread FROM spice_decode");
    assert_eq!(got, [vec![json!("ok"), json!(46 + world.unit.len() - end)]]);
    assert_eq!(records_named(world, "area", "asset").len(), assets.len());
}

// Rev 7: read_xml (FR-KESSEL-045, 047 and 056).

/// What an element holds, in document order: an attribute's name and text, a child, or text.
#[derive(Debug, PartialEq)]
enum Part {
    Attribute(String, String),
    Child(Element),
    Text(String),
}

/// An element: its name and what it holds.
#[derive(Debug, PartialEq)]
struct Element {
    name: String,
    parts: Vec<Part>,
}

/// The text of an XML fixture: UTF-16-LE after FF FE, else UTF-8 after its mark when it has one.
fn xml_text(b: &[u8]) -> String {
    match b {
        [0xFF, 0xFE, rest @ ..] => String::from_utf16(
            &rest
                .as_chunks::<2>()
                .0
                .iter()
                .map(|&p| u16::from_le_bytes(p))
                .collect::<Vec<_>>(),
        )
        .unwrap(),
        [0xEF, 0xBB, 0xBF, rest @ ..] => String::from_utf8(rest.to_vec()).unwrap(),
        _ => String::from_utf8(b.to_vec()).unwrap(),
    }
}

/// The root element of an XML fixture, read by the test apart from `read_xml`. The fixtures hold
/// no entity, comment or CDATA, and their attribute values are double-quoted; text is trimmed and
/// whitespace alone is not text.
fn xml_root(b: &[u8]) -> Element {
    let text = xml_text(b);
    assert!(!text.contains('&') && !text.contains("<!"));
    let mut open: Vec<Element> = Vec::new();
    let mut rest = text.as_str();
    while let Some(lt) = rest.find('<') {
        let between = rest[..lt].trim();
        if !between.is_empty() {
            let parent = open.last_mut().unwrap();
            parent.parts.push(Part::Text(between.to_owned()));
        }
        let gt = lt + rest[lt..].find('>').unwrap();
        let tag = &rest[lt + 1..gt];
        rest = &rest[gt + 1..];
        if tag.starts_with('?') {
            continue;
        }
        if tag.starts_with('/') {
            let done = open.pop().unwrap();
            match open.last_mut() {
                Some(parent) => parent.parts.push(Part::Child(done)),
                None => return done,
            }
            continue;
        }
        let empty = tag.ends_with('/');
        let tag = tag.trim_end_matches('/').trim();
        let (name, mut attrs) = tag.split_once(char::is_whitespace).unwrap_or((tag, ""));
        let mut element = Element {
            name: name.to_owned(),
            parts: Vec::new(),
        };
        while let Some((key, after)) = attrs.split_once("=\"") {
            let (value, after) = after.split_once('"').unwrap();
            element
                .parts
                .push(Part::Attribute(key.trim().to_owned(), value.to_owned()));
            attrs = after;
        }
        if empty {
            match open.last_mut() {
                Some(parent) => parent.parts.push(Part::Child(element)),
                None => return element,
            }
        } else {
            open.push(element);
        }
    }
    panic!("no root element")
}

/// The name a label of xml holds for `id`, checking its status is client.
fn xml_name(world: &World, id: i64) -> String {
    let got = rows(
        world,
        &format!("SELECT name, status FROM spice_label WHERE of = 'xml' AND id = {id}"),
    );
    assert_eq!(got.len(), 1, "the label of {id}: {got:?}");
    assert_eq!(got[0][1], "client");
    got[0][0].as_str().unwrap().to_owned()
}

/// The element node `node` of the decoded unit's tree as spice holds it: its name from its class
/// id's label; its facts in slot order, each an attribute (a value with a field, tag 0x100), a
/// child element (whose field is its name's label id), or text (a value with no field, 0x100).
fn spice_element(world: &World, node: i64) -> Element {
    let got = rows(
        world,
        &format!("SELECT tag, class_id FROM spice_node WHERE node = {node}"),
    );
    assert_eq!(got[0][0], "element");
    let class_id = got[0][1].as_i64().unwrap();
    let facts = rows(
        world,
        &format!(
            "SELECT f.slot, f.field, f.child, v.tag, v.text FROM spice_fact f \
             LEFT JOIN spice_value v ON v.value = f.value WHERE f.node = {node} ORDER BY f.slot"
        ),
    );
    let parts = facts
        .iter()
        .enumerate()
        .map(|(i, f)| {
            assert_eq!(f[0], json!(i), "slots count from 0");
            match (&f[1], &f[2]) {
                (Value::Number(field), Value::Number(child)) => {
                    let child = spice_element(world, child.as_i64().unwrap());
                    assert_eq!(field.as_i64(), Some(label("xml", &child.name)));
                    Part::Child(child)
                }
                (Value::Number(field), Value::Null) => {
                    assert_eq!(f[3], 0x100);
                    let name = xml_name(world, field.as_i64().unwrap());
                    Part::Attribute(name, f[4].as_str().unwrap().to_owned())
                }
                (Value::Null, Value::Null) => {
                    assert_eq!(f[3], 0x100);
                    Part::Text(f[4].as_str().unwrap().to_owned())
                }
                other => panic!("a fact holds {other:?}"),
            }
        })
        .collect();
    Element {
        name: xml_name(world, class_id),
        parts,
    }
}

/// The decoded unit's root element, which must be node 0 of the one tree `spice_unit` names.
fn spice_root(world: &World) -> Element {
    let got = rows(
        world,
        "SELECT u.tree, n.tree FROM spice_unit u JOIN spice_node n ON n.node = 0 AND n.parent IS NULL",
    );
    assert_eq!(got.len(), 1);
    assert_eq!(got[0][0], got[0][1]);
    spice_element(world, 0)
}

/// Every attribute of `element` and its descendants, each with its element's name.
fn attributes(element: &Element) -> Vec<(String, String, String)> {
    element
        .parts
        .iter()
        .flat_map(|p| match p {
            Part::Attribute(k, v) => vec![(element.name.clone(), k.clone(), v.clone())],
            Part::Child(c) => attributes(c),
            Part::Text(_) => vec![],
        })
        .collect()
}

#[given("a .tex unit from the live install")]
#[given("a .tex file from the live install, whose root element is TextureObject")]
fn a_tex(world: &mut World) {
    rev7(world, "dog_horranth_a01_v01_d.tex", "xml");
    assert_eq!(xml_root(&world.unit).name, "TextureObject");
}

#[given("an XML document from the live install")]
#[given("an .epp file from the live install, which begins FF FE 3C 00")]
#[given("a .epp file from the live install whose elements carry attributes")]
fn an_epp(world: &mut World) {
    rev7(world, "utest2.epp", "xml");
    assert_eq!(world.unit[..4], [0xFF, 0xFE, 0x3C, 0x00]);
    assert!(!attributes(&xml_root(&world.unit)).is_empty());
}

#[given("a .mat file from the live install")]
fn a_mat(world: &mut World) {
    rev7(world, "sky_dro_skydome.mat", "xml");
}

#[given(
    "an environments/manaan_main/dogfight_surface_ .fxspec from the live install, shipped as plain UTF-8"
)]
fn a_plain_fxspec(world: &mut World) {
    rev7(world, "dogfight_surface_1v1_rep_chase_imp.fxspec", "xml");
    assert!(world.unit.starts_with(b"<nodeWClasses>"));
    assert!(std::str::from_utf8(&world.unit).is_ok());
}

#[given("a spice holding a decoded GOM object and a decoded .tex unit")]
fn an_object_and_a_tex(world: &mut World) {
    let spice = Spice::new();
    let object = fixture("abl.sith_warrior.ravage.obj");
    let tex = fixture("dog_horranth_a01_v01_d.tex");
    spice.run(vec![
        (1, spice.unit(&object, of_kind("object"))),
        (XML, spice.unit(&tex, of_kind("xml"))),
    ]);
    // A GOM field's label comes from the client's names, not from a processor; the scenario
    // gives the object's first field one, of field, as spice holds such a label.
    let conn = spice.conn();
    conn.execute(
        "INSERT INTO spice_label (id, of, name, status) \
         SELECT f.field, 'field', 'ravageField', 'client' FROM spice_object o \
         JOIN spice_fact f ON f.tree = o.tree AND f.node = 0 ORDER BY f.slot LIMIT 1",
        [],
    )
    .unwrap();
    world.spice = Some(spice);
}

#[when("read_xml decodes it")]
fn read_xml(world: &mut World) {
    let unit = world.unit.clone();
    decode_rev7(world, &[unit]);
    let got = rows(world, "SELECT decoder, status FROM spice_decode");
    assert_eq!(got, [vec![json!("read_xml"), json!("ok")]]);
}

#[when("the agent queries spice_fact joined to spice_label by slot name")]
fn query_by_name(world: &mut World) {
    world.answered = rows(
        world,
        "SELECT f.tree, l.of, l.name FROM spice_fact f JOIN spice_label l ON l.id = f.field \
         WHERE l.name IN ('ravageField', 'MagFilter') ORDER BY l.name",
    );
}

#[then("facts of both trees are answered by that one query")]
fn both_answered(world: &World) {
    let object_tree = object(world, "tree");
    let tex_tree = rows(world, "SELECT tree FROM spice_unit WHERE kind = 'xml'")[0][0].clone();
    let answered: Vec<(Value, Value)> = world
        .answered
        .iter()
        .map(|r| (r[0].clone(), r[2].clone()))
        .collect();
    assert_eq!(
        answered,
        [
            (tex_tree, json!("MagFilter")),
            (object_tree, json!("ravageField")),
        ]
    );
}

#[then(
    "spice_unit.tree names a tree whose nodes, facts and values are rows of spice_node, spice_fact and spice_value"
)]
fn tex_tree(world: &World) {
    let tree = rows(world, "SELECT tree FROM spice_unit")[0][0].clone();
    let tree = tree.as_str().unwrap();
    let mut bytes = Vec::new();
    node_bytes(&db(world), tree, 0, &mut bytes);
    assert_eq!(sha256(&bytes), tree);
    let count = |sql: &str| rows(world, sql)[0][0].as_i64().unwrap();
    // The TextureObject and its ten children, each child holding its text.
    assert_eq!(count("SELECT count(*) FROM spice_node"), 11);
    assert_eq!(count("SELECT count(*) FROM spice_fact"), 20);
    assert_eq!(
        count("SELECT count(*) FROM spice_fact f JOIN spice_value v ON v.value = f.value"),
        10
    );
    for table in ["spice_node", "spice_fact"] {
        let others = format!("SELECT count(*) FROM {table} WHERE tree <> '{tree}'");
        assert_eq!(count(&others), 0, "{table}");
    }
    assert_eq!(spice_root(world), xml_root(&world.unit));
}

#[then(
    "each attribute's fact has as its field the FNV-1a 64 of \"xml:\" followed by the attribute's name"
)]
fn attribute_fields(world: &World) {
    let expected = attributes(&xml_root(&world.unit));
    let got: Vec<(String, String, String)> = rows(
        world,
        "SELECT f.field, v.text FROM spice_fact f JOIN spice_value v ON v.value = f.value \
         WHERE f.field IS NOT NULL ORDER BY f.node, f.slot",
    )
    .into_iter()
    .map(|r| {
        let field = r[0].as_i64().unwrap();
        let (_, name, _) = expected
            .iter()
            .find(|(_, k, _)| label("xml", k) == field)
            .unwrap_or_else(|| panic!("no attribute's label is {field}"));
        (
            String::new(),
            name.clone(),
            r[1].as_str().unwrap().to_owned(),
        )
    })
    .collect();
    let expected: Vec<_> = expected
        .into_iter()
        .map(|(_, k, v)| (String::new(), k, v))
        .collect();
    assert_eq!(got, expected);
}

#[then("each attribute's value is a spice_value with tag 0x100")]
fn attribute_tags(world: &World) {
    let expected = attributes(&xml_root(&world.unit));
    let got = rows(
        world,
        "SELECT v.tag, v.text FROM spice_fact f JOIN spice_value v ON v.value = f.value \
         WHERE f.field IS NOT NULL ORDER BY f.node, f.slot",
    );
    let expected: Vec<Vec<Value>> = expected
        .into_iter()
        .map(|(_, _, v)| vec![json!(0x100), json!(v)])
        .collect();
    assert_eq!(got, expected);
}

#[then("it gives, with the tree, a label of xml named TextureObject with status client")]
fn tex_labels(world: &World) {
    let got = rows(
        world,
        "SELECT id, of, name, status FROM spice_label ORDER BY name",
    );
    let root = xml_root(&world.unit);
    let mut names: Vec<String> = std::iter::once(root.name.clone())
        .chain(root.parts.iter().map(|p| match p {
            Part::Child(c) => c.name.clone(),
            other => panic!("{other:?}"),
        }))
        .collect();
    names.sort();
    names.dedup();
    let expected: Vec<Vec<Value>> = names
        .iter()
        .map(|n| {
            vec![
                json!(label("xml", n)),
                json!("xml"),
                json!(n),
                json!("client"),
            ]
        })
        .collect();
    assert_eq!(got, expected);
    assert!(names.contains(&"TextureObject".to_owned()));
}

#[then(
    "its root is a spice_node with tag element whose class id is the FNV-1a 64 of \"xml:TextureObject\""
)]
fn tex_root(world: &World) {
    let got = rows(world, "SELECT tag, class_id FROM spice_node WHERE node = 0");
    assert_eq!(
        got,
        [vec![json!("element"), json!(label("xml", "TextureObject"))]]
    );
    assert_eq!(spice_root(world), xml_root(&world.unit));
}

#[then("each attribute is a fact of its element, its value the attribute's text")]
#[then(
    "each element's child elements and text are its facts, in the order the document gives them"
)]
fn whole_document(world: &World) {
    assert_eq!(spice_root(world), xml_root(&world.unit));
}

#[then("its root is an element node for Appearance")]
fn appearance_root(world: &World) {
    let root = spice_root(world);
    assert_eq!(root.name, "Appearance");
    assert_eq!(root, xml_root(&world.unit));
}

#[then("its root is an element node for nodeWClasses")]
fn node_w_classes_root(world: &World) {
    let root = spice_root(world);
    assert_eq!(root.name, "nodeWClasses");
    assert_eq!(root, xml_root(&world.unit));
}

// FR-KESSEL-046 and FR-KESSEL-058: read_scpt and a script's body, the first buffer.

/// The script fixture, and its file id: the name its archive files it under.
const SCRIPT: &str = "compilednative_14988206292365018106";
const SCRIPT_ID: u64 = 14_988_206_292_365_018_106;
/// Where a script's body starts.
const SCRIPT_BODY: usize = 37;

/// A script's body size, the u24 little-endian at 33-35.
fn body_size(unit: &[u8]) -> usize {
    usize::try_from(u32::from_le_bytes([unit[33], unit[34], unit[35], 0])).unwrap()
}

/// `body` with the keystream reapplied: each byte XOR ((0x43 + 11 x its index) mod 256).
fn keystream(body: &[u8]) -> Vec<u8> {
    body.iter()
        .zip(0_u8..=255)
        .map(|(&b, i)| b ^ 0x43_u8.wrapping_add(i.wrapping_mul(11)))
        .collect()
}

/// The one int the script's record `record` holds in its slot `name`, checking its tag is 0x101.
fn script_fact(world: &World, record: &str, name: &str) -> i64 {
    let nodes = records_named(world, "scpt", record);
    assert_eq!(nodes.len(), 1, "{record} records");
    let got = held(world, nodes[0], label("scpt", name));
    assert_eq!(got.len(), 1, "{record}.{name}: {got:?}");
    assert_eq!(got[0][0], 0x101, "{record}.{name}'s tag");
    got[0][1].as_i64().unwrap()
}

#[given("a unit of a rev 7 kind that holds a buffer")]
#[given("a compilednative script from the live install")]
fn a_script(world: &mut World) {
    rev7(world, SCRIPT, "scpt");
    assert!(world.unit.starts_with(b"SCPT"));
}

#[given("a decoded compilednative script from the live install")]
fn a_decoded_script(world: &mut World) {
    a_script(world);
    read_scpt(world);
}

#[when("read_scpt decodes it")]
fn read_scpt(world: &mut World) {
    let unit = world.unit.clone();
    decode_rev7(world, &[unit]);
    let got = rows(
        world,
        "SELECT decoder, status, bytes_unread FROM spice_decode",
    );
    assert_eq!(got, [vec![json!("read_scpt"), json!("ok"), json!(0)]]);
}

#[then(
    "its header record holds the file id from bytes 16-23 read little-endian and the body size from bytes 33-35"
)]
fn script_header(world: &World) {
    let b = &world.unit;
    // Read little-endian, bytes 16-23 are the file's id (its name, and scriptdef.list's), as for
    // all 1,196 live scripts; read big-endian they are not (FR-KESSEL-058 rev 5).
    let id = u64::from_le_bytes(b[16..24].try_into().unwrap());
    assert_eq!(id, SCRIPT_ID);
    assert_ne!(u64::from_be_bytes(b[16..24].try_into().unwrap()), SCRIPT_ID);
    assert_eq!(script_fact(world, "header", "file_id"), id.cast_signed());
    let size = script_fact(world, "header", "body_size");
    assert_eq!(usize::try_from(size).unwrap(), body_size(b));
}

#[then("its tree holds the buffer's offset and size as facts")]
#[then("its tree holds the body's offset 37 and the size its header's bytes 33-35 give as facts")]
fn script_buffer(world: &World) {
    let size = body_size(&world.unit);
    assert_eq!(size, world.unit.len() - SCRIPT_BODY);
    assert_eq!(script_fact(world, "body", "offset"), 37);
    assert_eq!(
        usize::try_from(script_fact(world, "body", "size")).unwrap(),
        size
    );
}

#[then("no spice_value holds the buffer's bytes")]
fn no_value_holds_the_body(world: &World) {
    // The tree's values are its ids, sizes and offset: numbers, none of them text.
    let got = rows(
        world,
        "SELECT tag, int, real, text, x, w FROM spice_value ORDER BY int",
    );
    let size = i64::try_from(body_size(&world.unit)).unwrap();
    let mut ints = vec![37, size, SCRIPT_ID.cast_signed()];
    ints.sort_unstable();
    let expected: Vec<Vec<Value>> = ints
        .into_iter()
        .map(|int| {
            vec![
                json!(0x101),
                json!(int),
                Value::Null,
                Value::Null,
                Value::Null,
                Value::Null,
            ]
        })
        .collect();
    assert_eq!(got, expected);
}

#[when("the agent reads its body buffer from the byte store and reapplies the keystream")]
fn read_the_body(world: &mut World) {
    let content = rows(world, "SELECT content FROM spice_unit")
        .remove(0)
        .remove(0);
    let offset = usize::try_from(script_fact(world, "body", "offset")).unwrap();
    let size = usize::try_from(script_fact(world, "body", "size")).unwrap();
    let store = &world.spice.as_ref().unwrap().store;
    let unit = store.get(content.as_str().unwrap()).unwrap();
    world.read_back = vec![keystream(&unit[offset..offset + size])];
}

#[then("the result is native x86-64 machine code")]
fn x86_64(world: &World) {
    // push rbp; mov rbp, rsp; push rax; mov byte [rbp-1], 1; mov al, [rbp-1]; add rsp, 8;
    // pop rbp; ret: a whole function, as a C compiler for x86-64 emits it.
    let function = [
        0x55, 0x48, 0x89, 0xE5, 0x50, 0xC6, 0x45, 0xFF, 0x01, 0x8A, 0x45, 0xFF, 0x48, 0x83, 0xC4,
        0x08, 0x5D, 0xC3,
    ];
    let body = &world.read_back[0];
    assert!(body.windows(function.len()).any(|w| w == function));
}

#[then("neither spice nor the byte store holds the decrypted body")]
fn no_decrypted_body(world: &World) {
    let plain = keystream(&world.unit[SCRIPT_BODY..]);
    let spice = world.spice.as_ref().unwrap();
    let mut held = Vec::new();
    let mut dirs = vec![spice.db.parent().unwrap().join("bytes")];
    while let Some(dir) = dirs.pop() {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                dirs.push(path);
            } else {
                held.push(zstd::decode_all(fs::read(path).unwrap().as_slice()).unwrap());
            }
        }
    }
    // The store holds the unit's bytes and nothing else.
    assert_eq!(held, std::slice::from_ref(&world.unit));
    assert!(!held[0].windows(plain.len()).any(|w| w == plain.as_slice()));
    let texts = rows(
        world,
        "SELECT count(*) FROM spice_value WHERE text IS NOT NULL",
    );
    assert_eq!(texts, [vec![json!(0)]]);
}

// FR-KESSEL-059: read_sdef.

/// scriptdef.list's records as the test reads them: id read big-endian, flag, hash, the hash's
/// form byte and where the record ends.
fn sdef_records(b: &[u8]) -> Vec<(i64, i64, i64, u8, usize)> {
    assert_eq!(b[..11], *b"SDEF\x02\x00\x05\x00\xc9\x09\x58");
    let mut at = 11;
    let mut records = Vec::new();
    while b[at] != 0xD3 {
        assert_eq!((b[at], b[at + 9]), (0xCF, 0));
        let id = i64::from_be_bytes(b[at + 1..at + 9].try_into().unwrap());
        let width = match b[at + 10] {
            0xCA => 3,
            0xCB => 4,
            other => panic!("a hash form {other:#04x}"),
        };
        let hash = b[at + 11..at + 11 + width]
            .iter()
            .fold(0_i64, |h, &d| h << 8 | i64::from(d));
        let end = at + 12 + width;
        records.push((id, i64::from(b[end - 1]), hash, b[at + 10], end));
        at = end;
    }
    records
}

/// `spice_script_listed`'s rows, each its id, flag and hash, ordered by id and flag.
fn scripts_listed(world: &World) -> Vec<(i64, i64, i64)> {
    rows(
        world,
        "SELECT id, flag, hash FROM spice_script_listed ORDER BY id, flag",
    )
    .into_iter()
    .map(|r| {
        (
            r[0].as_i64().unwrap(),
            r[1].as_i64().unwrap(),
            r[2].as_i64().unwrap(),
        )
    })
    .collect()
}

#[given("the live install's scriptdef.list")]
fn scriptdef(world: &mut World) {
    rev7(world, "scriptdef.list", "sdef");
}

#[given("the live install's scriptdef.list, holding records whose hash is written CA + u24")]
fn scriptdef_short_hashes(world: &mut World) {
    scriptdef(world);
    assert!(sdef_records(&world.unit).iter().any(|r| r.3 == 0xCA));
}

#[given(
    "the live install's scriptdef.list, whose version 02 00 05 00 is followed by the count C9 09 58"
)]
fn scriptdef_count(world: &mut World) {
    scriptdef(world);
    assert_eq!(world.unit[4..11], [2, 0, 5, 0, 0xC9, 0x09, 0x58]);
}

#[when("read_sdef reads it")]
fn read_sdef(world: &mut World) {
    let unit = world.unit.clone();
    decode_rev7(world, &[unit]);
}

#[then("spice_script_listed holds each record's id, read big-endian, its flag and its hash")]
fn script_listed(world: &World) {
    let mut expected: Vec<(i64, i64, i64)> = sdef_records(&world.unit)
        .into_iter()
        .map(|(id, flag, hash, _, _)| (id, flag, hash))
        .collect();
    expected.sort_unstable();
    assert_eq!(expected.len(), 2392);
    assert_eq!(scripts_listed(world), expected);
    let sdef = rows(world, "SELECT DISTINCT sdef FROM spice_script_listed");
    assert_eq!(sdef, [vec![json!(sha256(&world.unit))]]);
}

#[then("each such record's hash is the 24-bit value that follows CA")]
fn short_hashes(world: &World) {
    let listed = scripts_listed(world);
    let short: Vec<_> = sdef_records(&world.unit)
        .into_iter()
        .filter(|r| r.3 == 0xCA)
        .collect();
    assert_eq!(short.len(), 12);
    for (id, flag, hash, _, end) in short {
        let b = &world.unit;
        let follows =
            i64::from(b[end - 4]) << 16 | i64::from(b[end - 3]) << 8 | i64::from(b[end - 2]);
        assert!(hash < 0x0100_0000);
        assert_eq!(follows, hash);
        assert!(listed.contains(&(id, flag, follows)));
    }
}

#[then("each id has one spice_script_listed row with flag 0 and one with flag 1")]
fn both_flags(world: &World) {
    let got = rows(
        world,
        "SELECT count(*) FROM (SELECT id FROM spice_script_listed GROUP BY id \
         HAVING count(*) = 2 AND min(flag) = 0 AND max(flag) = 1 AND min(hash) = max(hash))",
    );
    let ids = rows(world, "SELECT count(DISTINCT id) FROM spice_script_listed");
    assert_eq!(got, [vec![json!(1196)]]);
    assert_eq!(ids, got);
}

#[then("the last row recorded is the record before the trailing 0xD3")]
fn ends_at_d3(world: &World) {
    let b = &world.unit;
    let records = sdef_records(b);
    let &(id, flag, hash, _, end) = records.last().unwrap();
    // The last record ends at the D3, the unit's last byte, and no row is past it.
    assert_eq!((end, b[end]), (b.len() - 1, 0xD3));
    let last = rows(
        world,
        "SELECT id, flag, hash FROM spice_script_listed ORDER BY rowid DESC LIMIT 1",
    );
    assert_eq!(last, [vec![json!(id), json!(flag), json!(hash)]]);
    assert_eq!(scripts_listed(world).len(), records.len());
}

#[then("the first row recorded is the first record after that count")]
fn first_after_count(world: &World) {
    let (id, flag, hash, _, _) = sdef_records(&world.unit)[0];
    // The first record starts at 11, after the 8 header bytes and the 3 of the count.
    assert_eq!(world.unit[11], 0xCF);
    let first = rows(
        world,
        "SELECT id, flag, hash FROM spice_script_listed ORDER BY rowid LIMIT 1",
    );
    assert_eq!(first, [vec![json!(id), json!(flag), json!(hash)]]);
}

#[then("spice_script_listed holds its rows and its spice_unit has no tree")]
fn rows_and_no_tree(world: &World) {
    assert_eq!(scripts_listed(world).len(), 2392);
    let unit = rows(world, "SELECT content, kind, tree FROM spice_unit");
    assert_eq!(
        unit,
        [vec![json!(sha256(&world.unit)), json!("sdef"), Value::Null]]
    );
    assert_eq!(tree_rows(world), [json!(0), json!(0), json!(0)]);
    let sigs: Vec<Sig> = serde_json::from_str(kessel_proc::SIGNATURES).unwrap();
    let sdef =
        serde_json::to_value(sigs.iter().find(|s| s.action == "read_sdef").unwrap()).unwrap();
    assert_eq!(
        sdef["gives"],
        json!({ "spice_script_listed": "list<string>" })
    );
}

// FR-KESSEL-060: read_dds; FR-KESSEL-046: a buffer read back; FR-KESSEL-051: per-kind counts.

/// A record's facts in slot order, each as its field and its int, or `{"child": node}`.
fn record_facts(world: &World, node: i64) -> Vec<(i64, Value)> {
    rows(
        world,
        &format!(
            "SELECT f.field, v.int, f.child FROM spice_fact f LEFT JOIN spice_value v \
             ON v.value = f.value WHERE f.node = {node} ORDER BY f.slot"
        ),
    )
    .into_iter()
    .map(|r| {
        let held = if r[2].is_null() {
            r[1].clone()
        } else {
            json!({ "child": r[2] })
        };
        (r[0].as_i64().unwrap(), held)
    })
    .collect()
}

/// The u32 LE fields `names` of a DDS from byte `at`, each with its slot's label id.
fn dds_u32s(unit: &[u8], at: usize, names: &[&str]) -> Vec<(i64, Value)> {
    (0..)
        .zip(names)
        .map(|(i, name)| (label("dds", name), json!(u32_at(unit, at + 4 * i))))
        .collect()
}

/// The one record named `name` of the decoded DDS.
fn dds_record(world: &World, name: &str) -> i64 {
    let got = records_named(world, "dds", name);
    assert_eq!(got.len(), 1, "{name} records: {got:?}");
    got[0]
}

/// The DDS header as the test reads it, from byte 4 to byte 128: its fields, then its pixel
/// format as the record `pixel_format`, then caps to reserved2.
fn expected_header(unit: &[u8], pixel_format: i64) -> Vec<(i64, Value)> {
    let mut names = vec![
        "size",
        "flags",
        "height",
        "width",
        "pitch_or_linear_size",
        "depth",
        "mip_map_count",
    ];
    names.extend(["reserved1"; 11]);
    let mut header = dds_u32s(unit, 4, &names);
    header.push((
        label("dds", "pixel_format"),
        json!({ "child": pixel_format }),
    ));
    let caps = ["caps", "caps2", "caps3", "caps4", "reserved2"];
    header.extend(dds_u32s(unit, 108, &caps));
    header
}

/// Its tree holds the DDS header as a record: the root record's first fact, its fields in file
/// order, with the pixel format a record of its own.
fn holds_the_dds_header(world: &World) {
    let header = dds_record(world, "header");
    let pixel_format = dds_record(world, "pixel_format");
    assert_eq!(
        record_facts(world, header),
        expected_header(&world.unit, pixel_format)
    );
    let pf = [
        "size",
        "flags",
        "fourcc",
        "rgb_bit_count",
        "r_bit_mask",
        "g_bit_mask",
        "b_bit_mask",
        "a_bit_mask",
    ];
    assert_eq!(
        record_facts(world, pixel_format),
        dds_u32s(&world.unit, 76, &pf)
    );
    assert_eq!(dds_record(world, "dds"), 0);
    assert_eq!(
        record_facts(world, 0)[0],
        (label("dds", "header"), json!({ "child": header }))
    );
}

/// The size of a block-compressed texture's mip chain: `block` bytes per 4x4 block.
fn mip_chain(unit: &[u8], block: usize) -> usize {
    let (height, width, mips) = (u32_at(unit, 12), u32_at(unit, 16), u32_at(unit, 28));
    (0..mips)
        .map(|m| {
            let side = |s: u32| (s >> m).max(1).div_ceil(4) as usize;
            side(width) * side(height) * block
        })
        .sum()
}

/// The decoded DDS's pixel data as its tree gives it: (offset, size), each tagged 0x101.
fn pixels(world: &World) -> (usize, usize) {
    let node = dds_record(world, "pixels");
    let got = record_facts(world, node);
    assert_eq!(
        got.iter().map(|f| f.0).collect::<Vec<_>>(),
        [label("dds", "offset"), label("dds", "size")]
    );
    for field in ["offset", "size"] {
        assert_eq!(held(world, node, label("dds", field))[0][0], 0x101);
    }
    let at = |i: usize| usize::try_from(got[i].1.as_i64().unwrap()).unwrap();
    (at(0), at(1))
}

#[given("a DXT5 texture from the live install")]
fn a_dxt5(world: &mut World) {
    rev7(world, "darkgreen.tiny.dds", "dds");
    assert_eq!(world.unit[84..88], *b"DXT5");
}

#[given("a BC7 texture with a DX10 header from the live install")]
fn a_bc7(world: &mut World) {
    rev7(world, "arena_phase_1_minimaps_r.dds", "dds");
    assert_eq!(world.unit[84..88], *b"DX10");
    // DXGI_FORMAT_BC7_UNORM.
    assert_eq!(u32_at(&world.unit, 128), 98);
}

#[given("a DXT1 texture from the live install")]
fn a_dxt1(world: &mut World) {
    rev7(world, "white_tile_01.tiny.dds", "dds");
    assert_eq!(world.unit[84..88], *b"DXT1");
}

#[given("a decoded DDS texture from the live install whose unit bytes are in the byte store")]
fn a_decoded_bc7(world: &mut World) {
    a_bc7(world);
    read_dds(world);
}

#[when("read_dds decodes it")]
fn read_dds(world: &mut World) {
    let unit = world.unit.clone();
    decode_rev7(world, &[unit]);
    let got = rows(
        world,
        "SELECT decoder, status, bytes_unread FROM spice_decode",
    );
    assert_eq!(got, [vec![json!("read_dds"), json!("ok"), json!(0)]]);
}

#[then("its tree holds its DDS header as a record")]
fn dds_header(world: &World) {
    holds_the_dds_header(world);
    assert!(records_named(world, "dds", "dx10").is_empty());
}

#[then("its tree holds its DDS header and its DX10 header as records")]
fn dds_and_dx10_headers(world: &World) {
    holds_the_dds_header(world);
    let dx10 = dds_record(world, "dx10");
    let names = [
        "dxgi_format",
        "resource_dimension",
        "misc_flag",
        "array_size",
        "alpha_mode",
    ];
    assert_eq!(
        record_facts(world, dx10),
        dds_u32s(&world.unit, 128, &names)
    );
    assert_eq!(
        record_facts(world, 0)[1],
        (label("dds", "dx10"), json!({ "child": dx10 }))
    );
}

#[then("its pixel data's offset and size are facts of its tree")]
fn dds_pixels(world: &World) {
    // DXT1: 8 bytes per 4x4 block, every mip the header declares, after the 128-byte header.
    let size = mip_chain(&world.unit, 8);
    assert_eq!(128 + size, world.unit.len());
    assert_eq!(pixels(world), (128, size));
    let node = dds_record(world, "pixels");
    assert_eq!(
        record_facts(world, 0).last().unwrap(),
        &(label("dds", "pixels"), json!({ "child": node }))
    );
}

#[when("the agent reads the unit's bytes at its pixel data's offset and size")]
fn read_the_pixels(world: &mut World) {
    let (offset, size) = pixels(world);
    let content = rows(world, "SELECT content FROM spice_unit WHERE kind = 'dds'");
    let spice = world.spice.as_ref().unwrap();
    let bytes = spice.store.get(content[0][0].as_str().unwrap()).unwrap();
    world.read_back = vec![bytes[offset..offset + size].to_vec()];
}

#[then("those bytes are the texture's pixel data")]
fn the_pixels(world: &World) {
    // BC7: 16 bytes per 4x4 block, every mip the header declares, after the DDS and DX10 headers.
    let size = mip_chain(&world.unit, 16);
    assert_eq!(148 + size, world.unit.len());
    assert_eq!(world.read_back, [world.unit[148..].to_vec()]);
}

#[given("a loaded build with files told as dds")]
fn a_build_with_dds(world: &mut World) {
    rev7(world, "darkgreen.tiny.dds", "dds");
    let units = [
        "darkgreen.tiny.dds",
        "white_tile_01.tiny.dds",
        "arena_phase_1_minimaps_r.dds",
    ]
    .map(fixture);
    decode_rev7(world, &units);
    let conn = db(world);
    let b = Rows::new(&conn, BUILD, "live", 1_000);
    for (key, unit) in (1..).zip(&units) {
        b.file(key, &sha256(unit));
    }
    // The first texture again, under a key of its own: one unit, held by two entries.
    b.file(4, &sha256(&units[0]));
    // A unit told as dds that no decoder ran on.
    b.unit("undecoded.dds");
    conn.execute(
        "INSERT INTO spice_unit (content, kind) VALUES ('undecoded.dds', 'dds')",
        [],
    )
    .unwrap();
    BUILD.clone_into(&mut world.build);
}

#[then(
    "spice_check records for kind dds the number of files told as expected and the number of units decoded as found"
)]
fn told_dds(world: &World) {
    // The kind's row; the unit that did not decode has a row of its own (FR-KESSEL-051).
    let got: Vec<Vec<Value>> = checked(world, "told_per_kind")
        .into_iter()
        .filter(|r| r[0] == "dds")
        .collect();
    assert_eq!(got, [row_of("dds", [Some(4), Some(3), Some(1)])]);
}

// FR-KESSEL-047, 061, 062 and 063: read_bnk, read_wem and read_acb.

/// The bank, streamed wem and voice-over container fixtures.
const BANK: &str = "z_giraffe.bnk";
const STREAMED: &str = "16755947.wem";
const VO: &str = "cnv_location_tatooine_class_trooper_republic_trooper.acb";

/// A bank's sections as the test reads them, apart from `read_bnk`: each tag and body.
fn sections(b: &[u8]) -> Vec<(String, &[u8])> {
    let mut out = Vec::new();
    let mut at = 0;
    while at < b.len() {
        let size = u32_at(b, at + 4) as usize;
        let tag = String::from_utf8(b[at..at + 4].to_vec()).unwrap();
        out.push((tag, &b[at + 8..at + 8 + size]));
        at += 8 + size;
    }
    assert_eq!(at, b.len());
    out
}

/// The body of a bank's section `tag`.
fn section<'b>(b: &'b [u8], tag: &str) -> &'b [u8] {
    sections(b).into_iter().find(|s| s.0 == tag).unwrap().1
}

/// A HIRC object as the test reads it: its type, id and the body after the id.
type Object<'b> = (u8, u32, &'b [u8]);

/// A bank's HIRC objects.
fn hirc_objects(b: &[u8]) -> Vec<Object<'_>> {
    let body = section(b, "HIRC");
    let mut at = 4;
    (0..u32_at(body, 0))
        .map(|_| {
            let size = u32_at(body, at + 1) as usize;
            let object = (body[at], u32_at(body, at + 5), &body[at + 9..at + 5 + size]);
            at += 5 + size;
            object
        })
        .collect()
}

/// The containers node `node` holds, in slot order, each as its node, tag and class id.
fn children(world: &World, node: i64) -> Vec<(i64, String, i64)> {
    rows(
        world,
        &format!(
            "SELECT n.node, n.tag, n.class_id FROM spice_fact f JOIN spice_node n \
             ON n.node = f.child WHERE f.node = {node} ORDER BY f.slot"
        ),
    )
    .into_iter()
    .map(|r| {
        (
            r[0].as_i64().unwrap(),
            r[1].as_str().unwrap().to_owned(),
            r[2].as_i64().unwrap(),
        )
    })
    .collect()
}

/// The records node `node` holds, each a record named `name` of `kind`.
fn records_in(world: &World, node: i64, kind: &str, name: &str) -> Vec<i64> {
    children(world, node)
        .into_iter()
        .map(|(n, tag, class)| {
            assert_eq!((tag.as_str(), class), ("record", label(kind, name)));
            n
        })
        .collect()
}

/// The one chunk named `name` of `kind`.
fn chunk_named(world: &World, kind: &str, name: &str) -> i64 {
    let got = rows(
        world,
        &format!(
            "SELECT node FROM spice_node WHERE tag = 'chunk' AND class_id = {}",
            label(kind, name)
        ),
    );
    assert_eq!(got.len(), 1, "{name} chunks");
    got[0][0].as_i64().unwrap()
}

/// The ints node `node` holds in its slots `name` of `kind`, in slot order, each tagged 0x101.
fn ints_in(world: &World, node: i64, kind: &str, name: &str) -> Vec<i64> {
    held(world, node, label(kind, name))
        .into_iter()
        .map(|v| {
            assert_eq!(v[0], 0x101, "{name}'s tag");
            v[1].as_i64().unwrap()
        })
        .collect()
}

/// Decodes the scenario's unit and checks its one decode run is `decoder`'s and ok.
fn decode_audio(world: &mut World, decoder: &str) {
    let unit = world.unit.clone();
    decode_rev7(world, &[unit]);
    let got = rows(world, "SELECT decoder, status FROM spice_decode");
    assert_eq!(got, [vec![json!(decoder), json!("ok")]]);
}

#[given("a Wwise bank from the live install")]
#[given("a Wwise bank from the live install with a DIDX section")]
#[given("a Wwise bank from the live install with a HIRC section")]
#[given("a Wwise bank from the live install with an STID section")]
fn a_bank(world: &mut World) {
    rev7(world, BANK, "bnk");
    let tags: Vec<String> = sections(&world.unit).into_iter().map(|s| s.0).collect();
    assert_eq!(tags, ["BKHD", "DIDX", "DATA", "HIRC", "STID"]);
}

#[given("a Wwise bank from the live install whose HIRC holds an Event")]
#[given("a Wwise bank from the live install whose HIRC holds a Play action (type 0x403)")]
#[given("a Wwise bank from the live install whose HIRC holds a Sound")]
fn a_bank_with_objects(world: &mut World) {
    a_bank(world);
    let objects = hirc_objects(&world.unit);
    assert!(objects.iter().any(|o| o.0 == 4));
    assert!(objects.iter().any(|o| o.0 == 3 && u16_at(o.2, 0) == 0x403));
    assert!(objects.iter().any(|o| o.0 == 2));
}

#[when("read_bnk decodes it")]
fn read_bnk(world: &mut World) {
    decode_audio(world, "read_bnk");
}

#[then("its tree holds a chunk per section, in the order the file gives them")]
fn bank_sections(world: &World) {
    let expected: Vec<(String, i64)> = sections(&world.unit)
        .into_iter()
        .map(|(tag, _)| ("chunk".to_owned(), label("bnk", &tag)))
        .collect();
    let got: Vec<(String, i64)> = children(world, 0)
        .into_iter()
        .map(|(_, tag, class)| (tag, class))
        .collect();
    assert_eq!(got, expected);
}

#[then("its BKHD chunk holds the bank version 62 and the bank id")]
fn bank_header(world: &World) {
    let body = section(&world.unit, "BKHD");
    let node = chunk_named(world, "bnk", "BKHD");
    assert_eq!(ints_in(world, node, "bnk", "version"), [62]);
    let id = i64::from(u32_at(body, 4));
    assert_eq!(ints_in(world, node, "bnk", "bank_id"), [id]);
}

#[then("each DIDX entry is a record of its media id, offset and size")]
fn media_index(world: &World) {
    let expected: Vec<[i64; 3]> = section(&world.unit, "DIDX")
        .chunks(12)
        .map(|e| [0, 4, 8].map(|at| i64::from(u32_at(e, at))))
        .collect();
    let node = chunk_named(world, "bnk", "DIDX");
    let got: Vec<[i64; 3]> = records_in(world, node, "bnk", "entry")
        .into_iter()
        .map(|e| ["media_id", "offset", "size"].map(|n| ints_in(world, e, "bnk", n)[0]))
        .collect();
    assert!(!expected.is_empty());
    assert_eq!(got, expected);
}

/// The bank's HIRC object records beside the objects as the test reads them.
fn objects(world: &World) -> Vec<(i64, Object<'_>)> {
    let node = chunk_named(world, "bnk", "HIRC");
    let records = records_in(world, node, "bnk", "object");
    let objects = hirc_objects(&world.unit);
    assert_eq!(records.len(), objects.len());
    records.into_iter().zip(objects).collect()
}

#[then("each HIRC object is a record holding its type and its id")]
fn hirc_records(world: &World) {
    for (record, (ty, id, _)) in objects(world) {
        assert_eq!(ints_in(world, record, "bnk", "type"), [i64::from(ty)]);
        assert_eq!(ints_in(world, record, "bnk", "id"), [i64::from(id)]);
    }
}

#[then("the Event's record holds its action ids")]
fn event_actions(world: &World) {
    let events: Vec<_> = objects(world).into_iter().filter(|o| o.1.0 == 4).collect();
    assert!(!events.is_empty());
    for (record, (_, _, body)) in events {
        let count = u32_at(body, 0) as usize;
        let ids: Vec<i64> = (0..count)
            .map(|n| i64::from(u32_at(body, 4 + 4 * n)))
            .collect();
        assert_ne!(ids.len(), 0);
        assert_eq!(ints_in(world, record, "bnk", "action_id"), ids);
    }
}

#[then("the Action's record holds type 0x403 and its target")]
fn play_action(world: &World) {
    let mut plays = 0;
    for (record, (ty, _, body)) in objects(world) {
        if ty != 3 {
            continue;
        }
        let kind = ints_in(world, record, "bnk", "action_type");
        assert_eq!(kind, [i64::try_from(u16_at(body, 0)).unwrap()]);
        let target = i64::from(u32_at(body, 2));
        assert_eq!(ints_in(world, record, "bnk", "target"), [target]);
        plays += usize::from(kind == [0x403]);
    }
    assert_ne!(plays, 0);
}

#[then(
    "the Sound's record holds its source id and whether the source is embedded, prefetch or streamed"
)]
fn sound_source(world: &World) {
    let media: Vec<u32> = section(&world.unit, "DIDX")
        .chunks(12)
        .map(|e| u32_at(e, 0))
        .collect();
    let sounds: Vec<_> = objects(world).into_iter().filter(|o| o.1.0 == 2).collect();
    assert!(!sounds.is_empty());
    for (record, (_, _, body)) in sounds {
        let source = u32_at(body, 8);
        assert_eq!(
            ints_in(world, record, "bnk", "source_id"),
            [i64::from(source)]
        );
        // 0 embedded, 1 streamed, 2 prefetch (claim 15): an embedded source is in DIDX (a
        // prefetch source's head is too, so only this direction holds).
        let kind = ints_in(world, record, "bnk", "source_kind");
        assert_eq!(kind, [i64::from(u32_at(body, 4))]);
        assert!([0, 1, 2].contains(&kind[0]));
        if kind[0] == 0 {
            assert!(
                media.contains(&source),
                "embedded source {source} is not in DIDX"
            );
        }
    }
}

#[then("its STID chunk holds each name the section gives")]
fn bank_names(world: &World) {
    let body = section(&world.unit, "STID");
    let (mut at, mut expected) = (8, Vec::new());
    for _ in 0..u32_at(body, 4) {
        let len = usize::from(body[at + 4]);
        let name = String::from_utf8(body[at + 5..at + 5 + len].to_vec()).unwrap();
        expected.push((i64::from(u32_at(body, at)), name));
        at += 5 + len;
    }
    let node = chunk_named(world, "bnk", "STID");
    let names: Vec<String> = held(world, node, label("bnk", "name"))
        .into_iter()
        .map(|v| {
            assert_eq!(v[0], 0x100);
            v[3].as_str().unwrap().to_owned()
        })
        .collect();
    let ids = ints_in(world, node, "bnk", "bank_id");
    let got: Vec<(i64, String)> = ids.into_iter().zip(names).collect();
    assert_ne!(expected.len(), 0);
    assert_eq!(got, expected);
}

#[then("each fact of its tree has as its field the FNV-1a 64 of \"bnk:<slot name>\"")]
fn bank_fields(world: &World) {
    let unnamed = rows(world, "SELECT count(*) FROM spice_fact WHERE field IS NULL");
    assert_eq!(unnamed, [vec![json!(0)]]);
    let got = rows(
        world,
        "SELECT DISTINCT f.field, l.name FROM spice_fact f \
         LEFT JOIN spice_label l ON l.id = f.field AND l.of = 'bnk'",
    );
    assert!(got.len() > 10);
    for r in got {
        let name = r[1]
            .as_str()
            .unwrap_or_else(|| panic!("no label for {}", r[0]));
        assert_eq!(r[0], json!(label("bnk", name)));
    }
}

#[then(
    "it gives, with the tree, a label for each slot it filled, of bnk, with the slot's name and status kessel"
)]
fn bank_labels(world: &World) {
    let filled = rows(
        world,
        "SELECT field FROM spice_fact UNION SELECT class_id FROM spice_node ORDER BY 1",
    );
    let got = rows(
        world,
        "SELECT id, of, name, status FROM spice_label ORDER BY id",
    );
    assert_eq!(got.len(), filled.len());
    for (label_row, id) in got.iter().zip(&filled) {
        let name = label_row[2].as_str().unwrap();
        assert_eq!(
            label_row,
            &vec![id[0].clone(), json!("bnk"), json!(name), json!("kessel")]
        );
        assert_eq!(id[0], json!(label("bnk", name)));
    }
}

/// A wem's RIFF chunks as the test reads them, apart from `read_wem`: each tag, body offset and
/// size.
fn riff_chunks(b: &[u8]) -> Vec<(String, usize, usize)> {
    assert_eq!((&b[..4], &b[8..12]), (&b"RIFF"[..], &b"WAVE"[..]));
    assert_eq!(u32_at(b, 4) as usize + 8, b.len());
    let (mut at, mut out) = (12, Vec::new());
    while at < b.len() {
        let size = u32_at(b, at + 4) as usize;
        let tag = String::from_utf8(b[at..at + 4].to_vec()).unwrap();
        out.push((tag, at + 8, size));
        at += 8 + size + (size & 1);
    }
    out
}

/// The body of a wem's chunk `tag`.
fn riff_chunk<'b>(b: &'b [u8], tag: &str) -> &'b [u8] {
    let (_, at, size) = riff_chunks(b).into_iter().find(|c| c.0 == tag).unwrap();
    &b[at..at + size]
}

#[given("a streamed .wem from the live install")]
#[given("a streamed .wem from the live install with fmt tag 0xFFFF")]
fn a_streamed_wem(world: &mut World) {
    rev7(world, STREAMED, "wem");
    assert_eq!(u16_at(riff_chunk(&world.unit, "fmt "), 0), 0xFFFF);
}

/// A voice-over container's entries as the test reads them, apart from `read_acb`: each name,
/// size and offset.
fn acb_entries(b: &[u8]) -> Vec<(String, i64, i64)> {
    let mut at = 8;
    (0..u64_at(b, 0))
        .map(|_| {
            let nul = at + b[at..].iter().position(|&c| c == 0).unwrap();
            let name = String::from_utf8(b[at..nul].to_vec()).unwrap();
            at = nul + 17;
            (name, u64_at(b, nul + 1), u64_at(b, nul + 9))
        })
        .collect()
}

#[given("a wem unit cut from a voice-over .acb of the live install")]
fn a_cut_wem(world: &mut World) {
    let acb = fixture(VO);
    let (_, size, offset) = acb_entries(&acb)[0].clone();
    let (size, offset) = (
        usize::try_from(size).unwrap(),
        usize::try_from(offset).unwrap(),
    );
    world.unit = acb[offset..offset + size].to_vec();
    "wem".clone_into(&mut world.kind);
}

#[when("read_wem decodes it")]
fn read_wem(world: &mut World) {
    decode_audio(world, "read_wem");
}

#[then("its tree holds a chunk per RIFF chunk, in file order")]
fn wem_chunks(world: &World) {
    let tags: Vec<String> = riff_chunks(&world.unit).into_iter().map(|c| c.0).collect();
    assert!(tags.contains(&"fmt ".to_owned()) && tags.contains(&"data".to_owned()));
    let expected: Vec<(String, i64)> = tags
        .iter()
        .map(|tag| ("chunk".to_owned(), label("wem", tag)))
        .collect();
    let got: Vec<(String, i64)> = children(world, 0)
        .into_iter()
        .map(|(_, tag, class)| (tag, class))
        .collect();
    assert_eq!(got, expected);
}

#[then("its fmt chunk holds the format tag 0xFFFF")]
fn vorbis_tag(world: &World) {
    let node = chunk_named(world, "wem", "fmt ");
    assert_eq!(ints_in(world, node, "wem", "format_tag"), [0xFFFF]);
}

#[then(
    "its fmt chunk holds the vorb block's sample count, seek table size, first audio packet, codebook hash and blocksize exponents"
)]
fn vorb_block(world: &World) {
    let fmt = riff_chunk(&world.unit, "fmt ");
    assert_eq!(fmt.len(), 0x42);
    let vorb = &fmt[0x18..];
    let node = chunk_named(world, "wem", "fmt ");
    for (name, expected) in [
        ("sample_count", u32_at(vorb, 0)),
        ("seek_table_size", u32_at(vorb, 0x10)),
        ("first_audio_packet", u32_at(vorb, 0x14)),
        ("codebook_hash", u32_at(vorb, 0x24)),
        ("blocksize_0", u32::from(vorb[0x28])),
        ("blocksize_1", u32::from(vorb[0x29])),
    ] {
        assert_eq!(
            ints_in(world, node, "wem", name),
            [i64::from(expected)],
            "{name}"
        );
    }
}

#[then("its audio data's offset and size are facts of its tree")]
fn audio_buffer(world: &World) {
    let (_, at, size) = riff_chunks(&world.unit)
        .into_iter()
        .find(|c| c.0 == "data")
        .unwrap();
    let node = chunk_named(world, "wem", "data");
    let offset = ints_in(world, node, "wem", "offset");
    let length = ints_in(world, node, "wem", "size");
    let expected = [at, size].map(|n| vec![i64::try_from(n).unwrap()]);
    assert_eq!([offset, length], expected);
    // The buffer is the unit's bytes in the byte store at that offset and size.
    let spice = world.spice.as_ref().unwrap();
    let stored = spice.store.get(&sha256(&world.unit)).unwrap();
    assert_eq!(&stored[at..at + size], riff_chunk(&world.unit, "data"));
}

#[then("its tree holds a chunk per RIFF chunk and its fmt chunk's format tag")]
fn cut_wem(world: &World) {
    wem_chunks(world);
    let tag = u16_at(riff_chunk(&world.unit, "fmt "), 0);
    let node = chunk_named(world, "wem", "fmt ");
    assert_eq!(
        ints_in(world, node, "wem", "format_tag"),
        [i64::try_from(tag).unwrap()]
    );
}

#[given("a voice-over .acb from the live install")]
fn a_vo_container(world: &mut World) {
    rev7(world, VO, "acb");
    assert!(acb_entries(&world.unit).len() > 1);
}

#[when("read_acb decodes it")]
fn read_acb(world: &mut World) {
    decode_audio(world, "read_acb");
}

#[then("its tree holds a record per entry, each with its name, its size and its offset")]
fn acb_records(world: &World) {
    let got: Vec<(String, i64, i64)> = records_in(world, 0, "acb", "entry")
        .into_iter()
        .map(|e| {
            let name = held(world, e, label("acb", "name"));
            assert_eq!((name.len(), &name[0][0]), (1, &json!(0x100)));
            (
                name[0][3].as_str().unwrap().to_owned(),
                ints_in(world, e, "acb", "size")[0],
                ints_in(world, e, "acb", "offset")[0],
            )
        })
        .collect();
    assert_eq!(got, acb_entries(&world.unit));
}

// Rev 7's model and animation processors (FR-KESSEL-046, 047, 057, 064, 065, 066, 067 and 068).

/// The child nodes of `parent` that are records named `name` of a unit of `kind`, in node order.
fn kids(world: &World, kind: &str, parent: i64, name: &str) -> Vec<i64> {
    rows(
        world,
        &format!(
            "SELECT node FROM spice_node WHERE parent = {parent} AND tag = 'record' \
             AND class_id = {} ORDER BY node",
            label(kind, name)
        ),
    )
    .into_iter()
    .map(|r| r[0].as_i64().unwrap())
    .collect()
}

/// The one record named `name` of a unit of `kind`.
fn record(world: &World, kind: &str, name: &str) -> i64 {
    let got = records_named(world, kind, name);
    assert_eq!(got.len(), 1, "{kind} records named {name}");
    got[0]
}

/// The ints node `node` holds in its slots `name` of a unit of `kind`, checking each tag.
fn tagged_ints(world: &World, kind: &str, node: i64, name: &str, tag: i64) -> Vec<i64> {
    held(world, node, label(kind, name))
        .into_iter()
        .map(|v| {
            assert_eq!(v[0], tag, "{name}'s tag");
            v[1].as_i64().unwrap()
        })
        .collect()
}

/// The one unsigned int node `node` holds in its slot `name` of a unit of `kind`.
fn int_in(world: &World, kind: &str, node: i64, name: &str) -> i64 {
    let got = tagged_ints(world, kind, node, name, 0x101);
    assert_eq!(got.len(), 1, "{name} of node {node}");
    got[0]
}

/// The reals (tag 0x103) node `node` holds in its slots `name` of a unit of `kind`.
fn reals_in(world: &World, kind: &str, node: i64, name: &str) -> Vec<f64> {
    held(world, node, label(kind, name))
        .into_iter()
        .map(|v| {
            assert_eq!(v[0], 0x103, "{name}'s tag");
            v[2].as_f64().unwrap()
        })
        .collect()
}

/// The texts (tag 0x100) node `node` holds in its slots `name` of a unit of `kind`.
fn texts_in(world: &World, kind: &str, node: i64, name: &str) -> Vec<String> {
    held(world, node, label(kind, name))
        .into_iter()
        .map(|v| {
            assert_eq!(v[0], 0x100, "{name}'s tag");
            v[3].as_str().unwrap().to_owned()
        })
        .collect()
}

fn f32_at(b: &[u8], at: usize) -> f64 {
    f64::from(f32::from_le_bytes(b[at..at + 4].try_into().unwrap()))
}

/// The NUL-terminated text at `at`.
fn c_text(b: &[u8], at: usize) -> String {
    let end = at + b[at..].iter().position(|&c| c == 0).unwrap();
    String::from_utf8(b[at..end].to_vec()).unwrap()
}

/// The text at the offset the u64 at `at` holds.
fn named_at(b: &[u8], at: usize) -> String {
    c_text(b, usize::try_from(u64_at(b, at)).unwrap())
}

/// The scenario's one `spice_decode` row of `decoder`: its status and bytes unread.
fn decoded(world: &World, decoder: &str) -> (String, Option<i64>) {
    let got = rows(
        world,
        &format!("SELECT status, bytes_unread FROM spice_decode WHERE decoder = '{decoder}'"),
    );
    assert_eq!(got.len(), 1);
    (got[0][0].as_str().unwrap().to_owned(), got[0][1].as_i64())
}

#[given("a GAWB model from the live install")]
#[given("a skinned GAWB model from the live install")]
#[given("a GAWB model from the live install whose tail BNRY length is 0")]
fn a_model(world: &mut World) {
    rev7(world, "face_gemask38_bmn_archetype.gr2", "gr2");
    let b = &world.unit;
    let tail = u32_at(b, 0x0C) as usize;
    assert_eq!(u32_at(b, tail), 0, "its BNRY length");
    let mesh = usize::try_from(u64_at(b, 0x58)).unwrap();
    assert_ne!(u32_at(b, mesh + 0x10) & 0x100, 0, "its mesh is skinned");
}

#[given("a GAWB model from the live install with a generated_collision mesh")]
fn a_collidable_model(world: &mut World) {
    rev7(world, "man_arch_ext_floor_16m_curve_small.gr2", "gr2");
    let b = &world.unit;
    let meshes = usize::try_from(u64_at(b, 0x58)).unwrap();
    assert!((0..u16_at(b, 0x18)).any(|m| {
        let h = meshes + 64 * m;
        named_at(b, h) == "generated_collision" && u32_at(b, h + 8) == 0xA000_FFFF
    }));
}

#[when("read_gr2 decodes it")]
#[when("read_jba decodes it")]
#[when("read_mph decodes it")]
#[when("read_amx decodes it")]
#[when("read_clo decodes it")]
#[when("read_facefx decodes it")]
fn read_model(world: &mut World) {
    let unit = world.unit.clone();
    decode_rev7(world, &[unit]);
    let decoder = format!("read_{}", world.kind);
    assert_eq!(decoded(world, &decoder).0, "ok");
}

/// The model's mesh records with each mesh header's offset in the unit.
fn meshes(world: &World) -> Vec<(i64, usize)> {
    let b = &world.unit;
    let nodes = kids(world, "gr2", record(world, "gr2", "gr2"), "mesh");
    assert_eq!(nodes.len(), u16_at(b, 0x18));
    let table = usize::try_from(u64_at(b, 0x58)).unwrap();
    nodes
        .into_iter()
        .enumerate()
        .map(|(i, n)| (n, table + 64 * i))
        .collect()
}

#[then("its tree holds its header as a record, with version 5 minor 3")]
fn model_header(world: &World) {
    let b = &world.unit;
    let header = record(world, "gr2", "header");
    assert_eq!(int_in(world, "gr2", header, "version"), 5);
    assert_eq!(int_in(world, "gr2", header, "minor"), 3);
    assert_eq!(
        int_in(world, "gr2", header, "tail_offset"),
        i64::from(u32_at(b, 0x0C))
    );
    assert_eq!(
        int_in(world, "gr2", header, "mesh_count"),
        i64::try_from(u16_at(b, 0x18)).unwrap()
    );
    let bounds: Vec<f64> = (0..8).map(|i| f32_at(b, 0x20 + 4 * i)).collect();
    assert_eq!(reals_in(world, "gr2", header, "bounds"), bounds);
}

#[then(
    "each mesh is a record holding its vertex flags, its vertex count, its index count and its pieces"
)]
fn model_meshes(world: &World) {
    let b = &world.unit;
    for (mesh, h) in meshes(world) {
        assert_eq!(
            int_in(world, "gr2", mesh, "vertex_flags"),
            i64::from(u32_at(b, h + 0x10))
        );
        assert_eq!(
            int_in(world, "gr2", mesh, "vertex_count"),
            i64::from(u32_at(b, h + 0x18))
        );
        assert_eq!(
            int_in(world, "gr2", mesh, "index_count"),
            i64::from(u32_at(b, h + 0x1C))
        );
        let pieces = kids(world, "gr2", mesh, "piece");
        assert_eq!(pieces.len(), u16_at(b, h + 0x0C));
        let table = usize::try_from(u64_at(b, h + 0x28)).unwrap();
        for (i, piece) in pieces.into_iter().enumerate() {
            let at = table + 48 * i;
            assert_eq!(
                int_in(world, "gr2", piece, "first_triangle"),
                i64::from(u32_at(b, at))
            );
            assert_eq!(
                int_in(world, "gr2", piece, "triangles"),
                i64::from(u32_at(b, at + 4))
            );
            let material = i64::from(u32_at(b, at + 8).cast_signed());
            assert_eq!(
                tagged_ints(world, "gr2", piece, "material", 0x102),
                [material]
            );
        }
    }
}

#[then("its tree holds its material names and its bone names")]
fn model_names(world: &World) {
    let b = &world.unit;
    let root = record(world, "gr2", "gr2");
    let table = usize::try_from(u64_at(b, 0x60)).unwrap();
    let materials: Vec<String> = (0..u16_at(b, 0x1A))
        .map(|i| named_at(b, table + 8 * i))
        .collect();
    assert!(!materials.is_empty());
    assert_eq!(texts_in(world, "gr2", root, "material"), materials);
    let mut bones = 0;
    for (mesh, h) in meshes(world) {
        let table = usize::try_from(u64_at(b, h + 0x38)).unwrap();
        let names: Vec<String> = (0..u16_at(b, h + 0x0E))
            .map(|i| named_at(b, table + 32 * i))
            .collect();
        bones += names.len();
        assert_eq!(texts_in(world, "gr2", mesh, "used_bone"), names);
    }
    assert_ne!(bones, 0);
}

/// The offset and size of buffer record `name` under `parent`.
fn buffer_of(world: &World, kind: &str, parent: i64, name: &str) -> (usize, usize) {
    let got = kids(world, kind, parent, name);
    assert_eq!(got.len(), 1, "{name} buffers");
    let n = |slot| usize::try_from(int_in(world, kind, got[0], slot)).unwrap();
    (n("offset"), n("size"))
}

#[then("each mesh's vertex buffer and index buffer have their offset and size as facts")]
fn model_buffers(world: &World) {
    let b = &world.unit;
    for (mesh, h) in meshes(world) {
        let vertices = (u32_at(b, h + 0x18) * u32_at(b, h + 0x14)) as usize;
        let at = usize::try_from(u64_at(b, h + 0x20)).unwrap();
        assert_eq!(buffer_of(world, "gr2", mesh, "vertices"), (at, vertices));
        let at = usize::try_from(u64_at(b, h + 0x30)).unwrap();
        assert_eq!(
            buffer_of(world, "gr2", mesh, "indices"),
            (at, 2 * u32_at(b, h + 0x1C) as usize)
        );
    }
}

#[then("its tree holds the BNRY blob's offset and size as facts")]
fn model_bnry(world: &World) {
    let b = &world.unit;
    let tail = u32_at(b, 0x0C) as usize;
    let (at, len) = buffer_of(world, "gr2", record(world, "gr2", "tail"), "bnry");
    assert_eq!((at, len), (tail + 4, u32_at(b, tail) as usize));
    assert_eq!(&b[at..at + 4], b"BNRY");
}

#[then("its tree holds no BNRY blob")]
fn model_no_bnry(world: &World) {
    assert!(records_named(world, "gr2", "bnry").is_empty());
    record(world, "gr2", "tail");
}

#[then("its tree holds each f32[6] box of its tail")]
fn model_boxes(world: &World) {
    let b = &world.unit;
    // No blob: the boxes follow the BNRY length and 28 zero bytes, up to a u32 0 and the footer.
    let from = u32_at(b, 0x0C) as usize + 32;
    let to = b.len() - 16;
    assert_eq!((to - from) % 24, 0);
    let boxes = kids(world, "gr2", record(world, "gr2", "tail"), "box");
    assert_eq!(boxes.len(), (to - from) / 24);
    assert_ne!(boxes.len(), 0);
    for (i, node) in boxes.into_iter().enumerate() {
        let names = ["min_x", "min_y", "min_z", "max_x", "max_y", "max_z"];
        for (j, name) in names.into_iter().enumerate() {
            let want = f32_at(b, from + 24 * i + 4 * j);
            assert_eq!(reals_in(world, "gr2", node, name), [want]);
        }
    }
}

#[then("its tree holds its EGCD footer as a record with its version and tail offset")]
fn model_footer(world: &World) {
    let b = &world.unit;
    let n = b.len();
    assert_eq!(&b[n - 12..n - 8], b"EGCD");
    let egcd = record(world, "gr2", "egcd");
    assert_eq!(
        int_in(world, "gr2", egcd, "version"),
        i64::from(u32_at(b, n - 8))
    );
    assert_eq!(
        int_in(world, "gr2", egcd, "tail_offset"),
        i64::from(u32_at(b, n - 4))
    );
}

/// The jba fixture's facts, read apart from `read_jba` (`jawb_census.py`'s walk): its one block,
/// five tracks, key data from 0x180 to 0x380, then 8 bytes and a bone-name table.
const JBA_KEYS: (usize, usize) = (0x180, 0x380);

#[given("a .jba animation from the live install")]
#[given("one of the live install's .jba animations that end with a bone-name table")]
fn a_jba(world: &mut World) {
    rev7(world, "ad_offset_down_up.jba", "jba");
    assert_eq!(&world.unit[..4], b"JAWB");
}

#[then(
    "its header record holds its length in seconds, its fps, its block count and its track count"
)]
fn jba_header(world: &World) {
    let b = &world.unit;
    let header = record(world, "jba", "header");
    assert_eq!(reals_in(world, "jba", header, "length"), [f32_at(b, 0x10)]);
    assert_eq!(reals_in(world, "jba", header, "fps"), [f32_at(b, 0x14)]);
    assert_eq!(
        int_in(world, "jba", header, "block_count"),
        i64::from(u32_at(b, 0x18))
    );
    assert_eq!(
        int_in(world, "jba", header, "track_count"),
        i64::from(u32_at(b, 0x30))
    );
}

#[then("its tree holds a record per block of its block table")]
fn jba_blocks(world: &World) {
    let b = &world.unit;
    let blocks = kids(world, "jba", record(world, "jba", "jba"), "block");
    assert_eq!(blocks.len(), u32_at(b, 0x18) as usize);
    for (i, block) in blocks.into_iter().enumerate() {
        assert_eq!(
            int_in(world, "jba", block, "start_frame"),
            i64::from(u32_at(b, 0x50 + 8 * i))
        );
        assert_eq!(
            int_in(world, "jba", block, "size"),
            i64::from(u32_at(b, 0x54 + 8 * i))
        );
    }
}

#[then("its first track record is the one at align128(0x50 + 16 x its block count) + 8")]
fn jba_first_track(world: &World) {
    let b = &world.unit;
    let at = ((0x50 + 16 * u32_at(b, 0x18) as usize + 127) & !127) + 8;
    let tracks = kids(world, "jba", record(world, "jba", "jba"), "track");
    assert_eq!(tracks.len(), u32_at(b, 0x30) as usize);
    let names = [
        "translation_stride",
        "translation_base",
        "rotation_stride",
        "rotation_base",
    ];
    for (i, name) in names.into_iter().enumerate() {
        let want: Vec<f64> = (0..3).map(|j| f32_at(b, at + 12 * i + 4 * j)).collect();
        assert_eq!(reals_in(world, "jba", tracks[0], name), want);
    }
}

#[then("its tree holds each bone name of that table")]
fn jba_bone_names(world: &World) {
    let table = record(world, "jba", "bone_names");
    let want = ["Master", "GOD", "Root", "platform_in", "platform_out"];
    assert_eq!(texts_in(world, "jba", table, "name"), want);
    assert_eq!(u32_at(&world.unit, JBA_KEYS.1 + 8) as usize, want.len());
}

#[then("its key data's offset and size are facts of its tree")]
fn jba_key_data(world: &World) {
    let (from, to) = JBA_KEYS;
    let got = buffer_of(world, "jba", record(world, "jba", "jba"), "key_data");
    assert_eq!(got, (from, to - from));
}

#[given("a .mph rig from the live install")]
fn an_mph(world: &mut World) {
    rev7(world, "taxi_neu_ship_small_02.anim_library.mph", "mph");
}

/// The mph fixture's bone count, parents and names, read apart from `read_mph`, and the bytes
/// they take with the magic.
fn rig_of(b: &[u8]) -> (usize, Vec<i64>, Vec<String>, usize) {
    let n = u32_at(b, 0x58) as usize;
    let parents = (0..n)
        .map(|i| i64::from(u32_at(b, 0x68 + 4 * i).cast_signed()))
        .collect();
    let mut at = b
        .windows(22)
        .position(|w| w == b"CharacterWorldSpaceTM\0")
        .unwrap();
    let mut names = Vec::new();
    let mut read = 4 + 4 + 4 * n;
    for _ in 0..n {
        let name = c_text(b, at);
        read += name.len() + 1;
        at += name.len() + 1;
        names.push(name);
    }
    (n, parents, names, read)
}

fn bones(world: &World) -> Vec<i64> {
    let rig = record(world, "mph", "rig");
    kids(world, "mph", rig, "bone")
}

#[then("its rig record holds the bone count read at 0x58")]
fn rig_count(world: &World) {
    let (n, ..) = rig_of(&world.unit);
    assert_eq!(
        int_in(world, "mph", record(world, "mph", "rig"), "bone_count"),
        i64::try_from(n).unwrap()
    );
    assert_eq!(bones(world).len(), n);
}

#[then("its tree holds each bone's parent from the table at 0x68")]
fn rig_parents(world: &World) {
    let (_, parents, ..) = rig_of(&world.unit);
    let got: Vec<i64> = bones(world)
        .into_iter()
        .flat_map(|bone| tagged_ints(world, "mph", bone, "parent", 0x102))
        .collect();
    assert_eq!(got, parents);
    assert_eq!(got[0], -1);
}

#[then("its tree holds its bone names, the first being CharacterWorldSpaceTM")]
fn rig_names(world: &World) {
    let (_, _, names, _) = rig_of(&world.unit);
    let got: Vec<String> = bones(world)
        .into_iter()
        .flat_map(|bone| texts_in(world, "mph", bone, "name"))
        .collect();
    assert_eq!(got, names);
    assert_eq!(got[0], "CharacterWorldSpaceTM");
}

#[then("spice_decode records the bytes outside the rig as bytes unread")]
fn rig_unread(world: &World) {
    let (.., read) = rig_of(&world.unit);
    let (_, unread) = decoded(world, "read_mph");
    assert_eq!(
        unread,
        Some(i64::try_from(world.unit.len() - read).unwrap())
    );
    assert!(unread.unwrap() > 0);
}

#[given("an .amx file from the live install")]
#[given("an .amx file from the live install, which the knowledge documents read to its last byte")]
fn an_amx(world: &mut World) {
    rev7(world, "creature_loco_cnv.mph.amx", "amx");
}

#[then("spice_decode records 0 bytes unread")]
fn no_bytes_unread(world: &World) {
    assert_eq!(decoded(world, "read_amx"), ("ok".to_owned(), Some(0)));
}

#[then("its tree holds a record per animation, each with its name and its pose list index")]
fn amx_animations(world: &World) {
    // The records, read apart from read_amx: kind, str8 name, str8 folder, and a u32 for kinds 1
    // and 3, until a kind of 0.
    let b = &world.unit;
    let mut at = 5;
    let mut want = Vec::new();
    while b[at] != 0 {
        let kind = b[at];
        let len = usize::from(b[at + 1]);
        let name = String::from_utf8(b[at + 2..at + 2 + len].to_vec()).unwrap();
        at += 2 + len;
        at += 1 + usize::from(b[at]);
        let index = matches!(kind, 1 | 3).then(|| i64::from(u32_at(b, at)));
        at += if index.is_some() { 4 } else { 0 };
        want.push((name, index));
    }
    let animations = kids(world, "amx", record(world, "amx", "amx"), "animation");
    let got: Vec<(String, Option<i64>)> = animations
        .into_iter()
        .map(|a| {
            let index = tagged_ints(world, "amx", a, "pose_list", 0x101);
            (
                texts_in(world, "amx", a, "name").remove(0),
                index.first().copied(),
            )
        })
        .collect();
    assert_eq!(got, want);
    assert!(want.iter().any(|w| w.1.is_some()));
}

#[given("a version-3 .clo file from the live install")]
fn a_clo(world: &mut World) {
    rev7(world, "acklay_swampacklay_a01.clo", "clo");
    assert_eq!(u32_at(&world.unit, 4), 3);
}

#[given("a version 1 .clo file from the live install")]
fn a_clo_v1(world: &mut World) {
    rev7(world, "cat_vrake_a01.clo", "clo");
    assert_eq!(u32_at(&world.unit, 4), 1);
}

#[then("its tree holds its header as a record")]
fn clo_header(world: &World) {
    let b = &world.unit;
    let header = record(world, "clo", "header");
    assert_eq!(int_in(world, "clo", header, "version"), 3);
    assert_eq!(int_in(world, "clo", header, "base"), 16);
    assert_eq!(
        int_in(world, "clo", header, "body_length"),
        i64::try_from(b.len() - 16).unwrap()
    );
    assert_eq!(
        int_in(world, "clo", header, "name_count"),
        i64::from(u32_at(b, 0x38))
    );
    assert_eq!(
        int_in(world, "clo", header, "node_count"),
        i64::from(u32_at(b, 0x3C))
    );
}

#[then("its tree holds as many names as the count at 0x38 gives")]
fn clo_names(world: &World) {
    let b = &world.unit;
    let table = 16 + usize::try_from(u64_at(b, 0x58)).unwrap();
    let want: Vec<String> = (0..u32_at(b, 0x38) as usize)
        .map(|i| c_text(b, table + 32 * i))
        .collect();
    let got = texts_in(world, "clo", record(world, "clo", "name_table"), "name");
    assert_eq!(got, want);
    assert!(got.iter().any(|n| n.starts_with("newtonparticle")));
}

#[then("its tree holds one record per 96-byte node record")]
fn clo_nodes(world: &World) {
    let b = &world.unit;
    let (from, to) = (16 + u64_at(b, 0x60), 16 + u64_at(b, 0x68));
    let nodes = kids(world, "clo", record(world, "clo", "clo"), "node");
    assert_eq!(i64::try_from(nodes.len()).unwrap(), (to - from) / 96);
    let offsets: Vec<i64> = nodes
        .iter()
        .map(|n| int_in(world, "clo", *n, "offset"))
        .collect();
    let want: Vec<i64> = (from..to).step_by(96).collect();
    assert_eq!(offsets, want);
}

#[then("spice_decode records its bytes unread")]
fn its_bytes_unread(world: &World) {
    let b = &world.unit;
    let decoder = format!("read_{}", world.kind);
    let (status, unread) = decoded(world, &decoder);
    assert_eq!(status, "ok");
    let want = if world.kind == "clo" {
        // A version 1 file is read to its first 16 bytes.
        b.len() - 16
    } else {
        b.len() - facefx_of(b).groups
    };
    assert_eq!(unread, Some(i64::try_from(want).unwrap()));
}

/// A `FaceFX` file read apart from `read_facefx` (`fxe_census.py`'s parse): its class and name
/// counts, where its groups start (at the two u32s before the group count), and each animation as
/// its group, its key pool's offset and key count, its curves' key counts, its start time and its
/// tail. It stops at a name index past the names.
/// An animation as `facefx_of` reads it: its group, its key pool's offset and key count, its
/// curves' key counts, its start time and its tail.
struct Fxa(usize, usize, usize, Vec<i64>, f64, Vec<i64>);

#[derive(Default)]
struct Fxe {
    classes: usize,
    names: Vec<String>,
    groups: usize,
    animations: Vec<Fxa>,
    group_count: usize,
    stopped: bool,
}

fn facefx_of(b: &[u8]) -> Fxe {
    let mut fxe = Fxe::default();
    let skip_str = |at: &mut usize| {
        let n = u32_at(b, *at) as usize;
        *at += 4 + n;
        String::from_utf8(b[*at - n..*at].to_vec())
            .unwrap()
            .trim_end_matches('\0')
            .to_owned()
    };
    let mut at = 12;
    skip_str(&mut at);
    skip_str(&mut at);
    at += 6;
    fxe.classes = u32_at(b, at) as usize;
    at += 4;
    for _ in 0..fxe.classes {
        at += 8;
        skip_str(&mut at);
        at += 2;
    }
    let names = u32_at(b, at) as usize;
    at += 4;
    for _ in 0..names {
        fxe.names.push(skip_str(&mut at));
    }
    fxe.groups = at;
    at += 8;
    fxe.group_count = u32_at(b, at) as usize;
    at += 4;
    for g in 0..fxe.group_count {
        let animations = u32_at(b, at + 4) as usize;
        at += 8;
        for _ in 0..animations {
            if u32_at(b, at) as usize >= names {
                fxe.stopped = true;
                return fxe;
            }
            let curves = u32_at(b, at + 4) as usize;
            at += 8 + 8 * curves;
            let keys = u32_at(b, at) as usize;
            let pool = at + 4;
            at = pool + 16 * keys + 4;
            let owned = (0..curves)
                .map(|i| i64::from(u32_at(b, at + 4 * i)))
                .collect();
            at += 4 * curves;
            let start = f32_at(b, at);
            at += 8;
            let tail = (0..4)
                .map(|i| i64::from(u32_at(b, at + 4 * i).cast_signed()))
                .collect();
            at += 16;
            fxe.animations.push(Fxa(g, pool, keys, owned, start, tail));
        }
    }
    assert_eq!(at, b.len());
    fxe
}

#[given("an .fxe file from the live install")]
#[given("an .fxe file from the live install that reads to its last byte")]
fn an_fxe(world: &mut World) {
    rev7(world, "lord_melicoste.fxe", "facefx");
    let fxe = facefx_of(&world.unit);
    assert!(!fxe.stopped && !fxe.animations.is_empty());
}

#[given("one of the live install's FaceFX files that fail on a name index")]
fn a_failing_fxa(world: &mut World) {
    rev7(world, "wampa_base.fxa", "facefx");
    assert!(facefx_of(&world.unit).stopped);
}

/// The `FaceFX` unit's animation records, in node order.
fn animations(world: &World) -> Vec<i64> {
    records_named(world, "facefx", "animation")
}

#[then("its tree holds its header, its class table and its name table as records")]
fn fxe_tables(world: &World) {
    let fxe = facefx_of(&world.unit);
    let header = record(world, "facefx", "header");
    assert_eq!(int_in(world, "facefx", header, "version"), 1720);
    assert_eq!(
        texts_in(world, "facefx", header, "licensee"),
        ["Bioware Edmonton"]
    );
    let classes = kids(
        world,
        "facefx",
        record(world, "facefx", "class_table"),
        "class",
    );
    assert_eq!(classes.len(), fxe.classes);
    let names = texts_in(
        world,
        "facefx",
        record(world, "facefx", "name_table"),
        "name",
    );
    assert_eq!(names, fxe.names);
}

#[then("each animation group is a record holding a record per animation")]
fn fxe_groups(world: &World) {
    let fxe = facefx_of(&world.unit);
    let groups = kids(world, "facefx", record(world, "facefx", "facefx"), "group");
    assert_eq!(groups.len(), fxe.group_count);
    for (g, group) in groups.into_iter().enumerate() {
        let want = fxe.animations.iter().filter(|a| a.0 == g).count();
        assert_eq!(kids(world, "facefx", group, "animation").len(), want);
    }
    assert_eq!(animations(world).len(), fxe.animations.len());
}

#[then("each curve of each animation is a record holding its key count")]
fn fxe_curves(world: &World) {
    let fxe = facefx_of(&world.unit);
    assert_eq!(animations(world).len(), fxe.animations.len());
    for (animation, want) in animations(world).into_iter().zip(&fxe.animations) {
        let keys: Vec<i64> = kids(world, "facefx", animation, "curve")
            .into_iter()
            .map(|c| int_in(world, "facefx", c, "keys"))
            .collect();
        assert_eq!(keys, want.3);
    }
}

#[then("its key pool's offset and size are facts of its tree")]
fn fxe_key_pool(world: &World) {
    let fxe = facefx_of(&world.unit);
    assert_eq!(animations(world).len(), fxe.animations.len());
    for (animation, want) in animations(world).into_iter().zip(&fxe.animations) {
        assert_eq!(
            buffer_of(world, "facefx", animation, "key_pool"),
            (want.1, 16 * want.2)
        );
    }
}

#[then("the -1 of its 16-byte tail (0, 0, 0, -1) is a spice_value with tag 0x102")]
fn fxe_tail(world: &World) {
    let fxe = facefx_of(&world.unit);
    assert_eq!(animations(world).len(), fxe.animations.len());
    for (animation, want) in animations(world).into_iter().zip(&fxe.animations) {
        assert_eq!(want.5, [0, 0, 0, -1]);
        assert_eq!(
            tagged_ints(world, "facefx", animation, "tail", 0x102),
            want.5
        );
    }
}

#[then("each animation's start time is a spice_value with tag 0x103")]
fn fxe_start(world: &World) {
    let fxe = facefx_of(&world.unit);
    assert_eq!(animations(world).len(), fxe.animations.len());
    for (animation, want) in animations(world).into_iter().zip(&fxe.animations) {
        assert_eq!(reals_in(world, "facefx", animation, "start_time"), [want.4]);
    }
}

// FR-KESSEL-051: the check's told units and bytes unread.

/// A unit of `kind` in the check scenario's build, decoded by `decoder` with `status` and
/// `unread`.
fn told(
    conn: &Connection,
    content: &str,
    kind: &str,
    decoder: &str,
    status: &str,
    unread: Option<i64>,
) {
    let b = Rows {
        conn,
        build: BUILD.to_owned(),
    };
    b.unit(content);
    conn.execute(
        "INSERT INTO spice_unit (content, kind) VALUES (?1, ?2)",
        params![content, kind],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO spice_decode (content, decoder, status, bytes_unread) VALUES (?1, ?2, ?3, ?4)",
        params![content, decoder, status, unread],
    )
    .unwrap();
}

#[given("a loaded build with a unit told as facefx that did not decode")]
fn a_facefx_not_decoded(world: &mut World) {
    check_spice(world, |conn| {
        loaded_build(conn, BUILD, 1_000);
        told(conn, "fxe-failed", "facefx", "read_facefx", "failed", None);
        told(conn, "fxe-ok", "facefx", "read_facefx", "ok", Some(0));
    });
}

#[then("that unit is listed as missing in the facefx check")]
fn facefx_missing(world: &World) {
    let got: Vec<Vec<Value>> = checked(world, "told_per_kind")
        .into_iter()
        .filter(|r| r[0].as_str().unwrap().starts_with("facefx:"))
        .collect();
    assert_eq!(
        got,
        [row_of("facefx:fxe-failed", [Some(1), Some(0), Some(1)])]
    );
}

#[given("a loaded build whose clo units recorded bytes unread")]
fn clo_with_unread(world: &mut World) {
    check_spice(world, |conn| {
        loaded_build(conn, BUILD, 1_000);
        told(conn, "clo-v3", "clo", "read_clo", "ok", Some(83));
        told(conn, "clo-v1", "clo", "read_clo", "ok", Some(880));
        told(conn, "clo-failed", "clo", "read_clo", "failed", None);
        told(conn, "amx", "amx", "read_amx", "ok", Some(0));
    });
}

#[then("spice_check records the clo kind's bytes unread")]
fn clo_unread_checked(world: &World) {
    assert_eq!(
        checked(world, "bytes_unread"),
        [
            row_of("amx", [None, None, Some(0)]),
            row_of("clo", [None, None, Some(963)])
        ]
    );
}

scenarios!("tests/features", fixtures = [world: World]);
