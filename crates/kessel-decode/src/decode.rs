//! `decode_stream`: a GOM field stream decoded into one tree of nodes, facts and values, each keyed
//! by the sha256 of its canonical bytes (FR-KESSEL-032, form 01a2413c rev 13).
//!
//! An object (singletons included) decodes from its header's stream start, hdr[36] - hdr[10] of
//! its decompressed payload; a conversation (.node) from the object at byte 33 of the region after
//! its PROT header. Either way one embedded object is read, and it must end at the last byte.
//!
//! A unit outside the GOM decodes to a [`Tree`] of the same nodes, facts and values, its slots
//! named by [`Slots`] (FR-KESSEL-045, FR-KESSEL-047); [`gives_tree`] gives its rows.

use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;

use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};

use crate::object::{region, stream};
use crate::{Error, gives, number, row, take};

/// Where a conversation's inner object starts in its region.
const INNER: usize = 33;
/// A 0x11 timer's marker that two tick counts follow.
const TICKS: i64 = 0xDEAD_BEEF;
/// The shape tags a value takes when its format writes no type number (FR-KESSEL-047): text, an
/// unsigned number, a signed one, a real. A timer's numbers take them too, having no wire tag.
pub(crate) const TEXT: u16 = 0x100;
pub(crate) const UNSIGNED: u16 = 0x101;
pub(crate) const SIGNED: u16 = 0x102;
pub(crate) const REAL: u16 = 0x103;

/// A container's kind, and its code in the canonical bytes and in `spice_node`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    Object = 1,
    List = 2,
    Map = 3,
    Tuple = 4,
    Timer = 5,
    /// Rev 7's element, record and chunk, coded 6, 7 and 8 as the form lists them.
    Element = 6,
    Record = 7,
    Chunk = 8,
}

/// A scalar: its tag and the columns of `spice_value` it fills.
#[derive(Debug, Clone, Default)]
pub(crate) struct Scalar {
    pub(crate) tag: u16,
    pub(crate) int: Option<i64>,
    pub(crate) real: Option<f64>,
    pub(crate) text: Option<String>,
    pub(crate) xyz: Option<[f64; 3]>,
    pub(crate) w: Option<f64>,
}

impl Scalar {
    pub(crate) fn int(tag: u16, int: i64) -> Self {
        Self {
            tag,
            int: Some(int),
            ..Self::default()
        }
    }

    pub(crate) fn text(tag: u16, text: String) -> Self {
        Self {
            tag,
            text: Some(text),
            ..Self::default()
        }
    }

    /// A real, tag 0x103.
    pub(crate) fn real(real: f64) -> Self {
        Self {
            tag: REAL,
            real: Some(real),
            ..Self::default()
        }
    }

    /// The sha256 of its tag as u16 LE, then by column: int as i64 LE, real as f64 LE, text as
    /// its u32 LE byte length then its UTF-8, and x, y, z and w as f64 LE each.
    fn hash(&self) -> [u8; 32] {
        let mut h = Sha256::new();
        h.update(self.tag.to_le_bytes());
        if let Some(int) = self.int {
            h.update(int.to_le_bytes());
        }
        if let Some(real) = self.real {
            h.update(real.to_le_bytes());
        }
        if let Some(text) = &self.text {
            // A string's length came from a GOM number of at most u32 range in any real stream;
            // a longer one saturates rather than wraps.
            h.update(u32::try_from(text.len()).unwrap_or(u32::MAX).to_le_bytes());
            h.update(text.as_bytes());
        }
        for v in self.xyz.iter().flatten().chain(&self.w) {
            h.update(v.to_le_bytes());
        }
        h.finalize().into()
    }
}

/// What a slot holds: a scalar, or a container.
#[derive(Debug)]
pub(crate) enum Held {
    Value(Scalar),
    Child(Node),
}

impl Held {
    /// An unsigned number of a format with no type numbers, tagged 0x101.
    pub(crate) fn unsigned(v: u32) -> Self {
        Self::Value(Scalar::int(UNSIGNED, i64::from(v)))
    }
}

#[derive(Debug)]
pub(crate) struct Fact {
    pub(crate) slot: u64,
    pub(crate) field: Option<u64>,
    pub(crate) key: Option<Scalar>,
    pub(crate) held: Held,
}

#[derive(Debug)]
pub(crate) struct Node {
    pub(crate) kind: Kind,
    pub(crate) class_id: Option<u64>,
    pub(crate) facts: Vec<Fact>,
}

impl Node {
    fn new(kind: Kind, class_id: Option<u64>, count: u64) -> Self {
        let facts = Vec::with_capacity(usize::try_from(count.min(1 << 12)).unwrap_or(0));
        Self {
            kind,
            class_id,
            facts,
        }
    }

