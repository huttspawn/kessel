//! `read_room`: a room .dat decoded to one record per placed instance, each holding its ids, its
//! three u8 fields, its property count and byte length, and its properties (FR-KESSEL-055).
//! Ported from the oracle's `kessel/src/area.rs`.
//!
//! The layout (01a1c429-4668 claims 18 and 19): a u32-length signature `ROOM_DAT_BINARY_FORMAT_`,
//! then the u32 offset of the instance table; there a u32 instance count and per instance the
//! magic 0xABCD1234, u8, u64 instance id, u64 asset id, u8, u32 property count, u32 property byte
//! length, u8, then the properties: a u8 type, a u32 key read little-endian (claim 20) and a
//! value. The bytes between the offset and the table, and after the last instance, are not proven,
//! so not read.

use sha2::{Digest, Sha256};

use crate::decode::{Held, Scalar, Slots, Tree, UNSIGNED, hex};
use crate::{Error, f32_at, take, u32_at, u64_at};

/// Each instance's magic, bytes 34 12 cd ab.
const MAGIC: u32 = 0xABCD_1234;
/// Where the proven header ends: the signature with its length, and the instance table's offset.
const HEADER: usize = 32;
/// A property of type t is tagged `PROPERTY` + t (FR-KESSEL-047).
const PROPERTY: u16 = 0x200;

/// A room .dat's tree, with each blob property's sha256 and bytes in read order ([`Tree::blobs`]).
///
/// # Errors
/// [`Error`] when the bytes end before, or differ from, what a room .dat's layout puts there.
pub fn read_room(b: &[u8]) -> Result<Tree, Error> {
    let (signature, _) = crate::len_text(b, 0, "signature")?;
    if signature != "ROOM_DAT_BINARY_FORMAT_" {
        return Err(Error::Layout(format!("not a room .dat: {signature:?}")));
    }
    let table = u32_at(b, 28, "instance table offset")?;
    let table = usize::try_from(table).map_err(|_| Error::Short("instance table"))?;
    let before = table
        .checked_sub(HEADER)
        .ok_or_else(|| Error::Layout(format!("the instance table at {table} is in the header")))?;
    let mut slots = Slots::new("room");
    let mut room = slots.record("room");
    let mut blobs = Vec::new();
    let count = u32_at(b, table, "instance count")?;
    let mut at = table + 4;
    for _ in 0..count {
        let magic = u32_at(b, at, "instance magic")?;
        if magic != MAGIC {
            return Err(Error::Layout(format!(
                "instance magic {magic:#010x} at {at}"
            )));
        }
        let mut instance = slots.record("instance");
        let mut unsigned = |name, int: i64| {
            instance.push(slots.id(name), Held::Value(Scalar::int(UNSIGNED, int)));
        };
        unsigned("u8_a", byte(b, at + 4)?);
        unsigned("instance_id", u64_at(b, at + 5, "instance id")?);
        unsigned("asset_id", u64_at(b, at + 13, "asset id")?);
        unsigned("u8_b", byte(b, at + 21)?);
        let properties = u32_at(b, at + 22, "property count")?;
        unsigned("property_count", i64::from(properties));
        unsigned(
            "property_byte_length",
            i64::from(u32_at(b, at + 26, "property byte length")?),
        );
        unsigned("u8_c", byte(b, at + 30)?);
        at += 31;
        for _ in 0..properties {
            let kind = take(b, at, 1, "property type")?[0];
            let key = u32_at(b, at + 1, "property key")?;
            let (value, next) = property(b, at + 5, kind, &mut blobs)?;
            instance.push(u64::from(key), Held::Value(value));
            at = next;
        }
        room.push(slots.id("instance"), Held::Child(instance));
    }
    Ok(Tree {
        root: room,
        slots,
        unread: before + (b.len() - at),
        blobs,
    })
}

/// The byte at `at`.
fn byte(b: &[u8], at: usize) -> Result<i64, Error> {
    Ok(i64::from(take(b, at, 1, "u8")?[0]))
}

