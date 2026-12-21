//! Cutting a bucket file (PBUK) into its GOM objects, each from its 42-byte header to its
//! payload's end.
//!
//! The bucket is a 12-byte PBUK header, a 16-byte DBLB wrapper and, at byte 28, the object DBLB:
//! a 16-byte header whose u32 at byte 8 is the first object's size, then the objects, 8-aligned,
//! each followed by an 8-byte footer that holds the next object's size. The footer chain is not
//! trusted alone (01a1c421 claim 10): where it lands inside an object's preamble the cut walks
//! back through the name to the object's true start, where a slice fails the walk scans on, and
//! after the walk a scan for `01 02 <name byte>` markers cuts any object the chain jumped past.
//! An object's payload starts where its header's u16 at byte 10 says (claim 8), and a stored
//! payload ends at hdr[36] + length (claim 11 of 01a1c428); offsets in the header count from 8
//! bytes before it. A name is printable ASCII starting with a letter or digit (01a1c428 claim 15).

use std::collections::HashSet;
use std::ops::Range;

use crate::myp::ZSTD_MAGIC;

/// Where the object DBLB starts in a bucket file.
const OBJECTS: usize = 28;
/// Footer sizes the chain trusts lie strictly between these.
const MIN_OBJECT: usize = 50;
const MAX_OBJECT: usize = 50_000;
/// A bound on the walk, far above any bucket's object count (live: about 720).
const MAX_OBJECTS: usize = 10_000;
/// The furthest the walk goes back through a name: the longest singleton name and more.
const WALKBACK_MAX: usize = 64;
/// Header byte 8 of an object whose payload is stored as it is, and of one whose payload is a
/// zstd frame.
const STORED: u8 = 0x0E;
const ZSTD: u8 = 0x0F;

/// The byte ranges of `bucket`'s objects in the bucket file, in file order, or why it is not a
/// bucket.
///
/// # Errors
/// Why the bytes are not a bucket: no PBUK header, or no DBLB at bytes 12 and 28.
pub fn objects(bucket: &[u8]) -> Result<Vec<Range<usize>>, String> {
    if bucket.len() < 44 || bucket.get(..4) != Some(b"PBUK") {
        return Err("no PBUK header".to_owned());
    }
    if &bucket[12..16] != b"DBLB" || &bucket[OBJECTS..OBJECTS + 4] != b"DBLB" {
        return Err("no DBLB at 12 and 28".to_owned());
    }
    let mut cut: Vec<Range<usize>> = walk(&bucket[OBJECTS..])
        .into_iter()
        .map(|r| r.start + OBJECTS..r.end + OBJECTS)
        .collect();
    cut.sort_by_key(|r| r.start);
    cut.dedup_by_key(|r| r.start);
    Ok(cut)
}

/// The objects of the object DBLB `data`, as ranges of `data`.
fn walk(data: &[u8]) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    let mut offset = 16;
    let mut size = usize::try_from(u32_le(data, 8)).unwrap_or(0);
    let mut chain = true;
    while offset + MIN_OBJECT < data.len() && found.len() < MAX_OBJECTS {
        if chain && size > MIN_OBJECT && offset + size <= data.len() {
            if printable(&data[offset + 42..offset + 46]) {
                let footer = &data[offset + size - 8..offset + size];
                let back = walkback(data, offset);
                let start = if back > 0 && offset >= back {
                    offset - back
                } else {
                    offset
                };
                // The slice the chain gives, shifted by the walk back as the object is.
                let Some(object) = sliced(data, start, start + size) else {
                    // A slice of the wrong size: the scan reads this same offset.
                    chain = false;
                    continue;
                };
                found.push(object);
                offset = (offset + size).next_multiple_of(8);
                match next_size(footer) {
                    Some(next) if next > MIN_OBJECT && next < MAX_OBJECT => {
                        size = next;
                        continue;
                    }
                    _ => chain = false,
                }
            } else {
                chain = false;
            }
        }
        // The scan: an object wherever a printable name sits at offset + 42.
        let name = offset + 42;
        if name + 4 >= data.len() {
            break;
        }
        if !printable(&data[name..name + 4]) {
            offset += 8;
            continue;
        }
        let start = offset.saturating_sub(walkback(data, offset));
        if let Some(object) = at(data, start) {
            offset = (object.end + 8).next_multiple_of(8).max(offset + 8);
            found.push(object);
        } else {
            offset = name_end(data, start + 42) + 8;
        }
    }
    recover(data, &mut found);
    found.retain(|o| is_object_name(name_of(data, o.start)));
    found
}

/// Cuts every object a `01 02 <name byte>` marker (`01 03` in the decimal-guid layout) starts
/// whose name the walk has not cut, from 42 bytes before its name.
fn recover(data: &[u8], found: &mut Vec<Range<usize>>) {
    let seen: HashSet<&[u8]> = found.iter().map(|o| name_of(data, o.start)).collect();
    let mut recovered = Vec::new();
    let mut i = 42;
    while i + 6 < data.len() {
        if data[i - 1] == 0x01 && matches!(data[i], 0x02 | 0x03) && is_name_byte(data[i + 1]) {
            let start = i + 1;
            let end = name_end(data, start);
            let name = &data[start..end];
            if end > start
                && end < data.len()
                && end - start < 200
                && !seen.contains(name)
                && name.contains(&b'.')
                && let Some(object) = at(data, start - 42)
            {
                i = object.end;
                recovered.push(object);
                continue;
            }
        }
        i += 1;
    }
    found.extend(recovered);
}

