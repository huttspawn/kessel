//! `read_wem`: a Wwise sound decoded to a chunk per RIFF chunk, its fmt fields, and its audio data
//! as a buffer (FR-KESSEL-062). Ported from `kessel-discovery/examples/wem_reader.py` on the
//! research/decode3-media branch.
//!
//! The layout (RESEARCH 01a1c3eb-f299 claims[22]): RIFF, a u32 size counting from byte 8, WAVE,
//! then chunks of a 4-byte tag, a u32 size and a body padded to an even length. fmt starts with
//! the u16 format tag, then the u16 channel count and u32 sample rate. A tag 0xFFFF fmt is 0x42
//! bytes and holds the vorb block at 0x18: the sample count at +0x00, the seek table size at
//! +0x10, the first audio packet at +0x14, the codebook hash at +0x24 and the two blocksize
//! exponents at +0x28 and +0x29. Its data chunk holds the seek table, then the setup packet, which
//! ends at the first audio packet, then the audio packets, which fill the chunk; each packet is a
//! u16 size and its bytes. The audio data is a buffer: its offset and size are facts, and it is not
//! decoded (claims[23]: decoding needs a codebook library no file of the client holds).
//!
//! A unit shorter than its RIFF size is a prefetch head, the part of a streamed wem a bank embeds:
//! its chunks are read as far as the unit goes, and its packets are not checked.
//!
//! What the layout does not give is unread: the rest of fmt, and every chunk other than fmt and
//! data.

use kessel_spice::ByteStore;

use crate::decode::{Held, Node, Scalar, Slots, Tree, UNSIGNED};
use crate::{Error, take, u16_at, u32_at};

/// Where the chunks start: after RIFF, its size and WAVE.
const CHUNKS: usize = 12;
/// The format tag of Wwise Vorbis, and its fmt chunk's size.
const VORBIS: u16 = 0xFFFF;
const VORBIS_FMT: usize = 0x42;
/// Where the vorb block starts in fmt.
const VORB: usize = 0x18;
/// The fmt bytes the layout gives: format tag, channel count and sample rate, and with vorb its
/// sample count, seek table size, first audio packet, codebook hash and blocksize exponents.
const FMT_FIELDS: usize = 8;
const VORB_FIELDS: usize = 18;

/// An unsigned scalar.
fn unsigned(v: u32) -> Held {
    Held::Value(Scalar::int(UNSIGNED, i64::from(v)))
}

/// `n` as an unsigned scalar.
fn length(n: usize) -> Held {
    Held::Value(Scalar::int(UNSIGNED, i64::try_from(n).unwrap_or(i64::MAX)))
}

/// A sound's tree.
pub(crate) fn read_wem(b: &[u8], _: &ByteStore) -> Result<Tree, Error> {
    if take(b, 0, 4, "magic")? != b"RIFF" || take(b, 8, 4, "form")? != b"WAVE" {
        return Err(Error::Layout("not RIFF/WAVE".to_owned()));
    }
    let declared = usize::try_from(u32_at(b, 4, "RIFF size")?).map_err(|_| Error::Short("RIFF"))?;
    let declared = declared.saturating_add(8);
    if declared < b.len() {
        return Err(Error::Layout(format!(
            "the RIFF size gives {declared} bytes, the unit holds {}",
            b.len()
        )));
    }
    let prefetch = declared > b.len();
    let mut slots = Slots::new("wem");
    let mut wem = slots.record("wem");
    let (mut at, mut unread) = (CHUNKS, 0);
    let (mut format, mut data) = (None, None);
    while at + 8 <= b.len() {
        let tag: String = b[at..at + 4].iter().map(|&c| char::from(c)).collect();
        let size =
            usize::try_from(u32_at(b, at + 4, "chunk size")?).map_err(|_| Error::Short("chunk"))?;
        let start = at + 8;
        let present = if prefetch {
            size.min(b.len() - start)
        } else {
            size
        };
        let body = take(b, start, present, "chunk")?;
        let mut chunk = slots.chunk(&tag);
        match tag.as_str() {
            "fmt " => {
                let (read, vorb) = fmt(body, &mut slots, &mut chunk)?;
                format = format.or(Some(vorb));
                unread += present - read;
            }
            "data" => {
                chunk.push(slots.id("offset"), length(start));
                chunk.push(slots.id("size"), length(present));
                data = data.or(Some(body));
            }
            _ => unread += present,
        }
        wem.push(slots.id(&tag), Held::Child(chunk));
        at = start + size + (size & 1);
    }
    let vorb = format.ok_or_else(|| Error::Layout("no fmt chunk".to_owned()))?;
    let data = data.ok_or_else(|| Error::Layout("no data chunk".to_owned()))?;
    if let (Some(vorb), false) = (vorb, prefetch) {
        packets(data, vorb)?;
    }
    Ok(Tree {
        root: wem,
        slots,
        unread: unread + b.len().saturating_sub(at),
    })
}

