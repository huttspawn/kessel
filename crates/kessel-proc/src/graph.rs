//! The graph step (FR-KESSEL-078, FR-KESSEL-079, FR-KESSEL-080): every object of a build, a link
//! for every reference one makes to another or to an area, and where they stand, kept by change,
//! once per build, after eras and before ryll.
//!
//! The step reads spice's rows and no bytes. The build's objects are their `spice_object` rows.
//! It finds which `spice_value` rows name one of them, or an area, in one pass of that table, then
//! reads the `spice_fact` rows of each distinct tree of the build once, whichever objects hold it.
//! An object that did not change may name one that is new, so every build's links are found anew.
//! Then [`places`] reads the areas and rooms. kessel-spice compares what the step gives with the
//! build's line and writes what changed.

use std::collections::{BTreeMap, HashMap};
use std::error::Error;
use std::path::Path;

use kessel_spice::Spice;
use rusqlite::Connection;
use serde_json::{Map, Value};
use uuid::Uuid;

use crate::places::{self, Areas, Place};
use crate::read_only;
use crate::ryll::recorded_ms;

/// The galaxy map, and the fields of its records that hold an area's id and a codex entry.
const GALAXY: &str = "gmGlobalDataPrototype";
const AREA_ID: i64 = 0x4000_0043_1183_c0e0;
const CODEX_ENTRY: i64 = 0x4000_0043_5dee_bde1;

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

/// A link: the number of the thing it goes from, the field's 64-bit id and the number of the
/// thing it goes to. The build's objects are numbered from 0, and its places after them.
pub(crate) type Link = (usize, i64, usize);

/// The things each value names, by the value's integer: objects and areas.
pub(crate) type Named = HashMap<i64, Vec<usize>>;

