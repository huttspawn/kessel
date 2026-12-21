//! The graph's decoders (FR-KESSEL-078, FR-KESSEL-079): each thing's `type`, and its references
//! in the fields the edge list proves, as named facts.
//!
//! A thing is a GOM object, by its FQN, or a singleton's row, by its row name (FR-KESSEL-071):
//! each entry of a map a singleton (an object whose FQN has no dot) holds at one of its own
//! fields, named by the singleton's FQN, the map's field id in 16 hexadecimal digits and the
//! entry's key, an integer as an unsigned decimal or a text as it is, joined by '#'. A thing's
//! kind is the part of its name before '#', or else its FQN's first segment.
//!
//! kessel-decode carries two files as data. `data/classes.tsv` names each class whose client.gom
//! name hash the graph toy proved (kessel-toy-rannoch `toys/graph/types/classes.tsv` at 445723e,
//! its rows with a name). `data/edges.tsv` is the edge list: the toy's proven rows
//! (`toys/graph/edges/edges.tsv` at 445723e, basis requirement, research, oracle-registry or
//! oracle-decoder), each a source kind, a target kind, a field id, the edge's name and the source
//! it cites.

use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use serde_json::{Value, json};

use crate::decode::{Held, Kind, Node, Scalar, decode};
use crate::{Decoded, Error, Fact, text_at, u64_at};

/// The classes the graph toy named, by class id: 16 lowercase hexadecimal digits, a tab, a name.
const CLASSES: &str = include_str!("../data/classes.tsv");
/// The edge list: source kind, target kind, field id, name and citation, tab-separated.
const EDGES: &str = include_str!("../data/edges.tsv");
/// Where a conversation's name starts in its PROT header.
const PROT_NAME: usize = 0x14;

/// The edge list's rows by source kind and field id: each row's target kind and name.
type Edges = HashMap<(&'static str, u64), Vec<(&'static str, &'static str)>>;

/// The edge list, read once.
fn edges() -> &'static Edges {
    static EDGE_LIST: OnceLock<Edges> = OnceLock::new();
    EDGE_LIST.get_or_init(|| {
        let mut edges = Edges::new();
        for line in EDGES.lines().skip(1) {
            let columns: Vec<&str> = line.split('\t').collect();
            if let [source, target, field, name, _] = columns[..]
                && let Ok(field) = u64::from_str_radix(field, 16)
            {
                edges
                    .entry((source, field))
                    .or_default()
                    .push((target, name));
            }
        }
        edges
    })
}

/// The class names, by class id.
fn classes() -> &'static HashMap<u64, &'static str> {
    static CLASS_NAMES: OnceLock<HashMap<u64, &'static str>> = OnceLock::new();
    CLASS_NAMES.get_or_init(|| {
        CLASSES
            .lines()
            .skip(1)
            .filter_map(|line| {
                let (id, name) = line.split_once('\t')?;
                Some((u64::from_str_radix(id, 16).ok()?, name))
            })
            .collect()
    })
}

/// Whether `name` is the name of an edge on the edge list, so a fact of that name holds
/// references.
#[must_use]
pub fn on_edge_list(name: &str) -> bool {
    static NAMES: OnceLock<HashSet<&'static str>> = OnceLock::new();
    NAMES
        .get_or_init(|| edges().values().flatten().map(|&(_, n)| n).collect())
        .contains(name)
}

