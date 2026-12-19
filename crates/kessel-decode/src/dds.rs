//! `read_dds`: a DDS texture decoded to one record holding its DDS header and, when present, its
//! DX10 header, each a record, and its pixel data as a buffer (FR-KESSEL-060). Ported from the
//! header reading of the oracle's `kessel/src/dds.rs` and the research/decode3-media branch's
//! `kessel-discovery/examples/dds_decode_all.rs`, which read a texture with ddsfile 0.5.2's
//! `Dds::read`; that read is carried over here, and no pixel is decoded.
//!
//! The layout, as ddsfile reads it: 'DDS ', then the 124-byte header of u32 LE fields (its size,
//! which must be 124; flags, height, width, pitch or linear size, depth, mip map count, eleven
//! reserved; the 32-byte pixel format, whose size must be 32, then its flags, fourcc, RGB bit count
//! and the R, G, B and A masks; caps, caps2, caps3, caps4 and one reserved). When the pixel format's
//! flags hold FOURCC (0x4) and its fourcc is 'DX10', the 20-byte DX10 header follows (DXGI format,
//! resource dimension, misc flag, array size, alpha mode). The pixel data is every byte after the
//! headers. It is a buffer (FR-KESSEL-046): its offset and size are facts, and its bytes stay in
//! the unit's bytes in the byte store. Every byte is read, so none is unread.

use crate::decode::{Held, Node, Scalar, Slots, Tree, UNSIGNED};
use crate::{Error, take, u32_at};

/// The header's fields before its pixel format, from byte 4.
const HEADER: [&str; 7] = [
    "size",
    "flags",
    "height",
    "width",
    "pitch_or_linear_size",
    "depth",
    "mip_map_count",
];
/// The pixel format's fields, from byte 76.
const PIXEL_FORMAT: [&str; 8] = [
    "size",
    "flags",
    "fourcc",
    "rgb_bit_count",
    "r_bit_mask",
    "g_bit_mask",
    "b_bit_mask",
    "a_bit_mask",
];
/// The header's fields after its pixel format, from byte 108.
const CAPS: [&str; 5] = ["caps", "caps2", "caps3", "caps4", "reserved2"];
/// The DX10 header's fields, from byte 128.
const DX10: [&str; 5] = [
    "dxgi_format",
    "resource_dimension",
    "misc_flag",
    "array_size",
    "alpha_mode",
];
/// The pixel format flag that says its fourcc is set.
const FOURCC: u32 = 0x4;

/// A DDS texture's tree.
///
/// # Errors
/// [`Error`] when the bytes end before, or differ from, what a DDS texture's layout puts there.
pub fn read_dds(b: &[u8]) -> Result<Tree, Error> {
    let magic = take(b, 0, 4, "magic")?;
    if magic != b"DDS " {
        return Err(Error::Layout(format!("not a DDS: {magic:02x?}")));
    }
    let size = u32_at(b, 4, "header size")?;
    if size != 124 {
        return Err(Error::Layout(format!("a header size of {size}, not 124")));
    }
    let size = u32_at(b, 76, "pixel format size")?;
    if size != 32 {
        return Err(Error::Layout(format!(
            "a pixel format size of {size}, not 32"
        )));
    }
    let mut slots = Slots::new("dds");
    let mut header = slots.record("header");
    let mut at = u32s(b, 4, &HEADER, &mut slots, &mut header)?;
    at = u32s(b, at, &["reserved1"; 11], &mut slots, &mut header)?;
    let mut pixel_format = slots.record("pixel_format");
    at = u32s(b, at, &PIXEL_FORMAT, &mut slots, &mut pixel_format)?;
    header.push(slots.id("pixel_format"), Held::Child(pixel_format));
    at = u32s(b, at, &CAPS, &mut slots, &mut header)?;
    let mut dds = slots.record("dds");
    dds.push(slots.id("header"), Held::Child(header));
    let dx10 = u32_at(b, 80, "pixel format flags")? & FOURCC != 0
        && u32_at(b, 84, "fourcc")? == u32::from_le_bytes(*b"DX10");
    if dx10 {
        let mut header = slots.record("dx10");
        at = u32s(b, at, &DX10, &mut slots, &mut header)?;
        dds.push(slots.id("dx10"), Held::Child(header));
    }
    let mut pixels = slots.record("pixels");
    for (name, n) in [("offset", at), ("size", b.len() - at)] {
        let n = i64::try_from(n).map_err(|_| Error::Layout(format!("pixels {name}: {n}")))?;
        pixels.push(slots.id(name), Held::Value(Scalar::int(UNSIGNED, n)));
    }
    dds.push(slots.id("pixels"), Held::Child(pixels));
    Ok(Tree {
        root: dds,
        slots,
        unread: 0,
        blobs: Vec::new(),
    })
}

