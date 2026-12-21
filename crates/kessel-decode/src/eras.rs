//! The eras domain (FR-KESSEL-072): the era specs of the singleton qstErasPrototype as named facts
//! with raw values.
//!
//! The singleton holds its era specs in a map at field 400000459584dda3, keyed by each spec's key
//! (RESEARCH 01a1c425 claim 56). Each spec is an object, and the decoder reads eight of its
//! fields: its name, a str.gui.quest string id (400000459584dda5); its order (400000459584dda4);
//! its visibility and requirement conditions (400000459584dda9 and 400003d34a017460; claim 56,
//! RESEARCH 01a1c2f6 claim 13); its three codex recaps, overview, in progress and completed
//! (400000459f1b8c10, 400000459f1b8c11 and 400000459f1b8c12; claim 56); and its missions
//! (400003d334787442), a list whose stored index is the position, counting from 1, each position
//! a list of one or more missions (claims 56 and 57). A mission's rank is its place in its
//! position's list, counting from 1, never the index the list stores it under: the order is
//! knowledge (FR-KESSEL-070). The oracle holds no era decoder to port: its probe read only the
//! first mission of each position.

use std::collections::BTreeMap;

use serde_json::{Value, json};

use crate::decode::{Held, Kind, Node, decode};
use crate::{Decoded, Error, Fact, Undecoded, text_at};

/// The map of era specs, keyed by each spec's key.
const SPECS: u64 = 0x4000_0045_9584_dda3;
/// The list of an era spec's positions, each listing its missions.
const POSITIONS: u64 = 0x4000_03d3_3478_7442;
/// The kind the fields no fact gives are counted under.
const KIND: &str = "era specs";

/// How a field's integer is given.
#[derive(Clone, Copy)]
enum Raw {
    /// As a JSON number: a string id or an integer.
    Number,
    /// As 16 upper-case hexadecimal digits: a GUID.
    Guid,
}

/// Each field of an era spec a fact gives, with the fact's name and how its value is given.
const FIELDS: [(u64, &str, Raw); 7] = [
    (0x4000_0045_9584_dda4, "order", Raw::Number),
    (0x4000_0045_9584_dda5, "name", Raw::Number),
    (0x4000_0045_9584_dda9, "visibility", Raw::Guid),
    (0x4000_0045_9f1b_8c10, "recap_overview", Raw::Guid),
    (0x4000_0045_9f1b_8c11, "recap_in_progress", Raw::Guid),
    (0x4000_0045_9f1b_8c12, "recap_completed", Raw::Guid),
    (0x4000_03d3_4a01_7460, "requirement", Raw::Guid),
];

/// The facts of the era specs the singleton qstErasPrototype holds, read from its unit's bytes as
/// `decode_stream` takes them. Each spec's thing is its row name: the singleton's FQN, the map's
/// field id as 16 hexadecimal digits and the spec's key as an unsigned decimal, joined by '#'. A
/// spec gives `name`, `order`, `visibility`, `requirement`, `recap_overview`, `recap_in_progress`
/// and `recap_completed` where it carries their fields, and `position.<p>.<r>` for the mission at
/// stored position p and rank r. A string id and an integer are JSON numbers, and a GUID is 16
/// upper-case hexadecimal digits. Every field a spec carries that no fact gives is counted under
/// `era specs` with the number of specs that carry it, and a spec whose fields do not read as
/// those facts gives no fact and is named, with why, among the failed.
///
/// # Errors
/// [`Error`] when the bytes are not a GOM object whose field stream decodes, or its stream holds
/// no map of era specs at field 400000459584dda3, or a spec's key is not an integer.
pub fn eras(bytes: &[u8]) -> Result<Decoded, Error> {
    let (fqn, _) = text_at(bytes, 42, "name")?;
    let root = decode(bytes, "object")?;
    let specs = root
        .facts
        .iter()
        .find(|f| f.field == Some(SPECS))
        .and_then(|f| match &f.held {
            Held::Child(map) if map.kind == Kind::Map => Some(map),
            _ => None,
        })
        .ok_or_else(|| Error::Layout(format!("{fqn} holds no map at field {SPECS:016x}")))?;
    let mut decoded = Decoded::default();
    let mut carried: BTreeMap<u64, usize> = BTreeMap::new();
    for entry in &specs.facts {
        let key = entry
            .key
            .as_ref()
            .and_then(|k| k.int)
            .ok_or_else(|| Error::Layout(format!("an era spec of {fqn} has no integer key")))?;
        let thing = format!("{fqn}#{SPECS:016x}#{}", key.cast_unsigned());
        let spec = match &entry.held {
            Held::Child(spec) if spec.kind == Kind::Object => spec,
            _ => {
                decoded
                    .failed
                    .push((thing, "the spec is not an object".to_owned()));
                continue;
            }
        };
        for field in spec.facts.iter().filter_map(|f| f.field) {
            if field != POSITIONS && !FIELDS.iter().any(|f| f.0 == field) {
                *carried.entry(field).or_default() += 1;
            }
        }
        match facts(&thing, spec) {
            Ok(facts) => decoded.facts.extend(facts),
            Err(why) => decoded.failed.push((thing, why)),
        }
    }
    decoded.undecoded = carried
        .into_iter()
        .map(|(field, objects)| Undecoded {
            kind: KIND.to_owned(),
            field,
            objects,
        })
        .collect();
    Ok(decoded)
}

