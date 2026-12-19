//! The build's registers: prototypes.info (PINF), buckets.info (PBCK) and version.txt.

use serde_json::{Map, Value, json};

use crate::{Error, gives, number, row, take};

/// The byte that ends a PINF, PBCK or SDEF list.
pub(crate) const END: u8 = 0xD3;

/// The offset after `magic`, `version` and the GOM-number count that follows them.
pub(crate) fn after_count(b: &[u8], magic: [u8; 4], version: [u8; 4]) -> Result<usize, Error> {
    if take(b, 0, 8, "header")? != [magic, version].concat() {
        return Err(Error::Layout(format!(
            "no {} header",
            String::from_utf8_lossy(&magic)
        )));
    }
    Ok(number(b, 8, "count")?.1)
}

/// A `spice_prototype` row per prototypes.info record: CF, an 8-byte big-endian GUID and a flag,
/// until D3.
///
/// # Errors
/// [`Error`] when the bytes end before, or differ from, what prototypes.info's layout puts there.
pub fn read_pinf(b: &[u8], input: &Map<String, Value>) -> Result<Map<String, Value>, Error> {
    let mut at = after_count(b, *b"PINF", [1, 0, 5, 0])?;
    let mut rows = Vec::new();
    while take(b, at, 1, "D3")?[0] != END {
        let record = take(b, at, 10, "record")?;
        if record[0] != 0xCF {
            return Err(Error::Layout(format!(
                "record at {at} begins {:#04x}",
                record[0]
            )));
        }
        let mut guid = [0; 8];
        guid.copy_from_slice(&record[1..9]);
        rows.push(row([
            ("pinf", input["content"].clone()),
            ("guid", json!(i64::from_be_bytes(guid))),
            ("flag", json!(record[9])),
        ]));
        at += 10;
    }
    Ok(gives([("spice_prototype", Value::Array(rows))]))
}

/// A `spice_bucket_listed` row per buckets.info name, each with a one-byte length, until D3.
///
/// # Errors
/// [`Error`] when the bytes end before, or differ from, what buckets.info's layout puts there.
pub fn read_pbck(b: &[u8], input: &Map<String, Value>) -> Result<Map<String, Value>, Error> {
    let mut at = after_count(b, *b"PBCK", [1, 0, 5, 0])?;
    let mut rows = Vec::new();
    while take(b, at, 1, "D3")?[0] != END {
        let name = take(b, at + 1, usize::from(b[at]), "bucket name")?;
        let name = std::str::from_utf8(name)
            .map_err(|e| Error::Layout(format!("bucket name at {at}: {e}")))?;
        rows.push(row([
            ("pbck", input["content"].clone()),
            ("position", json!(rows.len())),
            ("bucket_name", json!(name)),
        ]));
        at += 1 + name.len();
    }
    Ok(gives([("spice_bucket_listed", Value::Array(rows))]))
}

/// version.txt's apesVersion, codeChangelist and dbVersion, from its INI lines.
///
/// # Errors
/// [`Error`] when the bytes are not text holding the three values, the last two numbers.
pub fn read_version(b: &[u8], _: &Map<String, Value>) -> Result<Map<String, Value>, Error> {
    let text = std::str::from_utf8(b).map_err(|e| Error::Layout(format!("not text: {e}")))?;
    let value = |key: &str| {
        text.lines()
            .filter_map(|line| line.trim().split_once('='))
            .find_map(|(k, v)| (k.trim() == key).then(|| v.trim()))
            .ok_or_else(|| Error::Layout(format!("no {key}")))
    };
    let int = |key: &str| {
        let v = value(key)?;
        v.parse::<i64>()
            .map_err(|e| Error::Layout(format!("{key}={v}: {e}")))
    };
    Ok(gives([
        ("apes_version", json!(value("apesVersion")?)),
        ("code_changelist", json!(int("codeChangelist")?)),
        ("db_version", json!(int("dbVersion")?)),
    ]))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn input() -> Map<String, Value> {
        gives([("content", json!("c"))])
    }

    #[test]
    fn a_list_without_its_d3_is_refused() {
        assert!(read_pbck(b"PBCK\x01\x00\x05\x00\x01\x050.bkt", &input()).is_err());
        assert!(read_pbck(b"PBCK\x01\x00\x05\x00\x01\x050.bkt\xd3", &input()).is_ok());
        assert!(read_pinf(b"PINF\x01\x00\x05\x00\x00", &input()).is_err());
    }

    #[test]
    fn a_pinf_record_not_led_by_cf_is_refused() {
        let b = b"PINF\x01\x00\x05\x00\x01\xce\xe0\x00\x00\x00\x00\x00\x00\x01\x03\xd3";
        assert!(read_pinf(b, &input()).is_err());
    }

    #[test]
    fn a_version_without_its_keys_is_refused() {
        assert!(read_version(b"apesVersion=1\r\ncodeChangelist=2\r\n", &input()).is_err());
        assert!(read_version(b"apesVersion=1\ncodeChangelist=x\ndbVersion=3", &input()).is_err());
        let ok = read_version(
            b"apesVersion=1.2\r\ncodeChangelist=2\r\ndbVersion=3\r\n",
            &input(),
        );
        assert_eq!(ok.unwrap()["db_version"], 3);
    }
}
