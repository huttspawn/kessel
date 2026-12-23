//! Kessel's processors: the steps spice's flows run on rannoch, each its flow's one step.
//!
//! A [`Processor`] is built with the name it is registered under, and its up does one event's
//! work, sending every row the event yields to kessel-spice, which writes them in one transaction:
//! - `build` writes the build event's rows, its `spice_build` row and its `spice_archive` rows.
//! - `read` is the read step of a read event, which names one archive entry of a kind kessel
//!   reads. It reads the entry from its archive, which it keeps open for the load with its file
//!   table indexed by key, and hashes it. When spice already holds a file of that sha256, it
//!   writes the build's `spice_file` row and nothing more. Otherwise it cuts the file into its
//!   units (a bucket into its objects, any other file into one unit), writes the bytes of each
//!   unit spice lacks to the byte store, decodes each such unit with its kind's kessel-decode
//!   readers, and writes the file's `spice_file` and `spice_unit_in` rows, the new units and
//!   their trees together. A unit whose reader fails is kept with no tree and a failed
//!   `spice_decode` row naming that reader, and the file's other units are kept with it.
//! - `check` reads spice through a read-only connection of its own and sends the build's
//!   `spice_check` rows.
//!
//! After the check, four steps take a build (`{"build": <spice build key>}`):
//! - `eras` decodes the build's era specs into `spice_named_fact` rows, with its `spice_check`
//!   record of the fields it left and the specs it could not decode.
//! - `graph` decodes every thing's `type` and its references in the fields the edge list proves
//!   into `spice_named_fact` rows, with its `spice_check` record of the objects it could not
//!   decode.
//! - `ryll` compares the build's decoded facts with those of the line's build before it and sends
//!   what changed as `ryll_change` rows, and the nodes and edges the build adds or no longer holds
//!   as `ryll_node` and `ryll_edge` rows.
//! - `views` writes the line's views file from the latest build's decoded facts, through a
//!   connection of its own to that file, and gives what it wrote as its output.
//!
//! A processor's down takes back nothing: an up writes all or nothing, and the same up again
//! writes the same rows, which kessel-spice ignores, or for `views` the same file. Every
//! processor's output is null but that of `views`.

mod check;
mod eras;
mod graph;
mod lookup3;
mod ryll;
mod views;

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use kessel_decode::Archive;
use kessel_spice::{ByteStore, Spice};
use rusqlite::{Connection, OpenFlags, OptionalExtension as _};
use serde_json::{Map, Value, json};
use sha2::{Digest as _, Sha256};
use uuid::Uuid;

pub use lookup3::lookup3;

/// What a processor does with its event.
#[derive(Debug)]
enum Run {
    /// Writes the build event's rows.
    Build,
    /// Reads, cuts, decodes and keeps one archive entry.
    Read(Box<Read>),
    /// Sends the build's `spice_check` rows.
    Check,
    /// Sends the build's era specs' decoded facts and their record.
    Eras,
    /// Sends the build's things' types and references as decoded facts, and their record.
    Graph,
    /// Sends what changed in the build's decoded facts since the line's build before it.
    Ryll,
    /// Writes the line's views file and gives what it wrote.
    Views,
}

/// What the read step keeps for the load: the archives it has opened, the byte store and its
/// read-only connection to spice.
#[derive(Debug)]
struct Read {
    assets: PathBuf,
    store: ByteStore,
    archives: Mutex<HashMap<String, Arc<Mutex<Indexed>>>>,
    reads: Mutex<Option<Connection>>,
}

/// An open archive and the place of each of its entries in its file table, by key.
#[derive(Debug)]
struct Indexed {
    archive: Archive,
    by_key: HashMap<u64, usize>,
}

/// A kessel-proc processor: the one step of the build event's, a read event's, the check
/// event's, or a build step's flow after the check.
#[derive(Debug)]
pub struct Processor {
    name: String,
    run: Run,
    store: ByteStore,
    spice: Arc<Spice>,
    path: PathBuf,
    views: PathBuf,
}