    /// Its canonical bytes: kind code, class id as u64 LE (0 when none), fact count as u32 LE,
    /// then each fact in slot order: slot and field as u64 LE (field 0 when none), the key's
    /// 32-byte hash (zeros when none), then 0x00 and the value's hash or 0x01 and the child's bytes.
    fn bytes(&self, out: &mut Vec<u8>) {
        out.push(self.kind as u8);
        out.extend_from_slice(&self.class_id.unwrap_or(0).to_le_bytes());
        let count = u32::try_from(self.facts.len()).unwrap_or(u32::MAX);
        out.extend_from_slice(&count.to_le_bytes());
        let mut facts: Vec<&Fact> = self.facts.iter().collect();
        facts.sort_by_key(|f| f.slot);
        for fact in facts {
            out.extend_from_slice(&fact.slot.to_le_bytes());
            out.extend_from_slice(&fact.field.unwrap_or(0).to_le_bytes());
            out.extend_from_slice(&fact.key.as_ref().map_or([0; 32], Scalar::hash));
            match &fact.held {
                Held::Value(v) => {
                    out.push(0);
                    out.extend_from_slice(&v.hash());
                }
                Held::Child(child) => {
                    out.push(1);
                    child.bytes(out);
                }
            }
        }
    }

    /// Adds a fact of `field` in the next slot, counting from 0.
    pub(crate) fn push(&mut self, field: u64, held: Held) {
        let slot = self.facts.len() as u64;
        self.facts.push(Fact {
            slot,
            field: Some(field),
            key: None,
            held,
        });
    }

    /// Adds a fact with no field in the next slot, counting from 0.
    pub(crate) fn push_unnamed(&mut self, held: Held) {
        let slot = self.facts.len() as u64;
        self.facts.push(Fact {
            slot,
            field: None,
            key: None,
            held,
        });
    }

    /// Its scalars and its children's in pre-order, each with its field (0 when none).
    #[cfg(test)]
    pub(crate) fn values(&self) -> Vec<(u64, &Scalar)> {
        self.facts
            .iter()
            .flat_map(|f| match &f.held {
                Held::Value(v) => vec![(f.field.unwrap_or(0), v)],
                Held::Child(child) => child.values(),
            })
            .collect()
    }

    /// The sha256 of its canonical bytes: the key of the tree it is the root of.
    fn tree(&self) -> [u8; 32] {
        let mut bytes = Vec::new();
        self.bytes(&mut bytes);
        Sha256::digest(&bytes).into()
    }

    fn fact_count(&self) -> usize {
        self.facts
            .iter()
            .map(|f| match &f.held {
                Held::Child(child) => 1 + child.fact_count(),
                Held::Value(_) => 1,
            })
            .sum()
    }
}

/// A cursor over a field stream.
struct Stream<'b> {
    b: &'b [u8],
    at: usize,
}

