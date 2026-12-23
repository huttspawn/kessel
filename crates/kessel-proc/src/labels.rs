//! The labels step (FR-KESSEL-037, FR-KESSEL-047): the names of what a build holds, once per
//! build, after the check and before eras.
//!
//! A field, class, enum or association of the build's client.gom is named by the name
//! kessel-decode carries for its id when that name's FNV-1a 32 is the hash its record holds, and
//! otherwise has no label. A file is named by a path the client's own data gives when the path's
//! lookup3 is a key of the build's `spice_file`: a string table's from its `spice_stb` row, a
//! conversation's dialogue table's from its FQN in each locale the build ships, a .node file's
//! from its GUID in prototypes.info, a bucket's from buckets.info, and four fixed paths. Every tag
//! a value can carry is named by [`TAGS`]. Each is a `spice_label` row; kessel-spice leaves a
//! label spice holds as it is.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use rusqlite::{Connection, Row};
use serde_json::{Map, Value, json};

use crate::{gives, lookup3, read_only, row};

/// The contents of the build's files, for `IN` against a content column; `?1` is the build. A
/// register, a string table and a conversation are each one unit, whose content is its file's.
const FILES: &str = "(SELECT content FROM spice_file WHERE build = ?1)";

/// The locales a build can ship.
const LOCALES: [&str; 3] = ["en-us", "fr-fr", "de-de"];

/// The files whose paths are fixed.
const FIXED: [&str; 4] = [
    "/resources/systemgenerated/client.gom",
    "/resources/systemgenerated/prototypes.info",
    "/resources/systemgenerated/buckets.info",
    "/resources/version.txt",
];

/// Every tag a value can carry and its name (RESEARCH 01a2413c, Every format).
const TAGS: [(u16, &str); 32] = [
    (0x00, "signed number, a map's key"),
    (0x01, "unsigned number"),
    (0x02, "signed number"),
    (0x03, "bool"),
    (0x04, "float"),
    (0x05, "enum"),
    (0x06, "string"),
    (0x07, "list"),
    (0x08, "map"),
    (0x09, "embedded object"),
    (0x0E, "number"),
    (0x0F, "object reference"),
    (0x11, "timer"),
    (0x12, "vector of three"),
    (0x14, "signed number"),
    (0x15, "signed number"),
    (0x18, "tuple"),
    (0x100, "text"),
    (0x101, "unsigned integer"),
    (0x102, "signed integer"),
    (0x103, "real"),
    (0x104, "bytes"),
    (0x200, "bool"),
    (0x201, "four bytes"),
    (0x202, "four bytes"),
    (0x203, "unsigned integer"),
    (0x204, "real"),
    (0x205, "unsigned 64-bit integer"),
    (0x206, "vector of three"),
    (0x207, "vector of four"),
    (0x208, "UTF-16 text"),
    (0x209, "bytes"),
];

/// The `spice_label` rows of `build`, read from the spice database at `spice`.
pub(crate) fn labels(
    spice: &Path,
    input: &Map<String, Value>,
) -> Result<Map<String, Value>, String> {
    let build = input
        .get("build")
        .and_then(Value::as_str)
        .ok_or("labels: no build")?;
    let conn = read_only(spice).map_err(|e| format!("labels: {}: {e}", spice.display()))?;
    let failed = |e: rusqlite::Error| format!("labels {build}: {e}");
    let names = kessel_decode::names().map_err(|e| format!("labels: {e}"))?;
    let records: Vec<(i64, String, i64)> = read(
        &conn,
        &format!("SELECT id, kind, name_hash FROM spice_gom_type WHERE gom IN {FILES}"),
        build,
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )
    .map_err(failed)?;
    let keys: HashSet<i64> = read(
        &conn,
        "SELECT key FROM spice_file WHERE build = ?1",
        build,
        |r| r.get(0),
    )
    .map_err(failed)?;
    let rows = records
        .iter()
        .filter_map(|(id, of, hash)| named(&names, *id, of, *hash))
        .chain(
            paths(&conn, build)
                .map_err(failed)?
                .iter()
                .filter_map(|path| file(&keys, path)),
        )
        .chain(tags())
        .collect();
    Ok(gives([("spice_label", Value::Array(rows))]))
}

/// What `each` gives of every row `sql` finds for `build`.
fn read<T, C: FromIterator<T>>(
    conn: &Connection,
    sql: &str,
    build: &str,
    each: impl FnMut(&Row) -> rusqlite::Result<T>,
) -> rusqlite::Result<C> {
    conn.prepare(sql)?.query_map([build], each)?.collect()
}