/// Writes the objects, the places and the links of the build `input` names that differ from its
/// line, read from the spice database at `path` and written through `spice`, recorded at the time
/// of `step`.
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
    let mut areas = Areas::new(places::files(&conn, build).map_err(failed)?)
        .map_err(|e| format!("graph {build}: {e}"))?;
    let (places, links) =
        read(&conn, &objects, &mut areas).map_err(|e| format!("graph {build}: {e}"))?;
    let name = |thing: usize| match objects.get(thing) {
        Some(object) => object.fqn.as_str(),
        None => &places[thing - objects.len()].name,
    };
    let nodes = objects.iter().map(|o| (o.fqn.as_str(), o.class, o.tree));
    spice
        .write_graph(
            build,
            recorded_ms,
            nodes.chain(places.iter().map(|p| (p.name.as_str(), None, p.tree))),
            links
                .iter()
                .map(|&(src, field, dst)| (name(src), field, name(dst))),
            places
                .iter()
                .filter_map(|p| Some((p.name.as_str(), p.stands?, p.volume))),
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

/// The build's places, with every link of its objects and places, read from spice's values and the
/// facts of the objects' trees and of the areas' and rooms'; `areas` keeps each area a value names.
fn read(
    conn: &Connection,
    objects: &[Object],
    areas: &mut Areas,
) -> Result<(Vec<Place>, Vec<Link>), Box<dyn Error>> {
    let ids: HashMap<i64, i64> = conn
        .prepare("SELECT n, id FROM spice_id")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let mut values = conn.prepare("SELECT value, tag, int, text FROM spice_value")?;
    let values = values.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?;
    let fqns = fqns(objects);
    let named = named(objects, &fqns, areas, values)?;
    let mut facts = conn.prepare(
        "SELECT node, field, key, value, child FROM spice_fact WHERE tree = ?1 ORDER BY node, slot",
    )?;
    let mut links = links(objects, &named, |tree| {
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
    })?;
    let facts = places::facts(conn, &ids)?;
    let (places, more) = places::places(areas, &fqns, &named, objects.len(), facts)?;
    links.extend(more);
    Ok((places, links))
}

/// Every link from `objects`, and from each area to its codex entry, each once, in order: `named`
/// gives the things a value names, and `facts` a tree's facts by node, each tree read once. A
/// value or a map's key is held by the nearest enclosing fact's field.
fn links(
    objects: &[Object],
    named: &Named,
    mut facts: impl FnMut(i64) -> rusqlite::Result<Vec<Fact>>,
) -> rusqlite::Result<Vec<Link>> {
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
        let facts = facts(tree)?;
        if holders.iter().any(|&at| objects[at].fqn == GALAXY) {
            links.extend(codex_entries(&facts, named));
        }
        for fact in facts {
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

/// The link from each area a record of the galaxy map names to the object the record's codex entry
/// names, `facts` being the map's.
fn codex_entries(facts: &[Fact], named: &Named) -> Vec<Link> {
    let of = |field| {
        let held = facts.iter().filter(move |fact| fact.field == Some(field));
        held.flat_map(|fact| {
            let things = fact.held[1].and_then(|value| named.get(&value));
            things
                .into_iter()
                .flatten()
                .map(|&thing| (fact.node, thing))
        })
    };
    of(AREA_ID)
        .flat_map(|(record, area)| {
            let entries = of(CODEX_ENTRY).filter(move |&(node, _)| node == record);
            entries.map(move |(_, entry)| (area, CODEX_ENTRY, entry))
        })
        .collect()
}

/// Each object whose FQN holds a dot, by that FQN.
fn fqns(objects: &[Object]) -> HashMap<&str, usize> {
    let fqns = (0..).zip(objects).map(|(at, o)| (o.fqn.as_str(), at));
    fqns.filter(|(fqn, _)| fqn.contains('.')).collect()
}

/// The things each of `values` names, by the value's integer: an integer tagged 0x0f, or 0x01
/// with 0xE000 as its top 16 bits, names the object of that GUID, a text the object of that FQN
/// in `fqns`, and any integer the area of that id, kept in `areas`.
fn named(
    objects: &[Object],
    fqns: &HashMap<&str, usize>,
    areas: &mut Areas,
    values: impl Iterator<Item = rusqlite::Result<Scalar>>,
) -> rusqlite::Result<Named> {
    let mut guids: HashMap<i64, Vec<usize>> = HashMap::new();
    for (at, object) in objects.iter().enumerate() {
        if let Some(guid) = object.guid {
            guids.entry(guid).or_default().push(at);
        }
    }
    let mut named = Named::new();
    for value in values {
        let (n, tag, int, text) = value?;
        let area = int.and_then(|int| areas.named(int));
        let mut things: Vec<usize> = area.map(|at| objects.len() + at).into_iter().collect();
        match (int, text) {
            (Some(guid), _)
                if tag == 0x0F || (tag == 0x01 && guid.cast_unsigned() >> 48 == 0xE000) =>
            {
                things.extend(guids.get(&guid).into_iter().flatten());
            }
            (_, Some(text)) => things.extend(fqns.get(text.as_str())),
            _ => {}
        }
        if !things.is_empty() {
            named.insert(n, things);
        }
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

    /// What [`links`] gives for `objects`, of which tree 1 holds `facts`, in a build with no file.
    fn linked(objects: &[Object], values: &[Scalar], facts: &[Fact]) -> Vec<Link> {
        linked_among(HashMap::new(), objects, values, facts)
    }

    /// As [`linked`], in a build whose area and room files are `files`.
    fn linked_among(
        files: HashMap<i64, Option<i64>>,
        objects: &[Object],
        values: &[Scalar],
        facts: &[Fact],
    ) -> Vec<Link> {
        let mut areas = Areas::new(files).unwrap();
        let values = values.iter().cloned().map(Ok);
        let named = named(objects, &fqns(objects), &mut areas, values).unwrap();
        links(objects, &named, |_| Ok(facts.to_vec())).unwrap()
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

    /// FR-KESSEL-080, 2cc8dfd88bed.
    #[test]
    fn an_integer_or_key_that_is_an_areas_id_links_to_it() {
        const AREA: i64 = 4_611_686_019_802_841_877;
        let path = format!("/resources/world/areas/{AREA}/area.dat");
        let files = HashMap::from([(crate::lookup3(&path).cast_signed(), None)]);
        let objects = [object("x.a", 1, Some(1))];
        // F holds a map whose key is value 1 and whose value is an object, whose field G holds
        // value 2.
        let key = Fact {
            held: [Some(1), None],
            ..fact(1, None, None, Some(2))
        };
        let facts = [
            fact(0, Some(F), None, Some(1)),
            key,
            fact(2, Some(G), Some(2), None),
        ];
        // The area is the thing after the one object.
        for tag in [0x00, 0x01, 0x02, 0x05, 0x0E, 0x0F, 0x14] {
            let linked = |ints: [i64; 2]| {
                let values = [(1, tag, Some(ints[0]), None), (2, tag, Some(ints[1]), None)];
                linked_among(files.clone(), &objects, &values, &facts)
            };
            assert_eq!(linked([AREA, AREA]), [(0, F, 1), (0, G, 1)], "{tag:#04x}");
            assert_eq!(linked([AREA, AREA + 1]), [(0, F, 1)], "{tag:#04x}");
            assert_eq!(linked([AREA + 1, 7]), [], "{tag:#04x}");
        }
    }
}
