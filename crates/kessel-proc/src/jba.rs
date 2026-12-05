//! `read_jba`: an animation (.jba, magic JAWB) decoded to its header, its blocks, its track records
//! and its bone-name table where it has one, its key data kept as a buffer (FR-KESSEL-065). Ported
//! from `walk` in `kessel-discovery/examples/jawb_census.py` on the `research/decode3-models`
//! branch, the bone-name table from `jawb_names` in `anim_rig.py` beside it.
//!
//! The layout (RESEARCH 01a1c412-d675 claims[4]; all 91,109 live files walk to the last byte):
//! 'JAWB', u32 version 2; f32 length in seconds at 0x10, f32 fps at 0x14, u32 block count at 0x18,
//! u32 track count at 0x30. The block table at 0x50 holds a u32 start frame and a u32 size per
//! block, 8 bytes each as the census reads them (its note's 16 is the table's room: the next 8 x
//! blocks bytes are zero in every live file). Track records start 8 bytes past align128(0x50 + 16 x
//! blocks), 48 bytes each: f32[3] translation stride, translation base, rotation stride and
//! rotation base. The key data starts at align128(the records' end - 8): per block a 16-byte head
//! whose u32 at 8 is the track count, then per track a rotation and a translation key count (16
//! bytes each, the count at 8, none past the block's frames), then per track its rotation keys (6
//! bytes each, padded to 4) and translation keys (4 bytes each), the block padded to 128; then the
//! root motion, its f32 fps at 0x10 the header's, its key counts at 0x48 and 0x58 and its keys from
//! 0x60. The key data is a buffer. After it, 8 bytes; then, where the u32 8 bytes on is the track
//! count, a bone-name table: that count, a u32, three u64 offsets from its start (an index table,
//! the name offsets, the names), and the names, NUL-terminated, each at its u32 offset. The
//! header's other bytes, the table's u32 and index table, and anything else after the key data are
//! unread.

use kessel_spice::ByteStore;

use crate::decode::{Held, Node, Scalar, Slots, TEXT, Tree, UNSIGNED};
use crate::{Error, Spans, f32_at, size, take, text_at, u32_at, u64_at};

const VERSION: u32 = 2;
const BLOCKS: usize = 0x50;
const TRACK: usize = 48;

fn align128(at: usize) -> usize {
    (at + 127) & !127
}

fn unsigned(n: u32) -> Held {
    Held::Value(Scalar::int(UNSIGNED, i64::from(n)))
}

/// An animation's tree.
pub(crate) fn read_jba(b: &[u8], _: &ByteStore) -> Result<Tree, Error> {
    let magic = take(b, 0, 4, "magic")?;
    let version = u32_at(b, 4, "version")?;
    if magic != b"JAWB" || version != VERSION {
        return Err(Error::Layout(format!(
            "not a JAWB v2 animation: {magic:02x?} {version}"
        )));
    }
    let mut spans = Spans::default();
    let mut slots = Slots::new("jba");
    let (length, fps) = (f32_at(b, 0x10, "length")?, f32_at(b, 0x14, "fps")?);
    let (blocks, tracks) = (
        u32_at(b, 0x18, "block count")?,
        u32_at(b, 0x30, "track count")?,
    );
    for (at, n) in [(0, 8), (0x10, 12), (0x30, 4)] {
        spans.read(at, n);
    }
    let mut header = slots.record("header");
    header.push(slots.id("version"), unsigned(version));
    header.push(slots.id("length"), Held::Value(Scalar::real(length)));
    header.push(slots.id("fps"), Held::Value(Scalar::real(fps)));
    header.push(slots.id("block_count"), unsigned(blocks));
    header.push(slots.id("track_count"), unsigned(tracks));
    let mut jba = slots.record("jba");
    jba.push(slots.id("header"), Held::Child(header));
    let (blocks, tracks) = (size(blocks, "block count")?, size(tracks, "track count")?);
    let mut starts = Vec::with_capacity(blocks.min(1 << 12));
    for i in 0..blocks {
        let mut block = slots.record("block");
        let start = u32_at(b, BLOCKS + 8 * i, "block start frame")?;
        starts.push(start);
        block.push(slots.id("start_frame"), unsigned(start));
        block.push(
            slots.id("size"),
            unsigned(u32_at(b, BLOCKS + 8 * i + 4, "block size")?),
        );
        jba.push(slots.id("block"), Held::Child(block));
    }
    let records = align128(BLOCKS + 16 * blocks) + 8;
    for i in 0..tracks {
        jba.push(
            slots.id("track"),
            Held::Child(track(b, records + TRACK * i, &mut slots)?),
        );
    }
    // The table, its room, the records and their padding are read with the key data.
    let keys = align128(records + TRACK * tracks - 8);
    let end = walk(
        b,
        keys,
        tracks,
        &starts,
        (length * fps).round_ties_even(),
        fps,
    )?;
    spans.read(BLOCKS, end - BLOCKS);
    let mut buffer = slots.record("key_data");
    for (name, n) in [("offset", keys), ("size", end - keys)] {
        let n = i64::try_from(n).map_err(|_| Error::Short("key data"))?;
        buffer.push(slots.id(name), Held::Value(Scalar::int(UNSIGNED, n)));
    }
    jba.push(slots.id("key_data"), Held::Child(buffer));
    if let Some(names) = bone_names(b, end, tracks, &mut slots, &mut spans)? {
        jba.push(slots.id("bone_names"), Held::Child(names));
    }
    Ok(Tree {
        root: jba,
        slots,
        unread: spans.unread(b.len()),
    })
}