/// Every path the data of `build` gives, whether or not the build holds a file there.
fn paths(conn: &Connection, build: &str) -> rusqlite::Result<Vec<String>> {
    let archives: Vec<String> = read(
        conn,
        "SELECT archive FROM spice_archive WHERE build = ?1",
        build,
        |r| r.get(0),
    )?;
    let conversations: Vec<String> = read(
        conn,
        &format!("SELECT fqn FROM spice_object WHERE kind = 'cnv' AND content IN {FILES}"),
        build,
        |r| r.get(0),
    )?;
    let mut paths: Vec<String> = read(
        conn,
        &format!("SELECT locale, path FROM spice_stb WHERE content IN {FILES}"),
        build,
        |r| Ok(table(&r.get::<_, String>(0)?, &r.get::<_, String>(1)?)),
    )?;
    let nodes: Vec<String> = read(
        conn,
        &format!("SELECT guid FROM spice_prototype WHERE pinf IN {FILES}"),
        build,
        |r| r.get(0).map(node),
    )?;
    let buckets: Vec<String> = read(
        conn,
        &format!("SELECT bucket_name FROM spice_bucket_listed WHERE pbck IN {FILES}"),
        build,
        |r| r.get::<_, String>(0).map(|name| bucket(&name)),
    )?;
    let locales = shipped(&archives);
    paths.extend(conversations.iter().flat_map(|fqn| dialogue(fqn, &locales)));
    paths.extend(nodes);
    paths.extend(buckets);
    paths.extend(FIXED.map(str::to_owned));
    Ok(paths)
}

/// The locales a build of `archives` ships: those with an archive named `swtor_<locale>_*`, or
/// `swtor_test_<locale>_*` on the PTS.
fn shipped(archives: &[String]) -> Vec<&'static str> {
    LOCALES
        .into_iter()
        .filter(|locale| {
            let starts = [format!("swtor_{locale}_"), format!("swtor_test_{locale}_")];
            archives
                .iter()
                .any(|name| starts.iter().any(|start| name.starts_with(start)))
        })
        .collect()
}

/// The path of the string table `path` of `locale`, as `spice_stb` holds them.
fn table(locale: &str, path: &str) -> String {
    format!("/resources/{locale}/str/{path}.stb")
}

/// The path of the dialogue table of the conversation `fqn` in each of `locales`.
fn dialogue(fqn: &str, locales: &[&str]) -> Vec<String> {
    let path = fqn.replace('.', "/");
    locales.iter().map(|locale| table(locale, &path)).collect()
}

/// The path of the .node file of `guid`, its bits in an i64.
fn node(guid: i64) -> String {
    format!(
        "/resources/systemgenerated/prototypes/{}.node",
        guid.cast_unsigned()
    )
}

/// The path of the bucket buckets.info lists as `name`.
fn bucket(name: &str) -> String {
    format!("/resources/systemgenerated/buckets/{name}")
}

/// The label of the client.gom record `id` of the kind `of`, when the name `names` has for its id
/// is one its name hash `hash` proves.
fn named(names: &HashMap<&str, &str>, id: i64, of: &str, hash: i64) -> Option<Value> {
    let name = names.get(format!("{id:016x}").as_str())?;
    (i64::from(fnv1a32(name)) == hash).then(|| proved(id, of, name, hash, "names.json"))
}

/// The label of the file at `path`, when its lookup3 is one of `keys`, the build's.
fn file(keys: &HashSet<i64>, path: &str) -> Option<Value> {
    let key = lookup3(path).cast_signed();
    keys.contains(&key)
        .then(|| proved(key, "file", path, key, "client"))
}

/// A label of each tag.
fn tags() -> impl Iterator<Item = Value> {
    TAGS.into_iter().map(|(tag, name)| {
        row([
            ("id", json!(tag)),
            ("of", json!("tag")),
            ("name", json!(name)),
            ("status", json!("kessel")),
            ("source", json!("kessel")),
        ])
    })
}

/// The label of `id`, whose `name` its `hash` proves.
fn proved(id: i64, of: &str, name: &str, hash: i64, source: &str) -> Value {
    row([
        ("id", json!(id)),
        ("of", json!(of)),
        ("name", json!(name)),
        ("hash", json!(hash)),
        ("status", json!("named")),
        ("proved_by", json!("hash")),
        ("source", json!(source)),
    ])
}