impl Stream<'_> {
    fn byte(&mut self, what: &'static str) -> Result<u8, Error> {
        let b = take(self.b, self.at, 1, what)?[0];
        self.at += 1;
        Ok(b)
    }

    fn bytes(&mut self, n: usize, what: &'static str) -> Result<&[u8], Error> {
        let s = take(self.b, self.at, n, what)?;
        self.at += n;
        Ok(s)
    }

    /// An unsigned GOM number (0xD0 reads the next byte; 0xD2 is skipped).
    fn unsigned(&mut self, what: &'static str) -> Result<u64, Error> {
        let (n, next) = number(self.b, self.at, what)?;
        self.at = next;
        Ok(n.cast_unsigned())
    }

    /// A signed GOM number: 0xC0-0xC7 are negative, 0xD0 means 0, and 0xD2 is a length byte
    /// followed by that many ASCII digits.
    fn signed(&mut self, what: &'static str) -> Result<i64, Error> {
        let first = self.byte(what)?;
        let len = match first {
            0..0xC0 => return Ok(i64::from(first)),
            0xC0..=0xC7 => first - 0xBF,
            0xC8..=0xCF => first - 0xC7,
            0xD0 => return Ok(0),
            0xD2 => {
                let len = usize::from(self.byte(what)?);
                let digits = self.bytes(len, what)?;
                return std::str::from_utf8(digits)
                    .ok()
                    .and_then(|d| d.parse().ok())
                    .ok_or_else(|| Error::Layout(format!("{what}: {digits:02x?} are not digits")));
            }
            _ => {
                return Err(Error::Layout(format!(
                    "{what}: no GOM number at {first:#04x}"
                )));
            }
        };
        let digits = self.bytes(usize::from(len), what)?;
        let value = digits.iter().fold(0_u64, |v, &d| v << 8 | u64::from(d));
        if first < 0xC8 {
            i64::try_from(value)
                .map(i64::wrapping_neg)
                .map_err(|_| Error::Layout(format!("{what}: -{value} is out of range")))
        } else {
            Ok(value.cast_signed())
        }
    }

    fn f32(&mut self, what: &'static str) -> Result<f64, Error> {
        let s = self.bytes(4, what)?;
        Ok(f64::from(f32::from_le_bytes([s[0], s[1], s[2], s[3]])))
    }

    /// Two equal counts.
    fn counts(&mut self, what: &'static str) -> Result<u64, Error> {
        let (n, again) = (self.unsigned(what)?, self.unsigned(what)?);
        if n != again {
            return Err(Error::Layout(format!("{what}: counts {n} and {again}")));
        }
        Ok(n)
    }

    /// A value of `tag`, the cursor just past the tag.
    fn held(&mut self, tag: u8) -> Result<Held, Error> {
        let t = u16::from(tag);
        let scalar = match tag {
            0x01 | 0x05 | 0x0E | 0x0F => Scalar::int(t, self.unsigned("number")?.cast_signed()),
            0x02 | 0x14 | 0x15 => Scalar::int(t, self.signed("signed number")?),
            0x03 => Scalar::int(t, i64::from(self.byte("bool")?)),
            0x04 => Scalar {
                tag: t,
                real: Some(self.f32("float")?),
                ..Scalar::default()
            },
            0x06 => {
                let len = usize::try_from(self.unsigned("string length")?)
                    .map_err(|_| Error::Short("string"))?;
                let text = std::str::from_utf8(self.bytes(len, "string")?)
                    .map_err(|e| Error::Layout(format!("string is not UTF-8: {e}")))?;
                Scalar {
                    tag: t,
                    text: Some(text.to_owned()),
                    ..Scalar::default()
                }
            }
            0x12 => Scalar {
                tag: t,
                xyz: Some([
                    self.f32("vector")?,
                    self.f32("vector")?,
                    self.f32("vector")?,
                ]),
                ..Scalar::default()
            },
            0x07 => return self.list().map(Held::Child),
            0x08 => return self.map().map(Held::Child),
            0x09 => return self.object().map(Held::Child),
            0x11 => return self.timer().map(Held::Child),
            0x18 => return self.tuple().map(Held::Child),
            other => {
                return Err(Error::Layout(format!(
                    "no tag {other:#04x} at {}",
                    self.at.saturating_sub(1)
                )));
            }
        };
        Ok(Held::Value(scalar))
    }

    /// An embedded object: its class number, its field count, then per field a field-id delta, a
    /// tag and a value; each field id is the running sum of the deltas. The class number is a place
    /// in the build's own list of classes and moves between builds, so the node has no class.
    fn object(&mut self) -> Result<Node, Error> {
        self.unsigned("class number")?;
        let count = self.unsigned("field count")?;
        let mut node = Node::new(Kind::Object, None, count);
        let mut field = 0_u64;
        for _ in 0..count {
            field = field.wrapping_add(self.unsigned("field id")?);
            let tag = self.byte("tag")?;
            let held = self.held(tag)?;
            node.facts.push(Fact {
                slot: field,
                field: Some(field),
                key: None,
                held,
            });
        }
        Ok(node)
    }

    /// A list: its element tag, its count twice, then index and value pairs.
    fn list(&mut self) -> Result<Node, Error> {
        let tag = self.byte("element tag")?;
        let count = self.counts("list")?;
        let mut node = Node::new(Kind::List, None, count);
        for _ in 0..count {
            let slot = self.unsigned("list index")?;
            let held = self.held(tag)?;
            node.facts.push(Fact {
                slot,
                field: None,
                key: None,
                held,
            });
        }
        Ok(node)
    }

    /// A map: its key tag, its value tag, its count twice, then key and value pairs. A key of tag
    /// 0x00 is a signed number.
    fn map(&mut self) -> Result<Node, Error> {
        let (key_tag, value_tag) = (self.byte("key tag")?, self.byte("value tag")?);
        let count = self.counts("map")?;
        let mut node = Node::new(Kind::Map, None, count);
        for slot in 0..count {
            let key = if key_tag == 0 {
                Scalar::int(0, self.signed("map key")?)
            } else {
                match self.held(key_tag)? {
                    Held::Value(key) => key,
                    Held::Child(_) => {
                        return Err(Error::Layout(format!(
                            "a map key of tag {key_tag:#04x} is a container"
                        )));
                    }
                }
            };
            let held = self.held(value_tag)?;
            node.facts.push(Fact {
                slot,
                field: None,
                key: Some(key),
                held,
            });
        }
        Ok(node)
    }

    /// A tuple: its count twice, then per element its position counting from 1, a tag and a value.
    fn tuple(&mut self) -> Result<Node, Error> {
        let count = self.counts("tuple")?;
        let mut node = Node::new(Kind::Tuple, None, count);
        for slot in 1..=count {
            let position = self.unsigned("tuple position")?;
            if position != slot {
                return Err(Error::Layout(format!(
                    "tuple position {position} where {slot} was due"
                )));
            }
            let tag = self.byte("tag")?;
            let held = self.held(tag)?;
            node.facts.push(Fact {
                slot,
                field: None,
                key: None,
                held,
            });
        }
        Ok(node)
    }

    /// A 0x11 `HeroTimer`: state since, state, a one-byte real-time flag, start, stop, last fired,
    /// fire rate, elapsed, marker and script, then a tick count and elapsed ticks when the marker is
    /// 0xDEADBEEF; each a fact by position, counting from 1.
    fn timer(&mut self) -> Result<Node, Error> {
        let mut numbers = vec![
            Scalar::int(SIGNED, self.signed("timer")?),
            Scalar::int(SIGNED, self.signed("timer")?),
            Scalar::int(UNSIGNED, i64::from(self.byte("timer")?)),
        ];
        for _ in 0..6 {
            numbers.push(Scalar::int(SIGNED, self.signed("timer")?));
        }
        let marker = numbers.last().and_then(|n| n.int);
        numbers.push(Scalar::int(SIGNED, self.signed("timer")?));
        if marker == Some(TICKS) {
            numbers.push(Scalar::int(SIGNED, self.signed("timer")?));
            numbers.push(Scalar::int(SIGNED, self.signed("timer")?));
        }
        let mut node = Node::new(Kind::Timer, None, 12);
        for (slot, n) in (1..).zip(numbers) {
            node.facts.push(Fact {
                slot,
                field: None,
                key: None,
                held: Held::Value(n),
            });
        }
        Ok(node)
    }
}

