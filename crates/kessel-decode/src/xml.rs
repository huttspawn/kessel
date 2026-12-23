//! `read_xml`: an XML document decoded to one tree of its elements (FR-KESSEL-056). Ported from
//! the oracle's `kessel/src/xml_utf16.rs` (the encoding, told by the first bytes) and
//! `kessel/src/xml_parser.rs` (quick-xml's reading, text trimmed).
//!
//! The encoding (01a1c421-7006 claim 3): FF FE is UTF-16-LE, FE FF UTF-16-BE, EF BB BF UTF-8 (each
//! mark dropped), 3C 00 UTF-16-LE with no mark, and anything else UTF-8; trailing NULs are
//! dropped. Each element is an element node whose class id is the label id of its name (FNV-1a 64
//! of "xml:<name>", status client); its facts are its attributes, each a text value (tag 0x100)
//! as the document writes it, then its child elements and its text in document order. A child's
//! field is its name's label id; text has no field. An element's text that begins with < is a
//! document of its own, escaped, and its root is a child element in the text's place, to any depth;
//! one that does not read as XML stays text. Reading ends at the root element's end, and the bytes
//! after it are unread, an inner document's among them, counted as UTF-8.

use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};

use crate::Error;
use crate::decode::{Held, Node, Scalar, Slots, TEXT, Tree};

/// How a document's text is encoded.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Encoding {
    Utf8,
    Utf16Le,
    Utf16Be,
}

/// The document's text, its encoding, and the length of its mark.
fn decode_xml_bom(b: &[u8]) -> Result<(String, Encoding, usize), Error> {
    if b.len() < 2 {
        return Err(Error::Short("byte order mark"));
    }
    let (encoding, mark) = match b {
        [0xFF, 0xFE, ..] => (Encoding::Utf16Le, 2),
        [0xFE, 0xFF, ..] => (Encoding::Utf16Be, 2),
        [0xEF, 0xBB, 0xBF, ..] => (Encoding::Utf8, 3),
        [0x3C, 0x00, ..] => (Encoding::Utf16Le, 0),
        _ => (Encoding::Utf8, 0),
    };
    let payload = &b[mark..];
    let text = match encoding {
        Encoding::Utf8 => std::str::from_utf8(payload)
            .map_err(|e| Error::Layout(format!("invalid UTF-8: {e}")))?
            .to_owned(),
        Encoding::Utf16Le | Encoding::Utf16Be => {
            let (units, odd) = payload.as_chunks::<2>();
            if !odd.is_empty() {
                return Err(Error::Layout(format!(
                    "UTF-16 input has odd byte length: {}",
                    payload.len()
                )));
            }
            let units = units.iter().map(|&pair| {
                if encoding == Encoding::Utf16Le {
                    u16::from_le_bytes(pair)
                } else {
                    u16::from_be_bytes(pair)
                }
            });
            char::decode_utf16(units)
                .collect::<Result<String, _>>()
                .map_err(|e| Error::Layout(format!("invalid UTF-16 surrogate pair: {e}")))?
        }
    };
    Ok((text.trim_end_matches('\0').to_owned(), encoding, mark))
}

/// The bytes `text` took in the document.
fn width(text: &str, encoding: Encoding) -> usize {
    match encoding {
        Encoding::Utf8 => text.len(),
        Encoding::Utf16Le | Encoding::Utf16Be => 2 * text.encode_utf16().count(),
    }
}

/// A name or an attribute's value, as the document's text holds it.
fn utf8(raw: &[u8]) -> Result<&str, Error> {
    std::str::from_utf8(raw).map_err(|e| Error::Layout(format!("not UTF-8: {e}")))
}

/// An element's name's label id, and the element with its attributes, each a fact of the
/// attribute's name holding its text.
fn element(slots: &mut Slots, start: &BytesStart) -> Result<(u64, Node), Error> {
    let qname = start.name();
    let element = utf8(qname.as_ref())?;
    let mut node = slots.element(element);
    for attribute in start.attributes() {
        let attribute = attribute.map_err(|e| Error::Layout(format!("an attribute: {e}")))?;
        let field = slots.id(utf8(attribute.key.as_ref())?);
        let text = utf8(&attribute.value)?.to_owned();
        node.push(field, Held::Value(Scalar::text(TEXT, text)));
    }
    Ok((slots.id(element), node))
}

