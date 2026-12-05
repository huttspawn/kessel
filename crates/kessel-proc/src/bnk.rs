//! `read_bnk`: a Wwise sound bank decoded to a chunk per section (FR-KESSEL-061). Ported from
//! `kessel-discovery/examples/wwise_banks.py` on the research/decode3-media branch.
//!
//! The layout, bank version 62 (RESEARCH 01a1c3eb-f299 claims[14] and [15]): sections of a 4-byte
//! tag, a u32 size and a body, tiling the file from BKHD. BKHD: u32 version, u32 bank id. DIDX: per
//! 12 bytes a u32 media id, a u32 offset into DATA and a u32 size. DATA: the embedded media, a
//! buffer. HIRC: a u32 count, then per object a u8 type, a u32 size counting the u32 id that
//! follows, and the object's body: an Event (type 4) a u32 count and that many action ids; an Action
//! (3) a u16 action type and a u32 target; a Sound (2) a u32 plugin, a u32 stream type (0 embedded,
//! 1 streamed, 2 prefetch), a u32 source id and a u32 file id. STID: a u32 string type, a u32
//! count, then per name a u32 bank id, a u8 length and the name.
//!
//! What the layout does not give is unread: BKHD after the bank id, each HIRC object after the
//! fields above (all of an object of another type), and every other section's body.

use kessel_spice::ByteStore;

use crate::decode::{Held, Node, Scalar, Slots, TEXT, Tree, UNSIGNED};
use crate::{Error, take, u16_at, u32_at};

/// A section's tag and size.
const SECTION: usize = 8;
/// A DIDX entry's bytes.
const ENTRY: usize = 12;
/// The HIRC object types whose fields the layout gives.
const SOUND: u8 = 2;
const ACTION: u8 = 3;
const EVENT: u8 = 4;
/// The bytes of a Sound's source the layout gives: plugin, stream type, source id and file id.
const SOURCE: usize = 16;
/// The bytes of an Action the layout gives: its type and its target.
const ACTION_FIELDS: usize = 6;

/// `n` as a length, or [`Error::Short`] naming `what`.
fn length(n: u32, what: &'static str) -> Result<usize, Error> {
    usize::try_from(n).map_err(|_| Error::Short(what))
}

/// A bank's tree.
pub(crate) fn read_bnk(b: &[u8], _: &ByteStore) -> Result<Tree, Error> {
    if !b.starts_with(b"BKHD") {
        let magic = &b[..b.len().min(4)];
        return Err(Error::Layout(format!("not a bank: {magic:02x?}")));
    }
    let mut slots = Slots::new("bnk");
    let mut bank = slots.record("bnk");
    let (mut at, mut unread) = (0, 0);
    while at < b.len() {
        let tag: String = take(b, at, 4, "section tag")?
            .iter()
            .map(|&c| char::from(c))
            .collect();
        let size = length(u32_at(b, at + 4, "section size")?, "section")?;
        let start = at + SECTION;
        let body = take(b, start, size, "section")?;
        let mut chunk = slots.chunk(&tag);
        unread += match tag.as_str() {
            "BKHD" => {
                chunk.push(
                    slots.id("version"),
                    Held::unsigned(u32_at(body, 0, "version")?),
                );
                chunk.push(
                    slots.id("bank_id"),
                    Held::unsigned(u32_at(body, 4, "bank id")?),
                );
                size - 8
            }
            "DIDX" => didx(body, &mut slots, &mut chunk)?,
            "DATA" => {
                let offset = Scalar::int(UNSIGNED, i64::try_from(start).unwrap_or(i64::MAX));
                chunk.push(slots.id("offset"), Held::Value(offset));
                let size = Scalar::int(UNSIGNED, i64::try_from(size).unwrap_or(i64::MAX));
                chunk.push(slots.id("size"), Held::Value(size));
                0
            }
            "HIRC" => hirc(body, &mut slots, &mut chunk)?,
            "STID" => stid(body, &mut slots, &mut chunk)?,
            _ => size,
        };
        bank.push(slots.id(&tag), Held::Child(chunk));
        at = start + size;
    }
    Ok(Tree {
        root: bank,
        slots,
        unread,
    })
}