/// One embedded object read from `b` at `at`, which must end at `b`'s last byte.
fn read_root(b: &[u8], at: usize) -> Result<Node, Error> {
    let mut s = Stream { b, at };
    let root = s.object()?;
    match b.len() - s.at.min(b.len()) {
        0 => Ok(root),
        left => Err(Error::Layout(format!(
            "{left} bytes after the object, from {}",
            s.at
        ))),
    }
}

/// The tree a unit of `kind` decodes to.
pub(crate) fn decode(b: &[u8], kind: &str) -> Result<Node, Error> {
    match kind {
        "object" => match stream(b)? {
            (_, None) => Ok(Node::new(Kind::Object, None, 0)),
            (payload, Some(start)) => read_root(&payload, start),
        },
        "node" => read_root(region(b)?, INNER),
        other => Err(Error::Layout(format!("no unit kind {other}"))),
    }
}

/// `bytes` as lowercase hex.
pub(crate) fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::with_capacity(64), |mut s, b| {
        let _ = write!(s, "{b:02x}");
        s
    })
}

/// The rows of a decoded tree, its nodes numbered in stream pre-order from the root's 0.
#[derive(Default)]
struct Rows {
    nodes: Vec<Value>,
    facts: Vec<Value>,
    values: HashMap<String, Value>,
}

impl Rows {
    fn value(&mut self, v: &Scalar) -> String {
        let key = hex(&v.hash());
        self.values.entry(key.clone()).or_insert_with(|| {
            let [x, y, z] = v.xyz.map_or([None; 3], |xyz| xyz.map(Some));
            row([
                ("value", json!(key)),
                ("tag", json!(v.tag)),
                ("int", json!(v.int)),
                ("real", json!(v.real)),
                ("text", json!(v.text)),
                ("x", json!(x)),
                ("y", json!(y)),
                ("z", json!(z)),
                ("w", json!(v.w)),
            ])
        });
        key
    }

