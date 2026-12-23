//! GOM objects: a bucket object's 42-byte header, name and payload (`read_header`), and a
//! conversation's PROT header (`read_prot`). Offsets the header stores count from 8 bytes before
//! its start.

use std::io::Read as _;

use serde_json::{Map, Value, json};

use crate::{Error, gives, number, row, take, text_at, u16_at, u32_at, u64_at};

/// Header byte 8 of an object whose payload is one zstd frame.
const ZSTD: u8 = 0x0F;
/// Header byte 8 of an object whose payload is stored as it is.
const STORED: u8 = 0x0E;

/// A bucket object's `spice_object` row and its `spice_object_class` rows.
///
/// # Errors
/// [`Error`] when the bytes end before, or differ from, what a bucket object's layout puts
/// there, or its zstd payload does not decompress.
pub fn read_header(b: &[u8], input: &Map<String, Value>) -> Result<Map<String, Value>, Error> {
    let content = &input["content"];
    take(b, 0, 42, "header")?;
    let guid = u64_at(b, 0, "guid")?;
    let flag = b[8];
    let at = |offset: u16| {
        usize::from(offset)
            .checked_sub(8)
            .ok_or(Error::Short("header"))
    };
    let (h10, h28, h30) = (
        u16_at(b, 10, "header")?,
        u16_at(b, 28, "header")?,
        u16_at(b, 30, "header")?,
    );
    let (h32, h36) = (u32_at(b, 32, "header")?, u16_at(b, 36, "header")?);
    let (fqn, nul) = text_at(b, 42, "name")?;
    let start = at(h10)?;
    let between = b.get(nul + 1..start).ok_or(Error::Short("payload start"))?;
    let layout = match between.split_last() {
        Some((0, [])) => "plain",
        Some((0, digits)) if digits.iter().all(u8::is_ascii_digit) => "decimal-guid",
        Some((0, _)) => "described",
        _ => {
            return Err(Error::Layout(format!(
                "no layout has {between:02x?} before the payload"
            )));
        }
    };
    let payload = payload(b)?;
    let in_payload = |offset: u16| usize::from(offset).checked_sub(usize::from(h10));
    let glommed = in_payload(h30).ok_or(Error::Short("glommed class ids"))?;
    let classes = (0..usize::from(h28))
        .map(|i| {
            let class_id = u64_at(&payload, glommed + 8 * i, "glommed class ids")?;
            Ok(row([
                ("content", content.clone()),
                ("position", json!(i)),
                ("class_id", json!(class_id)),
            ]))
        })
        .collect::<Result<Vec<_>, Error>>()?;
    let (class_id, field_count) = if h32 == 0 {
        (Value::Null, Value::Null)
    } else {
        let stream = in_payload(h36).ok_or(Error::Short("field stream"))?;
        let (class_id, next) = number(&payload, stream, "stream class id")?;
        (
            json!(class_id),
            json!(number(&payload, next, "field count")?.0),
        )
    };
    let object = row([
        ("content", content.clone()),
        ("guid", json!(guid)),
        ("kind", json!(kind(&fqn))),
        ("guid_proved", json!(folds(&fqn, guid))),
        ("fqn", json!(fqn)),
        ("layout", json!(layout)),
        ("payload_flag", json!(flag)),
        ("class_id", json!(u64_at(b, 16, "class id")?)),
        ("stream_class_id", class_id),
        ("field_count", field_count),
    ]);
    Ok(gives([
        ("spice_object", object),
        ("spice_object_class", Value::Array(classes)),
    ]))
}

