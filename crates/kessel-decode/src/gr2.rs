//! `read_gr2`: a model (.gr2, `BioWare`'s GAWB, not RAD `Granny3D`) decoded to its header, its meshes
//! with their pieces, its material and bone names and its tail, its geometry kept as buffers
//! (FR-KESSEL-064). Ported from `kessel-discovery/examples/gr2_census.rs` on the
//! `research/decode3-models` branch, its tail from `gr2_tail.py` beside it.
//!
//! The layout (RESEARCH 01a1c412-d675 claims[0]-[2]; all 133,111 live files are version 5 minor
//! 3), little-endian, offsets u64: 'GAWB', u32 version, u32 minor, u32 tail offset at 0x0C; u32
//! file type at 0x14; u16 mesh, material, bone and attachment counts at 0x18; f32[8] bounds at
//! 0x20; the mesh table at 0x58, the material table at 0x60 and the bone table at 0x68.
//! - A mesh header is 64 bytes: its name at +0x00, u32 flags +0x08, u16 piece count +0x0C, u16
//!   used-bone count +0x0E, u32 vertex flags +0x10, u32 vertex size +0x14 (always the sum the
//!   vertex flags give), u32 vertex and index counts +0x18 and +0x1C, and its vertices +0x20,
//!   pieces +0x28, u16 indices +0x30 and used-bone table +0x38 (32 bytes a used bone, its name
//!   first, then f32[6] bounds). A skinned model's bone names are its used bones'; a skeleton's
//!   (file type 2) are its bone table's.
//! - A piece is 48 bytes: u32 first triangle, u32 triangle count, i32 material index (-1 for none).
//! - The material table is a name offset per material; a bone is 144 bytes, its name first.
//! - The tail, from the tail offset to the 'EGCD' footer: u32 L, the BNRY collision blob's length;
//!   with a blob (L bytes, from 'BNRY') a u32 n and n u32-length names; without, 28 zero bytes;
//!   then f32[6] boxes (min x, y, z, max x, y, z), a u32 0, and the footer: 'EGCD', the version and
//!   the tail offset again. The box count is what lies between, 24 bytes a box.
//!
//! Vertices, indices and the BNRY blob are buffers: their offsets and sizes are facts. Bytes the
//! tree holds no value of are unread: the relocation table and count, the 16 bytes at 0x40, the
//! attachment table, the rest of each piece (its i32 and bounds), of each used bone (its bounds)
//! and of each bone of the bone table (its parent and matrices). Live, 9 collidable models' tails
//! hold more after their boxes and before a u32 1; their tails are read to their names and the rest
//! is unread. A model whose tail offset is not followed by a tail and its footer (one live file) is
//! refused.

use crate::decode::{Held, Node, SIGNED, Scalar, Slots, TEXT, Tree, UNSIGNED};
use crate::{Error, Spans, f32_at, len_text, size, take, text_at, u16_at, u32_at, u64_at};

const VERSION: u32 = 5;
/// The header's tables: meshes, material names, bones.
const MESHES: usize = 0x58;
const MATERIALS: usize = 0x60;
const BONES: usize = 0x68;
/// Record lengths.
const MESH: usize = 64;
const PIECE: usize = 48;
const BONE: usize = 144;
const BOX: usize = 24;
/// The footer's length: 'EGCD', version and tail offset.
const FOOTER: usize = 12;

/// What a model's tree is read with: its bytes, its slots, and the spans read.
struct Model<'b> {
    b: &'b [u8],
    slots: Slots,
    spans: Spans,
}