/// Reads a u32 LE per name from `at` into `node`, each a fact of that name, and gives the offset
/// after them.
fn u32s(
    b: &[u8],
    at: usize,
    names: &[&'static str],
    slots: &mut Slots,
    node: &mut Node,
) -> Result<usize, Error> {
    for (i, name) in names.iter().enumerate() {
        let value = u32_at(b, at + 4 * i, name)?;
        node.push(
            slots.id(name),
            Held::Value(Scalar::int(UNSIGNED, value.into())),
        );
    }
    Ok(at + 4 * names.len())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    /// A 4x4 texture of `fourcc` whose pixel data is `pixels`, with a DX10 header of DXGI format
    /// `dxgi` when the fourcc is 'DX10'; the oracle's test texture.
    fn dds(fourcc: [u8; 4], dxgi: u32, pixels: &[u8]) -> Vec<u8> {
        let mut d = b"DDS ".to_vec();
        for v in [124, 0x000A_1007, 4, 4, 8, 0, 1] {
            d.extend_from_slice(&u32::to_le_bytes(v));
        }
        d.extend_from_slice(&[0; 44]);
        d.extend_from_slice(&32_u32.to_le_bytes());
        d.extend_from_slice(&FOURCC.to_le_bytes());
        d.extend_from_slice(&fourcc);
        d.extend_from_slice(&[0; 20]);
        d.extend_from_slice(&0x1000_u32.to_le_bytes());
        d.extend_from_slice(&[0; 16]);
        if &fourcc == b"DX10" {
            for v in [dxgi, 3, 0, 1, 0] {
                d.extend_from_slice(&u32::to_le_bytes(v));
            }
        }
        d.extend_from_slice(pixels);
        d
    }

    fn read(b: &[u8]) -> Result<Tree, Error> {
        read_dds(b)
    }

    /// The tree's values of the slot `name`.
    fn of(tree: &Tree, name: &str) -> Vec<i64> {
        let id = Slots::new("dds").id(name);
        let values = tree.root.values();
        values
            .into_iter()
            .filter(|(field, _)| *field == id)
            .map(|(_, v)| v.int.unwrap())
            .collect()
    }

    #[test]
    fn reads_every_header_field_and_the_pixels_as_offset_and_size() {
        let tree = read(&dds(*b"DXT1", 0, &[0xFF, 0x7F, 0, 0, 0, 0, 0, 0])).unwrap();
        // 7 + 11 + 5 header fields, 8 pixel format fields, offset and size.
        assert_eq!(tree.root.values().len(), 33);
        assert_eq!(of(&tree, "width"), [4]);
        assert_eq!(of(&tree, "reserved1"), [0; 11]);
        assert_eq!(of(&tree, "size"), [124, 32, 8]);
        assert_eq!(
            of(&tree, "fourcc"),
            [i64::from(u32::from_le_bytes(*b"DXT1"))]
        );
        assert_eq!(of(&tree, "offset"), [128]);
        assert_eq!(of(&tree, "dxgi_format"), Vec::<i64>::new());
        assert_eq!(tree.unread, 0);
    }

    #[test]
    fn a_dx10_fourcc_reads_the_dx10_header() {
        let tree = read(&dds(*b"DX10", 98, &[0; 16])).unwrap();
        assert_eq!(of(&tree, "dxgi_format"), [98]);
        assert_eq!(of(&tree, "array_size"), [1]);
        assert_eq!(of(&tree, "offset"), [148]);
        assert_eq!(of(&tree, "size"), [124, 32, 16]);
    }

    #[test]
    fn a_header_alone_has_pixels_of_size_0() {
        let tree = read(&dds(*b"DXT5", 0, &[])).unwrap();
        assert_eq!(of(&tree, "size"), [124, 32, 0]);
    }

    #[test]
    fn what_ddsfile_refuses_is_refused() {
        let good = dds(*b"DXT1", 0, &[0; 8]);
        let mut magic = good.clone();
        magic[3] = b'X';
        let mut header = good.clone();
        header[4] = 128;
        let mut pixel_format = good.clone();
        pixel_format[76] = 0;
        for bad in [&magic[..], &header, &pixel_format, &good[..127]] {
            assert!(read(bad).is_err());
        }
        assert!(read(&dds(*b"DX10", 98, &[])[..147]).is_err());
    }
}
