//! client.gom: a DBLB file of type records ('DBLB', u32 version 2, records from +8, each padded
//! to 8 bytes, a length of 0 ends the list).

use serde_json::{Map, Value, json};

use crate::{Error, gives, row, take, text_at, u16_at, u32_at, u64_at};

/// The declared tag of a field that holds an enum.
const ENUM: u8 = 0x05;

/// A `spice_gom_type` row per record, a `spice_gom_field_of` row per class record's property ref,
/// and a `spice_gom_member` row per enum record's member. No field record carries a default, so
/// default is null; a field declared 0x05 names its enum's type id, the u64 little-endian at 0x21.
///
/// # Errors
/// [`Error`] when the bytes end before, or differ from, what client.gom's layout puts there.
pub fn read_client_gom(b: &[u8], input: &Map<String, Value>) -> Result<Map<String, Value>, Error> {
    let gom = &input["content"];
    if take(b, 0, 4, "magic")? != b"DBLB" || u32_at(b, 4, "version")? != 2 {
        return Err(Error::Layout("not a DBLB file of version 2".to_owned()));
    }
    let (mut types, mut fields, mut members) = (Vec::new(), Vec::new(), Vec::new());
    let mut at = 8;
    loop {
        let len =
            usize::try_from(u32_at(b, at, "record length")?).map_err(|_| Error::Short("record"))?;
        if len == 0 {
            break;
        }
        let r = take(b, at, len, "record")?;
        let id = u64_at(r, 8, "record id")?;
        let flags = u16_at(r, 0x10, "record flags")?;
        let (mut parents, mut declared_tag) = ((Value::Null, Value::Null), Value::Null);
        let mut enum_type = Value::Null;
        let kind = match (flags >> 3) & 0xF {
            1 => "instance",
            2 => {
                let table = usize::from(u16_at(r, 0x1A, "member table")?);
                for index in 0..usize::from(u16_at(r, 0x18, "member count")?) {
                    let name_at = usize::from(u16_at(r, table + 2 * index, "member")?);
                    let (name, _) = text_at(r, name_at, "member")?;
                    members.push(row([
                        ("gom", gom.clone()),
                        ("enum_id", json!(id)),
                        ("index", json!(index)),
                        ("name", json!(name)),
                    ]));
                }
                "enum"
            }
            3 => {
                let tag = take(r, 0x20, 1, "declared tag")?[0];
                if tag == ENUM {
                    enum_type = json!(u64_at(r, 0x21, "enum type")?);
                }
                declared_tag = json!(tag);
                "field"
            }
            4 => {
                parents = (
                    json!(u64_at(r, 0x18, "parent")?),
                    json!(u64_at(r, 0x20, "parent")?),
                );
                for position in 0..usize::from(u16_at(r, 0x2E, "property count")?) {
                    let field_id = u64_at(r, 0x38 + 8 * position, "property ref")?;
                    fields.push(row([
                        ("gom", gom.clone()),
                        ("class_id", json!(id)),
                        ("position", json!(position)),
                        ("field_id", json!(field_id)),
                    ]));
                }
                "class"
            }
            5 => "association",
            other => return Err(Error::Layout(format!("record {id:#x} has kind {other}"))),
        };
        types.push(row([
            ("gom", gom.clone()),
            ("id", json!(id)),
            ("kind", json!(kind)),
            ("name_hash", json!(u32_at(r, 4, "name hash")?)),
            ("flags", json!(flags)),
            ("parent1", parents.0),
            ("parent2", parents.1),
            ("declared_tag", declared_tag),
            ("default", Value::Null),
            ("enum_type", enum_type),
        ]));
        at += len.next_multiple_of(8);
    }
    Ok(gives([
        ("spice_gom_type", Value::Array(types)),
        ("spice_gom_field_of", Value::Array(fields)),
        ("spice_gom_member", Value::Array(members)),
    ]))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn read(b: &[u8]) -> Result<Map<String, Value>, Error> {
        read_client_gom(b, &gives([("content", json!("g"))]))
    }

    #[test]
    fn a_list_with_no_zero_length_is_refused() {
        assert!(read(b"DBLB\x02\x00\x00\x00").is_err());
        assert!(read(b"DBLB\x03\x00\x00\x00\x00\x00\x00\x00").is_err());
        assert!(read(b"DBLB\x02\x00\x00\x00\x00\x00\x00\x00").is_ok());
    }

    #[test]
    fn an_unknown_kind_is_refused() {
        let mut b = b"DBLB\x02\x00\x00\x00".to_vec();
        let mut record = vec![0; 24];
        record[0] = 24;
        record[0x10] = 7 << 3;
        b.extend_from_slice(&record);
        b.extend_from_slice(&[0; 4]);
        assert!(read(&b).is_err());
    }
}
