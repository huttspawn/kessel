//! The graph step (FR-KESSEL-078, FR-KESSEL-079): every object of a build, and a link for every
//! reference one makes to another, kept by change, once per build, after eras and before ryll.
//!
//! The step reads spice's rows and no bytes. The build's objects are their `spice_object` rows.
//! It finds which `spice_value` rows name one of them in one pass of that table, then reads the
//! `spice_fact` rows of each distinct tree of the build once, whichever objects hold it. An
//! object that did not change may name one that is new, so every build's links are found anew.
//! kessel-spice compares what the step gives with the build's line and writes what changed.

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use kessel_spice::Spice;
use rusqlite::Connection;
use serde_json::{Map, Value};
use uuid::Uuid;

use crate::read_only;
use crate::ryll::recorded_ms;

/// An object of the build: its FQN, GUID, class and tree.
struct Object {
    fqn: String,
    guid: Option<i64>,
    class: Option<i64>,
    tree: Option<i64>,
}

/// A value of spice: its integer, tag, int and text.
type Scalar = (i64, i64, Option<i64>, Option<String>);

/// A fact of a tree: the node it is in, its field's 64-bit id, its key's and its value's
/// integers, and the node it holds.
#[derive(Clone)]
struct Fact {
    node: i64,
    field: Option<i64>,
    held: [Option<i64>; 2],
    child: Option<i64>,
}

/// A link: the place of the object it goes from, the field's 64-bit id and the place of the
/// object it goes to.
type Link = (usize, i64, usize);

/// Writes the objects and the links of the build `input` names that differ from its line, read
/// from the spice database at `path` and written through `spice`, recorded at the time of `step`.
pub(crate) fn graph(
    path: &Path,
    spice: &Spice,
    input: &Map<String, Value>,
    step: Uuid,
) -> Result<(), String> {
    let build = input
        .get("build")
        .and_then(Value::as_str)
        .ok_or("graph: no build")?;
    let recorded_ms =
        recorded_ms(step).ok_or_else(|| format!("graph {build}: {step} is no UUIDv7"))?;
    let failed = |e: rusqlite::Error| format!("graph {build}: {e}");
    let conn = read_only(path).map_err(|e| format!("graph: {}: {e}", path.display()))?;
    let objects = objects(&conn, build).map_err(failed)?;
    let links = read(&conn, &objects).map_err(failed)?;
    spice
        .write_graph(
            build,
            recorded_ms,
            objects.iter().map(|o| (o.fqn.as_str(), o.class, o.tree)),
            links
                .iter()
                .map(|&(src, field, dst)| (&*objects[src].fqn, field, &*objects[dst].fqn)),
        )
        .map_err(|e| format!("graph {build}: {e}"))
}

/// The objects of `build`, by FQN.
fn objects(conn: &Connection, build: &str) -> rusqlite::Result<Vec<Object>> {
    conn.prepare(
        "SELECT DISTINCT fqn, guid, class_id, tree FROM spice_object WHERE content IN \
         (SELECT u.unit FROM spice_file f JOIN spice_unit_in u ON u.file = f.content \
         WHERE f.build = ?1) ORDER BY fqn",
    )?
    .query_map([build], |r| {
        Ok(Object {
            fqn: r.get(0)?,
            guid: r.get(1)?,
            class: r.get(2)?,
            tree: r.get(3)?,
        })
    })?
    .collect()
}

/// Every link between `objects`, read from spice's values and the facts of the objects' trees.
fn read(conn: &Connection, objects: &[Object]) -> rusqlite::Result<Vec<Link>> {
    let ids: HashMap<i64, i64> = conn
        .prepare("SELECT n, id FROM spice_id")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let mut values = conn.prepare("SELECT value, tag, int, text FROM spice_value")?;
    let values = values.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?;
    let mut facts = conn.prepare(
        "SELECT node, field, key, value, child FROM spice_fact WHERE tree = ?1 ORDER BY node, slot",
    )?;
    links(objects, values, |tree| {
        facts
            .query_map([tree], |r| {
                Ok(Fact {
                    node: r.get(0)?,
                    field: r.get::<_, Option<i64>>(1)?.map(|n| ids[&n]),
                    held: [r.get(2)?, r.get(3)?],
                    child: r.get(4)?,
                })
            })?
            .collect()
    })
}

