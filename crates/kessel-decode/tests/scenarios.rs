//! Runs kessel-decode's scenarios from `tests/features/`: FR-KESSEL-070's tool that takes
//! kessel-decode alone. The tool is this test binary, built from kessel-decode and its
//! dev-dependencies; its unit's bytes are cut from the live 8.0 build 27318942.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;
use std::process::Command;

use rstest_bdd_macros::{given, scenarios, then, when};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};

/// The codex entry's name, which its header holds at byte 42.
const ENTRY: &str = "cdx.locations.tython.jedi_temple";

/// What a scenario holds between its steps.
#[derive(Default)]
struct World {
    /// The crates the tool is built from, by name.
    crates: Vec<String>,
    /// The unit's bytes.
    unit: Vec<u8>,
    /// What `decode_stream` gave.
    decoded: Option<Map<String, Value>>,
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

#[given(
    "a tool whose only kessel dependency is kessel-decode, and the bytes of the codex entry cdx.locations.tython.jedi_temple cut from the live 8.0 build 27318942 (~/swtor/builds/27318942/Assets)"
)]
fn a_tool_and_the_codex_entry(world: &mut World) {
    world.crates = tool_crates();
    let kessel: Vec<&String> = world
        .crates
        .iter()
        .filter(|c| c.starts_with("kessel"))
        .collect();
    assert_eq!(kessel, ["kessel-decode"]);
    world.unit = include_bytes!("fixtures/cdx.locations.tython.jedi_temple.obj").to_vec();
    assert_eq!(&world.unit[42..42 + ENTRY.len()], ENTRY.as_bytes());
    assert_eq!(world.unit[42 + ENTRY.len()], 0);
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
    assert!(world.decoded.is_some());
}

scenarios!("tests/features", fixtures = [world: World]);