/// The `type` facts of one unit of `kind` (`object`, a bucket object, or `node`, a
/// conversation), read from its bytes as `decode_stream` takes them. An object's type is the
/// class at byte 16 of its header, by its name in `data/classes.tsv`, else as 16 lowercase
/// hexadecimal digits; a conversation's is `conversation`; a singleton's row's is `row of` and the
/// singleton's FQN. Each value is a JSON string. A singleton whose stream does not decode gives
/// its own type and no row, and is named, with why, among the failed; so is a row whose key is
/// neither an integer nor a text.
///
/// # Errors
/// [`Error`] when the bytes end before the header or the name, or `kind` is neither.
pub fn types(bytes: &[u8], kind: &str) -> Result<Decoded, Error> {
    let fact = |thing: &str, value: String| Fact {
        thing: thing.to_owned(),
        name: "type".to_owned(),
        value: json!(value),
    };
    let mut decoded = Decoded::default();
    let fqn = match kind {
        "node" => {
            let (fqn, _) = text_at(bytes, PROT_NAME, "name")?;
            decoded.facts.push(fact(&fqn, "conversation".to_owned()));
            return Ok(decoded);
        }
        "object" => text_at(bytes, 42, "name")?.0,
        other => return Err(Error::Layout(format!("no unit kind {other}"))),
    };
    let class = u64_at(bytes, 16, "template id")?.cast_unsigned();
    let name = classes()
        .get(&class)
        .map_or_else(|| format!("{class:016x}"), |&name| name.to_owned());
    decoded.facts.push(fact(&fqn, name));
    if fqn.contains('.') {
        return Ok(decoded);
    }
    let root = match decode(bytes, "object") {
        Ok(root) => root,
        Err(e) => {
            decoded.failed.push((fqn, e.to_string()));
            return Ok(decoded);
        }
    };
    for (field, map) in maps(&root) {
        for entry in &map.facts {
            match entry.key.as_ref().and_then(key) {
                Some(key) => {
                    let row = format!("{fqn}#{field:016x}#{key}");
                    decoded.facts.push(fact(&row, format!("row of {fqn}")));
                }
                None => decoded.failed.push((
                    format!("{fqn}#{field:016x}"),
                    format!("a row at slot {} has no integer or text key", entry.slot),
                )),
            }
        }
    }
    Ok(decoded)
}

/// The reference facts of one unit of `kind` (`object` or `node`), read from its bytes as
/// `decode_stream` takes them, against the build's things: `guids`, each object's FQN by its
/// GUID, and `fqns`, every object's FQN.
///
/// Each field the edge list holds for the kind of the thing that holds it is found at any depth.
/// The thing that holds a field is the innermost: a singleton's row when the field sits inside
/// one, else the object. The field's references are the objects its value names, at any depth,
/// by GUID (an integer that is a build object's GUID) or by FQN (a text that is a build object's
/// FQN): list elements and map values, never map keys, and never the values of other fields
/// nested inside it. For each of the field's rows on the list, the thing gets the fact the row
/// names, whose value is an array of `{"ref": <FQN>}`, one per reference whose kind is the row's
/// target kind, in the order first found, without repeats. A field found more than once in a
/// thing, or two fields under one name, give one fact. A singleton's row is never a target.
///
/// # Errors
/// [`Error`] when the bytes end before the name, `kind` is neither, or the stream does not
/// decode.
pub fn references<S: std::hash::BuildHasher>(
    bytes: &[u8],
    kind: &str,
    guids: &HashMap<u64, String, S>,
    fqns: &HashSet<String, S>,
) -> Result<Decoded, Error> {
    let at = match kind {
        "node" => PROT_NAME,
        "object" => 42,
        other => return Err(Error::Layout(format!("no unit kind {other}"))),
    };
    let (fqn, _) = text_at(bytes, at, "name")?;
    let root = decode(bytes, kind)?;
    let mut found = Found::default();
    let resolve = |scalar: &Scalar| match (&scalar.text, scalar.int) {
        (Some(text), _) => fqns.get(text).map(String::as_str),
        (None, Some(int)) => guids.get(&int.cast_unsigned()).map(String::as_str),
        (None, None) => None,
    };
    let kind = thing_kind(&fqn);
    if fqn.contains('.') {
        found.walk(&root, &fqn, kind, &resolve);
    } else {
        // A singleton's own fields are its own; what sits inside the rows of a map it holds at
        // one of them is the row's.
        for held in &root.facts {
            found.check(held, &fqn, kind, &resolve);
            match (&held.held, held.field) {
                (Held::Child(map), Some(field)) if map.kind == Kind::Map => {
                    for entry in &map.facts {
                        if let (Some(key), Held::Child(row)) =
                            (entry.key.as_ref().and_then(key), &entry.held)
                        {
                            let thing = format!("{fqn}#{field:016x}#{key}");
                            found.walk(row, &thing, kind, &resolve);
                        }
                    }
                }
                (Held::Child(child), _) => found.walk(child, &fqn, kind, &resolve),
                (Held::Value(_), _) => {}
            }
        }
    }
    Ok(Decoded {
        facts: found.facts(),
        ..Decoded::default()
    })
}