/// DIDX's entries, each a record of its media id, offset and size; none of its bytes is unread.
fn didx(body: &[u8], slots: &mut Slots, chunk: &mut Node) -> Result<usize, Error> {
    let (entries, rest) = body.as_chunks::<ENTRY>();
    if !rest.is_empty() {
        return Err(Error::Layout(format!(
            "a DIDX of {} bytes is not whole entries",
            body.len()
        )));
    }
    for e in entries {
        let mut entry = slots.record("entry");
        for (at, name) in [(0, "media_id"), (4, "offset"), (8, "size")] {
            entry.push(slots.id(name), Held::unsigned(u32_at(e, at, "DIDX entry")?));
        }
        chunk.push(slots.id("entry"), Held::Child(entry));
    }
    Ok(0)
}

/// HIRC's objects, each a record of its type and id with the fields its type's layout gives, and
/// the bytes of their bodies the layout does not give. The objects must fill the section.
fn hirc(body: &[u8], slots: &mut Slots, chunk: &mut Node) -> Result<usize, Error> {
    let count = u32_at(body, 0, "HIRC count")?;
    let (mut at, mut unread) = (4, 0);
    for _ in 0..count {
        let ty = take(body, at, 1, "HIRC object type")?[0];
        let size = length(u32_at(body, at + 1, "HIRC object size")?, "HIRC object")?;
        let Some(len) = size.checked_sub(4) else {
            return Err(Error::Layout(format!(
                "a HIRC object of {size} bytes holds no id"
            )));
        };
        let id = u32_at(body, at + 5, "HIRC object id")?;
        let fields = take(body, at + 9, len, "HIRC object")?;
        let mut object = slots.record("object");
        object.push(slots.id("type"), Held::unsigned(u32::from(ty)));
        object.push(slots.id("id"), Held::unsigned(id));
        let read = match ty {
            EVENT => {
                let actions = length(u32_at(fields, 0, "Event action count")?, "Event")?;
                for n in 0..actions {
                    let action = u32_at(fields, 4 + 4 * n, "Event action id")?;
                    object.push(slots.id("action_id"), Held::unsigned(action));
                }
                4 + 4 * actions
            }
            ACTION => {
                let kind = u16_at(fields, 0, "Action type")?;
                object.push(slots.id("action_type"), Held::unsigned(u32::from(kind)));
                object.push(
                    slots.id("target"),
                    Held::unsigned(u32_at(fields, 2, "Action target")?),
                );
                ACTION_FIELDS
            }
            SOUND => {
                take(fields, 0, SOURCE, "Sound source")?;
                object.push(
                    slots.id("source_id"),
                    Held::unsigned(u32_at(fields, 8, "source")?),
                );
                object.push(
                    slots.id("source_kind"),
                    Held::unsigned(u32_at(fields, 4, "stream")?),
                );
                SOURCE
            }
            _ => 0,
        };
        unread += fields.len() - read;
        chunk.push(slots.id("object"), Held::Child(object));
        at += 5 + size;
    }
    if at != body.len() {
        return Err(Error::Layout(format!(
            "HIRC's {count} objects end at {at} of its {} bytes",
            body.len()
        )));
    }
    Ok(unread)
}