/// The seek table size and first audio packet a Vorbis data chunk's packets are checked by.
type Vorb = (usize, usize);

/// fmt's format tag and, for 0xFFFF, its vorb fields, as facts of `chunk`; the number of bytes the
/// layout gives, and for 0xFFFF what its packets are checked by.
fn fmt(body: &[u8], slots: &mut Slots, chunk: &mut Node) -> Result<(usize, Option<Vorb>), Error> {
    let tag = u16_at(body, 0, "format tag")?;
    take(body, 0, FMT_FIELDS, "fmt")?;
    chunk.push(slots.id("format_tag"), unsigned(u32::from(tag)));
    if tag != VORBIS {
        return Ok((FMT_FIELDS, None));
    }
    if body.len() != VORBIS_FMT {
        return Err(Error::Layout(format!(
            "a 0xFFFF fmt of {:#x} bytes",
            body.len()
        )));
    }
    let samples = u32_at(body, VORB, "sample count")?;
    let seek = u32_at(body, VORB + 0x10, "seek table size")?;
    let first = u32_at(body, VORB + 0x14, "first audio packet")?;
    let hash = u32_at(body, VORB + 0x24, "codebook hash")?;
    let (small, large) = (body[VORB + 0x28], body[VORB + 0x29]);
    if !(6..=13).contains(&small) || !(6..=13).contains(&large) || small > large {
        return Err(Error::Layout(format!(
            "blocksize exponents {small} and {large}"
        )));
    }
    chunk.push(slots.id("sample_count"), unsigned(samples));
    chunk.push(slots.id("seek_table_size"), unsigned(seek));
    chunk.push(slots.id("first_audio_packet"), unsigned(first));
    chunk.push(slots.id("codebook_hash"), unsigned(hash));
    chunk.push(slots.id("blocksize_0"), unsigned(u32::from(small)));
    chunk.push(slots.id("blocksize_1"), unsigned(u32::from(large)));
    let at = |n: u32| usize::try_from(n).map_err(|_| Error::Short("vorb"));
    Ok((FMT_FIELDS + VORB_FIELDS, Some((at(seek)?, at(first)?))))
}

