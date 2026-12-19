//! `read_clo`: a cloth file (.clo, magic OLCB) decoded to its header, its name table and one record
//! per simulated node (FR-KESSEL-068). Ported from `kessel-discovery/examples/clo_census.py` on the
//! `research/decode3-models` branch.
//!
//! The layout (RESEARCH 01a1c412-d675 claims[7]): 'OLCB', a u32 version, a u32 16 (the base of
//! every offset) and a u32 body length, the file's length minus 16, in all 2,252 live files. A
//! version-3 file holds a u32 name count at 0x38, a u32 node count at 0x3C and a u32 at 0x40, and
//! u64 offsets from the base at 0x58 (the name table), 0x60 (the node records) and 0x68 (the cloth
//! parameter block). The name table is the name count's 32-byte NUL-padded names; the node records
//! are 96 bytes each, up to the parameter block. In all 2,223 live version-3 files the node records
//! fill 96 x the node count at 0x3C (the claim's "one per simulated node"; 1,320 of those files name
//! no newtonparticle). The parameter block, the header's other bytes and every byte after the
//! first 16 of a version 1 or 2 file are unread.

use crate::decode::{Held, Scalar, Slots, TEXT, Tree, UNSIGNED};
use crate::{Error, Spans, size, take, u32_at, u64_at};

/// The base every offset counts from, and the length of the header all versions share.
const BASE: usize = 16;
/// Where a version-3 file's counts and offsets are.
const COUNTS: usize = 0x38;
const OFFSETS: usize = 0x58;
/// A name's and a node record's length.
const NAME: usize = 32;
const NODE: usize = 96;