/// STID's names, each a fact after its bank id; none of its bytes is unread. The names must fill
/// the section.
fn stid(body: &[u8], slots: &mut Slots, chunk: &mut Node) -> Result<usize, Error> {
    let count = u32_at(body, 4, "STID count")?;
    let mut at = 8;
    for _ in 0..count {
        let bank = u32_at(body, at, "STID bank id")?;
        let len = usize::from(take(body, at + 4, 1, "STID name length")?[0]);
        let name = take(body, at + 5, len, "STID name")?;
        chunk.push(slots.id("bank_id"), Held::unsigned(bank));
        let name = name.iter().map(|&c| char::from(c)).collect();
        chunk.push(slots.id("name"), Held::Value(Scalar::text(TEXT, name)));
        at += 5 + len;
    }
    if at != body.len() {
        return Err(Error::Layout(format!(
            "STID's {count} names end at {at} of its {} bytes",
            body.len()
        )));
    }
    Ok(0)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn section(out: &mut Vec<u8>, tag: [u8; 4], body: &[u8]) {
        out.extend_from_slice(&tag);
        out.extend_from_slice(&u32::try_from(body.len()).unwrap().to_le_bytes());
        out.extend_from_slice(body);
    }

    fn words(words: &[u32]) -> Vec<u8> {
        words.iter().flat_map(|w| w.to_le_bytes()).collect()
    }

    /// A HIRC object of `ty` and `id` whose body is `fields`.
    fn object(out: &mut Vec<u8>, ty: u8, id: u32, fields: &[u8]) {
        out.push(ty);
        out.extend_from_slice(&u32::try_from(fields.len() + 4).unwrap().to_le_bytes());
        out.extend_from_slice(&id.to_le_bytes());
        out.extend_from_slice(fields);
    }

    /// A bank of every section the layout gives, and an STMG of 3 bytes.
    fn bank() -> Vec<u8> {
        let mut b = Vec::new();
        section(&mut b, *b"BKHD", &words(&[62, 0xABCD, 0, 0]));
        section(&mut b, *b"DIDX", &words(&[77, 0, 6]));
        section(&mut b, *b"DATA", b"RIFF..");
        let mut hirc = words(&[4]);
        object(&mut hirc, EVENT, 10, &words(&[2, 20, 21]));
        let mut action = 0x403_u16.to_le_bytes().to_vec();
        action.extend_from_slice(&words(&[30, 0]));
        object(&mut hirc, ACTION, 20, &action);
        object(
            &mut hirc,
            SOUND,
            30,
            &words(&[0x0004_0001, 0, 77, 77, 0, 6]),
        );
        object(&mut hirc, 7, 40, b"mixer");
        section(&mut b, *b"HIRC", &hirc);
        let mut stid = words(&[1, 1, 0xABCD]);
        stid.push(4);
        stid.extend_from_slice(b"core");
        section(&mut b, *b"STID", &stid);
        section(&mut b, *b"STMG", b"abc");
        b
    }

    #[test]
    fn reads_every_section_the_layout_gives() {
        let tree = read_bnk(&bank(), &ByteStore::new("unused")).unwrap();
        let mut slots = Slots::new("bnk");
        let got: Vec<(u64, Option<i64>, Option<&str>)> = tree
            .root
            .values()
            .into_iter()
            .map(|(f, v)| (f, v.int, v.text.as_deref()))
            .collect();
        let int = |slots: &mut Slots, name: &str, v: i64| (slots.id(name), Some(v), None);
        let expected = vec![
            int(&mut slots, "version", 62),
            int(&mut slots, "bank_id", 0xABCD),
            int(&mut slots, "media_id", 77),
            int(&mut slots, "offset", 0),
            int(&mut slots, "size", 6),
            int(&mut slots, "offset", 52),
            int(&mut slots, "size", 6),
            int(&mut slots, "type", 4),
            int(&mut slots, "id", 10),
            int(&mut slots, "action_id", 20),
            int(&mut slots, "action_id", 21),
            int(&mut slots, "type", 3),
            int(&mut slots, "id", 20),
            int(&mut slots, "action_type", 0x403),
            int(&mut slots, "target", 30),
            int(&mut slots, "type", 2),
            int(&mut slots, "id", 30),
            int(&mut slots, "source_id", 77),
            int(&mut slots, "source_kind", 0),
            int(&mut slots, "type", 7),
            int(&mut slots, "id", 40),
            int(&mut slots, "bank_id", 0xABCD),
            (slots.id("name"), None, Some("core")),
        ];
        assert_eq!(got, expected);
        // BKHD's 8 bytes after the bank id, the Action's 4 after its target, the Sound's 8 after
        // its file id, the mixer's 5 and STMG's 3.
        assert_eq!(tree.unread, 8 + 4 + 8 + 5 + 3);
    }

    #[test]
    fn sections_that_do_not_tile_the_file_are_refused() {
        let mut b = bank();
        b.push(0);
        assert!(read_bnk(&b, &ByteStore::new("unused")).is_err());
        let b = bank();
        assert!(read_bnk(&b[..b.len() - 1], &ByteStore::new("unused")).is_err());
    }

    #[test]
    fn hirc_objects_that_do_not_fill_the_section_are_refused() {
        let mut b = Vec::new();
        section(&mut b, *b"BKHD", &words(&[62, 1]));
        let mut hirc = words(&[1]);
        object(&mut hirc, 7, 40, b"mixer");
        hirc.push(0);
        section(&mut b, *b"HIRC", &hirc);
        assert!(read_bnk(&b, &ByteStore::new("unused")).is_err());
    }

    #[test]
    fn a_unit_without_bkhd_is_refused() {
        let mut b = bank();
        b[0] = b'X';
        assert!(read_bnk(&b, &ByteStore::new("unused")).is_err());
        assert!(read_bnk(b"BK", &ByteStore::new("unused")).is_err());
    }
}