/// A bucket object's payload: its zstd frame decompressed, or its stored bytes as they are.
fn payload(b: &[u8]) -> Result<Vec<u8>, Error> {
    let start = usize::from(u16_at(b, 10, "header")?)
        .checked_sub(8)
        .ok_or(Error::Short("header"))?;
    match take(b, 8, 1, "header")?[0] {
        ZSTD => {
            let frame = b.get(start..).ok_or(Error::Short("payload"))?;
            let mut out = Vec::new();
            zstd::stream::read::Decoder::new(frame)
                .map(zstd::stream::read::Decoder::single_frame)
                .and_then(|mut d| d.read_to_end(&mut out))
                .map_err(Error::Zstd)?;
            Ok(out)
        }
        STORED => {
            let len =
                usize::try_from(u32_at(b, 32, "header")?).map_err(|_| Error::Short("payload"))?;
            let end = usize::from(u16_at(b, 36, "header")?)
                .checked_sub(8)
                .ok_or(Error::Short("header"))?
                + len;
            let len = end.checked_sub(start).ok_or(Error::Short("payload"))?;
            Ok(take(b, start, len, "payload")?.to_vec())
        }
        other => Err(Error::Layout(format!("payload flag {other:#04x}"))),
    }
}

/// A bucket object's payload and where its field stream starts in it (hdr[36] - hdr[10]), or no
/// start when the stream is empty (hdr[32] = 0).
pub(crate) fn stream(b: &[u8]) -> Result<(Vec<u8>, Option<usize>), Error> {
    take(b, 0, 42, "header")?;
    let payload = payload(b)?;
    if u32_at(b, 32, "header")? == 0 {
        return Ok((payload, None));
    }
    let start = usize::from(u16_at(b, 36, "header")?)
        .checked_sub(usize::from(u16_at(b, 10, "header")?))
        .ok_or(Error::Short("field stream"))?;
    Ok((payload, Some(start)))
}

/// A conversation's `spice_object` row from its PROT header: what the header proves, the rest null.
///
/// # Errors
/// [`Error`] when the bytes end before, or differ from, what a conversation's PROT header puts
/// there.
pub fn read_prot(b: &[u8], input: &Map<String, Value>) -> Result<Map<String, Value>, Error> {
    if take(b, 0, 4, "magic")? != b"PROT" {
        return Err(Error::Layout("no PROT magic".to_owned()));
    }
    let guid = u64_at(b, 8, "guid")?;
    let (fqn, _) = text_at(b, 0x14, "name")?;
    let object = row([
        ("content", input["content"].clone()),
        ("guid", json!(guid)),
        ("kind", json!(kind(&fqn))),
        ("guid_proved", json!(folds(&fqn, guid))),
        ("fqn", json!(fqn)),
        ("layout", json!("prot")),
        ("payload_flag", Value::Null),
        ("class_id", Value::Null),
        ("stream_class_id", Value::Null),
        ("field_count", Value::Null),
    ]);
    Ok(gives([("spice_object", object)]))
}

/// A conversation's content region: the bytes after its PROT header's name, whose length (its
/// NUL included) is the u32 at byte 16.
pub(crate) fn region(b: &[u8]) -> Result<&[u8], Error> {
    if take(b, 0, 4, "magic")? != b"PROT" {
        return Err(Error::Layout("no PROT magic".to_owned()));
    }
    let len = usize::try_from(u32_at(b, 16, "name length")?).map_err(|_| Error::Short("name"))?;
    b.get(20 + len..).ok_or(Error::Short("name"))
}

/// The first segment of a dotted name, or `singleton` for a name with no dot.
fn kind(fqn: &str) -> &str {
    fqn.split_once('.').map_or("singleton", |(first, _)| first)
}

