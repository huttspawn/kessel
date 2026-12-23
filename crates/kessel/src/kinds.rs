//! Telling a file's kind by its bytes and by the client's own lists, never a hand-kept list of
//! paths (01a2413c "Producers: the delta"): a bucket by PBUK, a conversation by PROT, the prototype
//! registry by PINF and the bucket list by PBCK; client.gom and version.txt by the lookup3 of their
//! fixed paths; string tables by the lookup3 of every path stb.manifest names and every dialogue
//! path derived from a conversation's FQN, for each locale the build ships.
//!
//! Area, room, xml, scpt and sdef files are told by their bytes alone, after those kinds
//! (FR-KESSEL-048): each by its first bytes, and xml only when its root element names neither art
//! nor the interface. A file no rule tells is of no kind kessel reads.

use std::collections::HashMap;

use kessel_decode::Archive;
use serde_json::{Value, json};

use crate::Error;

pub(crate) const VERSION_TXT: &str = "/resources/version.txt";
pub(crate) const CLIENT_GOM: &str = "/resources/systemgenerated/client.gom";
pub(crate) const STB_MANIFEST: &str = "/resources/gamedata/str/stb.manifest";
/// The locales a build can ship (FR-KESSEL-029).
const LOCALES: [&str; 3] = ["en-us", "fr-fr", "de-de"];
/// The most of a file's first bytes a rule reads: an XML file's root element is within them.
const HEAD: u64 = 512;
/// The root elements of the XML files that are art or the interface, which kessel does not read.
const ART: [&str; 15] = [
    "TextureObject",
    "Material",
    "nodeWClasses",
    "Appearance",
    "Palette",
    "EnvironmentMaterial",
    "aam",
    "Assets",
    "AssetIndexFiles",
    "LODSchemaGroup",
    "ScaleformFontMapping",
    "createControlType",
    "GUIProfile",
    "GUIProfiles",
    "GUIProfileVersions",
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
    Xml,
    Scpt,
    Sdef,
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
            Self::Xml => "xml",
            Self::Scpt => "scpt",
            Self::Sdef => "sdef",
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

    /// The kind the first bytes of a file, `head`, tell it as.
    fn by_bytes(head: &[u8]) -> Option<Self> {
        let signed =
            |name: &[u8]| head.starts_with(&[0x18, 0, 0, 0]) && head[4..].starts_with(name);
        if signed(b"AREA_DAT_BINARY_FORMAT_") {
            Some(Self::Area)
        } else if signed(b"ROOM_DAT_BINARY_FORMAT_") {
            Some(Self::Room)
        } else if head.starts_with(b"SCPT") {
            Some(Self::Scpt)
        } else if head.starts_with(b"SDEF") {
            Some(Self::Sdef)
        } else {
            let root = root(head)?;
            (!ART.contains(&root.as_str())).then_some(Self::Xml)
        }
    }
}