impl Processor {
    /// The processor registered under `name`: `read` reads the archives in `assets` and keeps
    /// units' bytes in `store`, from which `eras` and `graph` read them; each sends its rows to `spice`;
    /// every one but `build` reads the spice database at `path`; `views` writes each line's views
    /// file in `views`. `None` when kessel-proc has no processor of that name.
    #[must_use]
    pub fn new(
        name: &str,
        assets: &Path,
        store: &ByteStore,
        spice: &Arc<Spice>,
        path: &Path,
        views: &Path,
    ) -> Option<Self> {
        let run = match name {
            "build" => Run::Build,
            "read" => Run::Read(Box::new(Read {
                assets: assets.to_owned(),
                store: store.clone(),
                archives: Mutex::default(),
                reads: Mutex::default(),
            })),
            "check" => Run::Check,
            "eras" => Run::Eras,
            "graph" => Run::Graph,
            "ryll" => Run::Ryll,
            "views" => Run::Views,
            _ => return None,
        };
        Some(Self {
            name: name.to_owned(),
            run,
            store: store.clone(),
            spice: Arc::clone(spice),
            path: path.to_owned(),
            views: views.to_owned(),
        })
    }

    /// Every row the event `input`, run by the step `step`, yields, by table: a row or a list of
    /// rows each.
    fn rows(&self, input: &Map<String, Value>, step: Uuid) -> Result<Map<String, Value>, String> {
        match &self.run {
            Run::Build => ["spice_build", "spice_archive"]
                .into_iter()
                .map(|table| {
                    let rows = input.get(table).cloned();
                    Ok((table.to_owned(), rows.ok_or(format!("build: no {table}"))?))
                })
                .collect(),
            Run::Read(read) => read.rows(&self.path, input),
            Run::Check => check::check(&self.path, input),
            Run::Eras => eras::eras(&self.store, &self.path, input),
            Run::Graph => graph::graph(&self.store, &self.path, input),
            Run::Ryll => ryll::ryll(&self.path, input, step),
            Run::Views => Ok(Map::new()),
        }
    }
}

impl rannoch_processor::Processor for Processor {
    type Input = Map<String, Value>;
    type Output = Value;

    fn up(&self, input: Map<String, Value>, step: Uuid) -> Result<Value, String> {
        if let Run::Views = self.run {
            return views::views(&self.path, &self.views, &input);
        }
        let rows = self.rows(&input, step)?;
        self.spice
            .write(&rows)
            .map_err(|e| format!("{}: {e}", self.name))?;
        Ok(Value::Null)
    }

    fn down(&self, _: Map<String, Value>, _: Uuid) -> Result<(), String> {
        Ok(())
    }
}

/// A read-only connection to the spice database at `path`.
fn read_only(path: &Path) -> rusqlite::Result<Connection> {
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    Connection::open_with_flags(path, flags)
}