/// A model's tree.
///
/// # Errors
/// [`Error`] when the bytes end before, or differ from, what a model's layout puts there.
pub fn read_gr2(b: &[u8]) -> Result<Tree, Error> {
    let magic = take(b, 0, 4, "magic")?;
    if magic != b"GAWB" {
        return Err(Error::Layout(format!("not a GAWB model: {magic:02x?}")));
    }
    let mut m = Model {
        b,
        slots: Slots::new("gr2"),
        spans: Spans::default(),
    };
    let mut gr2 = m.slots.record("gr2");
    let header = m.header()?;
    gr2.push(m.slots.id("header"), Held::Child(header));
    let meshes = m.offset(MESHES)?;
    for i in 0..usize::from(u16_at(b, 0x18, "mesh count")?) {
        let mesh = m.mesh(meshes + MESH * i)?;
        gr2.push(m.slots.id("mesh"), Held::Child(mesh));
    }
    let materials = m.offset(MATERIALS)?;
    for i in 0..usize::from(u16_at(b, 0x1A, "material count")?) {
        let name = m.name(materials + 8 * i, "material name")?;
        gr2.push(m.slots.id("material"), name);
    }
    let bones = m.offset(BONES)?;
    for i in 0..usize::from(u16_at(b, 0x1C, "bone count")?) {
        let name = m.name(bones + BONE * i, "bone name")?;
        gr2.push(m.slots.id("bone"), name);
    }
    let tail = m.tail()?;
    gr2.push(m.slots.id("tail"), Held::Child(tail));
    Ok(Tree {
        root: gr2,
        slots: m.slots,
        unread: m.spans.unread(b.len()),
        blobs: Vec::new(),
    })
}

fn unsigned(n: impl Into<u64>) -> Held {
    Held::Value(Scalar::int(UNSIGNED, n.into().cast_signed()))
}

fn real(v: f64) -> Held {
    Held::Value(Scalar::real(v))
}