/// Each map a singleton holds at one of its own fields, with that field.
fn maps(root: &Node) -> impl Iterator<Item = (u64, &Node)> {
    root.facts.iter().filter_map(|f| match (&f.held, f.field) {
        (Held::Child(map), Some(field)) if map.kind == Kind::Map => Some((field, map)),
        _ => None,
    })
}

/// A row's key in its row name: an integer as an unsigned decimal, a text as it is.
fn key(key: &Scalar) -> Option<String> {
    match (key.int, &key.text) {
        (Some(int), _) => Some(int.cast_unsigned().to_string()),
        (None, Some(text)) => Some(text.clone()),
        (None, None) => None,
    }
}

/// A thing's kind: the part of its name before '#', or else its FQN's first segment.
fn thing_kind(thing: &str) -> &str {
    match thing.split_once('#') {
        Some((kind, _)) => kind,
        None => thing.split('.').next().unwrap_or(thing),
    }
}

/// The references found so far, by thing and fact name, each in the order first found.
#[derive(Default)]
struct Found {
    order: Vec<(String, &'static str)>,
    refs: HashMap<(String, &'static str), Vec<String>>,
}

impl Found {
    /// Finds, in `node` and every node below it, each field the edge list holds for `kind`, the
    /// kind of `thing`, which holds them.
    fn walk<'r>(
        &mut self,
        node: &Node,
        thing: &str,
        kind: &str,
        resolve: &impl Fn(&Scalar) -> Option<&'r str>,
    ) {
        for held in &node.facts {
            self.check(held, thing, kind, resolve);
            if let Held::Child(child) = &held.held {
                self.walk(child, thing, kind, resolve);
            }
        }
    }

    /// Adds the references of `held` when its field is on the edge list for `kind`, the kind of
    /// `thing`, which holds it.
    fn check<'r>(
        &mut self,
        held: &crate::decode::Fact,
        thing: &str,
        kind: &str,
        resolve: &impl Fn(&Scalar) -> Option<&'r str>,
    ) {
        let Some(rows) = held.field.and_then(|field| edges().get(&(kind, field))) else {
            return;
        };
        let mut named = Vec::new();
        values(&held.held, &mut named);
        let named: Vec<&str> = named.into_iter().filter_map(resolve).collect();
        for &(target, name) in rows {
            let key = (thing.to_owned(), name);
            if !self.refs.contains_key(&key) {
                self.order.push(key.clone());
            }
            let refs = self.refs.entry(key).or_default();
            for fqn in named.iter().filter(|fqn| thing_kind(fqn) == target) {
                if !refs.iter().any(|r| r == fqn) {
                    refs.push((*fqn).to_owned());
                }
            }
        }
    }

    /// The facts, in the order first found.
    fn facts(mut self) -> Vec<Fact> {
        self.order
            .into_iter()
            .map(|key| {
                let refs = self.refs.remove(&key).unwrap_or_default();
                Fact {
                    thing: key.0,
                    name: key.1.to_owned(),
                    value: Value::Array(refs.into_iter().map(|r| json!({ "ref": r })).collect()),
                }
            })
            .collect()
    }
}