impl Read {
    /// The rows of the read event `input`: `{build, archive, key, crc32, kind}`, with `path` for
    /// a string table.
    fn rows(&self, spice: &Path, input: &Map<String, Value>) -> Result<Map<String, Value>, String> {
        let text = |field: &str| {
            input
                .get(field)
                .and_then(Value::as_str)
                .ok_or_else(|| format!("read: no {field}"))
        };
        let (build, archive, kind) = (text("build")?, text("archive")?, text("kind")?);
        let key = input
            .get("key")
            .and_then(Value::as_i64)
            .ok_or("read: no key")?;
        let (entry, bytes) = self.entry(archive, key.cast_unsigned())?;
        let file = sha256(&bytes);
        let mut rows = Rows::default();
        rows.push(
            "spice_file",
            json!({ "build": build, "archive": archive, "key": key, "crc32": entry.crc32,
                "compression": entry.compression, "packed_size": entry.packed_size,
                "size": entry.size, "content": file }),
        );
        let failed = |why: &dyn std::fmt::Display| format!("read {archive} {key:016x}: {why}");
        let held =
            |sql: &str, content: &str| self.held(spice, sql, content).map_err(|e| failed(&e));
        if held(HOLDS_FILE, &file)? {
            return Ok(rows.0);
        }
        let units = if kind == "object" {
            kessel_decode::objects(&bytes).map_err(|e| failed(&e))?
        } else {
            std::iter::once(0..bytes.len()).collect()
        };
        let mut seen = HashSet::new();
        for range in units {
            let unit = &bytes[range.clone()];
            let content = sha256(unit);
            rows.push(
                "spice_unit_in",
                json!({ "file": file, "position": range.start, "unit": content }),
            );
            if !seen.insert(content.clone()) || held(HOLDS_UNIT, &content)? {
                continue;
            }
            self.store.put(unit).map_err(|e| failed(&e))?;
            let path = input.get("path").cloned().unwrap_or_default();
            rows.extend(decode(kind, unit, &content, path, &self.store)?);
        }
        Ok(rows.0)
    }

    /// Whether the query `sql` finds a row for `content` in the spice database at `spice`, read
    /// through the step's read-only connection, opened on its first read.
    fn held(&self, spice: &Path, sql: &str, content: &str) -> rusqlite::Result<bool> {
        let mut reads = self.reads.lock().unwrap_or_else(PoisonError::into_inner);
        let reads = match &mut *reads {
            Some(reads) => reads,
            empty => empty.insert(read_only(spice)?),
        };
        let found = reads
            .prepare_cached(sql)?
            .query_row([content], |_| Ok(()))
            .optional()?;
        Ok(found.is_some())
    }

    /// The entry filed under `key` in the archive named `archive`, and its bytes decompressed.
    fn entry(&self, archive: &str, key: u64) -> Result<(kessel_decode::Entry, Vec<u8>), String> {
        let failed = |why: &dyn std::fmt::Display| format!("read {archive} {key:016x}: {why}");
        let open = {
            let mut archives = self.archives.lock().unwrap_or_else(PoisonError::into_inner);
            if let Some(open) = archives.get(archive) {
                Arc::clone(open)
            } else {
                let opened = Archive::open(&self.assets.join(archive)).map_err(|e| failed(&e))?;
                let by_key = (opened.entries.iter().enumerate())
                    .map(|(i, e)| (e.key, i))
                    .collect();
                let open = Arc::new(Mutex::new(Indexed {
                    archive: opened,
                    by_key,
                }));
                archives.insert(archive.to_owned(), Arc::clone(&open));
                open
            }
        };
        let mut open = open.lock().unwrap_or_else(PoisonError::into_inner);
        let at = *open.by_key.get(&key).ok_or_else(|| failed(&"no entry"))?;
        let entry = open.archive.entries[at].clone();
        let bytes = open.archive.read(&entry).map_err(|e| failed(&e))?;
        Ok((entry, bytes))
    }
}

/// Whether spice holds a file of content `?1`: its units are placed.
const HOLDS_FILE: &str = "SELECT 1 FROM spice_unit_in WHERE file = ?1 LIMIT 1";
/// Whether spice holds the unit `?1`.
const HOLDS_UNIT: &str = "SELECT 1 FROM spice_unit WHERE content = ?1";

