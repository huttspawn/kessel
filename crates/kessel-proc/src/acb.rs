//! `read_acb`: a voice-over container decoded to a record per entry, holding its name, size and
//! offset (FR-KESSEL-063). Ported from `kessel-discovery/examples/acb_reader.py` on the
//! research/decode3-media branch.
//!
//! The layout (RESEARCH 01a1c3eb-f299 claims[21]): a `BioWare` container, not a CRIWARE ACB. A u64
//! count, then per entry a NUL-terminated name, a u64 size and a u64 offset, then the entries'
//! wems back to back: each starts with RIFF, its RIFF size plus 8 is its entry's size, and taken
//! in offset order they tile the file from the end of the table to its last byte. Each wem is a
//! buffer, its offset and size facts of its entry; none of the bytes is unread.

use kessel_spice::ByteStore;

use crate::decode::{Held, Scalar, Slots, TEXT, Tree, UNSIGNED};
use crate::{Error, take, text_at, u32_at, u64_at};

/// A container's tree.
pub(crate) fn read_acb(b: &[u8], _: &ByteStore) -> Result<Tree, Error> {
    let count = u64_at(b, 0, "entry count")?;
    let mut at = 8;
    let mut entries = Vec::new();
    for _ in 0..count {
        let (name, nul) = text_at(b, at, "entry name")?;
        let size = u64_at(b, nul + 1, "entry size")?;
        let offset = u64_at(b, nul + 9, "entry offset")?;
        entries.push((name, size, offset));
        at = nul + 17;
    }
    let mut tiled: Vec<(u64, u64)> = entries
        .iter()
        .map(|e| (e.2.cast_unsigned(), e.1.cast_unsigned()))
        .collect();
    tiled.sort_unstable();
    let mut end = at;
    for (offset, size) in tiled {
        let (offset, size) = (usize::try_from(offset), usize::try_from(size));
        let (Ok(offset), Ok(size)) = (offset, size) else {
            return Err(Error::Short("entry"));
        };
        if offset != end {
            return Err(Error::Layout(format!(
                "an entry at {offset} where {end} was due"
            )));
        }
        if take(b, offset, 4, "entry")? != b"RIFF"
            || usize::try_from(u32_at(b, offset + 4, "RIFF size")?).ok() != size.checked_sub(8)
        {
            return Err(Error::Layout(format!(
                "the entry at {offset} is not a RIFF of {size} bytes"
            )));
        }
        end = offset + size;
    }
    if end != b.len() {
        return Err(Error::Layout(format!(
            "the entries end at {end} of {} bytes",
            b.len()
        )));
    }
    let mut slots = Slots::new("acb");
    let mut acb = slots.record("acb");
    for (name, size, offset) in entries {
        let mut entry = slots.record("entry");
        entry.push(slots.id("name"), Held::Value(Scalar::text(TEXT, name)));
        entry.push(slots.id("size"), Held::Value(Scalar::int(UNSIGNED, size)));
        entry.push(
            slots.id("offset"),
            Held::Value(Scalar::int(UNSIGNED, offset)),
        );
        acb.push(slots.id("entry"), Held::Child(entry));
    }
    Ok(Tree {
        root: acb,
        slots,
        unread: 0,
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    /// A container of `wems` named `names`, the table in the order given and the wems in reverse.
    fn acb(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let table: usize = 8 + entries.iter().map(|(n, _)| n.len() + 17).sum::<usize>();
        let mut wems = Vec::new();
        let mut offsets = vec![0; entries.len()];
        for (i, (_, body)) in entries.iter().enumerate().rev() {
            offsets[i] = table + wems.len();
            wems.extend_from_slice(b"RIFF");
            wems.extend_from_slice(&u32::try_from(body.len()).unwrap().to_le_bytes());
            wems.extend_from_slice(body);
        }
        let mut b = u64::try_from(entries.len()).unwrap().to_le_bytes().to_vec();
        for ((name, body), offset) in entries.iter().zip(offsets) {
            b.extend_from_slice(name.as_bytes());
            b.push(0);
            b.extend_from_slice(&u64::try_from(body.len() + 8).unwrap().to_le_bytes());
            b.extend_from_slice(&u64::try_from(offset).unwrap().to_le_bytes());
        }
        b.extend_from_slice(&wems);
        b
    }

    #[test]
    fn reads_each_entry_in_table_order() {
        let b = acb(&[("cnv_a_1_m.wem", b"WAVEone"), ("cnv_a_2_f.wem", b"WAVE2")]);
        let tree = read_acb(&b, &ByteStore::new("unused")).unwrap();
        let got: Vec<(Option<i64>, Option<&str>)> = tree
            .root
            .values()
            .into_iter()
            .map(|(_, v)| (v.int, v.text.as_deref()))
            .collect();
        let table = 8 + 2 * (13 + 17);
        assert_eq!(
            got,
            [
                (None, Some("cnv_a_1_m.wem")),
                (Some(15), None),
                (Some(table + 13), None),
                (None, Some("cnv_a_2_f.wem")),
                (Some(13), None),
                (Some(table), None),
            ]
        );
        assert_eq!(tree.unread, 0);
    }

    #[test]
    fn an_empty_container_has_no_entries() {
        let tree = read_acb(&[0; 8], &ByteStore::new("unused")).unwrap();
        assert!(tree.root.values().is_empty());
    }

    #[test]
    fn entries_that_do_not_tile_the_file_are_refused() {
        let mut b = acb(&[("cnv_a_1_m.wem", b"WAVEone")]);
        b.push(0);
        assert!(read_acb(&b, &ByteStore::new("unused")).is_err());
        let b = acb(&[("cnv_a_1_m.wem", b"WAVEone")]);
        let mut gap = b[..8 + 14 + 8].to_vec();
        gap.extend_from_slice(&u64::try_from(8 + 14 + 16 + 1).unwrap().to_le_bytes());
        gap.push(0);
        gap.extend_from_slice(&b[8 + 14 + 16..]);
        assert!(read_acb(&gap, &ByteStore::new("unused")).is_err());
    }
}