/// The object the chain's slice `start..end` holds: its payload must end where the slice's
/// footer begins (zstd) or within the slice (stored).
fn sliced(data: &[u8], start: usize, end: usize) -> Option<Range<usize>> {
    if end > data.len() || end < start + MIN_OBJECT {
        return None;
    }
    let object = at(&data[..end], start)?;
    match data[start + 8] {
        ZSTD => (object.end == end - 8).then_some(object),
        _ => Some(object),
    }
}

/// The object whose header starts at `start` in `data`: from its header to its payload's end,
/// the payload starting at hdr[10] - 8 and ending at the zstd frame's end or, stored, at
/// hdr[36] + length - 8.
fn at(data: &[u8], start: usize) -> Option<Range<usize>> {
    let header = data.get(start..start + 42)?;
    let u16_at = |i: usize| usize::from(u16::from_le_bytes([header[i], header[i + 1]]));
    let payload = (start + u16_at(10)).checked_sub(8)?;
    if payload <= start + 42 {
        return None;
    }
    let end = match header[8] {
        STORED => {
            let length = usize::try_from(u32_le(header, 32)).ok()?;
            let end = (start + u16_at(36) + length).checked_sub(8)?;
            (payload <= end).then_some(end)?
        }
        ZSTD => {
            let frame = data.get(payload..)?;
            if !frame.starts_with(&ZSTD_MAGIC) {
                return None;
            }
            let size = zstd::zstd_safe::find_frame_compressed_size(frame).ok()?;
            (size > 0).then_some(payload + size)?
        }
        _ => return None,
    };
    (end <= data.len()).then_some(start..end)
}

/// How far the name before `offset + 42` runs back past it: the nominal header is shorter when
/// the bytes before its name's nominal start are themselves name bytes.
fn walkback(data: &[u8], offset: usize) -> usize {
    let nominal = offset + 42;
    if nominal >= data.len() {
        return 0;
    }
    let mut steps = 0;
    while steps < WALKBACK_MAX && nominal > steps && is_name_byte(data[nominal - 1 - steps]) {
        steps += 1;
    }
    steps
}

/// The next object's size a footer holds: a u16 from its first non-zero byte, or that byte alone.
fn next_size(footer: &[u8]) -> Option<usize> {
    let first = footer.iter().position(|&b| b != 0)?;
    if first + 2 <= footer.len() {
        let size = usize::from(u16::from_le_bytes([footer[first], footer[first + 1]]));
        if size > MIN_OBJECT && size < MAX_OBJECT {
            return Some(size);
        }
    }
    let size = usize::from(footer[first]);
    (size > MIN_OBJECT).then_some(size)
}

fn u32_le(b: &[u8], at: usize) -> u32 {
    b.get(at..at + 4)
        .map_or(0, |s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}

fn printable(b: &[u8]) -> bool {
    b.iter().all(|c| (0x20..0x7f).contains(c))
}

/// A byte a walk back through a name passes: letters, digits, '.' and '_'.
fn is_name_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'.' || b == b'_'
}

/// Where the NUL-terminated text at `at` ends: its NUL, or the end of `data`.
fn name_end(data: &[u8], at: usize) -> usize {
    data.get(at..)
        .and_then(|rest| rest.iter().position(|&b| b == 0))
        .map_or(data.len(), |n| at + n)
}

/// The name of the object whose header starts at `start`.
fn name_of(data: &[u8], start: usize) -> &[u8] {
    let at = (start + 42).min(data.len());
    &data[at..name_end(data, at)]
}

/// A name a real object can carry: printable ASCII, starting with a letter or digit.
fn is_object_name(name: &[u8]) -> bool {
    name.first().is_some_and(u8::is_ascii_alphanumeric) && printable(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn walkback_runs_back_through_a_pascal_case_name() {
        let mut data = vec![0xCC; 25];
        data.extend_from_slice(b"tagTablePrototype");
        data.push(0);
        data.extend_from_slice(&[0xCC; 16]);
        assert_eq!(walkback(&data, 0), 17);
    }

    #[test]
    fn walkback_stops_at_its_cap() {
        assert_eq!(walkback(&[b'a'; 200], 100), WALKBACK_MAX);
    }

    #[test]
    fn a_footer_gives_the_next_size_from_its_first_non_zero_byte() {
        assert_eq!(next_size(&[0, 0, 0x34, 0x12, 0, 0, 0, 0]), Some(0x1234));
        assert_eq!(next_size(&[0; 8]), None);
        assert_eq!(next_size(&[0, 0, 0, 0, 0, 0, 0, 0x40]), Some(0x40));
    }

    #[test]
    fn names_start_with_a_letter_or_digit_and_are_printable() {
        assert!(is_object_name(
            b"dynamic.garmenthue.garmenthue_tier-x-0_h33_p"
        ));
        assert!(is_object_name(b"2chr"));
        assert!(!is_object_name(b".\x03chr"));
        assert!(!is_object_name(b"2\x05\x06chr.darth_kallig"));
        assert!(!is_object_name(b""));
    }

    #[test]
    fn a_header_with_another_payload_flag_is_no_object() {
        let mut data = vec![0; 120];
        data[8] = 0x0D;
        data[10] = 60;
        assert_eq!(at(&data, 0), None);
    }
}
