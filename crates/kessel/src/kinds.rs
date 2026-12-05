//! Telling a file's kind by its bytes and by the client's own lists, never a hand-kept list of
//! paths (01a2413c "Producers: the delta"): a bucket by PBUK, a conversation by PROT, the prototype
//! registry by PINF and the bucket list by PBCK; client.gom and version.txt by the lookup3 of their
//! fixed paths; string tables by the lookup3 of every path stb.manifest names and every dialogue
//! path derived from a conversation's FQN, for each locale the build ships.
//!
//! Every other format the client ships is told by its bytes alone, after the rev 6 kinds and in
//! the order of the form's "Every format" (01a2413c rev 20): area, room, acb, xml, facefx, scpt,
//! sdef, dds, bnk, wem, gr2, jba, mph, amx, clo. A file no kind matches keeps its first four bytes
//! as its `head`, by which the check counts it.

use std::collections::HashMap;
use std::sync::Arc;

use kessel_spice::ByteStore;
use rannoch_processor::Action;
use serde_json::{Value, json};

use crate::myp::Archive;
use crate::{Error, hex, run, ty};

pub(crate) const VERSION_TXT: &str = "/resources/version.txt";
pub(crate) const CLIENT_GOM: &str = "/resources/systemgenerated/client.gom";
pub(crate) const STB_MANIFEST: &str = "/resources/gamedata/str/stb.manifest";
/// The locales a build can ship (FR-KESSEL-029).
const LOCALES: [&str; 3] = ["en-us", "fr-fr", "de-de"];
/// The most of a file's first bytes a rule reads: area and room's u32 length 24 and the 23 bytes
/// of their signature.
const HEAD: u64 = 27;
/// The starts that tell xml: FF FE 3C 00, FE FF, EF BB BF then <, 3C 00, or <.
const XML: [&[u8]; 5] = [
    &[0xFF, 0xFE, 0x3C, 0x00],
    &[0xFE, 0xFF],
    &[0xEF, 0xBB, 0xBF, b'<'],
    &[0x3C, 0x00],
    b"<",
];

/// A kind of file spice reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    /// A bucket, cut into units of kind object.
    Bucket,
    Node,
    Stb,
    ClientGom,
    PrototypesInfo,
    BucketsInfo,
    VersionTxt,
    Area,
    Room,
    Acb,
    Xml,
    Facefx,
    Scpt,
    Sdef,
    Dds,
    Bnk,
    Wem,
    Gr2,
    Jba,
    Mph,
    Amx,
    Clo,
}

