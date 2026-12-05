//! `read_area`: an area.dat decoded to one record holding its room names, and its assets, each a
//! record of its id and path (FR-KESSEL-054). Ported from the oracle's `kessel/src/area.rs`.
//!
//! The layout (01a1c429-4668 claim 11): a u32-length signature `AREA_DAT_BINARY_FORMAT_` from
//! byte 4, a u32 version, section offsets at 0x20 and 0x24; at 0x56 a u32 room count and that many
//! u32-length room names; then a u32 asset count and per asset a u64 id, a u32 length counting the
//! NUL, and the path. The asset table ends exactly at the second section offset. The bytes from
//! 0x28 to 0x56, and from the second section offset to the end, are not proven, so not read.

use kessel_spice::ByteStore;

use crate::decode::{Held, Scalar, Slots, TEXT, Tree, UNSIGNED};
use crate::{Error, len_text, u32_at, u64_at};

/// Where the second section offset is.
const SECOND_SECTION: usize = 0x24;
/// Where the proven header ends: the signature with its length, the version and the two offsets.
const HEADER: usize = 0x28;
/// Where the room list starts.
const ROOMS: usize = 0x56;

/// An area.dat's tree.
pub(crate) fn read_area(b: &[u8], _: &ByteStore) -> Result<Tree, Error> {
    let (signature, _) = len_text(b, 0, "signature")?;
    if signature != "AREA_DAT_BINARY_FORMAT_" {
        return Err(Error::Layout(format!("not an area.dat: {signature:?}")));
    }
    let end = u32_at(b, SECOND_SECTION, "second section offset")?;
    let end = usize::try_from(end).map_err(|_| Error::Short("second section"))?;
    let mut slots = Slots::new("area");
    let mut area = slots.record("area");
    let rooms = u32_at(b, ROOMS, "room count")?;
    let mut at = ROOMS + 4;
    for _ in 0..rooms {
        let (room, next) = len_text(b, at, "room name")?;
        area.push(slots.id("room"), Held::Value(Scalar::text(TEXT, room)));
        at = next;
    }
    let assets = u32_at(b, at, "asset count")?;
    at += 4;
    for _ in 0..assets {
        let mut asset = slots.record("asset");
        let id = u64_at(b, at, "asset id")?;
        asset.push(slots.id("id"), Held::Value(Scalar::int(UNSIGNED, id)));
        let (path, next) = len_text(b, at + 8, "asset path")?;
        asset.push(slots.id("path"), Held::Value(Scalar::text(TEXT, path)));
        area.push(slots.id("asset"), Held::Child(asset));
        at = next;
    }
    if at != end {
        return Err(Error::Layout(format!(
            "the asset table ends at {at}, not at the second section offset {end}"
        )));
    }
    Ok(Tree {
        root: area,
        slots,
        unread: (ROOMS - HEADER) + (b.len() - end),
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn len_str(out: &mut Vec<u8>, s: &str) {
        out.extend_from_slice(&u32::try_from(s.len() + 1).unwrap().to_le_bytes());
        out.extend_from_slice(s.as_bytes());
        out.push(0);
    }

    /// An area.dat of two rooms and one asset, with `tail` bytes of a second section.
    fn area(tail: usize) -> Vec<u8> {
        let mut d = Vec::new();
        len_str(&mut d, "AREA_DAT_BINARY_FORMAT_");
        d.resize(ROOMS, 0);
        d.extend_from_slice(&2_u32.to_le_bytes());
        len_str(&mut d, "default_01");
        len_str(&mut d, "hutta_west");
        d.extend_from_slice(&1_u32.to_le_bytes());
        d.extend_from_slice(&0x4000_0000_0000_0007_u64.to_le_bytes());
        len_str(&mut d, "\\spn\\codex\\species\\hutt.spn_p");
        let end = u32::try_from(d.len()).unwrap();
        d[SECOND_SECTION..HEADER].copy_from_slice(&end.to_le_bytes());
        d.resize(d.len() + tail, 0xEE);
        d
    }

    #[test]
    fn reads_rooms_and_assets_in_file_order() {
        let tree = read_area(&area(5), &ByteStore::new("unused")).unwrap();
        let values: Vec<(u64, Option<&str>, Option<i64>)> = tree
            .root
            .values()
            .into_iter()
            .map(|(field, v)| (field, v.text.as_deref(), v.int))
            .collect();
        let mut slots = Slots::new("area");
        let (room, id, path) = (slots.id("room"), slots.id("id"), slots.id("path"));
        assert_eq!(
            values,
            [
                (room, Some("default_01"), None),
                (room, Some("hutta_west"), None),
                (id, None, Some(0x4000_0000_0000_0007)),
                (path, Some(r"\spn\codex\species\hutt.spn_p"), None),
            ]
        );
        assert_eq!(tree.unread, (ROOMS - HEADER) + 5);
    }

    #[test]
    fn an_asset_table_that_misses_the_second_section_is_refused() {
        let mut d = area(0);
        d[SECOND_SECTION] += 1;
        d.push(0);
        assert!(read_area(&d, &ByteStore::new("unused")).is_err());
    }

    #[test]
    fn a_room_dat_is_not_an_area() {
        let mut d = Vec::new();
        len_str(&mut d, "ROOM_DAT_BINARY_FORMAT_");
        d.resize(0x80, 0);
        assert!(read_area(&d, &ByteStore::new("unused")).is_err());
        assert!(read_area(b"\x04\0\0\0nope", &ByteStore::new("unused")).is_err());
    }
}