/// A property value of `kind` at `at`, tagged 0x200 + `kind`, and the offset after it: 0 a bool
/// (one byte); 1 to 3 a u32; 4 an f32; 5 a u64; 6 a vec3; 7 a vec4; 8 UTF-16 text after its u32
/// byte length; 9 a blob after its u32 byte length, held as its sha256, which goes into `blobs`
/// with its bytes.
fn property(
    b: &[u8],
    at: usize,
    kind: u8,
    blobs: &mut Vec<(String, Vec<u8>)>,
) -> Result<(Scalar, usize), Error> {
    let tag = PROPERTY + u16::from(kind);
    let floats = |n: usize| -> Result<Vec<f64>, Error> {
        (0..n).map(|i| f32_at(b, at + 4 * i, "f32")).collect()
    };
    let sized = |what| -> Result<&[u8], Error> {
        let len = u32_at(b, at, what)?;
        take(
            b,
            at + 4,
            usize::try_from(len).map_err(|_| Error::Short(what))?,
            what,
        )
    };
    Ok(match kind {
        0 => (Scalar::int(tag, byte(b, at)?), at + 1),
        1..=3 => (Scalar::int(tag, i64::from(u32_at(b, at, "u32")?)), at + 4),
        4 => (
            Scalar {
                tag,
                real: Some(f32_at(b, at, "f32")?),
                ..Scalar::default()
            },
            at + 4,
        ),
        5 => (Scalar::int(tag, u64_at(b, at, "u64")?), at + 8),
        6 | 7 => {
            let v = floats(usize::from(kind) - 3)?;
            let scalar = Scalar {
                tag,
                xyz: Some([v[0], v[1], v[2]]),
                w: v.get(3).copied(),
                ..Scalar::default()
            };
            (scalar, at + 4 * v.len())
        }
        8 => {
            let units = sized("UTF-16 text")?;
            if units.len() % 2 != 0 {
                return Err(Error::Layout(format!(
                    "UTF-16 text of {} bytes at {at}",
                    units.len()
                )));
            }
            let text = char::decode_utf16(
                units
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|u| u16::from_le_bytes(*u)),
            )
            .collect::<Result<String, _>>()
            .map_err(|e| Error::Layout(format!("UTF-16 text at {at}: {e}")))?;
            let next = at + 4 + units.len();
            (
                Scalar::text(tag, text.trim_end_matches('\0').to_owned()),
                next,
            )
        }
        9 => {
            let blob = sized("blob")?;
            let next = at + 4 + blob.len();
            // The text `ByteStore::put` gives these bytes: their sha256 in lowercase hex.
            let hash = hex(&Sha256::digest(blob));
            blobs.push((hash.clone(), blob.to_vec()));
            (Scalar::text(tag, hash), next)
        }
        other => {
            return Err(Error::Layout(format!("property type {other} at {at}")));
        }
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn prop(out: &mut Vec<u8>, kind: u8, key: u32, value: &[u8]) {
        out.push(kind);
        out.extend_from_slice(&key.to_le_bytes());
        out.extend_from_slice(value);
    }

    fn floats(fs: &[f32]) -> Vec<u8> {
        fs.iter().flat_map(|f| f.to_le_bytes()).collect()
    }

    /// A room of one instance holding one property of each type, with `gap` bytes before its
    /// instance table and `tail` after it.
    fn room(gap: usize, tail: usize) -> Vec<u8> {
        let mut props = Vec::new();
        prop(&mut props, 0, 1, &[1]);
        prop(&mut props, 3, 2, &6_u32.to_le_bytes());
        prop(&mut props, 4, 3, &4.5_f32.to_le_bytes());
        prop(&mut props, 5, 4, &9_u64.to_le_bytes());
        prop(&mut props, 6, 0x4f77_e269, &floats(&[1.0, 2.0, 3.0]));
        prop(&mut props, 7, 5, &floats(&[1.0, 2.0, 3.0, 4.0]));
        let script: Vec<u8> = "hyd.a\0"
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect();
        let mut s = u32::try_from(script.len()).unwrap().to_le_bytes().to_vec();
        s.extend_from_slice(&script);
        prop(&mut props, 8, 6, &s);
        prop(&mut props, 9, 0xa3ab_26ae, &[2, 0, 0, 0, 0xaa, 0xbb]);
        let mut d = Vec::new();
        d.extend_from_slice(&24_u32.to_le_bytes());
        d.extend_from_slice(b"ROOM_DAT_BINARY_FORMAT_\0");
        d.extend_from_slice(&u32::try_from(HEADER + gap).unwrap().to_le_bytes());
        d.resize(HEADER + gap, 0xEE);
        d.extend_from_slice(&1_u32.to_le_bytes());
        d.extend_from_slice(&MAGIC.to_le_bytes());
        d.push(0x11);
        d.extend_from_slice(&7_u64.to_le_bytes());
        d.extend_from_slice(&8_u64.to_le_bytes());
        d.push(0x22);
        d.extend_from_slice(&8_u32.to_le_bytes());
        d.extend_from_slice(&u32::try_from(props.len()).unwrap().to_le_bytes());
        d.push(0x33);
        d.extend_from_slice(&props);
        d.resize(d.len() + tail, 0xEE);
        d
    }

    #[test]
    fn reads_an_instance_and_each_property_type() {
        let d = room(3, 2);
        let tree = read_room(&d).unwrap();
        assert_eq!(tree.unread, 5);
        let mut slots = Slots::new("room");
        let values: Vec<(u64, u16, Option<i64>)> = tree
            .root
            .values()
            .into_iter()
            .map(|(field, v)| (field, v.tag, v.int))
            .collect();
        assert_eq!(
            values[..7],
            [
                (slots.id("u8_a"), UNSIGNED, Some(0x11)),
                (slots.id("instance_id"), UNSIGNED, Some(7)),
                (slots.id("asset_id"), UNSIGNED, Some(8)),
                (slots.id("u8_b"), UNSIGNED, Some(0x22)),
                (slots.id("property_count"), UNSIGNED, Some(8)),
                (slots.id("property_byte_length"), UNSIGNED, Some(107)),
                (slots.id("u8_c"), UNSIGNED, Some(0x33)),
            ]
        );
        let props: Vec<(u64, u16)> = values[7..].iter().map(|v| (v.0, v.1)).collect();
        assert_eq!(
            props,
            [
                (1, 0x200),
                (2, 0x203),
                (3, 0x204),
                (4, 0x205),
                (0x4f77_e269, 0x206),
                (5, 0x207),
                (6, 0x208),
                (0xa3ab_26ae, 0x209)
            ]
        );
        let all = tree.root.values();
        assert_eq!(all[9].1.real, Some(4.5));
        assert_eq!(all[11].1.xyz, Some([1.0, 2.0, 3.0]));
        assert_eq!(
            (all[12].1.xyz, all[12].1.w),
            (Some([1.0, 2.0, 3.0]), Some(4.0))
        );
        assert_eq!(all[13].1.text.as_deref(), Some("hyd.a"));
        let blob = all[14].1.text.as_deref().unwrap();
        assert_eq!(blob, hex(&Sha256::digest([0xaa, 0xbb])));
        assert_eq!(tree.blobs(), [(blob.to_owned(), vec![0xaa, 0xbb])]);
    }

    #[test]
    fn a_bad_magic_or_property_type_is_refused() {
        let d = room(0, 0);
        let mut bad = d.clone();
        bad[HEADER + 4] ^= 1;
        assert!(read_room(&bad).is_err());
        let mut bad = d;
        let first_property = HEADER + 4 + 31;
        bad[first_property] = 10;
        assert!(read_room(&bad).is_err());
    }

    #[test]
    fn a_table_inside_the_header_is_refused() {
        let mut d = room(0, 0);
        d[28..32].copy_from_slice(&4_u32.to_le_bytes());
        assert!(read_room(&d).is_err());
    }
}