fn track(b: &[u8], at: usize, slots: &mut Slots) -> Result<Node, Error> {
    let mut track = slots.record("track");
    for (i, name) in [
        "translation_stride",
        "translation_base",
        "rotation_stride",
        "rotation_base",
    ]
    .into_iter()
    .enumerate()
    {
        for j in 0..3 {
            let v = f32_at(b, at + 12 * i + 4 * j, "track record")?;
            track.push(slots.id(name), Held::Value(Scalar::real(v)));
        }
    }
    Ok(track)
}

/// Walks the blocks and the root motion from `at`, checking each block's track count and that no
/// key count passes its block's frames (the last block runs to `frames` + 1), to the root
/// motion's last key; gives where that is.
fn walk(
    b: &[u8],
    mut at: usize,
    tracks: usize,
    starts: &[u32],
    frames: f64,
    fps: f64,
) -> Result<usize, Error> {
    for (i, start) in starts.iter().enumerate() {
        let block = match starts.get(i + 1) {
            Some(next) => f64::from(*next) - f64::from(*start) + 1.0,
            None => frames + 1.0 - f64::from(*start),
        };
        if size(u32_at(b, at + 8, "block head")?, "block head")? != tracks {
            return Err(Error::Layout(format!(
                "block {i}'s head is not {tracks} tracks"
            )));
        }
        let mut counts = Vec::with_capacity(2 * tracks.min(1 << 12));
        for k in 0..2 * tracks {
            let n = u32_at(b, at + 16 + 16 * k + 8, "key count")?;
            if f64::from(n) > block {
                return Err(Error::Layout(format!(
                    "block {i}: {n} keys in {block} frames"
                )));
            }
            counts.push(size(n, "key count")?);
        }
        at += 16 + 32 * tracks;
        for [rotations, translations] in counts.as_chunks::<2>().0 {
            at = (at + 6 * rotations + 3) & !3;
            at += 4 * translations;
        }
        at = align128(at);
    }
    let root = f32_at(b, at + 0x10, "root motion fps")?;
    if (root - fps).abs() > 1e-3 {
        return Err(Error::Layout(format!(
            "root motion at {root} fps, not {fps}"
        )));
    }
    let rotations = size(u32_at(b, at + 0x48, "root rotation keys")?, "root keys")?;
    let translations = size(u32_at(b, at + 0x58, "root translation keys")?, "root keys")?;
    let end = ((at + 0x60 + 6 * rotations + 3) & !3) + 4 * translations;
    take(b, end, 0, "key data")?;
    Ok(end)
}

