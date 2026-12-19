//! String tables: /resources/<locale>/str/<path>.stb, a 7-byte header and 26-byte entries.

use serde_json::{Map, Value, json};

use crate::{Error, gives, row, take, u16_at, u32_at};

/// A string table's `spice_stb` row, from its path, and a `spice_string` row per entry.
///
/// # Errors
/// [`Error`] when the bytes end before, or differ from, what a string table's layout puts there.
pub fn read_stb(b: &[u8], input: &Map<String, Value>) -> Result<Map<String, Value>, Error> {
    let content = &input["content"];
    let file = input
        .get("path")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let (locale, path) = file
        .strip_prefix("/resources/")
        .and_then(|rest| rest.split_once("/str/"))
        .and_then(|(locale, path)| Some((locale, path.strip_suffix(".stb")?)))
        .filter(|(locale, path)| !locale.contains('/') && !path.is_empty())
        .ok_or_else(|| {
            Error::Layout(format!("{file} is not /resources/<locale>/str/<path>.stb"))
        })?;
    if take(b, 0, 7, "header")?[0] != 0x01 {
        return Err(Error::Layout(format!("string table version {:#04x}", b[0])));
    }
    let count = u32_at(b, 3, "entry count")?;
    let entries = (0..count)
        .map(|i| {
            let at = 7 + 26 * usize::try_from(i).map_err(|_| Error::Short("entries"))?;
            let at_u32 = |offset| u32_at(b, at + offset, "entry");
            let flags = u16_at(b, at + 8, "entry")?;
            let (len, offset) = (at_u32(14)?, at_u32(18)?);
            let usize = |n: u32| usize::try_from(n).map_err(|_| Error::Short("text"));
            let text = take(b, usize(offset)?, usize(len)?, "text")?;
            let text = std::str::from_utf8(text)
                .map_err(|e| Error::Layout(format!("entry {i}'s text is not UTF-8: {e}")))?;
            Ok(row([
                ("content", content.clone()),
                ("id1", json!(at_u32(0)?)),
                ("id2", json!(at_u32(4)?)),
                ("kind", json!(flags & 0xFF)),
                ("flags", json!(flags)),
                ("version", json!(at_u32(10)?)),
                ("text", json!(text.trim_end_matches('\0'))),
            ]))
        })
        .collect::<Result<Vec<_>, Error>>()?;
    let table = row([
        ("content", content.clone()),
        ("locale", json!(locale)),
        ("path", json!(path)),
        (
            "table_name",
            json!(format!("str.{}", path.replace('/', "."))),
        ),
    ]);
    Ok(gives([
        ("spice_stb", table),
        ("spice_string", Value::Array(entries)),
    ]))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn read(path: &str, b: &[u8]) -> Result<Map<String, Value>, Error> {
        read_stb(b, &gives([("content", json!("c")), ("path", json!(path))]))
    }

    #[test]
    fn a_path_outside_str_is_refused() {
        let empty = [1, 0, 0, 0, 0, 0, 0];
        assert!(read("/resources/en-us/abl.stb", &empty).is_err());
        assert!(read("/resources/en-us/str/abl.txt", &empty).is_err());
        assert!(read("/resources/en-us/str/abl.stb", &empty).is_ok());
    }

    #[test]
    fn an_entry_whose_text_runs_past_the_end_is_refused() {
        let mut b = vec![1, 0, 0, 1, 0, 0, 0];
        b.extend_from_slice(&[0; 26]);
        b[7 + 14] = 9;
        b[7 + 18] = 30;
        assert!(read("/resources/en-us/str/abl.stb", &b).is_err());
    }
}
