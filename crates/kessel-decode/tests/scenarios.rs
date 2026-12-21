//! Runs kessel-decode's scenarios from `tests/features/`: FR-KESSEL-070's tool that takes
//! kessel-decode alone. The tool is this test binary, built from kessel-decode and its
//! dev-dependencies; its units' bytes are cut from the live 8.0 build 27318942: the codex entry
//! `cdx.locations.tython.jedi_temple` (321 bytes) and the singleton `qstErasPrototype` (6,974
//! bytes, sha256 9642985ce772d7efa4d0e5aa54d1370032efbdfffd1adddd176f155975be7e69, in bucket
//! 333dd18ef6196076 of `swtor_main_global_1.tor`), each from its header to its payload's end.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;
use std::process::Command;

use rstest_bdd_macros::{given, scenarios, then, when};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};

/// The codex entry's name, which its header holds at byte 42.
const ENTRY: &str = "cdx.locations.tython.jedi_temple";
/// The singleton's name, which its header holds at byte 42.
const SINGLETON: &str = "qstErasPrototype";
/// The Jedi Knight's era spec's row name.
const JEDI_KNIGHT: &str = "qstErasPrototype#400000459584dda3#16458619158024900853";

/// What a scenario holds between its steps.
#[derive(Default)]
struct World {
    /// The crates the tool is built from, by name.
    crates: Vec<String>,
    /// The unit's bytes.
    unit: Vec<u8>,
    /// What `decode_stream` gave.
    decoded: Option<Map<String, Value>>,
    /// What the eras decoder gave.
    facts: Option<kessel_decode::Decoded>,
}

#[rstest::fixture]
fn world() -> World {
    World::default()
}

/// The names of the crates in kessel-decode's dependency tree, its dev-dependencies included.
fn tool_crates() -> Vec<String> {
    let out = Command::new(env!("CARGO"))
        .args(["tree", "--offline", "--prefix", "none", "-e", "normal,dev"])
        .args([
            "--manifest-path",
            concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml"),
        ])
        .args(["-p", "kessel-decode"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let mut crates: Vec<String> = String::from_utf8(out.stdout)
        .unwrap()
        .lines()
        .filter_map(|line| line.split_whitespace().next())
        .map(str::to_owned)
        .collect();
    crates.sort();
    crates.dedup();
    crates
}

/// A decoded tree's rows: its facts, and its values by their key.
struct Rows<'a> {
    facts: &'a [Value],
    values: HashMap<&'a str, &'a Value>,
}

impl<'a> Rows<'a> {
    fn new(decoded: &'a Map<String, Value>) -> Self {
        let values = decoded["spice_value"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| (v["value"].as_str().unwrap(), v))
            .collect();
        Self {
            facts: decoded["spice_fact"].as_array().unwrap(),
            values,
        }
    }

    /// The facts of node `node`.
    fn of(&self, node: i64) -> impl Iterator<Item = &'a Value> {
        self.facts.iter().filter(move |f| f["node"] == node)
    }

    /// The value a fact's `value` or `key` names.
    fn value(&self, key: &Value) -> &'a Value {
        self.values[key.as_str().unwrap()]
    }
}

// FR-KESSEL-070: a tool that takes kessel-decode alone.

/// The tool's crates, which must hold no kessel crate but kessel-decode, and the unit `bytes`,
/// whose header names `name`.
fn a_tool_and(world: &mut World, bytes: &[u8], name: &str) {
    world.crates = tool_crates();
    let kessel: Vec<&String> = world
        .crates
        .iter()
        .filter(|c| c.starts_with("kessel"))
        .collect();
    assert_eq!(kessel, ["kessel-decode"]);
    world.unit = bytes.to_vec();
    assert_eq!(&world.unit[42..42 + name.len()], name.as_bytes());
    assert_eq!(world.unit[42 + name.len()], 0);
}

#[given(
    "a tool whose only kessel dependency is kessel-decode, and the bytes of the codex entry cdx.locations.tython.jedi_temple cut from the live 8.0 build 27318942 (~/swtor/builds/27318942/Assets)"
)]
fn a_tool_and_the_codex_entry(world: &mut World) {
    let bytes = include_bytes!("fixtures/cdx.locations.tython.jedi_temple.obj");
    a_tool_and(world, bytes, ENTRY);
}

#[given(
    "a tool whose only kessel dependency is kessel-decode, and the bytes of the singleton qstErasPrototype cut from the live 8.0 build 27318942 (~/swtor/builds/27318942/Assets)"
)]
fn a_tool_and_the_singleton(world: &mut World) {
    let bytes = include_bytes!("fixtures/qstErasPrototype.obj");
    assert_eq!(bytes.len(), 6_974);
    a_tool_and(world, bytes, SINGLETON);
}

#[when("the tool decodes them into the eras domain's named facts")]
fn the_tool_decodes_the_eras(world: &mut World) {
    world.facts = Some(kessel_decode::eras(&world.unit).unwrap());
}

/// The value of the fact `name` about the Jedi Knight's era spec.
fn jedi_knight<'w>(world: &'w World, name: &str) -> Option<&'w Value> {
    world
        .facts
        .as_ref()
        .unwrap()
        .facts
        .iter()
        .find(|f| f.thing == JEDI_KNIGHT && f.name == name)
        .map(|f| &f.value)
}