/// The bone-name table after the key data's end and its 8 bytes, where its count is `tracks`.
fn bone_names(
    b: &[u8],
    end: usize,
    tracks: usize,
    slots: &mut Slots,
    spans: &mut Spans,
) -> Result<Option<Node>, Error> {
    let left = b.len() - end;
    if left >= 8 {
        spans.read(end, 8);
    }
    let at = end + 8;
    if left <= 16 || size(u32_at(b, at, "bone count")?, "bone count")? != tracks {
        return Ok(None);
    }
    let offset = |o: usize| -> Result<usize, Error> {
        Ok(at.saturating_add(size(
            u64_at(b, o, "bone-name table")?.cast_unsigned(),
            "offset",
        )?))
    };
    let (offsets, names) = (offset(at + 16)?, offset(at + 24)?);
    spans.read(at, 4);
    spans.read(at + 16, 16);
    spans.read(offsets, 4 * tracks);
    let mut table = slots.record("bone_names");
    for i in 0..tracks {
        let from = names.saturating_add(size(u32_at(b, offsets + 4 * i, "name offset")?, "name")?);
        let (name, nul) = text_at(b, from, "bone name")?;
        spans.read(from, nul + 1 - from);
        table.push(slots.id("name"), Held::Value(Scalar::text(TEXT, name)));
    }
    Ok(Some(table))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn put(d: &mut Vec<u8>, at: usize, bytes: &[u8]) {
        if d.len() < at + bytes.len() {
            d.resize(at + bytes.len(), 0);
        }
        d[at..at + bytes.len()].copy_from_slice(bytes);
    }

    /// An animation of one block and one track, 1 s at 2 fps, its key data at 0x100 to 0x1EC, then
    /// its 8 bytes and, with `names`, a bone-name table of one name.
    fn jba(names: bool) -> Vec<u8> {
        let mut d = Vec::new();
        put(&mut d, 0, b"JAWB");
        put(&mut d, 4, &2_u32.to_le_bytes());
        put(&mut d, 0x10, &1.0_f32.to_le_bytes());
        put(&mut d, 0x14, &2.0_f32.to_le_bytes());
        put(&mut d, 0x18, &1_u32.to_le_bytes());
        put(&mut d, 0x30, &1_u32.to_le_bytes());
        put(&mut d, 0x40, &u32::MAX.to_le_bytes());
        put(&mut d, 0x54, &99_u32.to_le_bytes());
        put(&mut d, 0x88, &0.5_f32.to_le_bytes());
        put(&mut d, 0x108, &1_u32.to_le_bytes());
        put(&mut d, 0x118, &2_u32.to_le_bytes());
        put(&mut d, 0x128, &1_u32.to_le_bytes());
        put(&mut d, 0x190, &2.0_f32.to_le_bytes());
        put(&mut d, 0x1C8, &1_u32.to_le_bytes());
        put(&mut d, 0x1D8, &1_u32.to_le_bytes());
        put(&mut d, 0x1EC, &[0; 8]);
        if names {
            let at = 0x1F4;
            put(&mut d, at, &1_u32.to_le_bytes());
            put(&mut d, at + 16, &32_u64.to_le_bytes());
            put(&mut d, at + 24, &36_u64.to_le_bytes());
            put(&mut d, at + 32, &0_u32.to_le_bytes());
            put(&mut d, at + 36, b"Pelvis\0");
        }
        d
    }

    fn ints(tree: &Tree, name: &str) -> Vec<i64> {
        let id = Slots::new("jba").id(name);
        tree.root
            .values()
            .into_iter()
            .filter(|(f, _)| *f == id)
            .filter_map(|(_, v)| v.int)
            .collect()
    }

    #[test]
    fn walks_to_the_key_data_end_and_keeps_it_as_a_buffer() {
        let tree = read_jba(&jba(false), &ByteStore::new("unused")).unwrap();
        assert_eq!(ints(&tree, "offset"), [0x100]);
        // The block's size, then the key data's.
        assert_eq!(ints(&tree, "size"), [99, 0x1EC - 0x100]);
        assert_eq!(ints(&tree, "start_frame"), [0]);
        let id = Slots::new("jba").id("translation_stride");
        let stride: Vec<Option<f64>> = tree
            .root
            .values()
            .into_iter()
            .filter(|(f, _)| *f == id)
            .map(|(_, v)| v.real)
            .collect();
        assert_eq!(stride, [Some(0.5), Some(0.0), Some(0.0)]);
        // The header's bytes 8-0x10, 0x1C-0x30 and 0x34-0x50.
        assert_eq!(tree.unread, 8 + 20 + 28);
    }

    #[test]
    fn reads_a_bone_name_table_after_the_key_data() {
        let tree = read_jba(&jba(true), &ByteStore::new("unused")).unwrap();
        let names: Vec<&str> = tree
            .root
            .values()
            .into_iter()
            .filter_map(|(_, v)| v.text.as_deref())
            .collect();
        assert_eq!(names, ["Pelvis"]);
        assert_eq!(tree.unread, 8 + 20 + 28 + 4 + 8);
    }

    #[test]
    fn a_block_head_without_the_track_count_is_refused() {
        let mut d = jba(false);
        put(&mut d, 0x108, &2_u32.to_le_bytes());
        assert!(read_jba(&d, &ByteStore::new("unused")).is_err());
    }
}