    fn node(&mut self, tree: &str, node: &Node, parent: Option<usize>) -> usize {
        let number = self.nodes.len();
        self.nodes.push(row([
            ("tree", json!(tree)),
            ("node", json!(number)),
            ("parent", json!(parent)),
            ("kind", json!(node.kind as u8)),
            ("class_id", json!(node.class_id.map(u64::cast_signed))),
        ]));
        for (place, fact) in node.facts.iter().enumerate() {
            // The canonical bytes count an object's field id as its slot; its row holds the
            // field's place in the object, its field naming the id.
            let slot = match node.kind {
                Kind::Object => json!(place),
                _ => json!(fact.slot.cast_signed()),
            };
            let key = fact.key.as_ref().map(|k| self.value(k));
            let (value, child) = match &fact.held {
                Held::Value(v) => (Some(self.value(v)), None),
                Held::Child(c) => (None, Some(self.node(tree, c, Some(number)))),
            };
            self.facts.push(row([
                ("tree", json!(tree)),
                ("node", json!(number)),
                ("slot", slot),
                ("field", json!(fact.field.map(u64::cast_signed))),
                ("value", json!(value)),
                ("key", json!(key)),
                ("child", json!(child)),
            ]));
        }
        number
    }
}

/// A unit's tree, as its `tree` key, its `spice_node`, `spice_fact` and `spice_value` rows and its
/// `spice_decode` row. A stream that does not decode gives a failed `spice_decode` row, no rows of
/// a tree, and a null `tree`. It returns a `Result` to share the readers' signature.
///
/// # Errors
/// None: a stream that does not decode gives a failed `spice_decode` row.
#[allow(clippy::unnecessary_wraps)]
pub fn decode_stream(b: &[u8], input: &Map<String, Value>) -> Result<Map<String, Value>, Error> {
    let content = &input["content"];
    let kind = input
        .get("kind")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let decode_row = |status: &str, error: Option<String>, facts: usize| {
        row([
            ("content", content.clone()),
            ("decoder", json!("decode_stream")),
            ("status", json!(status)),
            ("error", json!(error)),
            ("values_read", json!(facts)),
        ])
    };
    let root = match decode(b, kind) {
        Ok(root) => root,
        Err(e) => {
            return Ok(gives([
                ("tree", Value::Null),
                ("spice_decode", decode_row("failed", Some(e.to_string()), 0)),
                ("spice_node", json!([])),
                ("spice_fact", json!([])),
                ("spice_value", json!([])),
            ]));
        }
    };
    let tree = hex(&root.tree());
    let mut rows = Rows::default();
    rows.node(&tree, &root, None);
    Ok(gives([
        ("spice_decode", decode_row("ok", None, root.fact_count())),
        ("tree", json!(tree)),
        ("spice_node", Value::Array(rows.nodes)),
        ("spice_fact", Value::Array(rows.facts)),
        ("spice_value", rows.values.into_values().collect()),
    ]))
}

/// The names of the slots a format outside the GOM fills, by their label ids.
#[derive(Debug)]
pub(crate) struct Slots {
    kind: &'static str,
    /// Whose names they are: kessel's (a binary slot) or the client's own text (an XML name).
    status: &'static str,
    pub(crate) names: BTreeMap<u64, String>,
}

impl Slots {
    /// The slots of units of `kind`, whose labels are of that kind; kessel names them.
    pub(crate) fn new(kind: &'static str) -> Self {
        Self {
            kind,
            status: "kessel",
            names: BTreeMap::new(),
        }
    }

    /// The slots of units of `kind` whose names are the client's own text.
    pub(crate) fn client(kind: &'static str) -> Self {
        Self {
            status: "client",
            ..Self::new(kind)
        }
    }

    /// The label id of the slot `name`: FNV-1a 64 of "<kind>:<name>". Its label is given with
    /// the tree.
    pub(crate) fn id(&mut self, name: &str) -> u64 {
        let id = format!("{}:{name}", self.kind)
            .bytes()
            .fold(0xCBF2_9CE4_8422_2325, |h, b| {
                (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01B3)
            });
        self.names.entry(id).or_insert_with(|| name.to_owned());
        id
    }

    /// An empty record named `name`: its class id is that name's label id.
    pub(crate) fn record(&mut self, name: &str) -> Node {
        Node::new(Kind::Record, Some(self.id(name)), 0)
    }

    /// An empty element named `name`: its class id is that name's label id.
    pub(crate) fn element(&mut self, name: &str) -> Node {
        Node::new(Kind::Element, Some(self.id(name)), 0)
    }

    /// An empty chunk named `name`: its class id is that name's label id.
    pub(crate) fn chunk(&mut self, name: &str) -> Node {
        Node::new(Kind::Chunk, Some(self.id(name)), 0)
    }

    /// A `spice_label` row per name, with its status.
    fn rows(&self) -> Vec<Value> {
        self.names
            .iter()
            .map(|(id, name)| {
                row([
                    ("id", json!(id.cast_signed())),
                    ("of", json!(self.kind)),
                    ("name", json!(name)),
                    ("status", json!(self.status)),
                ])
            })
            .collect()
    }
}

