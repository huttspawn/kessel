//! Telling a file's kind by its bytes and by the client's own lists, never a hand-kept list of
//! paths (01a2413c "Producers: the delta"): a bucket by PBUK, a conversation by PROT, the prototype
//! registry by PINF and the bucket list by PBCK; client.gom and version.txt by the lookup3 of their
//! fixed paths; string tables by the lookup3 of every path stb.manifest names and every dialogue
//! path derived from a conversation's FQN, for each locale the build ships.

use std::collections::HashMap;
use std::sync::Arc;

use kessel_spice::ByteStore;
use rannoch_processor::Action;
use serde_json::{Value, json};

use crate::myp::Archive;
use crate::{Error, run, ty};

pub(crate) const VERSION_TXT: &str = "/resources/version.txt";
pub(crate) const CLIENT_GOM: &str = "/resources/systemgenerated/client.gom";
pub(crate) const STB_MANIFEST: &str = "/resources/gamedata/str/stb.manifest";
/// The locales a build can ship (FR-KESSEL-029).
const LOCALES: [&str; 3] = ["en-us", "fr-fr", "de-de"];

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
    /// The kind each entry's first bytes tell, by archive and entry.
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

    /// Reads every entry's first bytes for its magic, and each conversation's PROT header for the
    /// dialogue tables its FQN names.
    pub(crate) fn tell(
        &mut self,
        archives: &mut [Archive],
        store: &ByteStore,
        readers: &[Arc<dyn Action>],
    ) -> Result<(), Error> {
        for archive in archives {
            let mut told = Vec::with_capacity(archive.entries.len());
            for e in 0..archive.entries.len() {
                let entry = archive.entries[e].clone();
                if self.fixed.contains_key(&entry.key) || self.tables.contains_key(&entry.key) {
                    told.push(None);
                    continue;
                }
                let kind = Kind::by_magic(&archive.head(&entry)?);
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

    /// The string table path filed under `key`.
    pub(crate) fn path(&self, key: u64) -> Value {
        self.tables.get(&key).map_or(Value::Null, |p| json!(p))
    }
}

#[cfg(test)]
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