/// Every link between `objects`, each once, in order: `values` is spice's values, and `facts`
/// gives a tree's facts by node, each tree read once. A value or a map's key is held by the
/// nearest enclosing fact's field.
fn links(
    objects: &[Object],
    values: impl Iterator<Item = rusqlite::Result<Scalar>>,
    mut facts: impl FnMut(i64) -> rusqlite::Result<Vec<Fact>>,
) -> rusqlite::Result<Vec<Link>> {
    let named = named(objects, values)?;
    let mut trees: BTreeMap<i64, Vec<usize>> = BTreeMap::new();
    for (at, object) in objects.iter().enumerate() {
        if let Some(tree) = object.tree {
            trees.entry(tree).or_default().push(at);
        }
    }
    let mut links = Vec::new();
    for (tree, holders) in trees {
        // The field that holds each node: a tree's nodes are numbered in pre-order, so the fact
        // that holds a node comes before the node's own.
        let mut held_by: HashMap<i64, i64> = HashMap::new();
        for fact in facts(tree)? {
            let Some(field) = fact.field.or_else(|| held_by.get(&fact.node).copied()) else {
                continue;
            };
            if let Some(child) = fact.child {
                held_by.insert(child, field);
            }
            let targets = fact.held.iter().flatten().filter_map(|v| named.get(v));
            for &dst in targets.flatten() {
                let others = holders.iter().filter(|&&src| src != dst);
                links.extend(others.map(|&src| (src, field, dst)));
            }
        }
    }
    links.sort_unstable();
    links.dedup();
    Ok(links)
}

