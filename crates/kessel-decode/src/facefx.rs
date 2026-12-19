//! `read_facefx`: a `FaceFX` file (.fxe and .fxa, magic FACE) decoded to its header, its class and
//! name tables, and its animation groups, animations and curves (FR-KESSEL-057). Ported from
//! `kessel-discovery/examples/fxe_census.py` on the `research/decode3-models` branch.
//!
//! The layout (RESEARCH 01a1c412-d675 claims[6]; str32 is a u32 length, at most 4,096, then the
//! bytes, kept without their trailing NULs): 'FACE', a u32 version, a u32, the licensee and project
//! (str32), a u32 and a u16. A u32 class count and per class a u32 id, a u32, its str32 name and a
//! u16 version. A u32 name count and the names (str32). Two u32s, then a u32 group count and per
//! group a u32 name index and a u32 animation count; per animation a u32 name index, a u32 curve
//! count and per curve a u32 name index and u32 flags; a u32 key count and the key pool, 16 bytes a
//! key (f32 time, value, slope in and slope out), a buffer; the curve count again and each curve's
//! u32 key count, summing to the key count; f32 start and end times; and a 16-byte tail of four i32
//! (0, 0, 0, -1 on the live install). A name index is below the name count.
//!
//! 4,458 of the 4,480 live files read to their last byte. The header always reads; a later section
//! (the class table, the name table, or the groups from the two u32s before them) that does not
//! read is left out of the tree, and its bytes and every byte after it are unread: 21 live files'
//! groups do not read (a first animation's name index past the names) and 1 file's class table does
//! not (a name length past 4,096).

use crate::decode::{Held, Node, SIGNED, Scalar, Slots, TEXT, Tree, UNSIGNED};
use crate::{Cursor, Error, len_text, size, take, u32_at};

/// The longest string the layout reads.
const LONGEST: u32 = 4096;
/// A key's length in the key pool.
const KEY: usize = 16;

/// A `FaceFX` file's tree.
///
/// # Errors
/// [`Error`] when the bytes end before, or differ from, what a `FaceFX` file's layout puts there.
pub fn read_facefx(b: &[u8]) -> Result<Tree, Error> {
    let magic = take(b, 0, 4, "magic")?;
    if magic != b"FACE" {
        return Err(Error::Layout(format!("not a FaceFX file: {magic:02x?}")));
    }
    let mut c = Cursor { b, at: 4 };
    let mut slots = Slots::new("facefx");
    let mut facefx = slots.record("facefx");
    let header = header(&mut c, &mut slots)?;
    facefx.push(slots.id("header"), Held::Child(header));
    let mut names = 0;
    for section in [classes, name_table, groups] {
        let start = c.at;
        match section(&mut c, &mut slots, &mut names) {
            Ok(facts) => {
                for (field, held) in facts {
                    facefx.push(field, held);
                }
            }
            Err(_) => {
                return Ok(Tree {
                    root: facefx,
                    slots,
                    unread: b.len() - start,
                    blobs: Vec::new(),
                });
            }
        }
    }
    Ok(Tree {
        root: facefx,
        slots,
        unread: b.len() - c.at,
        blobs: Vec::new(),
    })
}

/// A section's facts of the root, each its field and what it holds.
type Facts = Vec<(u64, Held)>;

/// A str32 as a text value.
fn str32(c: &mut Cursor, what: &'static str) -> Result<Held, Error> {
    let len = u32_at(c.b, c.at, what)?;
    if len > LONGEST {
        return Err(Error::Layout(format!("{what}: a string length of {len}")));
    }
    let (text, end) = len_text(c.b, c.at, what)?;
    c.at = end;
    Ok(Held::Value(Scalar::text(TEXT, text)))
}

/// A name index, below the name count.
fn name_index(c: &mut Cursor, names: u32, what: &'static str) -> Result<Held, Error> {
    let index = c.u32(what)?;
    if index >= names {
        return Err(Error::Layout(format!("{what} {index} of {names} names")));
    }
    Ok(Held::unsigned(index))
}

