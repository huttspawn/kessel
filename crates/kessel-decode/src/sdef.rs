//! `read_sdef`: scriptdef.list (SDEF), a register, read to a `spice_script_listed` row per record
//! and no tree (FR-KESSEL-059). Written from the layout RESEARCH 01a1c421-0053
//! claims[21] records, on `read_pinf`'s pattern; the oracle holds no reader of it to port.
//!
//! 'SDEF', version 02 00 05 00 and a GOM-number count, as prototypes.info's header; then records
//! of CF, the u64 big-endian numeric id, 00, the hash as CB + u32 or CA + u24 (a GOM number), and
//! a flag byte, until 0xD3. The hash is recorded as read; what it is a hash of is not known.

use serde_json::{Map, Value, json};

use crate::registers::{END, after_count};
use crate::{Error, gives, number, row, take};

/// A `spice_script_listed` row per scriptdef.list record.
///
/// # Errors
/// [`Error`] when the bytes end before, or differ from, what scriptdef.list's layout puts there.
pub fn read_sdef(b: &[u8], input: &Map<String, Value>) -> Result<Map<String, Value>, Error> {
    let mut at = after_count(b, *b"SDEF", [2, 0, 5, 0])?;
    let mut rows = Vec::new();
    while take(b, at, 1, "D3")?[0] != END {
        let record = take(b, at, 12, "record")?;
        if record[0] != 0xCF || record[9] != 0 {
            return Err(Error::Layout(format!(
                "record at {at} is not CF, an id and 00: {record:02x?}"
            )));
        }
        let mut id = [0; 8];
        id.copy_from_slice(&record[1..9]);
        if !matches!(record[10], 0xCA | 0xCB) {
            return Err(Error::Layout(format!(
                "record at {at}: a hash begins {:#04x}",
                record[10]
            )));
        }
        let (hash, next) = number(b, at + 10, "hash")?;
        let flag = take(b, next, 1, "flag")?[0];
        rows.push(row([
            ("sdef", input["content"].clone()),
            ("id", json!(i64::from_be_bytes(id))),
            ("flag", json!(flag)),
            ("hash", json!(hash)),
        ]));
        at = next + 1;
    }
    Ok(gives([("spice_script_listed", Value::Array(rows))]))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn input() -> Map<String, Value> {
        gives([("content", json!("c"))])
    }

    const HEADER: &[u8] = b"SDEF\x02\x00\x05\x00\x02";

    #[test]
    fn reads_both_hash_forms() {
        let b = [
            HEADER,
            b"\xcf\xd0\x00\x00\x05\xe2\x13\x80\x15\x00\xcb\x7a\x73\x94\x16\x00",
            b"\xcf\xd0\x00\x00\x05\xe2\x13\x80\x16\x00\xca\xe6\x30\x7a\x01\xd3",
        ]
        .concat();
        let out = read_sdef(&b, &input()).unwrap();
        let rows = out["spice_script_listed"].as_array().unwrap();
        let got: Vec<(i64, i64, i64)> = rows
            .iter()
            .map(|r| {
                let int = |c: &str| r[c].as_i64().unwrap();
                (int("id"), int("flag"), int("hash"))
            })
            .collect();
        assert_eq!(
            got,
            [
                (0xD000_0005_E213_8015_u64.cast_signed(), 0, 0x7A73_9416),
                (0xD000_0005_E213_8016_u64.cast_signed(), 1, 0x00E6_307A),
            ]
        );
    }

    #[test]
    fn a_list_without_its_d3_or_with_another_hash_form_is_refused() {
        let unended = [
            HEADER,
            b"\xcf\x00\x00\x00\x00\x00\x00\x00\x01\x00\xca\x00\x00\x01\x00",
        ];
        assert!(read_sdef(&unended.concat(), &input()).is_err());
        let wide = [
            HEADER,
            b"\xcf\x00\x00\x00\x00\x00\x00\x00\x01\x00\xc9\x00\x01\x00\xd3",
        ];
        assert!(read_sdef(&wide.concat(), &input()).is_err());
        assert!(read_sdef(b"PINF\x02\x00\x05\x00\x00\xd3", &input()).is_err());
    }
}