/// The rows of one unit of `kind` whose bytes are `unit` and whose sha256 is `content`: its
/// kind's readers' rows, and its `spice_unit` row with its size and its tree. An object (a bucket
/// object, singletons included) is read by `read_header` and a conversation by `read_prot`, then
/// each by `decode_stream`, whose tree their `spice_object` row is stored with; a string table by
/// `read_stb`, given its `path`; client.gom, prototypes.info and buckets.info by
/// `read_client_gom`, `read_pinf` and `read_pbck`, and scriptdef.list by `read_sdef`, which give
/// rows and no tree; version.txt by `read_version`, whose values the producer sends, so only its
/// unit's row is written. Each of these registers' readers that reads its unit has an ok
/// `spice_decode` row with the number of rows it gave. An area, a room, an XML file and a script are
/// read by `read_area`, `read_room`, `read_xml` and `read_scpt` into a tree with its slots' labels,
/// a room's blobs going into `store`. A unit whose reader fails has no tree and a failed
/// `spice_decode` row naming that reader.
fn decode(
    kind: &str,
    unit: &[u8],
    content: &str,
    path: Value,
    store: &ByteStore,
) -> Result<Rows, String> {
    type Reader =
        fn(&[u8], &Map<String, Value>) -> Result<Map<String, Value>, kessel_decode::Error>;
    type TreeReader = fn(&[u8]) -> Result<kessel_decode::Tree, kessel_decode::Error>;
    let unit_row =
        |tree: Value| json!({ "content": content, "kind": kind, "size": unit.len(), "tree": tree });
    let tree_reader: Option<(&str, TreeReader)> = match kind {
        "area" => Some(("read_area", kessel_decode::read_area)),
        "room" => Some(("read_room", kessel_decode::read_room)),
        "xml" => Some(("read_xml", kessel_decode::read_xml)),
        "scpt" => Some(("read_scpt", kessel_decode::read_scpt)),
        _ => None,
    };
    if let Some((name, reader)) = tree_reader {
        let read = reader(unit);
        for (_, blob) in read.iter().flat_map(kessel_decode::Tree::blobs) {
            store
                .put(blob)
                .map_err(|e| format!("{name} {content}: {e}"))?;
        }
        let mut given = kessel_decode::gives_tree(name, &json!(content), read);
        let tree = given.remove("tree").unwrap_or_default();
        let mut rows = Rows::from(given);
        rows.push("spice_unit", unit_row(tree));
        return Ok(rows);
    }
    let (name, reader, object): (&str, Reader, bool) = match kind {
        "object" => ("read_header", kessel_decode::read_header, true),
        "node" => ("read_prot", kessel_decode::read_prot, true),
        "stb" => ("read_stb", kessel_decode::read_stb, false),
        "client_gom" => ("read_client_gom", kessel_decode::read_client_gom, false),
        "prototypes_info" => ("read_pinf", kessel_decode::read_pinf, false),
        "buckets_info" => ("read_pbck", kessel_decode::read_pbck, false),
        "version_txt" => ("read_version", kessel_decode::read_version, false),
        "sdef" => ("read_sdef", kessel_decode::read_sdef, false),
        _ => return Err(format!("read: kessel reads no kind {kind}")),
    };
    let input = Map::from_iter([
        ("content".to_owned(), json!(content)),
        ("kind".to_owned(), json!(kind)),
        ("path".to_owned(), path),
    ]);
    let mut rows = Rows::default();
    let mut tree = Value::Null;
    match reader(unit, &input) {
        Ok(mut read) => {
            if object {
                let mut decoded = kessel_decode::decode_stream(unit, &input)
                    .map_err(|e| format!("decode_stream {content}: {e}"))?;
                tree = decoded.remove("tree").unwrap_or_default();
                if let Some(o) = read.get_mut("spice_object").and_then(Value::as_object_mut) {
                    o.insert("tree".to_owned(), tree.clone());
                }
                rows.extend(Rows::from(decoded));
            } else {
                // version.txt's reader gives its values as fields, and no row.
                read.retain(|_, given| given.is_object() || given.is_array());
                let given = |rows: &Value| rows.as_array().map_or(1, Vec::len);
                rows.push(
                    "spice_decode",
                    json!({ "content": content, "decoder": name, "status": "ok",
                        "values_read": read.values().map(given).sum::<usize>() }),
                );
            }
            rows.extend(Rows::from(read));
        }
        Err(e) => {
            rows.push(
                "spice_decode",
                json!({ "content": content, "decoder": name, "status": "failed",
                    "error": e.to_string(), "values_read": 0 }),
            );
        }
    }
    rows.push("spice_unit", unit_row(tree));
    Ok(rows)
}