#[then(
    "the facts give the era spec qstErasPrototype#400000459584dda3#16458619158024900853 its name string 836109873447202, its order 1 and its visibility condition E00089FA11E082A9"
)]
fn the_jedi_knights_name_order_and_visibility(world: &World) {
    let failed = &world.facts.as_ref().unwrap().failed;
    assert!(failed.is_empty(), "{failed:?}");
    assert_eq!(
        jedi_knight(world, "name"),
        Some(&json!(836_109_873_447_202_i64))
    );
    assert_eq!(jedi_knight(world, "order"), Some(&json!(1)));
    assert_eq!(
        jedi_knight(world, "visibility"),
        Some(&json!("E00089FA11E082A9"))
    );
}

#[then(
    "they give its 65 positions in order, position 3 listing the mission E000F7755A02B770 and position 17 listing two missions"
)]
fn the_jedi_knights_positions(world: &World) {
    // Each position's missions as the facts give them, by position and rank, in the order given.
    let mut positions: Vec<(u64, Vec<(u64, String)>)> = Vec::new();
    for fact in &world.facts.as_ref().unwrap().facts {
        let Some(rest) = fact
            .name
            .strip_prefix("position.")
            .filter(|_| fact.thing == JEDI_KNIGHT)
        else {
            continue;
        };
        let (position, rank) = rest.split_once('.').unwrap();
        let (position, rank): (u64, u64) = (position.parse().unwrap(), rank.parse().unwrap());
        let mission = fact.value.as_str().unwrap().to_owned();
        match positions.last_mut() {
            Some(last) if last.0 == position => last.1.push((rank, mission)),
            _ => positions.push((position, vec![(rank, mission)])),
        }
    }
    let numbers: Vec<u64> = positions.iter().map(|p| p.0).collect();
    assert_eq!(numbers, (1..=65).collect::<Vec<u64>>());
    assert_eq!(positions[2].1, [(1, "E000F7755A02B770".to_owned())]);
    let ranks: Vec<u64> = positions[16].1.iter().map(|m| m.0).collect();
    assert_eq!(ranks, [1, 2]);
}

#[when("the tool decodes the bytes into the entry's tree")]
fn the_tool_decodes(world: &mut World) {
    let content = Sha256::digest(&world.unit)
        .iter()
        .fold(String::new(), |mut hex, b| {
            let _ = write!(hex, "{b:02x}");
            hex
        });
    let input = Map::from_iter([
        ("content".to_owned(), json!(content)),
        ("kind".to_owned(), json!("object")),
    ]);
    world.decoded = Some(kessel_decode::decode_stream(&world.unit, &input).unwrap());
}

#[then(
    "the tree's field 40000013a787ee87 holds three entries: key 0x84ff0fc71a1c42c9 with str.cdx string 869181121626112, key 0x0ef6b5fa7da9437e with str.cdx string 869181121626113, and key 0xfae6810148905fd1 with str.sys.codexcategories string 836144233186282"
)]
fn the_field_holds_three_strings(world: &World) {
    let decoded = world.decoded.as_ref().unwrap();
    assert_eq!(decoded["spice_decode"]["status"], "ok");
    let rows = Rows::new(decoded);
    // The root is node 0; the field's fact holds its map as a child node.
    let field = rows
        .of(0)
        .find(|f| f["field"] == 0x4000_0013_a787_ee87_i64)
        .unwrap();
    let map = field["child"].as_i64().unwrap();
    let entries: Vec<&Value> = rows.of(map).collect();
    assert_eq!(entries.len(), 3);
    // Each entry holds a string: the table its text names and the id its number gives.
    let strings: BTreeMap<u64, (String, i64)> = entries
        .iter()
        .map(|entry| {
            let key = rows.value(&entry["key"])["int"].as_i64().unwrap();
            let held: Vec<&Value> = rows
                .of(entry["child"].as_i64().unwrap())
                .filter(|f| !f["value"].is_null())
                .map(|f| rows.value(&f["value"]))
                .collect();
            assert_eq!(held.len(), 2, "{held:?}");
            let table = held.iter().find_map(|v| v["text"].as_str()).unwrap();
            let id = held.iter().find_map(|v| v["int"].as_i64()).unwrap();
            (key.cast_unsigned(), (table.to_owned(), id))
        })
        .collect();
    let string = |table: &str, id: i64| (table.to_owned(), id);
    assert_eq!(
        strings,
        BTreeMap::from([
            (
                0x84ff_0fc7_1a1c_42c9,
                string("str.cdx", 869_181_121_626_112)
            ),
            (
                0x0ef6_b5fa_7da9_437e,
                string("str.cdx", 869_181_121_626_113)
            ),
            (
                0xfae6_8101_4890_5fd1,
                string("str.sys.codexcategories", 836_144_233_186_282)
            ),
        ])
    );
}

#[then("the tool opened no database")]
fn the_tool_opened_no_database(world: &World) {
    // Nothing in the tool can open a database unless a SQLite crate is built into it.
    let sqlite: Vec<&String> = world
        .crates
        .iter()
        .filter(|c| c.contains("sqlite"))
        .collect();
    assert!(sqlite.is_empty(), "the tool is built with {sqlite:?}");
    assert!(world.decoded.is_some() || world.facts.is_some());
}

scenarios!("tests/features", fixtures = [world: World]);