impl Model<'_> {
    fn u32(&mut self, at: usize, what: &'static str) -> Result<u32, Error> {
        self.spans.read(at, 4);
        u32_at(self.b, at, what)
    }

    /// The offset the u64 at `at` holds; it is read.
    fn offset(&mut self, at: usize) -> Result<usize, Error> {
        self.spans.read(at, 8);
        size(u64_at(self.b, at, "offset")?.cast_unsigned(), "offset")
    }

    /// The NUL-terminated name at the offset the u64 at `at` holds.
    fn name(&mut self, at: usize, what: &'static str) -> Result<Held, Error> {
        let from = self.offset(at)?;
        let (name, nul) = text_at(self.b, from, what)?;
        self.spans.read(from, nul + 1 - from);
        Ok(Held::Value(Scalar::text(TEXT, name)))
    }

    /// A buffer of `len` bytes at `at`, in the unit: its offset and size.
    fn buffer(&mut self, name: &str, at: usize, len: usize) -> Result<Node, Error> {
        take(self.b, at, len, "buffer")?;
        self.spans.read(at, len);
        let mut buffer = self.slots.record(name);
        buffer.push(self.slots.id("offset"), unsigned(at as u64));
        buffer.push(self.slots.id("size"), unsigned(len as u64));
        Ok(buffer)
    }

    fn header(&mut self) -> Result<Node, Error> {
        let mut header = self.slots.record("header");
        self.spans.read(0, 4);
        let version = self.u32(4, "version")?;
        if version != VERSION {
            return Err(Error::Layout(format!("version {version}")));
        }
        header.push(self.slots.id("version"), unsigned(version));
        header.push(self.slots.id("minor"), unsigned(self.u32(8, "minor")?));
        header.push(
            self.slots.id("tail_offset"),
            unsigned(self.u32(0x0C, "tail offset")?),
        );
        header.push(
            self.slots.id("file_type"),
            unsigned(self.u32(0x14, "file type")?),
        );
        for (at, name) in [
            (0x18, "mesh_count"),
            (0x1A, "material_count"),
            (0x1C, "bone_count"),
            (0x1E, "attachment_count"),
        ] {
            self.spans.read(at, 2);
            header.push(self.slots.id(name), unsigned(u16_at(self.b, at, name)?));
        }
        for i in 0..8 {
            let at = 0x20 + 4 * i;
            self.spans.read(at, 4);
            header.push(self.slots.id("bounds"), real(f32_at(self.b, at, "bounds")?));
        }
        Ok(header)
    }

    fn mesh(&mut self, h: usize) -> Result<Node, Error> {
        let mut mesh = self.slots.record("mesh");
        let name = self.name(h, "mesh name")?;
        mesh.push(self.slots.id("name"), name);
        mesh.push(
            self.slots.id("flags"),
            unsigned(self.u32(h + 0x08, "mesh flags")?),
        );
        self.spans.read(h + 0x0C, 4);
        let pieces = u16_at(self.b, h + 0x0C, "piece count")?;
        let bones = u16_at(self.b, h + 0x0E, "used bone count")?;
        let flags = self.u32(h + 0x10, "vertex flags")?;
        let stride = self.u32(h + 0x14, "vertex size")?;
        if vertex_size(flags) != stride {
            return Err(Error::Layout(format!(
                "vertex size {stride} where flags {flags:#x} give {}",
                vertex_size(flags)
            )));
        }
        let vertices = self.u32(h + 0x18, "vertex count")?;
        let indices = self.u32(h + 0x1C, "index count")?;
        mesh.push(self.slots.id("vertex_flags"), unsigned(flags));
        mesh.push(self.slots.id("vertex_size"), unsigned(stride));
        mesh.push(self.slots.id("vertex_count"), unsigned(vertices));
        mesh.push(self.slots.id("index_count"), unsigned(indices));
        let at = self.offset(h + 0x28)?;
        for p in 0..usize::from(pieces) {
            let piece = self.piece(at + PIECE * p)?;
            mesh.push(self.slots.id("piece"), Held::Child(piece));
        }
        let at = self.offset(h + 0x38)?;
        for i in 0..usize::from(bones) {
            let name = self.name(at + 32 * i, "used bone name")?;
            mesh.push(self.slots.id("used_bone"), name);
        }
        let len = size(u64::from(vertices) * u64::from(stride), "vertex buffer")?;
        let at = self.offset(h + 0x20)?;
        let buffer = self.buffer("vertices", at, len)?;
        mesh.push(self.slots.id("vertices"), Held::Child(buffer));
        let len = size(u64::from(indices) * 2, "index buffer")?;
        let at = self.offset(h + 0x30)?;
        let buffer = self.buffer("indices", at, len)?;
        mesh.push(self.slots.id("indices"), Held::Child(buffer));
        Ok(mesh)
    }

    fn piece(&mut self, at: usize) -> Result<Node, Error> {
        let mut piece = self.slots.record("piece");
        piece.push(
            self.slots.id("first_triangle"),
            unsigned(self.u32(at, "piece")?),
        );
        piece.push(
            self.slots.id("triangles"),
            unsigned(self.u32(at + 4, "piece")?),
        );
        let material = self.u32(at + 8, "piece material")?.cast_signed();
        let material = Scalar::int(SIGNED, i64::from(material));
        piece.push(self.slots.id("material"), Held::Value(material));
        Ok(piece)
    }

    fn tail(&mut self) -> Result<Node, Error> {
        let b = self.b;
        let footer = b.len().checked_sub(FOOTER).ok_or(Error::Short("footer"))?;
        let mut at = size(u32_at(b, 0x0C, "tail offset")?, "tail offset")?;
        let (version, offset) = (
            u32_at(b, footer + 4, "footer")?,
            u32_at(b, footer + 8, "footer")?,
        );
        if at + 4 > footer
            || &b[footer..footer + 4] != b"EGCD"
            || version != VERSION
            || size(offset, "footer")? != at
        {
            return Err(Error::Layout(format!(
                "no tail and EGCD footer from the tail offset {at}"
            )));
        }
        self.spans.read(footer, FOOTER);
        let mut tail = self.slots.record("tail");
        let blob = size(self.u32(at, "BNRY length")?, "BNRY length")?;
        at += 4;
        if blob > 0 {
            if take(b, at, 4, "BNRY")? != b"BNRY" {
                return Err(Error::Layout("a tail blob without BNRY".to_owned()));
            }
            let buffer = self.buffer("bnry", at, blob)?;
            tail.push(self.slots.id("bnry"), Held::Child(buffer));
            at += blob;
            let names = self.u32(at, "collision name count")?;
            at += 4;
            for _ in 0..names {
                let (name, end) = len_text(b, at, "collision name")?;
                self.spans.read(at, end - at);
                tail.push(self.slots.id("name"), Held::Value(Scalar::text(TEXT, name)));
                at = end;
            }
        } else {
            if take(b, at, 28, "no blob")?.iter().any(|&z| z != 0) {
                return Err(Error::Layout(
                    "a tail without a blob whose 28 bytes are not zero".to_owned(),
                ));
            }
            self.spans.read(at, 28);
            at += 28;
        }
        let boxes = footer.checked_sub(at + 4);
        let zero = u32_at(b, footer - 4, "before the footer")?;
        if let Some(boxes) = boxes.filter(|n| n % BOX == 0 && zero == 0) {
            for i in 0..boxes / BOX {
                let mut bounds = self.slots.record("box");
                for (j, name) in ["min_x", "min_y", "min_z", "max_x", "max_y", "max_z"]
                    .into_iter()
                    .enumerate()
                {
                    bounds.push(
                        self.slots.id(name),
                        real(f32_at(b, at + BOX * i + 4 * j, "box")?),
                    );
                }
                tail.push(self.slots.id("box"), Held::Child(bounds));
            }
            self.spans.read(at, boxes + 4);
        }
        let mut egcd = self.slots.record("egcd");
        egcd.push(self.slots.id("version"), unsigned(version));
        egcd.push(self.slots.id("tail_offset"), unsigned(offset));
        tail.push(self.slots.id("egcd"), Held::Child(egcd));
        Ok(tail)
    }
}

