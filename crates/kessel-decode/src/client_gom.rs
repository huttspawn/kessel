//! client.gom: a DBLB file of type records ('DBLB', u32 version 2, records from +8, each padded
//! to 8 bytes, a length of 0 ends the list).

use serde_json::{Map, Value, json};

use crate::{Error, gives, row, take, text_at, u16_at, u32_at, u64_at};

/// The declared tag of a field that holds an enum.
const ENUM: u8 = 0x05;

/// A `spice_gom_type` row per record, a `spice_gom_base` row per class record's base class, a
/// `spice_gom_field_of` row per class record's own field, and a `spice_gom_member` row per enum
/// record's member. A field declared 0x05 names its enum's type id, the u64 little-endian at 0x21.
/// A class record holds two D000 ids, at 0x18 and 0x20, and two lists of u64 ids: its base classes,
/// counted at 0x2A and starting where 0x2C says, and its own fields, counted at 0x2E and starting
/// where 0x30 says, both from the record's start.
///
/// # Errors
/// [`Error`] when the bytes end before, or differ from, what client.gom's layout puts there.
pub fn read_client_gom(b: &[u8], input: &Map<String, Value>) -> Result<Map<String, Value>, Error> {
    let gom = &input["content"];
    if take(b, 0, 4, "magic")? != b"DBLB" || u32_at(b, 4, "version")? != 2 {
        return Err(Error::Layout("not a DBLB file of version 2".to_owned()));
    }
    let (mut types, mut members) = (Vec::new(), Vec::new());
    let (mut bases, mut fields) = (Vec::new(), Vec::new());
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
        let (mut declared_tag, mut enum_type) = (Value::Null, Value::Null);
        let (mut script1, mut script2) = (Value::Null, Value::Null);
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
                script1 = json!(u64_at(r, 0x18, "script1")?);
                script2 = json!(u64_at(r, 0x20, "script2")?);
                for (list, column, count_at, start_at) in [
                    (&mut bases, "base_id", 0x2A, 0x2C),
                    (&mut fields, "field_id", 0x2E, 0x30),
                ] {
                    let start = usize::from(u16_at(r, start_at, column)?);
                    for position in 0..usize::from(u16_at(r, count_at, column)?) {
                        list.push(row([
                            ("gom", gom.clone()),
                            ("class_id", json!(id)),
                            ("position", json!(position)),
                            (column, json!(u64_at(r, start + 8 * position, column)?)),
                        ]));
                    }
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
            ("script1", script1),
            ("script2", script2),
            ("declared_tag", declared_tag),
            ("enum_type", enum_type),
        ]));
        at += len.next_multiple_of(8);
    }
    Ok(gives([
        ("spice_gom_type", Value::Array(types)),
        ("spice_gom_base", Value::Array(bases)),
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

    /// A client.gom of one class record, 0xC1, with two base classes and three own fields, each
    /// list away from 0x38.
    fn a_class() -> Vec<u8> {
        let mut record = vec![0; 0x70];
        record[0] = 0x70;
        record[8] = 0xC1;
        record[0x10] = 4 << 3;
        for (at, byte) in [(0x2A, 2), (0x2C, 0x40), (0x2E, 3), (0x30, 0x58)] {
            record[at] = byte;
        }
        for (at, id) in [
            (0x40, 0xB2),
            (0x48, 0xB1),
            (0x58, 0xF3),
            (0x60, 0xF1),
            (0x68, 0xF2),
        ] {
            record[at] = id;
        }
        let mut b = b"DBLB\x02\x00\x00\x00".to_vec();
        b.extend_from_slice(&record);
        b.extend_from_slice(&[0; 4]);
        b
    }

    /// FR-KESSEL-035 8058f1dbe51c.
    #[test]
    fn a_classs_base_classes_are_given_in_their_order() {
        assert_eq!(
            read(&a_class()).unwrap()["spice_gom_base"],
            json!([
                { "gom": "g", "class_id": 0xC1, "position": 0, "base_id": 0xB2 },
                { "gom": "g", "class_id": 0xC1, "position": 1, "base_id": 0xB1 },
            ])
        );
    }

    /// FR-KESSEL-035 808237383df1.
    #[test]
    fn a_classs_own_fields_are_given_in_their_order_and_no_base_class() {
        assert_eq!(
            read(&a_class()).unwrap()["spice_gom_field_of"],
            json!([
                { "gom": "g", "class_id": 0xC1, "position": 0, "field_id": 0xF3 },
                { "gom": "g", "class_id": 0xC1, "position": 1, "field_id": 0xF1 },
                { "gom": "g", "class_id": 0xC1, "position": 2, "field_id": 0xF2 },
            ])
        );
    }

    /// FR-KESSEL-035 8064a8a3ea01: the fixture's two field records start at 0x78 and 0xA0.
    #[test]
    fn a_fields_declared_tag_is_its_records_byte_at_0x20() {
        let b = include_bytes!("../../kessel-proc/tests/fixtures/client.gom");
        let rows = read(b).unwrap();
        let types = rows["spice_gom_type"].as_array().unwrap();
        let tags: Vec<&Value> = types
            .iter()
            .filter(|t| t["kind"] == "field")
            .map(|t| &t["declared_tag"])
            .collect();
        assert_eq!(tags, [&json!(b[0x78 + 0x20]), &json!(b[0xA0 + 0x20])]);
        assert_eq!(tags, [4, 5]);
    }
}