/// Checks a Vorbis data chunk's packets: the setup packet after the seek table ends at the first
/// audio packet, and the audio packets fill the chunk.
fn packets(data: &[u8], (seek, first): Vorb) -> Result<(), Error> {
    let setup = usize::from(u16_at(data, seek, "setup packet")?);
    if seek + 2 + setup != first {
        return Err(Error::Layout(format!(
            "the setup packet ends at {}, the first audio packet is at {first}",
            seek + 2 + setup
        )));
    }
    let mut at = first;
    while at < data.len() {
        at += 2 + usize::from(u16_at(data, at, "audio packet")?);
    }
    if at != data.len() {
        return Err(Error::Layout(format!(
            "the audio packets overrun the data by {}",
            at - data.len()
        )));
    }
    Ok(())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn chunk(out: &mut Vec<u8>, tag: [u8; 4], body: &[u8]) {
        out.extend_from_slice(&tag);
        out.extend_from_slice(&u32::try_from(body.len()).unwrap().to_le_bytes());
        out.extend_from_slice(body);
        if body.len() % 2 == 1 {
            out.push(0);
        }
    }

    fn riff(chunks: &[u8]) -> Vec<u8> {
        let mut b = b"RIFF".to_vec();
        b.extend_from_slice(&u32::try_from(chunks.len() + 4).unwrap().to_le_bytes());
        b.extend_from_slice(b"WAVE");
        b.extend_from_slice(chunks);
        b
    }

    /// A Vorbis wem: a seek table of 2 bytes, a setup packet of 3, two audio packets of 1 and 4.
    fn vorbis() -> Vec<u8> {
        let mut fmt = vec![0; VORBIS_FMT];
        fmt[..2].copy_from_slice(&VORBIS.to_le_bytes());
        fmt[VORB..VORB + 4].copy_from_slice(&1000_u32.to_le_bytes());
        fmt[VORB + 0x10..VORB + 0x14].copy_from_slice(&2_u32.to_le_bytes());
        fmt[VORB + 0x14..VORB + 0x18].copy_from_slice(&7_u32.to_le_bytes());
        fmt[VORB + 0x24..VORB + 0x28].copy_from_slice(&0x4A0B_A5CC_u32.to_le_bytes());
        fmt[VORB + 0x28] = 8;
        fmt[VORB + 0x29] = 11;
        let mut chunks = Vec::new();
        chunk(&mut chunks, *b"fmt ", &fmt);
        chunk(&mut chunks, *b"cue ", b"abc");
        chunk(&mut chunks, *b"data", b"ss\x03\x00SSS\x01\x00a\x04\x00bbbb");
        riff(&chunks)
    }

    #[test]
    fn reads_fmt_and_the_data_buffer() {
        let tree = read_wem(&vorbis(), &ByteStore::new("unused")).unwrap();
        let mut slots = Slots::new("wem");
        let got: Vec<(u64, Option<i64>)> = tree
            .root
            .values()
            .into_iter()
            .map(|(f, v)| (f, v.int))
            .collect();
        let data = 12 + 8 + VORBIS_FMT + 8 + 4 + 8;
        let expected: Vec<(u64, Option<i64>)> = [
            ("format_tag", 0xFFFF),
            ("sample_count", 1000),
            ("seek_table_size", 2),
            ("first_audio_packet", 7),
            ("codebook_hash", 0x4A0B_A5CC),
            ("blocksize_0", 8),
            ("blocksize_1", 11),
            ("offset", i64::try_from(data).unwrap()),
            ("size", 16),
        ]
        .into_iter()
        .map(|(name, v)| (slots.id(name), Some(v)))
        .collect();
        assert_eq!(got, expected);
        // fmt's 40 bytes the layout does not give, and cue's 3.
        assert_eq!(tree.unread, VORBIS_FMT - 26 + 3);
    }

    #[test]
    fn packets_that_do_not_fill_the_data_are_refused() {
        let mut b = vorbis();
        let last = b.len() - 5;
        b[last] = 5;
        assert!(read_wem(&b, &ByteStore::new("unused")).is_err());
    }

    #[test]
    fn a_prefetch_head_reads_as_far_as_it_goes() {
        let b = vorbis();
        let tree = read_wem(&b[..b.len() - 6], &ByteStore::new("unused")).unwrap();
        let size = tree.root.values().last().unwrap().1.int;
        assert_eq!(size, Some(10));
    }

    #[test]
    fn another_format_holds_its_tag_alone() {
        let mut fmt = vec![0; 24];
        fmt[..2].copy_from_slice(&2_u16.to_le_bytes());
        let mut chunks = Vec::new();
        chunk(&mut chunks, *b"fmt ", &fmt);
        chunk(&mut chunks, *b"data", b"pcm");
        let tree = read_wem(&riff(&chunks), &ByteStore::new("unused")).unwrap();
        assert_eq!(tree.root.values()[0].1.int, Some(2));
        assert_eq!(tree.unread, 24 - 8);
    }

    #[test]
    fn a_unit_longer_than_its_riff_size_or_not_riff_is_refused() {
        let mut b = vorbis();
        b.extend_from_slice(b"xx");
        assert!(read_wem(&b, &ByteStore::new("unused")).is_err());
        assert!(read_wem(b"RIFF\0\0\0\0WAVX", &ByteStore::new("unused")).is_err());
    }
}