/// The bytes a vertex holds by its flags: position 12 (0x001), weights and bone indices 8 (0x100),
/// normal and tangent 8 (0x002), colour 4 (0x010), and a UV 4 each (0x020, 0x040, 0x080).
fn vertex_size(flags: u32) -> u32 {
    [
        (0x001, 12),
        (0x100, 8),
        (0x002, 8),
        (0x010, 4),
        (0x020, 4),
        (0x040, 4),
        (0x080, 4),
    ]
    .into_iter()
    .filter(|(bit, _)| flags & bit != 0)
    .map(|(_, n)| n)
    .sum()
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn put(d: &mut [u8], at: usize, bytes: &[u8]) {
        d[at..at + bytes.len()].copy_from_slice(bytes);
    }

    /// A model of one position-only mesh (three vertices, one piece, one bone), one material and
    /// one bone of a bone table (the mesh's, as its bone table shares the record), with `blob`
    /// bytes of BNRY and one box in its tail.
    fn model(blob: usize) -> Vec<u8> {
        let mut d = vec![0; 0x1C0];
        put(&mut d, 0, b"GAWB");
        for (at, v) in [(4, 5_u32), (8, 3), (0x0C, 0x1C0)] {
            put(&mut d, at, &v.to_le_bytes());
        }
        for at in [0x18, 0x1A, 0x1C] {
            put(&mut d, at, &1_u16.to_le_bytes());
        }
        for (at, v) in [(0x58, 0x80_u64), (0x60, 0x120), (0x68, 0x128)] {
            put(&mut d, at, &v.to_le_bytes());
        }
        put(&mut d, 0x80, &0x1B8_u64.to_le_bytes());
        put(&mut d, 0x8C, &1_u16.to_le_bytes());
        put(&mut d, 0x8E, &1_u16.to_le_bytes());
        put(&mut d, 0xB8, &0x128_u64.to_le_bytes());
        for (at, v) in [(0x90, 1_u32), (0x94, 12), (0x98, 3), (0x9C, 3)] {
            put(&mut d, at, &v.to_le_bytes());
        }
        for (at, v) in [(0xA0, 0xF0_u64), (0xA8, 0xC0), (0xB0, 0x114)] {
            put(&mut d, at, &v.to_le_bytes());
        }
        put(&mut d, 0xC4, &1_u32.to_le_bytes());
        put(&mut d, 0xC8, &(-1_i32).to_le_bytes());
        put(&mut d, 0x114, &[0, 0, 1, 0, 2, 0]);
        put(&mut d, 0x120, &0x1BA_u64.to_le_bytes());
        put(&mut d, 0x128, &0x1BE_u64.to_le_bytes());
        put(&mut d, 0x1B8, b"m\0mat\0b\0");
        let mut tail = u32::try_from(blob).unwrap().to_le_bytes().to_vec();
        if blob > 0 {
            tail.extend_from_slice(b"BNRY");
            tail.resize(4 + blob, 0xEE);
            tail.extend_from_slice(&1_u32.to_le_bytes());
            tail.extend_from_slice(&4_u32.to_le_bytes());
            tail.extend_from_slice(b"col\0");
        } else {
            tail.resize(32, 0);
        }
        for f in [-1.0_f32, -1.0, -1.0, 1.0, 1.0, 1.0] {
            tail.extend_from_slice(&f.to_le_bytes());
        }
        tail.extend_from_slice(&0_u32.to_le_bytes());
        tail.extend_from_slice(b"EGCD");
        tail.extend_from_slice(&5_u32.to_le_bytes());
        tail.extend_from_slice(&0x1C0_u32.to_le_bytes());
        d.extend_from_slice(&tail);
        d
    }

    fn texts(tree: &Tree) -> Vec<&str> {
        tree.root
            .values()
            .into_iter()
            .filter_map(|(_, v)| v.text.as_deref())
            .collect()
    }

    fn ints(tree: &Tree, name: &str) -> Vec<i64> {
        let id = Slots::new("gr2").id(name);
        tree.root
            .values()
            .into_iter()
            .filter(|(f, _)| *f == id)
            .filter_map(|(_, v)| v.int)
            .collect()
    }

    #[test]
    fn reads_meshes_names_buffers_and_the_tail() {
        let tree = read_gr2(&model(0)).unwrap();
        assert_eq!(texts(&tree), ["m", "b", "mat", "b"]);
        // Vertices then indices: their offsets and sizes.
        assert_eq!(ints(&tree, "offset"), [0xF0, 0x114]);
        assert_eq!(ints(&tree, "size"), [36, 6]);
        assert_eq!(ints(&tree, "material"), [-1]);
        let id = Slots::new("gr2").id("min_x");
        let min: Vec<Option<f64>> = tree
            .root
            .values()
            .into_iter()
            .filter(|(f, _)| *f == id)
            .map(|(_, v)| v.real)
            .collect();
        assert_eq!(min, [Some(-1.0)]);
        assert_eq!(ints(&tree, "tail_offset"), [0x1C0, 0x1C0]);
        // The relocation count, 0x40-0x58, the attachment offset, the gap before the meshes, the
        // piece's rest, the gap after the indices, the bone's rest.
        assert_eq!(tree.unread, 4 + 24 + 8 + 8 + 36 + 6 + 136);
    }

    #[test]
    fn a_collidable_tail_holds_its_bnry_buffer_and_names() {
        let tree = read_gr2(&model(24)).unwrap();
        assert_eq!(texts(&tree), ["m", "b", "mat", "b", "col"]);
        assert_eq!(ints(&tree, "offset"), [0xF0, 0x114, 0x1C4]);
        assert_eq!(ints(&tree, "size"), [36, 6, 24]);
    }

    #[test]
    fn a_vertex_size_the_flags_do_not_give_or_no_footer_is_refused() {
        let mut d = model(0);
        put(&mut d, 0x94, &16_u32.to_le_bytes());
        assert!(read_gr2(&d).is_err());
        let d = model(0);
        assert!(read_gr2(&d[..0x1C0]).is_err());
    }

    #[test]
    fn a_collidable_model_reads_its_collision_names_and_their_lengths() {
        // man_arch_ext_floor_16m_curve_small.gr2, cut from the live install and kept with
        // kessel-proc's fixtures: each collision name's u32 length is read with its name, as the
        // census reads it.
        let d = include_bytes!(
            "../../kessel-proc/tests/fixtures/man_arch_ext_floor_16m_curve_small.gr2"
        );
        let tree = read_gr2(d).unwrap();
        assert_eq!(tree.unread, 312);
    }
}