/// The name of the root element of the XML file starting `head`, read in the file's encoding: its
/// first tag after any declaration and comments. None when `head` does not begin as XML does (FF
/// FE 3C 00, FE FF, EF BB BF then <, 3C 00, or <) or holds no such tag.
fn root(head: &[u8]) -> Option<String> {
    let wide = |b: &[u8], unit: fn([u8; 2]) -> u16| {
        let units: Vec<u16> = b.as_chunks().0.iter().map(|&pair| unit(pair)).collect();
        String::from_utf16_lossy(&units)
    };
    let text = match head {
        [0xFF, 0xFE, 0x3C, 0x00, ..] => wide(&head[2..], u16::from_le_bytes),
        [0xFE, 0xFF, ..] => wide(&head[2..], u16::from_be_bytes),
        [0x3C, 0x00, ..] => wide(head, u16::from_le_bytes),
        [0xEF, 0xBB, 0xBF, b'<', ..] => String::from_utf8_lossy(&head[3..]).into_owned(),
        [b'<', ..] => String::from_utf8_lossy(head).into_owned(),
        _ => return None,
    };
    let mut rest = text.as_str();
    loop {
        rest = rest.split_once('<')?.1;
        let end = if rest.starts_with("!--") {
            "-->"
        } else if rest.starts_with(['?', '!']) {
            ">"
        } else {
            break;
        };
        rest = rest.split_once(end)?.1;
    }
    let name = |c: char| c.is_alphanumeric() || "_:-.".contains(c);
    let root: String = rest.chars().take_while(|&c| name(c)).collect();
    (!root.is_empty()).then_some(root)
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

    /// Reads every entry's first bytes for its kind, and each conversation's PROT header for the
    /// dialogue tables its FQN names.
    pub(crate) fn tell(&mut self, archives: &mut [Archive]) -> Result<(), Error> {
        for archive in archives.iter_mut() {
            let mut told = Vec::with_capacity(archive.entries.len());
            for e in 0..archive.entries.len() {
                let entry = archive.entries[e].clone();
                if self.fixed.contains_key(&entry.key) || self.tables.contains_key(&entry.key) {
                    told.push(None);
                    continue;
                }
                let head = archive.head(&entry, HEAD)?;
                let kind = Kind::by_magic(&head).or_else(|| Kind::by_bytes(&head));
                if kind == Some(Kind::Node) {
                    let input = serde_json::Map::from_iter([("content".to_owned(), Value::Null)]);
                    let read = kessel_decode::read_prot(&archive.read(&entry)?, &input)
                        .map_err(|e| Error::Unit(e.to_string()))?;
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

    /// FR-KESSEL-048, rule 2c454e761b6a.
    #[test]
    fn an_area_file_is_told_by_its_signature() {
        let area = include_bytes!("../../kessel-proc/tests/fixtures/area.dat");
        assert_eq!(Kind::by_bytes(area), Some(Kind::Area));
    }

    /// FR-KESSEL-048, rule 2c5c83027348.
    #[test]
    fn a_room_file_is_told_by_its_signature() {
        let room =
            include_bytes!("../../kessel-proc/tests/fixtures/cine_soundstage_hyperspace.dat");
        assert_eq!(Kind::by_bytes(room), Some(Kind::Room));
    }

    /// FR-KESSEL-048, rule 2c62424991d4.
    #[test]
    fn an_xml_file_is_told_by_a_root_that_is_neither_art_nor_the_interface() {
        let utf8 = |root: &str| format!("<?xml version=\"1.0\"?><!-- <aam> --><{root} a=\"1\"/>");
        let wide = |mark: &[u8], unit: fn(u16) -> [u8; 2], root: &str| {
            let units = utf8(root);
            let units = units.encode_utf16().flat_map(unit);
            mark.iter().copied().chain(units).collect::<Vec<u8>>()
        };
        let told = |root: &str| {
            [
                utf8(root).into_bytes(),
                [b"\xEF\xBB\xBF", utf8(root).as_bytes()].concat(),
                wide(&[0xFF, 0xFE], u16::to_le_bytes, root),
                wide(&[0xFE, 0xFF], u16::to_be_bytes, root),
                wide(&[], u16::to_le_bytes, root),
            ]
            .map(|b| Kind::by_bytes(&b))
        };
        assert_eq!(told("v"), [Some(Kind::Xml); 5]);
        for art in ART {
            assert_eq!(told(art), [None; 5], "{art}");
        }
    }

    /// FR-KESSEL-048, rule 2c857e5a46bd.
    #[test]
    fn a_script_is_told_by_scpt() {
        let script =
            include_bytes!("../../kessel-proc/tests/fixtures/compilednative_14988206292365018106");
        assert_eq!(Kind::by_bytes(script), Some(Kind::Scpt));
    }

    /// FR-KESSEL-048, rule 2c958f7c1031.
    #[test]
    fn scriptdef_list_is_told_by_sdef() {
        let list = include_bytes!("../../kessel-proc/tests/fixtures/scriptdef.list");
        assert_eq!(Kind::by_bytes(list), Some(Kind::Sdef));
    }

    /// FR-KESSEL-048, rule 5a17134c178a.
    #[test]
    fn a_container_whose_count_begins_as_xml_does_is_of_no_kind() {
        // A count of 60, then its first record: a name, a NUL, a size and an offset.
        let mut container = 60_u64.to_le_bytes().to_vec();
        container.extend_from_slice(b"line_1.wem\0");
        container.extend_from_slice(&[0; 16]);
        assert!(container.starts_with(&[0x3C, 0x00]));
        assert_eq!(Kind::by_bytes(&container), None);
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