/// A cloth file's tree.
///
/// # Errors
/// [`Error`] when the bytes end before, or differ from, what a cloth file's layout puts there.
pub fn read_clo(b: &[u8]) -> Result<Tree, Error> {
    let magic = take(b, 0, 4, "magic")?;
    if magic != b"OLCB" {
        return Err(Error::Layout(format!("not a cloth file: {magic:02x?}")));
    }
    let (version, base, body) = (
        u32_at(b, 4, "version")?,
        u32_at(b, 8, "base")?,
        u32_at(b, 12, "body length")?,
    );
    if size(base, "base")? != BASE || size(body, "body length")? != b.len() - BASE {
        return Err(Error::Layout(format!(
            "base {base} and body length {body} in a file of {} bytes",
            b.len()
        )));
    }
    let mut slots = Slots::new("clo");
    let mut header = slots.record("header");
    let unsigned = |n: u64| Held::Value(Scalar::int(UNSIGNED, n.cast_signed()));
    header.push(slots.id("version"), unsigned(version.into()));
    header.push(slots.id("base"), unsigned(base.into()));
    header.push(slots.id("body_length"), unsigned(body.into()));
    let mut clo = slots.record("clo");
    let mut spans = Spans::default();
    spans.read(0, BASE);
    if version != 3 {
        clo.push(slots.id("header"), Held::Child(header));
        return Ok(Tree {
            root: clo,
            slots,
            unread: spans.unread(b.len()),
            blobs: Vec::new(),
        });
    }
    let names = u32_at(b, COUNTS, "name count")?;
    let nodes = u32_at(b, COUNTS + 4, "node count")?;
    header.push(slots.id("name_count"), unsigned(names.into()));
    header.push(slots.id("node_count"), unsigned(nodes.into()));
    header.push(
        slots.id("u32_a"),
        unsigned(u32_at(b, COUNTS + 8, "u32 at 0x40")?.into()),
    );
    spans.read(COUNTS, 12);
    let mut offsets = [0; 3];
    for (i, (offset, name)) in offsets
        .iter_mut()
        .zip([
            "name_table_offset",
            "node_record_offset",
            "parameter_offset",
        ])
        .enumerate()
    {
        let raw = u64_at(b, OFFSETS + 8 * i, name)?;
        header.push(slots.id(name), Held::Value(Scalar::int(UNSIGNED, raw)));
        *offset = size(raw.cast_unsigned(), name)?.saturating_add(BASE);
    }
    spans.read(OFFSETS, 24);
    let [table, records, parameters] = offsets;
    let (names, nodes) = (size(names, "name count")?, size(nodes, "node count")?);
    if !(table < records && records <= parameters && parameters <= b.len())
        || records - table != NAME.saturating_mul(names)
        || parameters - records != NODE.saturating_mul(nodes)
    {
        return Err(Error::Layout(format!(
            "{names} names and {nodes} node records do not fit offsets {table}, {records} and {parameters}"
        )));
    }
    let mut table_record = slots.record("name_table");
    for name in b[table..records].as_chunks::<NAME>().0 {
        let len = name.iter().position(|&c| c == 0).unwrap_or(NAME);
        let name = std::str::from_utf8(&name[..len])
            .map_err(|e| Error::Layout(format!("a node name is not UTF-8: {e}")))?;
        table_record.push(
            slots.id("name"),
            Held::Value(Scalar::text(TEXT, name.to_owned())),
        );
    }
    spans.read(table, records - table);
    clo.push(slots.id("header"), Held::Child(header));
    clo.push(slots.id("name_table"), Held::Child(table_record));
    for at in (records..parameters).step_by(NODE) {
        let mut node = slots.record("node");
        node.push(slots.id("offset"), unsigned(at as u64));
        clo.push(slots.id("node"), Held::Child(node));
    }
    spans.read(records, parameters - records);
    Ok(Tree {
        root: clo,
        slots,
        unread: spans.unread(b.len()),
        blobs: Vec::new(),
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    /// A version-3 file of two names, one node record and `parameters` bytes of parameters.
    fn clo(parameters: usize) -> Vec<u8> {
        let mut d = b"OLCB".to_vec();
        d.extend_from_slice(&3_u32.to_le_bytes());
        d.extend_from_slice(&16_u32.to_le_bytes());
        d.resize(0x80, 0);
        d[COUNTS..COUNTS + 4].copy_from_slice(&2_u32.to_le_bytes());
        d[COUNTS + 4..COUNTS + 8].copy_from_slice(&1_u32.to_le_bytes());
        d[COUNTS + 8..COUNTS + 12].copy_from_slice(&1_u32.to_le_bytes());
        for (i, at) in [0x80_u64, 0xC0, 0x120].into_iter().enumerate() {
            d[OFFSETS + 8 * i..OFFSETS + 8 * i + 8].copy_from_slice(&(at - 16).to_le_bytes());
        }
        for name in ["Pelvis", "newtonparticle001"] {
            let mut n = name.as_bytes().to_vec();
            n.resize(NAME, 0);
            d.extend_from_slice(&n);
        }
        d.resize(0x120 + parameters, 0xEE);
        let body = u32::try_from(d.len() - 16).unwrap();
        d[12..16].copy_from_slice(&body.to_le_bytes());
        d
    }

    #[test]
    fn reads_the_names_and_a_record_per_node() {
        let tree = read_clo(&clo(7)).unwrap();
        let names: Vec<&str> = tree
            .root
            .values()
            .into_iter()
            .filter_map(|(_, v)| v.text.as_deref())
            .collect();
        assert_eq!(names, ["Pelvis", "newtonparticle001"]);
        // The header's bytes 16-0x38 and 0x44-0x58, the gap before the names, and the parameters.
        assert_eq!(tree.unread, 40 + 20 + 16 + 7);
    }

    #[test]
    fn a_version_1_file_is_read_to_its_header() {
        let mut d = clo(0);
        d[4] = 1;
        let tree = read_clo(&d).unwrap();
        assert_eq!(tree.unread, d.len() - 16);
    }

    #[test]
    fn a_body_length_or_a_node_table_out_of_true_is_refused() {
        let mut d = clo(0);
        d[12] ^= 1;
        assert!(read_clo(&d).is_err());
        let mut d = clo(0);
        d[COUNTS + 4] = 2;
        assert!(read_clo(&d).is_err());
    }
}