/// An XML document's tree.
///
/// # Errors
/// [`Error`] when the bytes are not an XML document in a known encoding whose root element
/// closes.
pub fn read_xml(b: &[u8]) -> Result<Tree, Error> {
    let (text, encoding, mark) = decode_xml_bom(b)?;
    let mut reader = Reader::from_str(&text);
    reader.trim_text(true);
    let mut slots = Slots::client("xml");
    // The open elements, each with its name's label id.
    let mut open: Vec<(u64, Node)> = Vec::new();
    let mut inner_unread = 0;
    loop {
        let xml = |e: quick_xml::Error| Error::Layout(format!("xml: {e}"));
        let closed = match reader.read_event().map_err(xml)? {
            Event::Start(start) => {
                open.push(element(&mut slots, &start)?);
                continue;
            }
            Event::Empty(start) => element(&mut slots, &start)?,
            Event::End(_) => open.pop().ok_or(Error::Short("an element"))?,
            Event::Text(t) => {
                if let Some((_, parent)) = open.last_mut() {
                    let t = t.unescape().map_err(xml)?.into_owned();
                    let inner = t.starts_with('<').then(|| read_xml(t.as_bytes()));
                    if let Some(Ok(inner)) = inner
                        && let Some(field) = inner.root.class_id
                    {
                        parent.push(field, Held::Child(inner.root));
                        slots.names.extend(inner.slots.names);
                        inner_unread += inner.unread;
                    } else {
                        parent.push_unnamed(Held::Value(Scalar::text(TEXT, t)));
                    }
                }
                continue;
            }
            Event::Eof => return Err(Error::Short("the root element")),
            _ => continue,
        };
        let Some((_, parent)) = open.last_mut() else {
            let read = mark + width(&text[..reader.buffer_position()], encoding);
            return Ok(Tree {
                root: closed.1,
                slots,
                unread: b.len().saturating_sub(read) + inner_unread,
                blobs: Vec::new(),
            });
        };
        parent.push(closed.0, Held::Child(closed.1));
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn encode_utf16(text: &str, little_endian: bool) -> Vec<u8> {
        let mark: [u8; 2] = if little_endian {
            [0xFF, 0xFE]
        } else {
            [0xFE, 0xFF]
        };
        let units = text.encode_utf16().flat_map(|u| {
            if little_endian {
                u.to_le_bytes()
            } else {
                u.to_be_bytes()
            }
        });
        mark.into_iter().chain(units).collect()
    }

    fn text(b: &[u8]) -> String {
        decode_xml_bom(b).unwrap().0
    }

    #[test]
    fn each_encoding_is_told_by_its_first_bytes() {
        assert_eq!(text(&encode_utf16("<Hello/>", true)), "<Hello/>");
        assert_eq!(text(&encode_utf16("<World/>", false)), "<World/>");
        assert_eq!(text(b"\xEF\xBB\xBF<Hello/>"), "<Hello/>");
        assert_eq!(text(b"<Hello/>"), "<Hello/>");
        assert_eq!(text(&encode_utf16("<Hello/>", true)[2..]), "<Hello/>");
        let mut nuls = encode_utf16("<Hello/>", true);
        nuls.extend_from_slice(&[0, 0]);
        assert_eq!(text(&nuls), "<Hello/>");
        assert_eq!(
            text(&encode_utf16("<Hi>\u{1F600}</Hi>", true)),
            "<Hi>\u{1F600}</Hi>"
        );
    }

    #[test]
    fn bytes_that_are_not_text_are_refused() {
        assert!(decode_xml_bom(b"").is_err());
        assert!(decode_xml_bom(b"X").is_err());
        assert!(decode_xml_bom(&[0xFF, 0xFE, 0x00, 0xD8]).is_err());
        assert!(decode_xml_bom(&[0xFF, 0xFE, 0x3C, 0x00, 0x00]).is_err());
        assert!(decode_xml_bom(b"<\xFF/>").is_err());
    }

    fn read(b: &[u8]) -> Result<Tree, Error> {
        read_xml(b)
    }

    #[test]
    fn attributes_then_children_and_text_in_document_order() {
        let tree = read(b"<a k=\"v\">one<b/>two &amp; three<c x=\"1\"></c></a>").unwrap();
        let mut slots = Slots::client("xml");
        let (k, x) = (slots.id("k"), slots.id("x"));
        let values: Vec<(u64, Option<&str>)> = tree
            .root
            .values()
            .into_iter()
            .map(|(field, v)| (field, v.text.as_deref()))
            .collect();
        assert_eq!(
            values,
            [
                (k, Some("v")),
                (0, Some("one")),
                (0, Some("two & three")),
                (x, Some("1"))
            ]
        );
        assert_eq!(tree.unread, 0);
    }

    #[test]
    fn the_bytes_after_the_root_are_unread() {
        assert_eq!(read(b"<a/>\r\n<b/>").unwrap().unread, 6);
        assert_eq!(read(&encode_utf16("<a/>\r\n", true)).unwrap().unread, 4);
    }

    /// FR-KESSEL-056, rule 7d489a60f612.
    #[test]
    fn xml_written_as_text_is_read_in_its_place_to_any_depth() {
        let escape = |t: &str| t.replace('&', "&amp;").replace('<', "&lt;");
        let notes = escape("<node><f name='x'>1</f></node>");
        let pairs = escape(&format!("<v><k>7</k><e>{notes}</e></v>"));
        let tree = read(format!("<v><k>mapNotes</k><e>{pairs}</e></v>").as_bytes()).unwrap();
        // The one tree the same elements give when none is written as text.
        let plain =
            "<v><k>mapNotes</k><e><v><k>7</k><e><node><f name='x'>1</f></node></e></v></e></v>";
        let content = serde_json::json!("c");
        let rows = |tree| crate::gives_tree("read_xml", &content, Ok(tree));
        let (got, want) = (rows(tree), rows(read(plain.as_bytes()).unwrap()));
        for table in [
            "tree",
            "spice_node",
            "spice_fact",
            "spice_label",
            "spice_decode",
        ] {
            assert_eq!(got[table], want[table], "{table}");
        }
        // A text that does not read as XML stays the text it is, and none of its names is a label;
        // the bytes after an inner document's root are unread.
        let tree = read(b"<a>&lt;x>&lt;y<d/>&lt;b/>&#233;</a>").unwrap();
        let texts = tree.root.values();
        assert_eq!(texts.len(), 1);
        assert_eq!(texts[0].1.text.as_deref(), Some("<x><y"));
        assert_eq!(tree.unread, 2);
        let mut names: Vec<&String> = tree.slots.names.values().collect();
        names.sort();
        assert_eq!(names, ["a", "b", "d"]);
    }

    #[test]
    fn a_document_that_ends_inside_its_root_is_refused() {
        assert!(read(b"<?xml version=\"1.0\"?><a><b>").is_err());
        assert!(read(b"<a></b>").is_err());
        assert!(read(b"<a b=c/>").is_err());
    }
}