/// The facts of the era spec `spec`, whose thing is `thing`, in its fields' order.
fn facts(thing: &str, spec: &Node) -> Result<Vec<Fact>, String> {
    let fact = |name: String, value: Value| Fact {
        thing: thing.to_owned(),
        name,
        value,
    };
    let mut facts = Vec::new();
    for held in &spec.facts {
        let Some(field) = held.field else { continue };
        if field == POSITIONS {
            for (position, rank, mission) in missions(&held.held)? {
                facts.push(fact(format!("position.{position}.{rank}"), guid(mission)));
            }
            continue;
        }
        let Some(&(_, name, raw)) = FIELDS.iter().find(|f| f.0 == field) else {
            continue;
        };
        let int =
            integer(&held.held).ok_or_else(|| format!("field {field:016x} holds no integer"))?;
        let value = match raw {
            Raw::Number => json!(int),
            Raw::Guid => guid(int),
        };
        facts.push(fact(name.to_owned(), value));
    }
    Ok(facts)
}

/// Each mission of a spec's positions, with its stored position and its rank, in the order
/// listed.
fn missions(held: &Held) -> Result<Vec<(u64, usize, i64)>, String> {
    let not_a_list = || format!("field {POSITIONS:016x} holds no list of lists");
    let positions = match held {
        Held::Child(list) if list.kind == Kind::List => list,
        _ => return Err(not_a_list()),
    };
    let mut out = Vec::new();
    for position in &positions.facts {
        let missions = match &position.held {
            Held::Child(list) if list.kind == Kind::List => list,
            _ => return Err(not_a_list()),
        };
        for (place, mission) in missions.facts.iter().enumerate() {
            let int = integer(&mission.held).ok_or_else(|| {
                format!(
                    "position {} holds a mission that is no integer",
                    position.slot
                )
            })?;
            out.push((position.slot, place + 1, int));
        }
    }
    Ok(out)
}

/// The integer a fact holds, if it holds one.
fn integer(held: &Held) -> Option<i64> {
    match held {
        Held::Value(scalar) => scalar.int,
        Held::Child(_) => None,
    }
}