/// The scalars a field's value holds at any depth, in order: list elements and map values, never
/// map keys, and never the values of fields nested inside it.
fn values<'h>(held: &'h Held, out: &mut Vec<&'h Scalar>) {
    match held {
        Held::Value(scalar) => out.push(scalar),
        Held::Child(node) => {
            for fact in node.facts.iter().filter(|f| f.field.is_none()) {
                values(&fact.held, out);
            }
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    const TASK_MAP_NOTES: u64 = 0x4000_0004_bce1_f1c6;
    const ERA_MISSIONS: u64 = 0x4000_03d3_3478_7442;
    const ERAS: u64 = 0x4000_0045_9584_dda3;
    const EVENTS: u64 = 0x4000_0040_55f6_4de0;
    const UNLISTED: u64 = 0x4000_0000_0000_0001;
    const QUEST_DEFINITION: u64 = 0x4000_0000_2ade_c3d2;

    /// A GOM number: below 0xC0 the byte itself, else 0xC7 plus its length, then its big-endian
    /// bytes.
    fn number(v: u64) -> Vec<u8> {
        if v < 0xC0 {
            return vec![u8::try_from(v).unwrap()];
        }
        let digits: Vec<u8> = v
            .to_be_bytes()
            .into_iter()
            .skip_while(|&b| b == 0)
            .collect();
        let mut out = vec![0xC7 + u8::try_from(digits.len()).unwrap()];
        out.extend(digits);
        out
    }

    /// An embedded object of class 0x0D holding `fields` (id, tag, value bytes), ascending.
    fn object(fields: &[(u64, u8, Vec<u8>)]) -> Vec<u8> {
        let mut out = number(0x0D);
        out.extend(number(fields.len() as u64));
        let mut last = 0;
        for (id, tag, value) in fields {
            out.extend(number(id - last));
            out.push(*tag);
            out.extend(value);
            last = *id;
        }
        out
    }

    /// The value bytes of a list of `tag` elements, each element's value bytes given.
    fn list(tag: u8, elements: &[Vec<u8>]) -> Vec<u8> {
        let mut out = vec![tag];
        out.extend(number(elements.len() as u64));
        out.extend(number(elements.len() as u64));
        for (index, element) in elements.iter().enumerate() {
            out.extend(number(index as u64 + 1));
            out.extend(element);
        }
        out
    }

    /// The value bytes of a map of `key_tag` keys and `value_tag` values.
    fn map(key_tag: u8, value_tag: u8, entries: &[(Vec<u8>, Vec<u8>)]) -> Vec<u8> {
        let mut out = vec![key_tag, value_tag];
        out.extend(number(entries.len() as u64));
        out.extend(number(entries.len() as u64));
        for (key, value) in entries {
            out.extend(key);
            out.extend(value);
        }
        out
    }

    fn text(t: &str) -> Vec<u8> {
        let mut out = number(t.len() as u64);
        out.extend(t.as_bytes());
        out
    }

    /// A stored (0x0E) bucket object named `fqn` of header class `class` whose stream is
    /// `stream`.
    fn stored(fqn: &str, class: u64, stream: &[u8]) -> Vec<u8> {
        let start = 42 + fqn.len() + 2;
        let mut b = vec![0; 42];
        b[8] = 0x0E;
        let h10 = u16::try_from(start + 8).unwrap().to_le_bytes();
        b[10..12].copy_from_slice(&h10);
        b[16..24].copy_from_slice(&class.to_le_bytes());
        b[30..32].copy_from_slice(&h10);
        b[32..36].copy_from_slice(&u32::try_from(stream.len()).unwrap().to_le_bytes());
        b[36..38].copy_from_slice(&h10);
        b.extend_from_slice(fqn.as_bytes());
        b.extend_from_slice(&[0, 0]);
        b.extend_from_slice(stream);
        b
    }

    /// A conversation's bytes: PROT, its name after the u32 length at 16, then its region.
    fn conversation(fqn: &str, inner: &[u8]) -> Vec<u8> {
        let mut b = b"PROT".to_vec();
        b.extend([0; 12]);
        b.extend(u32::try_from(fqn.len() + 1).unwrap().to_le_bytes());
        b.extend(fqn.as_bytes());
        b.push(0);
        b.extend([0; 33]);
        b.extend(inner);
        b
    }

    fn facts(decoded: &Decoded) -> Vec<(String, String, Value)> {
        decoded
            .facts
            .iter()
            .map(|f| (f.thing.clone(), f.name.clone(), f.value.clone()))
            .collect()
    }

    fn refs(fqns: &[&str]) -> Value {
        Value::Array(fqns.iter().map(|f| json!({ "ref": f })).collect())
    }

    /// The build's things: GUIDs 1 to n naming `fqns` in order, and every FQN.
    fn things(fqns: &[&str]) -> (HashMap<u64, String>, HashSet<String>) {
        let guids = (1..).zip(fqns.iter().map(|f| (*f).to_owned())).collect();
        (guids, fqns.iter().map(|f| (*f).to_owned()).collect())
    }

    fn guid(n: u64) -> Vec<u8> {
        number(n)
    }

    #[test]
    fn the_edge_list_holds_the_toys_191_rows_over_120_fields() {
        let rows: Vec<_> = edges().values().flatten().collect();
        assert_eq!(rows.len(), 191);
        assert_eq!(
            edges().keys().map(|k| k.1).collect::<HashSet<_>>().len(),
            120
        );
        assert_eq!(
            edges()[&("qst", TASK_MAP_NOTES)],
            [("mpn", "qstTaskMapNoteList")]
        );
        // A row with no hash name is named by its meaning, cut at the first colon.
        assert!(
            edges()[&("lgcAchievementEventsPrototype", EVENTS)]
                .contains(&("ach", "lgcAchievementEventsPrototype map"))
        );
        assert!(on_edge_list("qstEraQuestOrder"));
        assert!(!on_edge_list("type"));
    }

    #[test]
    fn the_class_names_are_the_toys_154() {
        assert_eq!(classes().len(), 154);
        assert_eq!(classes()[&QUEST_DEFINITION], "qstQuestDefinition");
    }

    #[test]
    fn an_object_is_typed_by_its_header_class_named_or_in_hex() {
        let named = types(&stored("qst.a", QUEST_DEFINITION, &object(&[])), "object").unwrap();
        assert_eq!(
            facts(&named),
            [("qst.a".into(), "type".into(), json!("qstQuestDefinition"))]
        );
        let unnamed = types(&stored("abl.a", 0x4000_0000_0275_4ee0, &[]), "object").unwrap();
        assert_eq!(unnamed.facts[0].value, json!("4000000002754ee0"));
        let node = types(&conversation("cnv.a.b", &object(&[])), "node").unwrap();
        assert_eq!(
            facts(&node),
            [("cnv.a.b".into(), "type".into(), json!("conversation"))]
        );
        assert!(types(&[0; 20], "object").is_err());
        assert!(types(&stored("x.y", 1, &[]), "stb").is_err());
    }

    #[test]
    fn a_singletons_rows_are_typed_row_of_it() {
        let rows = map(
            0x01,
            0x01,
            &[(number(u64::MAX - 1), number(1)), (number(7), number(2))],
        );
        let texts = map(0x06, 0x01, &[(text("EMPIRE"), number(3))]);
        let stream = object(&[
            (ERAS, 0x08, rows),
            (ERAS + 1, 0x08, texts),
            (ERAS + 2, 0x01, number(4)),
        ]);
        let decoded = types(
            &stored("qstErasPrototype", 0x4000_0000_0000_0099, &stream),
            "object",
        )
        .unwrap();
        let row = |name: &str| {
            (
                name.to_owned(),
                "type".to_owned(),
                json!("row of qstErasPrototype"),
            )
        };
        assert_eq!(
            facts(&decoded),
            [
                (
                    "qstErasPrototype".into(),
                    "type".into(),
                    json!("4000000000000099")
                ),
                row("qstErasPrototype#400000459584dda3#18446744073709551614"),
                row("qstErasPrototype#400000459584dda3#7"),
                row("qstErasPrototype#400000459584dda4#EMPIRE"),
            ]
        );
        assert_eq!(decoded.failed, []);
    }

    #[test]
    fn a_singleton_whose_stream_does_not_decode_keeps_its_own_type() {
        let decoded = types(&stored("qstErasPrototype", 1, &[0x0D, 0x01]), "object").unwrap();
        assert_eq!(decoded.facts.len(), 1);
        assert_eq!(decoded.failed.len(), 1);
    }

    #[test]
    fn a_listed_field_at_any_depth_gives_its_references_of_the_target_kind() {
        let (guids, fqns) = things(&[
            "mpn.one",
            "mpn.two",
            "cdx.c",
            "mpn.key",
            "mpn.value",
            "mpn.nested",
            "mpn.text",
        ]);
        let nested = object(&[(UNLISTED, 0x01, guid(6))]);
        let first = object(&[(
            TASK_MAP_NOTES,
            0x07,
            list(0x01, &[guid(1), guid(3), guid(2), guid(1), guid(99)]),
        )]);
        let second = object(&[
            (UNLISTED + 1, 0x07, list(0x09, &[nested])),
            (TASK_MAP_NOTES, 0x08, map(0x01, 0x01, &[(guid(4), guid(5))])),
        ]);
        let third = object(&[(
            TASK_MAP_NOTES,
            0x07,
            list(
                0x06,
                &[text("mpn.text"), text("mpn.not_in_build"), text("mpn.one")],
            ),
        )]);
        let tasks = list(0x09, &[first, second, third]);
        let stream = object(&[(UNLISTED, 0x07, tasks)]);
        let decoded = references(&stored("qst.a", 0, &stream), "object", &guids, &fqns).unwrap();
        assert_eq!(
            facts(&decoded),
            [(
                "qst.a".into(),
                "qstTaskMapNoteList".into(),
                refs(&["mpn.one", "mpn.two", "mpn.value", "mpn.text"])
            )]
        );
    }

    #[test]
    fn the_values_of_a_field_nested_in_a_listed_field_are_not_its_references() {
        let (guids, fqns) = things(&["mpn.inner"]);
        let inner = object(&[(UNLISTED, 0x01, guid(1))]);
        let stream = object(&[(TASK_MAP_NOTES, 0x07, list(0x09, &[inner]))]);
        let decoded = references(&stored("qst.a", 0, &stream), "object", &guids, &fqns).unwrap();
        assert_eq!(
            facts(&decoded),
            [("qst.a".into(), "qstTaskMapNoteList".into(), json!([]))]
        );
    }

    #[test]
    fn a_field_not_listed_for_the_things_kind_gives_no_fact() {
        let (guids, fqns) = things(&["mpn.one"]);
        let stream = object(&[(UNLISTED, 0x01, guid(1)), (TASK_MAP_NOTES, 0x01, guid(1))]);
        let decoded = references(&stored("abl.a", 0, &stream), "object", &guids, &fqns).unwrap();
        assert_eq!(decoded.facts, []);
    }

    #[test]
    fn a_field_in_a_singletons_row_is_the_rows_and_a_field_of_its_own_is_its() {
        let (guids, fqns) = things(&["qst.one", "qst.two", "ach.one"]);
        let spec = object(&[(
            ERA_MISSIONS,
            0x07,
            list(0x07, &[list(0x01, &[guid(2), guid(1)])]),
        )]);
        let eras = object(&[(ERAS, 0x08, map(0x01, 0x09, &[(number(7), spec)]))]);
        let decoded = references(
            &stored("qstErasPrototype", 0, &eras),
            "object",
            &guids,
            &fqns,
        )
        .unwrap();
        assert_eq!(
            facts(&decoded),
            [
                ("qstErasPrototype".into(), "qstErasMap".into(), json!([])),
                (
                    "qstErasPrototype#400000459584dda3#7".into(),
                    "qstEraQuestOrder".into(),
                    refs(&["qst.two", "qst.one"])
                ),
            ]
        );
        let events = object(&[(
            EVENTS,
            0x08,
            map(0x01, 0x07, &[(number(5), list(0x01, &[guid(3)]))]),
        )]);
        let decoded = references(
            &stored("lgcAchievementEventsPrototype", 0, &events),
            "object",
            &guids,
            &fqns,
        )
        .unwrap();
        assert_eq!(
            facts(&decoded),
            [(
                "lgcAchievementEventsPrototype".into(),
                "lgcAchievementEventsPrototype map".into(),
                refs(&["ach.one"])
            )]
        );
    }

    #[test]
    fn a_conversations_fields_are_read_from_its_inner_object() {
        let (guids, fqns) = things(&["npc.one"]);
        let inner = object(&[(0x4000_0002_080c_e2d2, 0x06, text("npc.one"))]);
        let decoded = references(&conversation("cnv.a", &inner), "node", &guids, &fqns).unwrap();
        assert_eq!(
            facts(&decoded),
            [("cnv.a".into(), "hydFQN".into(), refs(&["npc.one"]))]
        );
    }
}