impl Kind {
    /// The kind of the file's units, as `spice_unit` records it.
    pub(crate) fn unit(self) -> &'static str {
        match self {
            Self::Bucket => "object",
            Self::Node => "node",
            Self::Stb => "stb",
            Self::ClientGom => "client_gom",
            Self::PrototypesInfo => "prototypes_info",
            Self::BucketsInfo => "buckets_info",
            Self::VersionTxt => "version_txt",
            Self::Area => "area",
            Self::Room => "room",
            Self::Acb => "acb",
            Self::Xml => "xml",
            Self::Facefx => "facefx",
            Self::Scpt => "scpt",
            Self::Sdef => "sdef",
            Self::Dds => "dds",
            Self::Bnk => "bnk",
            Self::Wem => "wem",
            Self::Gr2 => "gr2",
            Self::Jba => "jba",
            Self::Mph => "mph",
            Self::Amx => "amx",
            Self::Clo => "clo",
        }
    }

    /// The type of the file's unit events.
    pub(crate) fn ty(self) -> u16 {
        match self {
            Self::Bucket => ty::OBJECT,
            Self::Node => ty::NODE,
            Self::Stb => ty::STB,
            Self::ClientGom => ty::CLIENT_GOM,
            Self::PrototypesInfo => ty::PROTOTYPES_INFO,
            Self::BucketsInfo => ty::BUCKETS_INFO,
            Self::VersionTxt => ty::VERSION_TXT,
            Self::Area => ty::AREA,
            Self::Room => ty::ROOM,
            Self::Acb => ty::ACB,
            Self::Xml => ty::XML,
            Self::Facefx => ty::FACEFX,
            Self::Scpt => ty::SCPT,
            Self::Sdef => ty::SDEF,
            Self::Dds => ty::DDS,
            Self::Bnk => ty::BNK,
            Self::Wem => ty::WEM,
            Self::Gr2 => ty::GR2,
            Self::Jba => ty::JBA,
            Self::Mph => ty::MPH,
            Self::Amx => ty::AMX,
            Self::Clo => ty::CLO,
        }
    }

    /// The kind whose magic `head` starts with.
    fn by_magic(head: &[u8]) -> Option<Self> {
        match head.get(..4)? {
            b"PBUK" => Some(Self::Bucket),
            b"PROT" => Some(Self::Node),
            b"PINF" => Some(Self::PrototypesInfo),
            b"PBCK" => Some(Self::BucketsInfo),
            _ => None,
        }
    }

    /// The rev 7 kind a file of `size` bytes starting `head` is, trying each in the form's order;
    /// `whole` gives the file's bytes for the acb test, read only when `size` admits a container.
    fn by_bytes(
        head: &[u8],
        size: u32,
        whole: impl FnOnce() -> Result<Vec<u8>, Error>,
    ) -> Result<Option<Self>, Error> {
        let starts = |magic: &[u8]| head.starts_with(magic);
        let signed = |name: &[u8]| starts(&[0x18, 0, 0, 0]) && head[4..].starts_with(name);
        if signed(b"AREA_DAT_BINARY_FORMAT_") {
            return Ok(Some(Self::Area));
        }
        if signed(b"ROOM_DAT_BINARY_FORMAT_") {
            return Ok(Some(Self::Room));
        }
        if may_tile(head, size) && tiles(&whole()?) {
            return Ok(Some(Self::Acb));
        }
        let kind = if XML.iter().any(|x| starts(x)) {
            Self::Xml
        } else if starts(b"FACE") {
            Self::Facefx
        } else if starts(b"SCPT") {
            Self::Scpt
        } else if starts(b"SDEF") {
            Self::Sdef
        } else if starts(b"DDS ") {
            Self::Dds
        } else if starts(b"BKHD") {
            Self::Bnk
        } else if starts(b"RIFF") && head.get(8..12) == Some(b"WAVE".as_slice()) {
            Self::Wem
        } else if starts(b"GAWB") {
            Self::Gr2
        } else if starts(b"JAWB") {
            Self::Jba
        } else if starts(b"MAWB") {
            Self::Mph
        } else if starts(b"AMX ") {
            Self::Amx
        } else if starts(b"OLCB") {
            Self::Clo
        } else {
            return Ok(None);
        };
        Ok(Some(kind))
    }
}

/// The u64 at `at` of `b`, if `b` holds one there.
fn u64_at(b: &[u8], at: usize) -> Option<u64> {
    let eight = b.get(at..at.checked_add(8)?)?;
    <[u8; 8]>::try_from(eight).ok().map(u64::from_le_bytes)
}

/// Whether a file of `size` bytes starting `head` is long enough for the records its u64 count
/// names to tile it: each record takes at least a NUL and two u64s, and each entry at least RIFF.
fn may_tile(head: &[u8], size: u32) -> bool {
    u64_at(head, 0)
        .and_then(|count| count.checked_mul(21)?.checked_add(8))
        .is_some_and(|least| least <= u64::from(size))
}

/// Whether `b` is a u64 count whose records (name, NUL, u64 size, u64 offset) tile it exactly,
/// each at RIFF: taken in offset order, the entries run from the records' end to the file's.
fn tiles(b: &[u8]) -> bool {
    let Some(count) = u64_at(b, 0) else {
        return false;
    };
    let mut at = 8;
    let mut entries = Vec::new();
    for _ in 0..count {
        let nul = b
            .get(at..)
            .and_then(|rest| rest.iter().position(|&c| c == 0));
        let Some(nul) = nul.map(|n| at + n) else {
            return false;
        };
        let (Some(size), Some(offset)) = (u64_at(b, nul + 1), u64_at(b, nul + 9)) else {
            return false;
        };
        entries.push((offset, size));
        at = nul + 17;
    }
    entries.sort_unstable();
    let mut end = at as u64;
    for (offset, size) in entries {
        let riff = usize::try_from(offset)
            .ok()
            .and_then(|o| b.get(o..o.checked_add(4)?));
        if offset != end || riff != Some(b"RIFF".as_slice()) {
            return false;
        }
        let Some(next) = end.checked_add(size) else {
            return false;
        };
        end = next;
    }
    b.len() as u64 == end
}