/// A GUID as 16 upper-case hexadecimal digits.
fn guid(int: i64) -> Value {
    json!(format!("{:016X}", int.cast_unsigned()))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    /// The singleton as cut from the live 8.0 build 27318942.
    const LIVE_80: &[u8] = include_bytes!("../tests/fixtures/qstErasPrototype.obj");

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

    /// The singleton `qstErasPrototype` holding at `field` a map of `specs` (key, object bytes),
    /// as a stored (0x0E) bucket object.
    fn singleton_at(field: u64, specs: &[(u64, Vec<u8>)]) -> Vec<u8> {
        let mut map = vec![0x02, 0x09];
        map.extend(number(specs.len() as u64));
        map.extend(number(specs.len() as u64));
        for (key, spec) in specs {
            map.extend(number(*key));
            map.extend(spec);
        }
        let stream = object(&[(field, 0x08, map)]);
        let fqn = b"qstErasPrototype";
        let start = 42 + fqn.len() + 2;
        let mut b = vec![0; 42];
        b[8] = 0x0E;
        let h10 = u16::try_from(start + 8).unwrap().to_le_bytes();
        b[10..12].copy_from_slice(&h10);
        b[30..32].copy_from_slice(&h10);
        b[32..36].copy_from_slice(&u32::try_from(stream.len()).unwrap().to_le_bytes());
        b[36..38].copy_from_slice(&h10);
        b.extend_from_slice(fqn);
        b.extend_from_slice(&[0, 0]);
        b.extend(stream);
        b
    }

    fn singleton(specs: &[(u64, Vec<u8>)]) -> Vec<u8> {
        singleton_at(SPECS, specs)
    }

    /// The value bytes of a list of positions (its element tag first), each at its stored index
    /// and listing its missions as (stored index, GUID) in wire order.
    fn positions(lists: &[(u64, &[(u64, u64)])]) -> Vec<u8> {
        let mut out = vec![0x07];
        out.extend(number(lists.len() as u64));
        out.extend(number(lists.len() as u64));
        for (index, missions) in lists {
            out.extend(number(*index));
            out.push(0x01);
            out.extend(number(missions.len() as u64));
            out.extend(number(missions.len() as u64));
            for (stored, guid) in *missions {
                out.extend(number(*stored));
                out.extend(number(*guid));
            }
        }
        out
    }

    fn named<'d>(decoded: &'d Decoded, thing: &str, name: &str) -> Option<&'d Value> {
        decoded
            .facts
            .iter()
            .find(|f| f.thing == thing && f.name == name)
            .map(|f| &f.value)
    }

    #[test]
    fn live_8_0_gives_23_specs_and_counts_the_fields_it_leaves() {
        let decoded = eras(LIVE_80).unwrap();
        assert!(decoded.failed.is_empty(), "{:?}", decoded.failed);
        let mut things: Vec<&str> = decoded.facts.iter().map(|f| f.thing.as_str()).collect();
        things.dedup();
        assert_eq!(things.len(), 23);
        assert!(
            things
                .iter()
                .all(|t| t.starts_with("qstErasPrototype#400000459584dda3#"))
        );
        let undecoded: Vec<(String, u64, usize)> = decoded
            .undecoded
            .iter()
            .map(|u| (u.kind.clone(), u.field, u.objects))
            .collect();
        let era = |field, objects| ("era specs".to_owned(), field, objects);
        assert_eq!(
            undecoded,
            [
                era(0x4000_0045_9584_dda8, 9),
                era(0x4000_0045_96f3_d6f0, 23),
                era(0x4000_0045_a3fe_9d85, 23),
                era(0x4000_03d3_4928_7981, 23),
                era(0x4000_03d3_4928_7982, 22),
            ]
        );
        let motf = "qstErasPrototype#400000459584dda3#5623601407617973167";
        assert_eq!(named(&decoded, motf, "order"), Some(&json!(10)));
        assert_eq!(
            named(&decoded, motf, "name"),
            Some(&json!(836_109_873_447_238_i64))
        );
        assert_eq!(named(&decoded, motf, "visibility"), None);
        assert_eq!(
            named(&decoded, motf, "requirement"),
            Some(&json!("E000B1BCFBCBD210"))
        );
        assert_eq!(
            named(&decoded, motf, "position.6.1"),
            Some(&json!("E00038805A4CB561"))
        );
        assert_eq!(named(&decoded, motf, "position.7.1"), None);
    }

    #[test]
    fn a_rank_is_the_place_in_the_list_not_its_stored_index() {
        // Position 19 lists two missions, stored under indexes 5 and 2, in that order.
        let missions = positions(&[(
            19,
            &[(5, 0xE000_0000_0000_00BB), (2, 0xE000_0000_0000_00AA)],
        )]);
        let spec = object(&[(POSITIONS, 0x07, missions)]);
        let decoded = eras(&singleton(&[(7, spec)])).unwrap();
        let thing = "qstErasPrototype#400000459584dda3#7";
        assert_eq!(
            named(&decoded, thing, "position.19.1"),
            Some(&json!("E0000000000000BB"))
        );
        assert_eq!(
            named(&decoded, thing, "position.19.2"),
            Some(&json!("E0000000000000AA"))
        );
    }

    #[test]
    fn a_spec_that_does_not_read_gives_no_fact_and_is_named() {
        let good = object(&[(0x4000_0045_9584_dda4, 0x02, number(3))]);
        let bad = object(&[
            (0x4000_0045_9584_dda4, 0x02, number(4)),
            (0x4000_0045_9584_dda5, 0x06, vec![2, b'h', b'i']),
        ]);
        let decoded = eras(&singleton(&[(1, good), (2, bad)])).unwrap();
        assert_eq!(
            decoded.facts,
            [Fact {
                thing: "qstErasPrototype#400000459584dda3#1".to_owned(),
                name: "order".to_owned(),
                value: json!(3),
            }]
        );
        assert_eq!(
            decoded.failed,
            [(
                "qstErasPrototype#400000459584dda3#2".to_owned(),
                "field 400000459584dda5 holds no integer".to_owned()
            )]
        );
    }

    #[test]
    fn a_field_a_spec_does_not_carry_gives_no_fact() {
        let spec = object(&[(0x4000_0045_9584_dda5, 0x02, number(9))]);
        let decoded = eras(&singleton(&[(1, spec)])).unwrap();
        let names: Vec<&str> = decoded.facts.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, ["name"]);
        assert!(decoded.undecoded.is_empty(), "{:?}", decoded.undecoded);
    }

    #[test]
    fn a_singleton_without_its_map_of_specs_is_refused() {
        assert!(eras(&singleton_at(SPECS + 1, &[])).is_err());
        assert!(eras(&[0; 20]).is_err());
    }
}