/// Whether `guid` is the fold of the FNV-1a 64 of the uppercased `fqn`:
/// 0xE000 << 48 | (h & 0x0000FFFFFFFF0000) | ((h ^ (h >> 48)) & 0xFFFF).
fn folds(fqn: &str, guid: i64) -> bool {
    let h = fqn.bytes().fold(0xCBF2_9CE4_8422_2325_u64, |h, c| {
        (h ^ u64::from(c.to_ascii_uppercase())).wrapping_mul(0x0100_0000_01B3)
    });
    let fold = 0xE000 << 48 | (h & 0x0000_FFFF_FFFF_0000) | ((h ^ (h >> 48)) & 0xFFFF);
    fold == guid.cast_unsigned()
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    /// A 0x0E object named `fqn` with `between` after its name's NUL and `stream` as its payload.
    fn stored(fqn: &str, between: &[u8], stream: &[u8]) -> Vec<u8> {
        let start = 42 + fqn.len() + 1 + between.len();
        let mut b = vec![0; 42];
        b[8] = STORED;
        let h10 = u16::try_from(start + 8).unwrap();
        b[10..12].copy_from_slice(&h10.to_le_bytes());
        b[30..32].copy_from_slice(&h10.to_le_bytes());
        b[32..36].copy_from_slice(&u32::try_from(stream.len()).unwrap().to_le_bytes());
        b[36..38].copy_from_slice(&h10.to_le_bytes());
        b.extend_from_slice(fqn.as_bytes());
        b.push(0);
        b.extend_from_slice(between);
        b.extend_from_slice(stream);
        b
    }

    fn input() -> Map<String, Value> {
        gives([("content", json!("c"))])
    }

    fn object(b: &[u8]) -> Result<Value, Error> {
        read_header(b, &input()).map(|mut out| out.remove("spice_object").unwrap())
    }

    #[test]
    fn a_stored_payload_gives_its_stream_numbers() {
        let o = object(&stored("dec.x", &[0], &[0xC9, 0x01, 0xD1, 0x02, 0xCF])).unwrap();
        assert_eq!(
            (o["stream_class_id"].clone(), o["field_count"].clone()),
            (json!(0x1D1), json!(2))
        );
        assert_eq!(o["kind"], "dec");
        assert_eq!(o["guid_proved"], false);
    }

    #[test]
    fn an_unknown_gap_before_the_payload_is_refused() {
        assert!(object(&stored("dec.x", &[], &[1, 1])).is_err());
        assert!(object(&stored("dec.x", b"12", &[1, 1])).is_err());
    }

    #[test]
    fn a_short_or_unknown_header_is_refused() {
        assert!(object(&[0; 20]).is_err());
        let mut b = stored("dec.x", &[0], &[1, 1]);
        b[8] = 0x0D;
        assert!(object(&b).is_err());
    }

    #[test]
    fn a_fqn_folds_to_its_guid() {
        assert!(folds(
            "cnv.test.alex.taxi",
            0xE000_5F3D_F6E9_4941_u64.cast_signed()
        ));
        assert!(!folds("cnv.test.alex.taxi", 0));
    }

    /// FR-KESSEL-031, f9861e3d1fa5.
    #[test]
    fn an_objects_class_is_header_bytes_16_to_23() {
        let mut b = stored("dec.x", &[0], &[1, 1]);
        let class = 0x4000_0009_6745_3DBA_u64;
        b[16..24].copy_from_slice(&class.to_le_bytes());
        assert_eq!(object(&b).unwrap()["class_id"], json!(class.cast_signed()));
    }

    /// FR-KESSEL-031, d47b433f6a33.
    #[test]
    fn a_conversation_records_what_its_prot_header_proves_and_the_rest_null() {
        let b = include_bytes!("../../kessel-proc/tests/fixtures/conversation.node");
        assert_eq!(
            read_prot(b, &input()).unwrap()["spice_object"],
            json!({
                "content": "c", "guid": 0xE000_5F3D_F6E9_4941_u64.cast_signed(),
                "kind": "cnv", "guid_proved": true, "fqn": "cnv.test.alex.taxi",
                "layout": "prot", "payload_flag": null, "class_id": null,
                "stream_class_id": null, "field_count": null,
            })
        );
    }

    #[test]
    fn a_prot_without_its_magic_is_refused() {
        assert!(read_prot(b"PROX\x02\x00\x05\x00", &input()).is_err());
    }
}