/// Rows by table, each table's rows as a list, as kessel-spice writes them.
#[derive(Debug, Default)]
struct Rows(Map<String, Value>);

impl Rows {
    /// Adds `row` to `table`'s rows.
    fn push(&mut self, table: &str, row: Value) {
        if let Value::Array(rows) = self.0.entry(table).or_insert_with(|| json!([])) {
            rows.push(row);
        }
    }

    /// Adds every row of `more`.
    fn extend(&mut self, more: Self) {
        for (table, rows) in more.0 {
            match rows {
                Value::Array(rows) => rows.into_iter().for_each(|row| self.push(&table, row)),
                row => self.push(&table, row),
            }
        }
    }
}

impl From<Map<String, Value>> for Rows {
    /// A reader's output, a row or a list of rows per table.
    fn from(read: Map<String, Value>) -> Self {
        let mut rows = Self::default();
        rows.extend(Self(read));
        rows
    }
}

/// The lowercase hex sha256 of `bytes`, as spice keys content.
fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .fold(String::with_capacity(64), |mut hex, b| {
            let _ = write!(hex, "{b:02x}");
            hex
        })
}

/// A row: its columns and their values.
fn row<const N: usize>(columns: [(&str, Value); N]) -> Value {
    Value::Object(
        columns
            .into_iter()
            .map(|(c, v)| (c.to_owned(), v))
            .collect(),
    )
}