/// The objects each of `values` names, by the value's integer: an integer tagged 0x0f, or 0x01
/// with 0xE000 as its top 16 bits, names the object of that GUID, and a text the object of that
/// FQN when it holds a dot.
fn named(
    objects: &[Object],
    values: impl Iterator<Item = rusqlite::Result<Scalar>>,
) -> rusqlite::Result<HashMap<i64, Vec<usize>>> {
    let mut guids: HashMap<i64, Vec<usize>> = HashMap::new();
    let mut fqns: HashMap<&str, Vec<usize>> = HashMap::new();
    for (at, object) in objects.iter().enumerate() {
        if let Some(guid) = object.guid {
            guids.entry(guid).or_default().push(at);
        }
        if object.fqn.contains('.') {
            fqns.entry(&object.fqn).or_default().push(at);
        }
    }
    let mut named = HashMap::new();
    for value in values {
        let objects = match value? {
            (n, tag, Some(guid), _)
                if tag == 0x0F || (tag == 0x01 && guid.cast_unsigned() >> 48 == 0xE000) =>
            {
                guids.get(&guid).map(|o| (n, o))
            }
            (n, _, _, Some(text)) => fqns.get(text.as_str()).map(|o| (n, o)),
            _ => None,
        };
        named.extend(objects.map(|(n, o)| (n, o.clone())));
    }
    Ok(named)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    /// Two fields.
    const F: i64 = 0x4000_0000_0000_00f1;
    const G: i64 = 0x4000_0000_0000_00f2;
    /// A GUID whose top 16 bits are 0xE000, less its last digits.
    const TOP: i64 = 0xE000_u64.cast_signed() << 48;

    /// The object `fqn` of `guid`; the first of a test's holds its tree, 1.
    fn object(fqn: &str, guid: i64, tree: Option<i64>) -> Object {
        Object {
            fqn: fqn.to_owned(),
            guid: Some(guid),
            class: None,
            tree,
        }
    }

    /// A fact in `node` of `field`, holding a value or a node.
    fn fact(node: i64, field: Option<i64>, value: Option<i64>, child: Option<i64>) -> Fact {
        Fact {
            node,
            field,
            held: [None, value],
            child,
        }
    }

    /// What [`links`] gives for `objects`, of which tree 1 holds `facts`.
    fn linked(objects: &[Object], values: &[Scalar], facts: &[Fact]) -> Vec<Link> {
        links(objects, values.iter().cloned().map(Ok), |_| {
            Ok(facts.to_vec())
        })
        .unwrap()
    }

    /// FR-KESSEL-079, 0e30f6ab35cf.
    #[test]
    fn a_value_or_key_counts_at_any_depth_by_the_nearest_field() {
        let objects = [
            object("x.a", 1, Some(1)),
            object("x.key", 2, None),
            object("x.listed", 3, None),
            object("x.within", 4, None),
        ];
        let values = [2, 3, 4].map(|n| (n, 0x0F, Some(n), None));
        // F holds a map of one entry, its key a reference and its value a list; the list holds a
        // reference and an object, whose own field G holds another.
        let entry = Fact {
            held: [Some(2), None],
            ..fact(1, None, None, Some(2))
        };
        let facts = [
            fact(0, Some(F), None, Some(1)),
            entry,
            fact(2, None, Some(3), None),
            fact(2, None, None, Some(3)),
            fact(3, Some(G), Some(4), None),
        ];
        assert_eq!(
            linked(&objects, &values, &facts),
            [(0, F, 1), (0, F, 2), (0, G, 3)]
        );
    }

    /// FR-KESSEL-079, 0e31a8e459bf.
    #[test]
    fn an_integer_counts_by_its_tag_and_an_objects_guid() {
        let objects = [
            object("x.a", 1, Some(1)),
            object("x.low", 77, None),
            object("x.high", TOP | 5, None),
        ];
        for (tag, int, counts) in [
            (0x0F, TOP | 5, Some(2)),
            (0x01, TOP | 5, Some(2)),
            (0x0F, 77, Some(1)),
            (0x01, 77, None),
            (0x00, TOP | 5, None),
            (0x02, TOP | 5, None),
            (0x05, 77, None),
            (0x0E, 77, None),
        ] {
            let values = [(9, tag, Some(int), None)];
            let got = linked(&objects, &values, &[fact(0, Some(F), Some(9), None)]);
            let want: Vec<Link> = counts.map(|dst| (0, F, dst)).into_iter().collect();
            assert_eq!(got, want, "{tag:#04x} {int:#x}");
        }
    }

    /// FR-KESSEL-079, 0e3286b06f9d.
    #[test]
    fn a_text_counts_when_it_is_a_whole_fqn_with_a_dot() {
        let objects = [
            object("x.a", 1, Some(1)),
            object("x.named.whole", 2, None),
            object("dotless", 3, None),
        ];
        for (text, counts) in [
            ("x.named.whole", Some(1)),
            ("x.named", None),
            ("x.named.whole.not", None),
            ("dotless", None),
        ] {
            let values = [(9, 0x06, None, Some(text.to_owned()))];
            let got = linked(&objects, &values, &[fact(0, Some(F), Some(9), None)]);
            let want: Vec<Link> = counts.map(|dst| (0, F, dst)).into_iter().collect();
            assert_eq!(got, want, "{text}");
        }
    }

    /// FR-KESSEL-079, 0e33b3b403d1.
    #[test]
    fn a_link_is_to_another_object_the_build_holds() {
        let first = [object("x.a", 1, Some(1))];
        let second = [object("x.a", 1, Some(1)), object("x.new", 2, None)];
        let values = [1, 2].map(|n| (n, 0x0F, Some(n), None));
        let facts = [1, 2].map(|n| fact(0, Some(F), Some(n), None));
        assert_eq!(linked(&first, &values, &facts), []);
        // The object holds the same tree in both builds; what it names is new in the second.
        assert_eq!(linked(&second, &values, &facts), [(0, F, 1)]);
    }

    /// FR-KESSEL-079, 0e346e2aa1c6.
    #[test]
    fn a_target_one_field_names_twice_is_one_link() {
        let objects = [object("x.a", 1, Some(1)), object("x.b", 2, None)];
        let values = [
            (1, 0x0F, Some(2), None),
            (2, 0x06, None, Some("x.b".to_owned())),
        ];
        let facts = [(F, 1), (F, 2), (F, 1), (G, 1)].map(|(f, n)| fact(0, Some(f), Some(n), None));
        assert_eq!(linked(&objects, &values, &facts), [(0, F, 1), (0, G, 1)]);
    }
}
