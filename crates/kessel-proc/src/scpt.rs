//! `read_scpt`: a compiled script (compilednative, SCPT) decoded to one record holding its header
//! and its body as a buffer (FR-KESSEL-058). Ported from the oracle's `kessel/src/scpt.rs`.
//!
//! The 37-byte header (RESEARCH 01a1c421-0053 claims[20]): 'SCPT', 06 00 05 00, u64 1, the u64
//! numeric file id at 16-23, u64 0x201, a zero, the u24 little-endian body size at 33-35, a zero.
//! The body follows and runs to the last byte. It is a buffer (FR-KESSEL-046): its offset and size
//! are facts, and its bytes stay in the unit's bytes in the byte store. Its keystream,
//! plaintext[i] = cipher[i] XOR ((0x43 + 11 * i) mod 256), is reapplied by whoever reads it; no
//! decrypted copy is kept.
//!
//! The file id is read little-endian, as the oracle reads it: on the live install (3106.1.2) all
//! 1,196 scripts' ids read so are their file names and scriptdef.list's ids, and none read
//! big-endian is.

use kessel_spice::ByteStore;

use crate::decode::{Held, Scalar, Slots, Tree, UNSIGNED};
use crate::{Error, take, u64_at};

/// Where the body starts: the header's length.
const BODY: u8 = 37;

/// A compiled script's tree.
pub(crate) fn read_scpt(b: &[u8], _: &ByteStore) -> Result<Tree, Error> {
    let magic = take(b, 0, 4, "magic")?;
    if magic != b"SCPT" {
        return Err(Error::Layout(format!("not a script: {magic:02x?}")));
    }
    let id = u64_at(b, 16, "file id")?;
    let size = take(b, 33, 3, "body size")?;
    let size = u32::from_le_bytes([size[0], size[1], size[2], 0]);
    let body = b.len().saturating_sub(usize::from(BODY));
    if usize::try_from(size).ok() != Some(body) {
        return Err(Error::Layout(format!(
            "the header gives a body of {size} bytes, the unit holds {body}"
        )));
    }
    let mut slots = Slots::new("scpt");
    let mut header = slots.record("header");
    header.push(slots.id("file_id"), Held::Value(Scalar::int(UNSIGNED, id)));
    let size = Scalar::int(UNSIGNED, i64::from(size));
    header.push(slots.id("body_size"), Held::Value(size.clone()));
    let mut buffer = slots.record("body");
    let offset = Scalar::int(UNSIGNED, i64::from(BODY));
    buffer.push(slots.id("offset"), Held::Value(offset));
    buffer.push(slots.id("size"), Held::Value(size));
    let mut scpt = slots.record("scpt");
    scpt.push(slots.id("header"), Held::Child(header));
    scpt.push(slots.id("body"), Held::Child(buffer));
    Ok(Tree {
        root: scpt,
        slots,
        unread: 0,
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    /// A script of file id `id` whose body is `body`, written as the header gives it.
    fn scpt(id: u64, body: &[u8]) -> Vec<u8> {
        let mut b = b"SCPT\x06\x00\x05\x00".to_vec();
        b.extend_from_slice(&1_u64.to_le_bytes());
        b.extend_from_slice(&id.to_le_bytes());
        b.extend_from_slice(&0x201_u64.to_le_bytes());
        b.push(0);
        b.extend_from_slice(&u32::try_from(body.len()).unwrap().to_le_bytes()[..3]);
        b.push(0);
        b.extend_from_slice(body);
        b
    }

    #[test]
    fn reads_the_file_id_and_the_body_as_offset_and_size() {
        let tree = read_scpt(
            &scpt(0xD000_0005_E213_8015, b"abcde"),
            &ByteStore::new("unused"),
        );
        let tree = tree.unwrap();
        let mut slots = Slots::new("scpt");
        let ints: Vec<(u64, Option<i64>)> = tree
            .root
            .values()
            .into_iter()
            .map(|(field, v)| (field, v.int))
            .collect();
        assert_eq!(
            ints,
            [
                (
                    slots.id("file_id"),
                    Some(0xD000_0005_E213_8015_u64.cast_signed())
                ),
                (slots.id("body_size"), Some(5)),
                (slots.id("offset"), Some(37)),
                (slots.id("size"), Some(5)),
            ]
        );
        assert_eq!(tree.unread, 0);
    }

    #[test]
    fn a_body_the_header_does_not_size_is_refused() {
        let mut b = scpt(7, b"abcd");
        b.push(0);
        assert!(read_scpt(&b, &ByteStore::new("unused")).is_err());
        assert!(read_scpt(&b[..20], &ByteStore::new("unused")).is_err());
    }

    #[test]
    fn a_unit_without_the_magic_is_refused() {
        let mut b = scpt(7, b"x");
        b[0] = b'X';
        assert!(read_scpt(&b, &ByteStore::new("unused")).is_err());
    }
}