/// A unit outside the GOM decoded: its tree's root, the slots it fills, the bytes no proven
/// layout covered, and each bytes value it read with its sha256.
#[derive(Debug)]
pub struct Tree {
    pub(crate) root: Node,
    pub(crate) slots: Slots,
    pub(crate) unread: usize,
    pub(crate) blobs: Vec<(String, Vec<u8>)>,
}

impl Tree {
    /// Every bytes value the reader read, in read order, as its sha256 in lowercase hex and its
    /// bytes. Only the room reader reads any (a room's blobs); every other tree's is empty.
    #[must_use]
    pub fn blobs(&self) -> &[(String, Vec<u8>)] {
        &self.blobs
    }
}

/// A rev 7 processor's output: its tree's `tree` key and its `spice_node`, `spice_fact`,
/// `spice_value` and `spice_label` rows, and its `spice_decode` row under `decoder`, with the
/// bytes unread. A unit that does not decode gives a failed `spice_decode` row, no other rows,
/// and a null `tree`.
#[must_use]
pub fn gives_tree(
    decoder: &str,
    content: &Value,
    result: Result<Tree, Error>,
) -> Map<String, Value> {
    let decode_row = |status: &str, error: Option<String>, facts: usize, unread: Option<usize>| {
        row([
            ("content", content.clone()),
            ("decoder", json!(decoder)),
            ("status", json!(status)),
            ("error", json!(error)),
            ("values_read", json!(facts)),
            ("bytes_unread", json!(unread)),
        ])
    };
    match result {
        Ok(Tree {
            root,
            slots,
            unread,
            ..
        }) => {
            let tree = hex(&root.tree());
            let mut rows = Rows::default();
            rows.node(&tree, &root, None);
            gives([
                (
                    "spice_decode",
                    decode_row("ok", None, root.fact_count(), Some(unread)),
                ),
                ("tree", json!(tree)),
                ("spice_node", Value::Array(rows.nodes)),
                ("spice_fact", Value::Array(rows.facts)),
                ("spice_value", rows.values.into_values().collect()),
                ("spice_label", Value::Array(slots.rows())),
            ])
        }
        Err(e) => gives([
            ("tree", Value::Null),
            (
                "spice_decode",
                decode_row("failed", Some(e.to_string()), 0, None),
            ),
            ("spice_node", json!([])),
            ("spice_fact", json!([])),
            ("spice_value", json!([])),
            ("spice_label", json!([])),
        ]),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn read(stream: &[u8]) -> Result<Node, Error> {
        read_root(stream, 0)
    }

    fn value(b: &[u8], tag: u8) -> Scalar {
        match (Stream { b, at: 0 }).held(tag).unwrap() {
            Held::Value(v) => v,
            Held::Child(_) => panic!("a container"),
        }
    }

    #[test]
    fn signed_numbers_read_as_claim_23_gives_them() {
        let signed = |b: &[u8]| Stream { b, at: 0 }.signed("n").unwrap();
        assert_eq!(signed(&[0xC0, 0x05]), -5);
        assert_eq!(signed(&[0xC8, 0x05]), 5);
        assert_eq!(signed(&[0xD0]), 0);
        assert_eq!(signed(&[0xD2, 0x03, b'1', b'2', b'3']), 123);
        assert_eq!(signed(&[0x17]), 0x17);
        assert!(
            Stream {
                b: &[0xD2, 2, b'x'],
                at: 0
            }
            .signed("n")
            .is_err()
        );
    }

    #[test]
    fn a_tuple_out_of_order_is_refused() {
        assert!(
            (Stream {
                b: &[1, 1, 2, 2, 1],
                at: 0
            })
            .held(0x18)
            .is_err()
        );
    }

    #[test]
    fn unequal_counts_are_refused() {
        assert!(
            (Stream {
                b: &[2, 1, 2, 0, 1],
                at: 0
            })
            .held(0x07)
            .is_err()
        );
    }

    #[test]
    fn bytes_after_the_object_are_refused() {
        assert!(read(&[0, 0]).is_ok());
        assert!(read(&[0, 0, 0]).is_err());
    }

    #[test]
    fn a_value_hash_covers_its_tag_and_columns() {
        let mut expected = Sha256::new();
        expected.update(1_u16.to_le_bytes());
        expected.update(1000_i64.to_le_bytes());
        let expected: [u8; 32] = expected.finalize().into();
        assert_eq!(value(&[0xC9, 0x03, 0xE8], 0x01).hash(), expected);
        let mut text = Sha256::new();
        text.update(6_u16.to_le_bytes());
        text.update(2_u32.to_le_bytes());
        text.update(b"hi");
        let text: [u8; 32] = text.finalize().into();
        assert_eq!(value(&[2, b'h', b'i'], 0x06).hash(), text);
        assert_ne!(Scalar::int(1, 7).hash(), Scalar::int(2, 7).hash());
    }

    #[test]
    fn an_unknown_tag_or_a_bare_zero_is_refused() {
        assert!((Stream { b: &[0], at: 0 }).held(0x00).is_err());
        assert!((Stream { b: &[0], at: 0 }).held(0x0A).is_err());
    }

    #[test]
    fn an_unknown_kind_is_refused() {
        assert!(decode(&[], "stb").is_err());
    }

    /// What `decode_stream` gives for the object unit `b`.
    fn given(b: &[u8]) -> Map<String, Value> {
        decode_stream(
            b,
            &gives([("content", json!("c")), ("kind", json!("object"))]),
        )
        .unwrap()
    }

    /// The rows of the object `stream` holds.
    fn rows(stream: &[u8]) -> Rows {
        let mut rows = Rows::default();
        rows.node("t", &read(stream).unwrap(), None);
        rows
    }

    /// The rows of `list` whose `column` is `of`, each as its `columns`.
    fn picked(list: &[Value], column: &str, of: &Value, columns: &[&str]) -> Vec<Vec<Value>> {
        list.iter()
            .filter(|r| r[column] == *of)
            .map(|r| columns.iter().map(|c| r[*c].clone()).collect())
            .collect()
    }

    const RAVAGE: &[u8] =
        include_bytes!("../../kessel-proc/tests/fixtures/abl.sith_warrior.ravage.obj");

    /// The canonical bytes of node `node`, rebuilt from the rows `decode_stream` gave.
    fn canonical(rows: &Map<String, Value>, node: &Value, out: &mut Vec<u8>) {
        let hash = |name: &Value| -> Vec<u8> {
            let name = name.as_str().unwrap();
            (0..32)
                .map(|i| u8::from_str_radix(&name[2 * i..2 * i + 2], 16).unwrap())
                .collect()
        };
        let nodes = rows["spice_node"].as_array().unwrap();
        let [kind, class] = &picked(nodes, "node", node, &["kind", "class_id"])[0][..] else {
            panic!("node {node}")
        };
        out.push(u8::try_from(kind.as_u64().unwrap()).unwrap());
        out.extend(class.as_i64().unwrap_or(0).to_le_bytes());
        let facts = rows["spice_fact"].as_array().unwrap();
        let columns = ["slot", "field", "key", "value", "child"];
        let mut facts = picked(facts, "node", node, &columns);
        // An object's fact counts its field id as its slot here.
        let slot = |f: &[Value]| f[usize::from(*kind == json!(1))].as_i64().unwrap();
        facts.sort_by_key(|f| slot(f).cast_unsigned());
        out.extend(u32::try_from(facts.len()).unwrap().to_le_bytes());
        for f in facts {
            out.extend(slot(&f).to_le_bytes());
            out.extend(f[1].as_i64().unwrap_or(0).to_le_bytes());
            out.extend(if f[2].is_null() {
                vec![0; 32]
            } else {
                hash(&f[2])
            });
            if f[4].is_null() {
                out.push(0);
                out.extend(hash(&f[3]));
            } else {
                out.push(1);
                canonical(rows, &f[4], out);
            }
        }
    }

    /// FR-KESSEL-032, 9906ae760806: the sha256 `spice_tree` holds; kessel-spice's own test shows
    /// it held once beside the tree's integer.
    #[test]
    fn a_tree_is_told_by_the_sha256_of_its_roots_canonical_bytes() {
        let rows = given(RAVAGE);
        let mut bytes = Vec::new();
        canonical(&rows, &json!(0), &mut bytes);
        assert_eq!(rows["tree"], json!(hex(&Sha256::digest(&bytes))));
    }

    /// FR-KESSEL-032, 993d9aef3022.
    #[test]
    fn a_container_is_a_node_with_its_parent_and_kind_and_no_class() {
        // An object of class number 1 whose field 5 holds a list of 10 and 20.
        let rows = rows(&[1, 1, 5, 0x07, 1, 2, 2, 0, 10, 1, 20]);
        assert_eq!(
            rows.nodes,
            [
                json!({ "tree": "t", "node": 0, "parent": null, "kind": 1, "class_id": null }),
                json!({ "tree": "t", "node": 1, "parent": 0, "kind": 2, "class_id": null }),
            ]
        );
    }

    /// FR-KESSEL-032, 407b6412dd2d.
    #[test]
    fn objects_that_differ_only_in_class_numbers_are_one_tree() {
        // An object whose field 5 holds an embedded object whose field 6 is 9, by the class number
        // of each.
        let tree = |root, embedded| {
            let stream = [root, 1, 5, 0x09, embedded, 1, 6, 0x01, 9];
            read(&stream).unwrap().tree()
        };
        assert_eq!(tree(161, 20), tree(163, 21));
    }

    /// FR-KESSEL-032, 9944f1849cf8.
    #[test]
    fn a_field_is_a_fact_at_its_place_naming_its_id() {
        // Fields 0x10 and, by a delta of 1, 0x11, both unsigned numbers.
        let rows = rows(&[1, 2, 0x10, 0x01, 7, 1, 0x01, 8]);
        assert_eq!(
            picked(&rows.facts, "node", &json!(0), &["slot", "field"]),
            [[json!(0), json!(0x10)], [json!(1), json!(0x11)]]
        );
    }

    /// FR-KESSEL-032, 99753d77ef13.
    #[test]
    fn a_tuples_elements_are_facts_by_position_from_1() {
        let rows = given(include_bytes!(
            "../../kessel-proc/tests/fixtures/lgcVentures_Prototype.obj"
        ));
        let list = |name: &str| rows[name].as_array().unwrap();
        let slots: Vec<_> = picked(list("spice_node"), "kind", &json!(4), &["node"])
            .iter()
            .map(|n| picked(list("spice_fact"), "node", &n[0], &["slot", "field"]))
            .filter(|facts| facts.len() == 3)
            .collect();
        assert_ne!(slots.len(), 0);
        for facts in slots {
            assert_eq!(facts, [1, 2, 3].map(|slot| [json!(slot), Value::Null]));
        }
    }

    /// FR-KESSEL-032, 999c9be18b21: the sha256 `spice_value` holds; kessel-spice's own test shows
    /// the value held once.
    #[test]
    fn a_scalar_is_told_by_the_sha256_of_its_canonical_bytes() {
        let sha = |parts: &[&[u8]]| hex(&Sha256::digest(parts.concat()));
        // Fields holding -5, 1.5, "hi" and the vector 1, -2.5, 3.25, then 9 twice.
        let mut stream = vec![1, 6, 1, 0x02, 0xC0, 5, 1, 0x04];
        stream.extend(1.5_f32.to_le_bytes());
        stream.extend([1, 0x06, 2, b'h', b'i', 1, 0x12]);
        let vector = [1.0_f32, -2.5, 3.25];
        stream.extend(vector.iter().flat_map(|v| v.to_le_bytes()));
        stream.extend([1, 0x01, 9, 1, 0x01, 9]);
        let rows = rows(&stream);
        let vector: Vec<u8> = vector
            .iter()
            .flat_map(|v| f64::from(*v).to_le_bytes())
            .collect();
        let nine = sha(&[&[1, 0], &9_i64.to_le_bytes()]);
        let named = picked(&rows.facts, "node", &json!(0), &["value"]).concat();
        assert_eq!(
            named,
            [
                sha(&[&[2, 0], &(-5_i64).to_le_bytes()]),
                sha(&[&[4, 0], &1.5_f64.to_le_bytes()]),
                sha(&[&[6, 0], &2_u32.to_le_bytes(), b"hi"]),
                sha(&[&[0x12, 0], &vector]),
                nine.clone(),
                nine,
            ]
        );
        assert_eq!(rows.values.len(), 5);
    }

    /// FR-KESSEL-032, 3c5465cdfd11.
    #[test]
    fn a_timers_numbers_are_facts_by_position_from_1() {
        // No object of an install holds a timer; this is claim 31's layout of 01a1c428: state
        // since 0, state 1, flag 1, five zeros, marker 0xDEADBEEF, script 0, then ticks 7 and -8.
        let timer = [
            0, 1, 1, 0, 0, 0, 0, 0, 0xCB, 0xDE, 0xAD, 0xBE, 0xEF, 0, 7, 0xC0, 8,
        ];
        let rows = rows(&[&[1, 1, 5, 0x11][..], &timer].concat());
        assert_eq!(rows.nodes[1]["kind"], 5);
        let got: Vec<(Value, Value)> = picked(&rows.facts, "node", &json!(1), &["slot", "value"])
            .into_iter()
            .map(|f| {
                let value = &rows.values[f[1].as_str().unwrap()];
                (f[0].clone(), value["int"].clone())
            })
            .collect();
        let expected: Vec<(Value, Value)> = (1..)
            .zip([0, 1, 1, 0, 0, 0, 0, 0, TICKS, 0, 7, -8])
            .map(|(slot, n)| (json!(slot), json!(n)))
            .collect();
        assert_eq!(got, expected);
    }
}