/// The output fields `fields` as a processor gives them.
fn gives<const N: usize>(fields: [(&str, Value); N]) -> Map<String, Value> {
    fields.into_iter().map(|(f, v)| (f.to_owned(), v)).collect()
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    /// FR-KESSEL-032, fd4f5219f4b6.
    #[test]
    fn a_failed_decode_names_no_tree() {
        // A stored object, dec.synthetic, of class 1 holding one field of tag 0x0A, which the
        // grammar does not have: its header, its name and one 00, then the stream.
        let stream = [1, 1, 5, 0x0A, 1];
        let name = b"dec.synthetic\0\0";
        let start = u16::try_from(42 + name.len() + 8).unwrap().to_le_bytes();
        let mut unit = vec![0; 42];
        unit[8] = 0x0E;
        for at in [10, 30, 36] {
            unit[at..at + 2].copy_from_slice(&start);
        }
        unit[32] = u8::try_from(stream.len()).unwrap();
        unit.extend(name);
        unit.extend(stream);
        let rows = decode("object", &unit, "c", Value::Null, &ByteStore::new(""))
            .unwrap()
            .0;
        assert_eq!(rows["spice_decode"][0]["status"], "failed");
        for table in ["spice_unit", "spice_object"] {
            assert_eq!(rows[table][0]["content"], "c", "{table}");
            assert_eq!(rows[table][0]["tree"], Value::Null, "{table}");
        }
    }

    /// The rows of the unit `bytes` of `kind`, whose content is its sha256.
    fn decoded(kind: &str, bytes: &[u8], path: Value, store: &ByteStore) -> Rows {
        decode(kind, bytes, &sha256(bytes), path, store).unwrap()
    }

    const AREA: &[u8] = include_bytes!("../tests/fixtures/area.dat");
    /// Two rooms of that area; the second holds a terrain blob.
    const ROOM: &[u8] = include_bytes!("../tests/fixtures/cine_soundstage_hyperspace.dat");
    const TERRAIN: &[u8] = include_bytes!("../tests/fixtures/terrain_jigunna_buffer.dat");

    /// FR-KESSEL-047, rules c16e90510219 and c17be6da59cf.
    #[test]
    fn the_slot_labels_a_reader_gives_are_stored_once() {
        // Spice migrated in memory, written through one connection and read through another.
        let at = "file:kessel-proc-labels?mode=memory&cache=shared";
        let migrations = migratr::load_dir(Path::new(kessel_spice::MIGRATIONS_DIR)).unwrap();
        let mut spice = migratr::RusqliteExecutor::new(Connection::open(at).unwrap());
        migratr::up(&mut spice, &migrations, None).unwrap();
        let writes = Spice::new(Connection::open(at).unwrap());
        let labels = || -> Vec<Value> {
            let mut rows = (spice.connection())
                .prepare("SELECT id, of, name, status FROM spice_label ORDER BY rowid")
                .unwrap();
            rows.query_map([], |r| {
                Ok(
                    json!({ "id": r.get::<_, i64>(0)?, "of": r.get::<_, String>(1)?,
                    "name": r.get::<_, String>(2)?, "status": r.get::<_, String>(3)? }),
                )
            })
            .unwrap()
            .map(Result::unwrap)
            .collect()
        };
        let dir = std::env::temp_dir().join(format!("kessel-proc-labels-{}", std::process::id()));
        let store = ByteStore::new(&dir);

        let area = decoded("area", AREA, Value::Null, &store).0;
        let room = decoded("room", ROOM, Value::Null, &store).0;
        writes.write(&area).unwrap();
        writes.write(&room).unwrap();
        let given = |rows: &Map<String, Value>| rows["spice_label"].as_array().unwrap().clone();
        let first = [given(&area), given(&room)].concat();
        assert_ne!(first, [] as [Value; 0]);
        assert_eq!(labels(), first);

        let terrain = decoded("room", TERRAIN, Value::Null, &store).0;
        assert!(given(&terrain).iter().any(|label| first.contains(label)));
        writes.write(&terrain).unwrap();
        let mut both = first.clone();
        both.extend(given(&terrain).into_iter().filter(|l| !first.contains(l)));
        assert_eq!(labels(), both);

        // The room's blobs are in the byte store.
        let tree = kessel_decode::read_room(TERRAIN).unwrap();
        assert_ne!(tree.blobs(), []);
        for (hash, blob) in tree.blobs() {
            assert_eq!(&store.get(hash).unwrap(), blob);
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// FR-KESSEL-050, rule 8e6828ca390b.
    #[test]
    fn a_register_read_is_an_ok_decode_run_of_the_rows_it_gave() {
        let registers: [(&str, &[u8], &str, usize); 6] = [
            (
                "stb",
                include_bytes!("../tests/fixtures/mount.stb"),
                "read_stb",
                6,
            ),
            (
                "client_gom",
                include_bytes!("../tests/fixtures/client.gom"),
                "read_client_gom",
                15,
            ),
            (
                "prototypes_info",
                include_bytes!("../tests/fixtures/prototypes.info"),
                "read_pinf",
                9,
            ),
            (
                "buckets_info",
                include_bytes!("../tests/fixtures/buckets.info"),
                "read_pbck",
                997,
            ),
            (
                "version_txt",
                include_bytes!("../tests/fixtures/version.txt"),
                "read_version",
                0,
            ),
            (
                "sdef",
                include_bytes!("../tests/fixtures/scriptdef.list"),
                "read_sdef",
                2_392,
            ),
        ];
        for (kind, bytes, reader, given) in registers {
            let path = json!("/resources/en-us/str/abl/player/mount.stb");
            let rows = decoded(kind, bytes, path, &ByteStore::new("")).0;
            let run = json!([{ "content": sha256(bytes), "decoder": reader, "status": "ok",
                "values_read": given }]);
            assert_eq!(rows["spice_decode"], run, "{kind}");
            assert_eq!(rows["spice_unit"][0]["tree"], Value::Null, "{kind}");
        }
    }
}
