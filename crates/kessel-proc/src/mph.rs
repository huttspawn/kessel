//! `read_mph`: a morpheme network (.mph, magic MAWB) decoded as far as its rig (FR-KESSEL-066).
//! Ported from `rig` in `kessel-discovery/examples/anim_rig.py` on the `research/decode3-models`
//! branch.
//!
//! The rig (RESEARCH 01a1c412-d675 claims[5]; all 18,664 live files hold one): the u32 bone count
//! at 0x58; the i32 parent of each bone from 0x68, -1 for bone 0 and every other bone's parent
//! before it; the bone names, NUL-terminated in bone order, from the first `CharacterWorldSpaceTM`.
//! Every other byte, the network's blend logic among them, is unread.

use kessel_spice::ByteStore;

use crate::decode::{Held, SIGNED, Scalar, Slots, TEXT, Tree, UNSIGNED};
use crate::{Error, Spans, size, take, text_at, u32_at};

/// Where the bone count is.
const COUNT: usize = 0x58;
/// Where the parent table starts.
const PARENTS: usize = 0x68;
/// The first bone's name, which starts the names.
const ROOT: &[u8] = b"CharacterWorldSpaceTM\0";

/// A network's tree: its rig.
pub(crate) fn read_mph(b: &[u8], _: &ByteStore) -> Result<Tree, Error> {
    let magic = take(b, 0, 4, "magic")?;
    if magic != b"MAWB" {
        return Err(Error::Layout(format!(
            "not a morpheme network: {magic:02x?}"
        )));
    }
    let mut spans = Spans::default();
    spans.read(0, 4);
    let count = u32_at(b, COUNT, "bone count")?;
    spans.read(COUNT, 4);
    let mut slots = Slots::new("mph");
    let mut rig = slots.record("rig");
    let bone_count = Scalar::int(UNSIGNED, i64::from(count));
    rig.push(slots.id("bone_count"), Held::Value(bone_count));
    let count = size(count, "bone count")?;
    let parents = take(b, PARENTS, count.saturating_mul(4), "parent table")?;
    spans.read(PARENTS, parents.len());
    let mut at = match count {
        0 => 0,
        _ => b
            .windows(ROOT.len())
            .position(|w| w == ROOT)
            .ok_or_else(|| Error::Layout("no CharacterWorldSpaceTM".to_owned()))?,
    };
    for (i, parent) in parents.as_chunks::<4>().0.iter().enumerate() {
        let parent = i32::from_le_bytes(*parent);
        let before = usize::try_from(parent).is_ok_and(|p| p < i);
        if (i == 0 && parent != -1) || (i > 0 && !before) {
            return Err(Error::Layout(format!("bone {i}'s parent is {parent}")));
        }
        let (name, nul) = text_at(b, at, "bone name")?;
        spans.read(at, nul + 1 - at);
        at = nul + 1;
        let mut bone = slots.record("bone");
        bone.push(slots.id("name"), Held::Value(Scalar::text(TEXT, name)));
        let parent = Scalar::int(SIGNED, i64::from(parent));
        bone.push(slots.id("parent"), Held::Value(parent));
        rig.push(slots.id("bone"), Held::Child(bone));
    }
    let mut mph = slots.record("mph");
    mph.push(slots.id("rig"), Held::Child(rig));
    Ok(Tree {
        root: mph,
        slots,
        unread: spans.unread(b.len()),
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    /// A network of three bones, parents -1, 0 and `third`, with `pad` bytes before the names.
    fn mph(third: i32, pad: usize) -> Vec<u8> {
        let mut d = b"MAWB".to_vec();
        d.resize(PARENTS, 0);
        d[COUNT..COUNT + 4].copy_from_slice(&3_u32.to_le_bytes());
        for p in [-1_i32, 0, third] {
            d.extend_from_slice(&p.to_le_bytes());
        }
        d.resize(d.len() + pad, 0xEE);
        d.extend_from_slice(b"CharacterWorldSpaceTM\0Root\0Pelvis\0");
        d.extend_from_slice(&[0xAA; 5]);
        d
    }

    #[test]
    fn reads_the_rig_and_counts_the_rest_unread() {
        let d = mph(1, 9);
        let tree = read_mph(&d, &ByteStore::new("unused")).unwrap();
        let ints: Vec<Option<i64>> = tree.root.values().iter().map(|v| v.1.int).collect();
        assert_eq!(
            ints,
            [Some(3), None, Some(-1), None, Some(0), None, Some(1)]
        );
        let names: Vec<&str> = tree
            .root
            .values()
            .into_iter()
            .filter_map(|(_, v)| v.text.as_deref())
            .collect();
        assert_eq!(names, ["CharacterWorldSpaceTM", "Root", "Pelvis"]);
        let read = 4 + 4 + 12 + "CharacterWorldSpaceTM\0Root\0Pelvis\0".len();
        assert_eq!(tree.unread, d.len() - read);
    }

    #[test]
    fn a_parent_after_its_child_is_refused() {
        assert!(read_mph(&mph(2, 0), &ByteStore::new("unused")).is_err());
        assert!(read_mph(&mph(-1, 0), &ByteStore::new("unused")).is_err());
    }
}