fn header(c: &mut Cursor, slots: &mut Slots) -> Result<Node, Error> {
    let mut header = slots.record("header");
    header.push(slots.id("version"), Held::unsigned(c.u32("version")?));
    header.push(slots.id("u32_a"), Held::unsigned(c.u32("header")?));
    header.push(slots.id("licensee"), str32(c, "licensee")?);
    header.push(slots.id("project"), str32(c, "project")?);
    header.push(slots.id("u32_b"), Held::unsigned(c.u32("header")?));
    header.push(slots.id("u16_a"), Held::unsigned(c.u16("header")?.into()));
    Ok(header)
}

fn classes(c: &mut Cursor, slots: &mut Slots, _: &mut u32) -> Result<Facts, Error> {
    let mut table = slots.record("class_table");
    for _ in 0..c.u32("class count")? {
        let mut class = slots.record("class");
        class.push(slots.id("id"), Held::unsigned(c.u32("class id")?));
        class.push(slots.id("u32_a"), Held::unsigned(c.u32("class")?));
        class.push(slots.id("name"), str32(c, "class name")?);
        class.push(
            slots.id("version"),
            Held::unsigned(c.u16("class version")?.into()),
        );
        table.push(slots.id("class"), Held::Child(class));
    }
    Ok(vec![(slots.id("class_table"), Held::Child(table))])
}

fn name_table(c: &mut Cursor, slots: &mut Slots, names: &mut u32) -> Result<Facts, Error> {
    let mut table = slots.record("name_table");
    *names = c.u32("name count")?;
    for _ in 0..*names {
        table.push(slots.id("name"), str32(c, "name")?);
    }
    Ok(vec![(slots.id("name_table"), Held::Child(table))])
}

fn groups(c: &mut Cursor, slots: &mut Slots, names: &mut u32) -> Result<Facts, Error> {
    let mut facts = vec![
        (
            slots.id("u32_a"),
            Held::unsigned(c.u32("before the groups")?),
        ),
        (
            slots.id("u32_b"),
            Held::unsigned(c.u32("before the groups")?),
        ),
    ];
    for _ in 0..c.u32("group count")? {
        let mut group = slots.record("group");
        group.push(slots.id("name"), name_index(c, *names, "group name index")?);
        for _ in 0..c.u32("animation count")? {
            let animation = animation(c, slots, *names)?;
            group.push(slots.id("animation"), Held::Child(animation));
        }
        facts.push((slots.id("group"), Held::Child(group)));
    }
    Ok(facts)
}