/// The hash client.gom holds of a name: the FNV-1a 32 of its ASCII uppercased.
fn fnv1a32(name: &str) -> u32 {
    name.bytes().fold(0x811C_9DC5, |h, b| {
        (h ^ u32::from(b.to_ascii_uppercase())).wrapping_mul(0x0100_0193)
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    /// The field dockMode of live client.gom: its id, and the hash its record holds.
    const DOCK_MODE: (i64, i64) = (0xE101_EE01, 0x5DC1_2961);

    /// The label `file` gives `path` in a build that holds a file under `key`. The tests' keys are
    /// those the live install's archives file the paths under.
    fn label(path: &str, key: u64) -> Option<Value> {
        file(&HashSet::from([key.cast_signed()]), path)
    }

    /// FR-KESSEL-037, 07658f890126.
    #[test]
    fn a_field_whose_records_hash_is_its_names_is_named() {
        let (id, hash) = DOCK_MODE;
        assert_eq!(
            named(&kessel_decode::names().unwrap(), id, "field", hash),
            Some(
                json!({ "id": id, "of": "field", "name": "dockMode", "hash": hash,
                "status": "named", "proved_by": "hash", "source": "names.json" })
            )
        );
    }

    /// FR-KESSEL-037, d48b12d9662e.
    #[test]
    fn a_name_its_record_does_not_prove_and_a_record_with_no_name_give_no_label() {
        let (id, hash) = DOCK_MODE;
        let names = kessel_decode::names().unwrap();
        assert_eq!(named(&names, id, "field", hash + 1), None);
        assert_eq!(named(&names, 1, "field", hash), None);
    }

    /// FR-KESSEL-037, 0791d720b4a3 and 2512a898b1fa.
    #[test]
    fn a_string_table_is_labelled_with_its_path_and_key() {
        let key = 0x8154_956D_5430_5B3B;
        assert_eq!(
            label(&table("en-us", "abl"), key),
            Some(json!({ "id": key.cast_signed(), "of": "file",
                "name": "/resources/en-us/str/abl.stb", "hash": key.cast_signed(),
                "status": "named", "proved_by": "hash", "source": "client" }))
        );
    }

    /// FR-KESSEL-037, 250439cdf1c2.
    #[test]
    fn a_registered_guid_is_labelled_with_its_node_path() {
        let path = "/resources/systemgenerated/prototypes/16141005784235985217.node";
        let label = label(
            &node(0xE000_5F3D_F6E9_4941_u64.cast_signed()),
            0x0AA3_CFCE_7936_CC17,
        )
        .unwrap();
        assert_eq!(label["name"], path);
        assert_eq!(label["hash"], 0x0AA3_CFCE_7936_CC17_u64.cast_signed());
    }

    /// FR-KESSEL-037, 2526702fb4d6.
    #[test]
    fn a_conversation_is_labelled_as_its_dialogue_table_in_each_locale_shipped() {
        let archives = ["swtor_en-us_global_1.tor", "swtor_test_fr-fr_global_1.tor"];
        let locales = shipped(&archives.map(str::to_owned));
        let paths = dialogue("cnv.location.taris.class.trooper.ensign_vise", &locales);
        assert_eq!(
            paths,
            ["en-us", "fr-fr"].map(|locale| format!(
                "/resources/{locale}/str/cnv/location/taris/class/trooper/ensign_vise.stb"
            ))
        );
        let label = label(&paths[0], 0xE533_029D_2D3B_6F96).unwrap();
        assert_eq!(label["hash"], 0xE533_029D_2D3B_6F96_u64.cast_signed());
    }

    /// FR-KESSEL-037, 253f84e8e97e.
    #[test]
    fn a_fixed_path_and_a_listed_bucket_are_labelled_when_the_build_holds_the_file() {
        let keys = [
            0x6107_069D_B7C7_0D58,
            0x070D_FD0C_68D2_A990,
            0x8D27_E571_4002_4B13,
            0xB189_490B_5452_B28A,
        ];
        for (path, key) in FIXED.into_iter().zip(keys) {
            assert_eq!(
                label(path, key).unwrap()["hash"],
                key.cast_signed(),
                "{path}"
            );
        }
        let (path, key) = (bucket("931.bkt"), 0x0055_C925_535C_F5AE);
        assert_eq!(label(&path, key).unwrap()["hash"], key.cast_signed());
        assert_eq!(label(&path, key + 1), None);
    }

    /// FR-KESSEL-047, 9f8822a58f31.
    #[test]
    fn every_tag_is_labelled_under_its_name() {
        let named: Vec<(Value, Value)> = tags()
            .map(|label| {
                assert_eq!(label["of"], "tag");
                assert_eq!(label["status"], "kessel");
                (label["id"].clone(), label["name"].clone())
            })
            .collect();
        // The names of RESEARCH 01a2413c's table, a line per run of tags, each from its first.
        let runs = [
            (
                0x00,
                "signed number, a map's key;unsigned number;signed number;bool;float;enum",
            ),
            (0x06, "string;list;map;embedded object"),
            (0x0E, "number;object reference"),
            (0x11, "timer;vector of three"),
            (0x14, "signed number;signed number"),
            (0x18, "tuple"),
            (0x100, "text;unsigned integer;signed integer;real;bytes"),
            (
                0x200,
                "bool;four bytes;four bytes;unsigned integer;real;unsigned 64-bit integer",
            ),
            (0x206, "vector of three;vector of four;UTF-16 text;bytes"),
        ];
        let table: Vec<(Value, Value)> = runs
            .into_iter()
            .flat_map(|(first, names)| {
                (first..)
                    .zip(names.split(';'))
                    .map(|(tag, name)| (json!(tag), json!(name)))
            })
            .collect();
        assert_eq!(named, table);
    }
}