/// The locales the build ships: those with an archive named `swtor_<locale>_*.tor`, or
/// `swtor_test_<locale>_*.tor` on the PTS.
pub(crate) fn locales(archives: &[&str]) -> Vec<&'static str> {
    LOCALES
        .into_iter()
        .filter(|locale| {
            archives.iter().any(|name| {
                let name = name.strip_prefix("swtor_").unwrap_or_default();
                let name = name.strip_prefix("test_").unwrap_or(name);
                name.strip_prefix(locale)
                    .is_some_and(|rest| rest.starts_with('_'))
            })
        })
        .collect()
}

/// The string table path a name gives for `locale`, its dots as slashes: a manifest name after its
/// `str.` (`abl.player.mount`) and a conversation's FQN (`cnv.alien.vss.droid`) name
/// /resources/<locale>/str/abl/player/mount.stb and /resources/<locale>/str/cnv/alien/vss/droid.stb.
fn table_path(locale: &str, name: &str) -> String {
    format!("/resources/{locale}/str/{}.stb", name.replace('.', "/"))
}

/// Every file's kind, as the build's own bytes and lists tell it.
pub(crate) struct Kinds {
    locales: Vec<&'static str>,
    fixed: HashMap<u64, Kind>,
    /// Each string table path the build's lists name, by its key.
    tables: HashMap<u64, String>,
    /// The kind each entry's bytes tell, by archive and entry.
    magic: Vec<Vec<Option<Kind>>>,
    /// The first four bytes, as lowercase hex, of each entry no kind matches, by archive and entry.
    heads: HashMap<(usize, usize), String>,
}

