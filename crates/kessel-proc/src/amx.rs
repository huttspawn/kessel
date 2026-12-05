//! `read_amx`: an animation list (.mph.amx, magic 'AMX ') decoded to a record per animation, with
//! its name and its pose list index, and the pose lists those index (FR-KESSEL-067). Ported from
//! `kessel-discovery/examples/amx_census.py` on the `research/decode3-models` branch.
//!
//! The layout (RESEARCH 01a1c412-d675 claims[3]; all 15,207 live files parse to the last byte):
//! 'AMX ', a u8 version; records until a kind byte of 0, each a u8 kind, the animation's name and
//! its network folder (str8: a u8 length, then the bytes), and for kinds 1 and 3 a u32 pose list
//! index; then a u32 pose list count, and per pose list a u32 bone count and per bone its str8
//! name, f32[4] rotation and f32[3] translation. Bytes after the last pose list are unread.

use kessel_spice::ByteStore;

use crate::decode::{Held, Node, Scalar, Slots, TEXT, Tree, UNSIGNED};
use crate::{Cursor, Error, size, take};

/// An animation list's tree.
pub(crate) fn read_amx(b: &[u8], _: &ByteStore) -> Result<Tree, Error> {
    let magic = take(b, 0, 4, "magic")?;
    if magic != b"AMX " {
        return Err(Error::Layout(format!(
            "not an animation list: {magic:02x?}"
        )));
    }
    let mut c = Cursor { b, at: 4 };
    let mut slots = Slots::new("amx");
    let mut amx = slots.record("amx");
    let unsigned = |n: u32| Held::Value(Scalar::int(UNSIGNED, i64::from(n)));
    amx.push(slots.id("version"), unsigned(c.u8("version")?.into()));
    loop {
        let kind = c.u8("record kind")?;
        if kind == 0 {
            break;
        }
        let mut animation = slots.record("animation");
        animation.push(slots.id("kind"), unsigned(kind.into()));
        animation.push(slots.id("name"), str8(&mut c, "animation name")?);
        animation.push(slots.id("folder"), str8(&mut c, "network folder")?);
        match kind {
            1 | 3 => animation.push(slots.id("pose_list"), unsigned(c.u32("pose list index")?)),
            2 => {}
            other => return Err(Error::Layout(format!("no record kind {other}"))),
        }
        amx.push(slots.id("animation"), Held::Child(animation));
    }
    for _ in 0..c.u32("pose list count")? {
        let mut list = slots.record("pose_list");
        for _ in 0..c.u32("bone count")? {
            list.push(slots.id("bone"), Held::Child(bone(&mut c, &mut slots)?));
        }
        amx.push(slots.id("pose_list"), Held::Child(list));
    }
    Ok(Tree {
        root: amx,
        slots,
        unread: b.len() - c.at,
    })
}

/// A pose list's bone: its name, rotation (x, y, z, w) and translation (x, y, z).
fn bone(c: &mut Cursor, slots: &mut Slots) -> Result<Node, Error> {
    let mut bone = slots.record("bone");
    bone.push(slots.id("name"), str8(c, "bone name")?);
    for _ in 0..4 {
        bone.push(
            slots.id("rotation"),
            Held::Value(Scalar::real(c.f32("rotation")?)),
        );
    }
    for _ in 0..3 {
        let translation = Scalar::real(c.f32("translation")?);
        bone.push(slots.id("translation"), Held::Value(translation));
    }
    Ok(bone)
}

/// A u8 length, then that many bytes of text.
fn str8(c: &mut Cursor, what: &'static str) -> Result<Held, Error> {
    let len = size(c.u8(what)?, what)?;
    Ok(Held::Value(Scalar::text(TEXT, c.text(len, what)?)))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn str8(out: &mut Vec<u8>, s: &str) {
        out.push(u8::try_from(s.len()).unwrap());
        out.extend_from_slice(s.as_bytes());
    }

    /// A list of a kind 3 animation (pose list 0), a kind 2 one, and one pose list of one bone.
    fn amx() -> Vec<u8> {
        let mut d = b"AMX \x01".to_vec();
        d.push(3);
        str8(&mut d, "idle");
        str8(&mut d, "humanoid\\bmnnew\\");
        d.extend_from_slice(&0_u32.to_le_bytes());
        d.push(2);
        str8(&mut d, "ad_wave");
        str8(&mut d, "humanoid\\");
        d.push(0);
        d.extend_from_slice(&1_u32.to_le_bytes());
        d.extend_from_slice(&1_u32.to_le_bytes());
        str8(&mut d, "Root");
        for f in [0.0_f32, 0.0, 0.0, 1.0, 1.5, 2.5, 3.5] {
            d.extend_from_slice(&f.to_le_bytes());
        }
        d
    }

    #[test]
    fn reads_each_animation_and_its_pose_list_to_the_last_byte() {
        let tree = read_amx(&amx(), &ByteStore::new("unused")).unwrap();
        assert_eq!(tree.unread, 0);
        let texts: Vec<&str> = tree
            .root
            .values()
            .into_iter()
            .filter_map(|(_, v)| v.text.as_deref())
            .collect();
        assert_eq!(
            texts,
            [
                "idle",
                "humanoid\\bmnnew\\",
                "ad_wave",
                "humanoid\\",
                "Root"
            ]
        );
        let mut slots = Slots::new("amx");
        let pose_lists: Vec<i64> = tree
            .root
            .values()
            .into_iter()
            .filter(|(field, _)| *field == slots.id("pose_list"))
            .filter_map(|(_, v)| v.int)
            .collect();
        assert_eq!(pose_lists, [0]);
    }

    #[test]
    fn trailing_bytes_are_unread_and_an_unknown_kind_is_refused() {
        let mut d = amx();
        d.extend_from_slice(&[0xEE; 3]);
        assert_eq!(read_amx(&d, &ByteStore::new("unused")).unwrap().unread, 3);
        let mut d = amx();
        d[5] = 4;
        assert!(read_amx(&d, &ByteStore::new("unused")).is_err());
        assert!(read_amx(&d[..20], &ByteStore::new("unused")).is_err());
    }
}
