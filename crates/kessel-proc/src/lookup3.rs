//! The archive's file key: Bob Jenkins' lookup3 `hashlittle2` of a file's path (case kept,
//! UTF-8, no NUL, both seeds 0), its `*pb` output in the key's high 32 bits and its `*pc` in the
//! low, as the install's archives and its `hashes_filename.txt` (`PH#SH#path`) have it.

/// The key a MYP archive files `path` under, as `spice_file.key` holds it.
#[must_use]
pub fn lookup3(path: &str) -> u64 {
    let (pc, pb) = hashlittle2(path.as_bytes());
    u64::from(pb) << 32 | u64::from(pc)
}

fn mix(mut a: u32, mut b: u32, mut c: u32) -> (u32, u32, u32) {
    a = a.wrapping_sub(c) ^ c.rotate_left(4);
    c = c.wrapping_add(b);
    b = b.wrapping_sub(a) ^ a.rotate_left(6);
    a = a.wrapping_add(c);
    c = c.wrapping_sub(b) ^ b.rotate_left(8);
    b = b.wrapping_add(a);
    a = a.wrapping_sub(c) ^ c.rotate_left(16);
    c = c.wrapping_add(b);
    b = b.wrapping_sub(a) ^ a.rotate_left(19);
    a = a.wrapping_add(c);
    c = c.wrapping_sub(b) ^ b.rotate_left(4);
    b = b.wrapping_add(a);
    (a, b, c)
}

fn final_mix(mut a: u32, mut b: u32, mut c: u32) -> (u32, u32) {
    c = (c ^ b).wrapping_sub(b.rotate_left(14));
    a = (a ^ c).wrapping_sub(c.rotate_left(11));
    b = (b ^ a).wrapping_sub(a.rotate_left(25));
    c = (c ^ b).wrapping_sub(b.rotate_left(16));
    a = (a ^ c).wrapping_sub(c.rotate_left(4));
    b = (b ^ a).wrapping_sub(a.rotate_left(14));
    c = (c ^ b).wrapping_sub(b.rotate_left(24));
    (c, b)
}

/// `hashlittle2` with both seeds 0: its `*pc` and `*pb` outputs, c and b.
fn hashlittle2(key: &[u8]) -> (u32, u32) {
    // lookup3 adds the length as a u32; a longer path wraps as the C code's does.
    #[allow(clippy::cast_possible_truncation)]
    let a0 = 0xDEAD_BEEF_u32.wrapping_add(key.len() as u32);
    let (mut a, mut b, mut c) = (a0, a0, a0);
    let mut rest = key;
    while rest.len() > 12 {
        let (block, tail) = rest.split_at(12);
        let word =
            |i: usize| u32::from_le_bytes([block[i], block[i + 1], block[i + 2], block[i + 3]]);
        (a, b, c) = mix(
            a.wrapping_add(word(0)),
            b.wrapping_add(word(4)),
            c.wrapping_add(word(8)),
        );
        rest = tail;
    }
    if rest.is_empty() {
        return (c, b);
    }
    // The last 1-12 bytes, zero-padded, as three little-endian words.
    let mut last = [0_u8; 12];
    last[..rest.len()].copy_from_slice(rest);
    let word = |i: usize| u32::from_le_bytes([last[i], last[i + 1], last[i + 2], last[i + 3]]);
    final_mix(
        a.wrapping_add(word(0)),
        b.wrapping_add(word(4)),
        c.wrapping_add(word(8)),
    )
}

#[cfg(test)]
mod tests {
    use super::lookup3;

    /// Keys the live install's archives file these paths under (its `hashes_filename.txt` lines
    /// `0055C925#535CF5AE#/resources/systemgenerated/buckets/931.bkt` and its neighbours).
    #[test]
    fn a_path_gives_the_key_its_archive_files_it_under() {
        assert_eq!(
            lookup3("/resources/systemgenerated/buckets/931.bkt"),
            0x0055_C925_535C_F5AE
        );
        assert_eq!(
            lookup3("/resources/systemgenerated/buckets/731.bkt"),
            0x0085_5E41_C6EB_4449
        );
        assert_eq!(
            lookup3("/resources/systemgenerated/buckets/902.bkt"),
            0x0087_55DC_A479_A18C
        );
    }
}