impl Kinds {
    /// The kinds the fixed paths and `manifest`'s names tell, for `locales`.
    pub(crate) fn new(manifest: &[u8], locales: &[&'static str]) -> Self {
        let fixed = [
            (VERSION_TXT, Kind::VersionTxt),
            (CLIENT_GOM, Kind::ClientGom),
        ]
        .into_iter()
        .map(|(path, kind)| (kessel_proc::lookup3(path), kind))
        .collect();
        let mut kinds = Self {
            locales: locales.to_vec(),
            fixed,
            tables: HashMap::new(),
            magic: Vec::new(),
            heads: HashMap::new(),
        };
        let manifest = String::from_utf8_lossy(manifest);
        let names = manifest
            .split("<file val=\"")
            .skip(1)
            .filter_map(|rest| rest.split_once('"').map(|(name, _)| name));
        for name in names.filter_map(|n| n.strip_prefix("str.")) {
            kinds.name_table(name);
        }
        kinds
    }

    /// Files `name`'s table for every shipped locale.
    fn name_table(&mut self, name: &str) {
        for locale in &self.locales {
            let path = table_path(locale, name);
            self.tables.insert(kessel_proc::lookup3(&path), path);
        }
    }

    /// Reads every entry's first bytes for its kind, each possible acb whole, and each
    /// conversation's PROT header for the dialogue tables its FQN names.
    pub(crate) fn tell(
        &mut self,
        archives: &mut [Archive],
        store: &ByteStore,
        readers: &[Arc<dyn Action>],
    ) -> Result<(), Error> {
        for (a, archive) in archives.iter_mut().enumerate() {
            let mut told = Vec::with_capacity(archive.entries.len());
            for e in 0..archive.entries.len() {
                let entry = archive.entries[e].clone();
                if self.fixed.contains_key(&entry.key) || self.tables.contains_key(&entry.key) {
                    told.push(None);
                    continue;
                }
                let head = archive.head(&entry, HEAD)?;
                let mut kind = Kind::by_magic(&head);
                if kind.is_none() {
                    kind = Kind::by_bytes(&head, entry.size, || archive.read(&entry))?;
                }
                if kind.is_none() {
                    self.heads.insert((a, e), hex(&head[..head.len().min(4)]));
                }
                if kind == Some(Kind::Node) {
                    let content = store.put(&archive.read(&entry)?)?;
                    let read = run(readers, "read_prot", json!({ "content": content }))?;
                    let fqn = read["spice_object"]["fqn"].as_str().unwrap_or_default();
                    if fqn.starts_with("cnv.") {
                        self.name_table(fqn);
                    }
                }
                told.push(kind);
            }
            self.magic.push(told);
        }
        Ok(())
    }

    /// The kind of entry `e` of archive `a`, filed under `key`, or none when no kind matches.
    pub(crate) fn of(&self, a: usize, e: usize, key: u64) -> Option<Kind> {
        self.fixed
            .get(&key)
            .copied()
            .or_else(|| self.tables.contains_key(&key).then_some(Kind::Stb))
            .or_else(|| self.magic.get(a)?.get(e).copied().flatten())
    }

    /// The first four bytes, as lowercase hex, of entry `e` of archive `a` when no kind matches it.
    pub(crate) fn head(&self, a: usize, e: usize) -> Value {
        self.heads.get(&(a, e)).map_or(Value::Null, |h| json!(h))
    }

    /// The string table path filed under `key`.
    pub(crate) fn path(&self, key: u64) -> Value {
        self.tables.get(&key).map_or(Value::Null, |p| json!(p))
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_locale_ships_with_its_archives() {
        let names = [
            "swtor_main_global_1.tor",
            "swtor_en-us_global_1.tor",
            "swtor_test_fr-fr_cnv_misc_1.tor",
        ];
        assert_eq!(locales(&names), ["en-us", "fr-fr"]);
        assert_eq!(locales(&["swtor_main_de-de_1.tor"]), [] as [&str; 0]);
    }

    /// A container of entries `sizes` long, each a RIFF, its records in file order.
    fn container(sizes: &[u64]) -> Vec<u8> {
        let mut b = (sizes.len() as u64).to_le_bytes().to_vec();
        let mut offset = 8 + 18 * sizes.len() as u64;
        for size in sizes {
            b.extend_from_slice(b"a\0");
            b.extend_from_slice(&size.to_le_bytes());
            b.extend_from_slice(&offset.to_le_bytes());
            offset += size;
        }
        for size in sizes {
            b.extend_from_slice(b"RIFF");
            b.resize(b.len() + usize::try_from(*size).unwrap() - 4, 0);
        }
        b
    }

    fn told(b: &[u8]) -> Option<Kind> {
        let size = u32::try_from(b.len()).unwrap();
        Kind::by_bytes(&b[..b.len().min(27)], size, || Ok(b.to_vec())).unwrap()
    }

    #[test]
    fn a_container_is_told_only_when_its_entries_tile_it() {
        let whole = container(&[8, 12]);
        assert_eq!(told(&whole), Some(Kind::Acb));
        let mut past = whole.clone();
        past.push(0);
        assert_eq!(told(&past), None);
        let mut not_riff = whole.clone();
        not_riff[8 + 36] = b'X';
        assert_eq!(told(&not_riff), None);
        assert!(!may_tile(&whole, 8 + 21 * 2 - 1));
    }

    #[test]
    fn the_first_kind_in_order_is_told() {
        let mut both = container(&[8; 60]);
        assert!(both.starts_with(&[0x3C, 0x00]));
        assert_eq!(told(&both), Some(Kind::Acb));
        both.push(0);
        assert_eq!(told(&both), Some(Kind::Xml));
        assert_eq!(told(b"RIFF\0\0\0\0WAVE"), Some(Kind::Wem));
        assert_eq!(told(b"RIFF\0\0\0\0AVI "), None);
        assert_eq!(told(b"\xEF\xBB\xBF<x/>"), Some(Kind::Xml));
        assert_eq!(told(b"\x89PNG"), None);
    }

    #[test]
    fn a_table_name_gives_its_path() {
        assert_eq!(
            table_path("en-us", "abl.player.mount"),
            "/resources/en-us/str/abl/player/mount.stb"
        );
        assert_eq!(
            table_path("fr-fr", "cnv.alien.vss.droid"),
            "/resources/fr-fr/str/cnv/alien/vss/droid.stb"
        );
    }
}