fn animation(c: &mut Cursor, slots: &mut Slots, names: u32) -> Result<Node, Error> {
    let mut animation = slots.record("animation");
    animation.push(
        slots.id("name"),
        name_index(c, names, "animation name index")?,
    );
    let count = c.u32("curve count")?;
    let mut curves = Vec::new();
    for _ in 0..count {
        let mut curve = slots.record("curve");
        curve.push(slots.id("name"), name_index(c, names, "curve name index")?);
        curve.push(slots.id("flags"), Held::unsigned(c.u32("curve flags")?));
        curves.push(curve);
    }
    let keys = c.u32("key count")?;
    let pool = size(keys, "key pool")?.saturating_mul(KEY);
    let mut buffer = slots.record("key_pool");
    for (name, n) in [("offset", c.at), ("size", pool)] {
        let n = i64::try_from(n).map_err(|_| Error::Short("key pool"))?;
        buffer.push(slots.id(name), Held::Value(Scalar::int(UNSIGNED, n)));
    }
    c.bytes(pool, "key pool")?;
    let again = c.u32("curve count")?;
    if again != count {
        return Err(Error::Layout(format!("curve counts {count} and {again}")));
    }
    let mut owned = 0_u64;
    for mut curve in curves {
        let n = c.u32("curve key count")?;
        owned += u64::from(n);
        curve.push(slots.id("keys"), Held::unsigned(n));
        animation.push(slots.id("curve"), Held::Child(curve));
    }
    if owned != u64::from(keys) {
        return Err(Error::Layout(format!("curves own {owned} of {keys} keys")));
    }
    animation.push(slots.id("key_pool"), Held::Child(buffer));
    for time in ["start_time", "end_time"] {
        animation.push(slots.id(time), Held::Value(Scalar::real(c.f32(time)?)));
    }
    for _ in 0..4 {
        let word = c.u32("tail")?.cast_signed();
        let word = Scalar::int(SIGNED, i64::from(word));
        animation.push(slots.id("tail"), Held::Value(word));
    }
    Ok(animation)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::decode::REAL;

    fn u32s(out: &mut Vec<u8>, words: &[u32]) {
        for w in words {
            out.extend_from_slice(&w.to_le_bytes());
        }
    }

    fn str32(out: &mut Vec<u8>, s: &str) {
        u32s(out, &[u32::try_from(s.len()).unwrap()]);
        out.extend_from_slice(s.as_bytes());
    }

    /// A file of one class, names "g", "a" and "Oat", and one group of one animation of one curve
    /// owning two keys, whose first animation's name index is `index`.
    fn fxe(index: u32) -> Vec<u8> {
        let mut d = b"FACE".to_vec();
        u32s(&mut d, &[1720, 0]);
        str32(&mut d, "Bioware Edmonton");
        str32(&mut d, "swtor");
        u32s(&mut d, &[0]);
        d.extend_from_slice(&0_u16.to_le_bytes());
        u32s(&mut d, &[1, 7, 1]);
        str32(&mut d, "FxAnim");
        d.extend_from_slice(&3_u16.to_le_bytes());
        u32s(&mut d, &[3]);
        for name in ["g", "a", "Oat"] {
            str32(&mut d, name);
        }
        u32s(&mut d, &[0, 0, 1, 0, 1, index, 1, 2, 0, 2]);
        d.resize(d.len() + 2 * KEY, 0x11);
        u32s(&mut d, &[1, 2]);
        for f in [0.25_f32, 1.5] {
            d.extend_from_slice(&f.to_le_bytes());
        }
        u32s(&mut d, &[0, 0, 0, u32::MAX]);
        d
    }

    #[test]
    fn reads_to_the_last_byte_with_the_key_pool_as_offset_and_size() {
        let d = fxe(1);
        let tree = read_facefx(&d).unwrap();
        assert_eq!(tree.unread, 0);
        let values = tree.root.values();
        let mut slots = Slots::new("facefx");
        let one = |name: &str, slots: &mut Slots| {
            let id = slots.id(name);
            values
                .iter()
                .filter(|v| v.0 == id)
                .map(|v| v.1.clone())
                .collect::<Vec<_>>()
        };
        let pool = d.len() - 16 - 8 - 8 - 2 * KEY;
        assert_eq!(
            one("offset", &mut slots)[0].int,
            Some(i64::try_from(pool).unwrap())
        );
        assert_eq!(one("size", &mut slots)[0].int, Some(32));
        assert_eq!(one("keys", &mut slots)[0].int, Some(2));
        let tail: Vec<(u16, Option<i64>)> = one("tail", &mut slots)
            .iter()
            .map(|v| (v.tag, v.int))
            .collect();
        assert_eq!(
            tail,
            [
                (SIGNED, Some(0)),
                (SIGNED, Some(0)),
                (SIGNED, Some(0)),
                (SIGNED, Some(-1))
            ]
        );
        let start = &one("start_time", &mut slots)[0];
        assert_eq!((start.tag, start.real), (REAL, Some(0.25)));
    }

    #[test]
    fn groups_that_do_not_read_are_unread_from_the_two_words_before_them() {
        let d = fxe(9);
        let tree = read_facefx(&d).unwrap();
        assert_eq!(tree.unread, 10 * 4 + 2 * KEY + 2 * 4 + 8 + 16);
        assert!(read_facefx(&d[..20]).is_err());
    }
}
