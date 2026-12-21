//! The gsf step (FR-KESSEL-077): the build's Galactic Starfighter ships, components and crew as
//! decoded facts, one per column of the views' `gsf_ships`, `gsf_components` and `gsf_crew` rows,
//! recorded under each row's key.
//!
//! The step reads the build's GSF units from the byte store and decodes each with its kessel-decode
//! `gsf` function: the nine singletons and every component object (an object whose FQN holds
//! `_scs.`, R claim 2), then the class packages the ships name, and the talents and abilities the
//! upgrade packages and the crew name. It resolves what the facts name for the build: a GUID as the
//! FQN of the build's object with that GUID, a name or description as its en-us text, an enum value
//! as its client.gom member name (the build's `spice_gom_member`, the value counting members from
//! 1), and a stat value as the f32 the client stores, written in the shortest decimal that reads
//! back as it. An id the build cannot resolve is `{"not_in_build": <raw value>}`.
//!
//! A ship's row is keyed by its row name, a component's by its FQN and a crew member's by its row
//! name. A ship whose class package is pkg.spvp.infiltrator, each component of such a ship, and a
//! crew package that only such ships name get no facts. A column's value is recorded as JSON text,
//! its objects' keys in the order the views' design gives them; an absent value gives no fact. The
//! load's record of the units: a `spice_check` row `undecoded_field` per field no fact gives,
//! subject `<kind> <field id>`, and a `decode_errors` row per kind of thing.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fmt::Write as _;
use std::path::Path;

use kessel_decode::{Decoded, Fact, gsf};
use kessel_spice::ByteStore;
use rusqlite::{Connection, OpenFlags, OptionalExtension};
use serde_json::{Map, Value, json};

use crate::{gives, row};

/// The units a build's files hold, for `IN` against a content column; `?1` is the build.
const UNITS: &str = "(SELECT u.unit FROM spice_file f JOIN spice_unit_in u ON u.file = f.content WHERE f.build = ?1)";

/// The en-us text of a string id is its table's entry of this kind (0x41, text).
const TEXT: i64 = 0x41;

/// The singletons the step decodes, each with its decoder.
const SINGLETONS: [(&str, Decoder); 9] = [
    ("scFFShipsDataPrototype", gsf::ships),
    ("scFFShipCostPrototype", gsf::ship_costs),
    ("scFFShipDefaultLoadoutsPrototype", gsf::loadouts),
    ("MasterComponentMap", gsf::loadouts),
    (
        "scFFComponentUpgradePackagesPrototype",
        gsf::upgrade_packages,
    ),
    ("scFFComponentsCostPrototype", gsf::component_costs),
    ("scFFComponentUpgradesCostPrototype", gsf::component_costs),
    ("scffCrewPrototype", gsf::crew),
    ("scffCrewPackagesPrototype", gsf::crew),
];

type Decoder = fn(&[u8]) -> Result<Decoded, kessel_decode::Error>;

/// The row names' prefixes: a ship's, a ship price's, a default loadout's, a slot map's, an
/// upgrade package's, an unlock price's, an upgrade price's, a crew member's, a by-faction list's
/// and a crew package's.
pub(crate) const SHIP: &str = "scFFShipsDataPrototype#4000004cd38cb78a#";
const SHIP_PRICE: &str = "scFFShipCostPrototype#40000041953b9c75#";
const DEFAULTS: &str = "scFFShipDefaultLoadoutsPrototype#4000004d391462d0#";
const MASTER: &str = "MasterComponentMap#40000041a3134ff0#";
const PACKAGE: &str = "scFFComponentUpgradePackagesPrototype#400000416c37e315#";
const UNLOCK: &str = "scFFComponentsCostPrototype#40000041953b9c77#";
const UPGRADE: &str = "scFFComponentUpgradesCostPrototype#40000041983fb4e0#";
pub(crate) const CREW: &str = "scffCrewPrototype#4000004193325efa#";
const BY_FACTION: &str = "scffCrewPrototype#4000004199290345#";
const CREW_PACKAGE: &str = "scffCrewPackagesPrototype#4000004d3f98ef2a#";

/// The string tables of a ship's and a component's names and descriptions (R claims 1 and 2).
const SHIP_STRINGS: &str = "str.spvp.ships";
const COMPONENT_STRINGS: &str = "str.spvp.components";

/// The client.gom enums the step names values by: conSlot, STAT, scFFComponent and
/// scffCrewPosition, by their records' ids.
const CON_SLOT: u64 = 0x4000_0000_012C_7B3F;
const STAT: u64 = 0x4000_0004_A4FA_FFD7;
const COMPONENT_TYPE: u64 = 0x4000_004C_CF7D_E608;
const CREW_POSITION: u64 = 0x4000_0041_9332_5EF1;

/// The class package of the ships that are not published.
const INFILTRATOR: &str = "pkg.spvp.infiltrator";

/// What a weapon's base damage, firing arc and accuracy are given as (P2 claim 64).
const NOT_IN_CLIENT: &str =
    r#"{"base_damage":"P2 claim 64","firing_arc":"P2 claim 64","accuracy":"P2 claim 64"}"#;

/// The `spice_named_fact` and `spice_check` rows of `build`'s GSF ships, components and crew, read
/// from the spice database at `spice` and the byte store `store`.
pub(crate) fn gsf(
    store: &ByteStore,
    spice: &Path,
    input: &Map<String, Value>,
) -> Result<Map<String, Value>, String> {
    let build = input
        .get("build")
        .and_then(Value::as_str)
        .ok_or("gsf: no build")?;
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let conn = Connection::open_with_flags(spice, flags)
        .map_err(|e| format!("gsf: {}: {e}", spice.display()))?;
    let failed = |e: &dyn std::fmt::Display| format!("gsf {build}: {e}");
    let mut read = Read::new(store, &conn, build);
    read.units().map_err(|e| failed(&e))?;
    let mut resolve =
        Resolve::new(&conn, build, read.facts, &read.objects).map_err(|e| failed(&e))?;
    let records = resolve.records().map_err(|e| failed(&e))?;
    let named: Vec<Value> = records
        .into_iter()
        .map(|(thing, name, value)| {
            row([
                ("build", json!(build)),
                ("thing", json!(thing)),
                ("name", json!(name)),
                ("value", json!(value)),
            ])
        })
        .collect();
    let checks = read.checks.rows(build);
    Ok(gives([
        ("spice_named_fact", Value::Array(named)),
        ("spice_check", Value::Array(checks)),
    ]))
}

/// The build's object of a GUID: its FQN and content.
#[derive(Clone)]
struct Object {
    fqn: String,
    content: String,
}

/// The step's reads: its decoded facts by thing, the objects it found by GUID, and its record.
struct Read<'c> {
    store: &'c ByteStore,
    conn: &'c Connection,
    build: &'c str,
    facts: Facts,
    objects: HashMap<i64, Object>,
    checks: Checks,
}

impl<'c> Read<'c> {
    fn new(store: &'c ByteStore, conn: &'c Connection, build: &'c str) -> Self {
        Self {
            store,
            conn,
            build,
            facts: Facts::default(),
            objects: HashMap::new(),
            checks: Checks::default(),
        }
    }

    /// Decodes the build's singletons and components, then the class packages, talents and
    /// abilities they name.
    fn units(&mut self) -> Result<(), String> {
        let sql = |e: rusqlite::Error| e.to_string();
        let names: Vec<&str> = SINGLETONS.iter().map(|s| s.0).collect();
        let mut statement = self
            .conn
            .prepare(&format!(
                "SELECT o.fqn, o.content, o.guid FROM spice_object o WHERE o.content IN {UNITS} \
                 AND (o.fqn IN (SELECT value FROM json_each(?2)) \
                 OR o.fqn LIKE '%\\_scs.%' ESCAPE '\\') ORDER BY o.fqn"
            ))
            .map_err(sql)?;
        let units: Vec<(String, String, Option<i64>)> = statement
            .query_map(
                rusqlite::params![self.build, json!(names).to_string()],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .map_err(sql)?
            .collect::<rusqlite::Result<_>>()
            .map_err(sql)?;
        for (fqn, content, guid) in units {
            let decoder = SINGLETONS
                .iter()
                .find(|s| s.0 == fqn)
                .map_or(gsf::component as Decoder, |s| s.1);
            self.decode(&fqn, &content, decoder)?;
            if let Some(guid) = guid {
                self.objects.insert(guid, Object { fqn, content });
            }
        }
        let guids = self.facts.guids();
        self.find(&guids).map_err(sql)?;
        let mut more: Vec<(String, String, Decoder)> = Vec::new();
        for (name, value) in self.facts.named() {
            let Some(object) = guid_of(value).and_then(|g| self.objects.get(&g)) else {
                continue;
            };
            let decoder: Decoder = if name == "stat_package" {
                gsf::stat_package
            } else if object.fqn.starts_with("tal.") {
                gsf::talent
            } else if object.fqn.starts_with("abl.") {
                gsf::ability
            } else {
                continue;
            };
            more.push((object.fqn.clone(), object.content.clone(), decoder));
        }
        let mut seen = HashSet::new();
        for (fqn, content, decoder) in more {
            if seen.insert(fqn.clone()) {
                self.decode(&fqn, &content, decoder)?;
            }
        }
        Ok(())
    }

    /// Decodes the unit `content`, whose FQN is `fqn`, with `decoder`.
    fn decode(&mut self, fqn: &str, content: &str, decoder: Decoder) -> Result<(), String> {
        let bytes = self.store.get(content).map_err(|e| format!("{fqn}: {e}"))?;
        let unit = decoder(&bytes).map_err(|e| format!("{fqn}: {e}"))?;
        self.checks.add(&unit);
        self.facts.add(unit.facts);
        Ok(())
    }

    /// Finds the build's objects of the GUIDs `guids` the step has not found.
    fn find(&mut self, guids: &BTreeSet<i64>) -> rusqlite::Result<()> {
        let wanted: Vec<i64> = guids
            .iter()
            .filter(|g| !self.objects.contains_key(g))
            .copied()
            .collect();
        let mut statement = self.conn.prepare(&format!(
            "SELECT o.guid, o.fqn, o.content FROM spice_object o JOIN json_each(?2) j \
             ON o.guid = j.value WHERE o.content IN {UNITS} AND o.fqn IS NOT NULL"
        ))?;
        let mut rows = statement.query(rusqlite::params![self.build, json!(wanted).to_string()])?;
        while let Some(r) = rows.next()? {
            let (guid, fqn, content) = (r.get(0)?, r.get(1)?, r.get(2)?);
            self.objects.entry(guid).or_insert(Object { fqn, content });
        }
        Ok(())
    }
}

/// The decoded facts, by thing, each thing's facts in the order read, and the things in the order
/// read.
#[derive(Default)]
struct Facts {
    things: Vec<String>,
    by_thing: HashMap<String, Vec<(String, Value)>>,
}

impl Facts {
    fn add(&mut self, facts: Vec<Fact>) {
        for fact in facts {
            let named = self.by_thing.entry(fact.thing.clone()).or_insert_with(|| {
                self.things.push(fact.thing.clone());
                Vec::new()
            });
            named.push((fact.name, fact.value));
        }
    }

    /// The facts of `thing`, in the order read.
    fn of(&self, thing: &str) -> &[(String, Value)] {
        self.by_thing.get(thing).map_or(&[], Vec::as_slice)
    }

    /// The value of `thing`'s fact `name`.
    fn get(&self, thing: &str, name: &str) -> Option<&Value> {
        self.of(thing).iter().find(|f| f.0 == name).map(|f| &f.1)
    }

    /// The things whose names start with `prefix`, in the order read.
    fn starting(&self, prefix: &str) -> Vec<&str> {
        self.things
            .iter()
            .filter(|t| t.starts_with(prefix))
            .map(String::as_str)
            .collect()
    }

    /// Every fact, with its name.
    fn named(&self) -> Vec<(&str, &Value)> {
        self.things
            .iter()
            .flat_map(|t| self.of(t).iter().map(|(n, v)| (n.as_str(), v)))
            .collect()
    }

    /// Every GUID a fact gives.
    fn guids(&self) -> BTreeSet<i64> {
        self.named()
            .into_iter()
            .filter_map(|(_, v)| guid_of(v))
            .collect()
    }
}

/// The GUID a raw value gives, 16 hexadecimal digits.
fn guid_of(value: &Value) -> Option<i64> {
    let text = value.as_str().filter(|t| t.len() == 16)?;
    u64::from_str_radix(text, 16).ok().map(u64::cast_signed)
}

/// A row key, the signed i64 a fact gives, as the unsigned decimal of a row name.
fn key(value: &Value) -> Option<u64> {
    value.as_i64().map(i64::cast_unsigned)
}

/// What the load's record counts: per kind, each undecoded field's objects, and the things that
/// gave facts and that failed.
#[derive(Default)]
struct Checks {
    undecoded: BTreeMap<(String, u64), usize>,
    kinds: BTreeMap<String, (BTreeSet<String>, usize)>,
}

impl Checks {
    fn add(&mut self, decoded: &Decoded) {
        for u in &decoded.undecoded {
            *self.undecoded.entry((u.kind.clone(), u.field)).or_default() += u.objects;
        }
        for fact in &decoded.facts {
            self.kinds
                .entry(kind_of(&fact.thing))
                .or_default()
                .0
                .insert(fact.thing.clone());
        }
        for (thing, _) in &decoded.failed {
            self.kinds.entry(kind_of(thing)).or_default().1 += 1;
        }
    }

    fn rows(&self, build: &str) -> Vec<Value> {
        let check = |check: &str, subject: String, counts: [Option<usize>; 3]| {
            row([
                ("build", json!(build)),
                ("check", json!(check)),
                ("subject", json!(subject)),
                ("expected", json!(counts[0])),
                ("found", json!(counts[1])),
                ("missing", json!(counts[2])),
            ])
        };
        let mut rows: Vec<Value> = self
            .undecoded
            .iter()
            .map(|((kind, field), objects)| {
                let subject = format!("gsf {kind} {field:016x}");
                check("undecoded_field", subject, [None, Some(*objects), None])
            })
            .collect();
        for (kind, (found, gone)) in &self.kinds {
            let found = found.len();
            rows.push(check(
                "decode_errors",
                kind.clone(),
                [Some(found + gone), Some(found), Some(*gone)],
            ));
        }
        rows
    }
}

/// The kind the record counts a thing under: `gsf` and a singleton row's singleton and map, or
/// `gsf components`, `gsf talents`, `gsf abilities` or `gsf stat packages`.
fn kind_of(thing: &str) -> String {
    let kind = if let Some((map, _)) = thing.rsplit_once('#') {
        map
    } else if is_component(thing) {
        "components"
    } else if thing.starts_with("tal.") {
        "talents"
    } else if thing.starts_with("abl.") {
        "abilities"
    } else {
        "stat packages"
    };
    format!("gsf {kind}")
}

/// What the build resolves: the objects of GUIDs, the en-us text of string ids, and the members
/// of the enums the step names values by.
struct Resolve<'c> {
    conn: &'c Connection,
    build: &'c str,
    facts: Facts,
    fqns: HashMap<i64, String>,
    members: HashMap<(u64, i64), String>,
    texts: HashMap<(String, i64), Option<String>>,
    tables: HashMap<String, Vec<String>>,
}

impl<'c> Resolve<'c> {
    fn new(
        conn: &'c Connection,
        build: &'c str,
        facts: Facts,
        objects: &HashMap<i64, Object>,
    ) -> rusqlite::Result<Self> {
        let fqns = objects.iter().map(|(g, o)| (*g, o.fqn.clone())).collect();
        let mut members = HashMap::new();
        let gom: Option<String> = conn
            .query_row(
                &format!(
                    "SELECT content FROM spice_unit WHERE kind = 'client_gom' AND content IN {UNITS} \
                     ORDER BY content LIMIT 1"
                ),
                [build],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(gom) = gom {
            let mut statement = conn.prepare(
                "SELECT enum_id, \"index\", name FROM spice_gom_member WHERE gom = ?1 \
                 AND enum_id IN (?2, ?3, ?4, ?5)",
            )?;
            let ids = [CON_SLOT, STAT, COMPONENT_TYPE, CREW_POSITION].map(u64::cast_signed);
            let mut rows =
                statement.query(rusqlite::params![gom, ids[0], ids[1], ids[2], ids[3]])?;
            while let Some(r) = rows.next()? {
                let (id, index, name): (i64, i64, String) = (r.get(0)?, r.get(1)?, r.get(2)?);
                members.insert((id.cast_unsigned(), index), name);
            }
        }
        Ok(Self {
            conn,
            build,
            facts,
            fqns,
            members,
            texts: HashMap::new(),
            tables: HashMap::new(),
        })
    }

    /// Every fact the step records: thing, column and value as JSON text.
    fn records(&mut self) -> rusqlite::Result<Vec<(String, String, String)>> {
        let ships = self.ships();
        let mut out = Vec::new();
        let unpublished: HashSet<u64> = ships
            .iter()
            .filter(|s| s.package.as_deref() == Some(INFILTRATOR))
            .map(|s| s.key)
            .collect();
        for ship in &ships {
            if !unpublished.contains(&ship.key) {
                out.extend(self.ship(ship)?);
            }
        }
        for thing in self.component_things() {
            let ship = self.facts.get(&thing, "ship").and_then(key);
            if ship.is_none_or(|s| !unpublished.contains(&s)) {
                out.extend(self.component(&thing)?);
            }
        }
        let served = self.packages_served(&ships, &unpublished);
        for thing in self
            .facts
            .starting(CREW)
            .into_iter()
            .map(str::to_owned)
            .collect::<Vec<_>>()
        {
            out.extend(self.crew(&thing, &ships, &served));
        }
        Ok(out)
    }

    /// The components: things whose FQN holds `_scs.` (R claim 2).
    fn component_things(&self) -> Vec<String> {
        self.facts
            .things
            .iter()
            .filter(|t| is_component(t))
            .cloned()
            .collect()
    }

    /// Each ship row: its key, its class package's FQN, its faction hash and its faction, as its
    /// components' FQNs name it.
    fn ships(&self) -> Vec<Ship> {
        let mut factions: HashMap<u64, BTreeSet<String>> = HashMap::new();
        for thing in self.component_things() {
            if let (Some(ship), Some(faction)) = (
                self.facts.get(&thing, "ship").and_then(key),
                faction_of(&thing),
            ) {
                factions.entry(ship).or_default().insert(faction.to_owned());
            }
        }
        self.facts
            .starting(SHIP)
            .into_iter()
            .filter_map(|thing| {
                let key = thing.strip_prefix(SHIP)?.parse().ok()?;
                let package = self
                    .facts
                    .get(thing, "stat_package")
                    .and_then(guid_of)
                    .and_then(|g| self.fqns.get(&g).cloned());
                let faction = factions
                    .get(&key)
                    .filter(|f| f.len() == 1)
                    .and_then(|f| f.first().cloned());
                Some(Ship {
                    thing: thing.to_owned(),
                    key,
                    package,
                    hash: self.facts.get(thing, "faction").and_then(Value::as_i64),
                    faction,
                })
            })
            .collect()
    }

    /// The crew packages some published ship names, by key.
    fn packages_served(&self, ships: &[Ship], unpublished: &HashSet<u64>) -> HashSet<u64> {
        let mut named: HashMap<u64, bool> = HashMap::new();
        for ship in ships {
            if let Some(package) = self.facts.get(&ship.thing, "crew_package").and_then(key) {
                let published = named.entry(package).or_default();
                *published |= !unpublished.contains(&ship.key);
            }
        }
        // A package no ship names serves no ship: it is kept.
        self.facts
            .starting(CREW_PACKAGE)
            .into_iter()
            .filter_map(|t| t.strip_prefix(CREW_PACKAGE)?.parse::<u64>().ok())
            .filter(|p| named.get(p).is_none_or(|published| *published))
            .collect()
    }

    /// A ship's facts.
    fn ship(&mut self, ship: &Ship) -> rusqlite::Result<Vec<(String, String, String)>> {
        let thing = &ship.thing;
        let mut out = Records::new(thing);
        for column in ["name", "description"] {
            if let Some(id) = self.facts.get(thing, column).cloned() {
                let text = self.text(SHIP_STRINGS, &id)?;
                out.push(column, text);
            }
        }
        for column in ["permission_bit", "stats_save_index"] {
            if let Some(value) = self.facts.get(thing, column) {
                out.push(column, value.to_string());
            }
        }
        if let Some(faction) = &ship.faction {
            out.push("faction", json!(faction).to_string());
        }
        let package_guid = self.facts.get(thing, "stat_package").cloned();
        if let Some(raw) = &package_guid {
            let class = match &ship.package {
                Some(fqn) => json!(fqn.rsplit('.').next().unwrap_or(fqn)).to_string(),
                None => not_in_build(raw),
            };
            out.push("class", class);
        }
        out.push("chassis_stats", self.chassis(ship.package.as_deref()));
        let key = ship.key;
        let price = format!("{SHIP_PRICE}{key}");
        if let Some(fleet) = self.facts.get(&price, "fleet_requisition") {
            out.push("requisition_price", fleet.to_string());
        }
        let mtx = self
            .facts
            .get(&price, "cartel_market")
            .and_then(Value::as_i64)
            .is_some_and(|v| v != 0);
        out.push("cartel_market", u8::from(mtx).to_string());
        out.push("default_loadout", self.default_loadout(key));
        out.push("slots", self.slots(key));
        Ok(out.0)
    }

    /// A class package's chassis stats, `{member: value}` in ascending member order.
    fn chassis(&self, package: Option<&str>) -> String {
        let Some(package) = package else {
            return "{}".to_owned();
        };
        let mut stats: Vec<(i64, f64)> = self
            .facts
            .of(package)
            .iter()
            .filter_map(|(n, v)| Some((n.strip_prefix("stat.")?.parse().ok()?, v.as_f64()?)))
            .collect();
        stats.sort_by_key(|s| s.0);
        object(
            stats
                .into_iter()
                .map(|(member, value)| (self.member_key(STAT, member), f32_text(value))),
        )
    }

    /// A ship's default loadout, `[{"slot", "component", "position"}]` in ascending position.
    fn default_loadout(&self, key: u64) -> String {
        let row = format!("{DEFAULTS}{key}");
        let mut placed: Vec<(Option<i64>, String)> = Vec::new();
        for (name, value) in self.facts.of(&row) {
            let Some(at) = name.strip_prefix("default.") else {
                continue;
            };
            let Some((slot, _)) = at.split_once('.') else {
                continue;
            };
            let position = self
                .facts
                .get(&row, &format!("position.{at}"))
                .and_then(Value::as_i64);
            let slot = slot
                .parse()
                .map_or_else(|_| "null".to_owned(), |s| self.member(CON_SLOT, s));
            let entry = ordered(&[
                ("slot", slot),
                ("component", self.fqn(value)),
                (
                    "position",
                    position.map_or_else(|| "null".to_owned(), |p| p.to_string()),
                ),
            ]);
            placed.push((position, entry));
        }
        placed.sort_by_key(|p| p.0.unwrap_or(i64::MAX));
        array(placed.into_iter().map(|p| p.1))
    }

    /// The components a ship can take, `[{"slot", "components": [fqn]}]`, slots in conSlot member
    /// order and components in `MasterComponentMap`'s order.
    fn slots(&self, key: u64) -> String {
        let row = format!("{MASTER}{key}");
        let mut slots: BTreeMap<i64, Vec<(usize, String)>> = BTreeMap::new();
        for (name, value) in self.facts.of(&row) {
            let Some((slot, rank)) = name.strip_prefix("slot.").and_then(|r| r.split_once('.'))
            else {
                continue;
            };
            if let (Ok(slot), Ok(rank)) = (slot.parse(), rank.parse()) {
                slots.entry(slot).or_default().push((rank, self.fqn(value)));
            }
        }
        array(slots.into_iter().map(|(slot, mut components)| {
            components.sort_by_key(|c| c.0);
            ordered(&[
                ("slot", self.member(CON_SLOT, slot)),
                ("components", array(components.into_iter().map(|c| c.1))),
            ])
        }))
    }

    /// A component's facts.
    fn component(&mut self, thing: &str) -> rusqlite::Result<Vec<(String, String, String)>> {
        let mut out = Records::new(thing);
        if let Some(ship) = self.facts.get(thing, "ship").and_then(key) {
            out.push("ship", json!(format!("{SHIP}{ship}")).to_string());
        }
        for column in ["name", "description"] {
            if let Some(id) = self.facts.get(thing, column).cloned() {
                let text = self.text(COMPONENT_STRINGS, &id)?;
                out.push(column, text);
            }
        }
        if let Some(value) = self.facts.get(thing, "type").and_then(Value::as_i64) {
            out.push("type", self.member(COMPONENT_TYPE, value));
        }
        let slots = self
            .facts
            .of(thing)
            .iter()
            .filter(|(n, _)| n.starts_with("slot."))
            .filter_map(|(_, v)| v.as_i64())
            .map(|v| self.member(CON_SLOT, v))
            .collect::<Vec<_>>();
        out.push("slots", array(slots));
        if let Some(tier) = self.facts.get(thing, "highest_tier") {
            out.push("highest_tier", tier.to_string());
        }
        let id = self
            .facts
            .get(thing, "component_id")
            .and_then(guid_of)
            .map(i64::cast_unsigned);
        if let Some(cost) = id.and_then(|id| {
            self.facts
                .get(&format!("{UNLOCK}{id}"), "ship_requisition")
                .cloned()
        }) {
            out.push("unlock_cost", cost.to_string());
        }
        let package = self.facts.get(thing, "upgrade_package").and_then(key);
        let tiers = package
            .map(|p| self.tiers(&format!("{PACKAGE}{p}")))
            .unwrap_or_default();
        let upgrades = self.upgrades(&tiers, id)?;
        out.push("upgrades", upgrades);
        if let Some(ability) = tiers
            .get(&0)
            .and_then(|choices| choices.iter().find_map(|c| c.1.ability.clone()))
        {
            let ability = self.ability(&ability)?;
            out.push("ability", ability);
        }
        out.push("not_in_client", NOT_IN_CLIENT.to_owned());
        Ok(out.0)
    }

    /// An upgrade package's tiers, ascending, each with its choices, ascending.
    fn tiers(&self, row: &str) -> BTreeMap<i64, BTreeMap<i64, Choice>> {
        let mut tiers: BTreeMap<i64, BTreeMap<i64, Choice>> = BTreeMap::new();
        for (name, value) in self.facts.of(row) {
            let mut parts = name
                .strip_prefix("tier.")
                .into_iter()
                .flat_map(|r| r.split('.'));
            let (Some(t), Some(c), Some(what)) = (parts.next(), parts.next(), parts.next()) else {
                continue;
            };
            let (Ok(t), Ok(c)) = (t.parse(), c.parse()) else {
                continue;
            };
            let choice = tiers.entry(t).or_default().entry(c).or_default();
            let named = (!value.is_null()).then(|| value.clone());
            match what {
                "talent" => choice.talent = named,
                "ability" => choice.ability = named,
                _ => {}
            }
        }
        tiers
    }

    /// A component's upgrade tree, `[{"tier", "cost", "choices"}]`, every tier of its package's
    /// tier map from tier 0, tier 0's cost null.
    fn upgrades(
        &mut self,
        tiers: &BTreeMap<i64, BTreeMap<i64, Choice>>,
        id: Option<u64>,
    ) -> rusqlite::Result<String> {
        let mut out = Vec::new();
        for (&tier, choices) in tiers {
            let cost = id
                .filter(|_| tier != 0)
                .and_then(|id| {
                    self.facts.get(
                        &format!("{UPGRADE}{id}"),
                        &format!("tier.{tier}.ship_requisition"),
                    )
                })
                .map_or_else(|| "null".to_owned(), Value::to_string);
            let mut written = Vec::new();
            for (&n, choice) in choices {
                let (name, stats) = match (&choice.talent, &choice.ability) {
                    (Some(talent), _) => (self.name_of(talent)?, self.talent_stats(talent)),
                    (None, Some(ability)) => (self.name_of(ability)?, "{}".to_owned()),
                    (None, None) => ("null".to_owned(), "{}".to_owned()),
                };
                written.push(ordered(&[
                    ("choice", n.to_string()),
                    (
                        "talent",
                        choice
                            .talent
                            .as_ref()
                            .map_or_else(|| "null".to_owned(), |t| self.fqn(t)),
                    ),
                    (
                        "ability",
                        choice
                            .ability
                            .as_ref()
                            .map_or_else(|| "null".to_owned(), |a| self.fqn(a)),
                    ),
                    ("name", name),
                    ("stats", stats),
                ]));
            }
            out.push(ordered(&[
                ("tier", tier.to_string()),
                ("cost", cost),
                ("choices", array(written)),
            ]));
        }
        Ok(array(out))
    }

    /// An ability's column: `{"ability", "name", "stats": [{"stat", "value", "unlabelled"}]}`, a
    /// stat given by its label where the dictionary verified one, else by its id, unlabelled.
    fn ability(&mut self, raw: &Value) -> rusqlite::Result<String> {
        let name = self.name_of(raw)?;
        let fqn = guid_of(raw).and_then(|g| self.fqns.get(&g).cloned());
        let mut stats = Vec::new();
        if let Some(fqn) = &fqn {
            for n in 1.. {
                let (Some(id), Some(value)) = (
                    self.facts
                        .get(fqn, &format!("stat.{n}.id"))
                        .and_then(Value::as_u64),
                    self.facts
                        .get(fqn, &format!("stat.{n}.value"))
                        .and_then(Value::as_f64),
                ) else {
                    break;
                };
                let label = self
                    .facts
                    .get(fqn, &format!("stat.{n}.label"))
                    .and_then(Value::as_str);
                let stat = label.map_or_else(|| format!("0x{id:04x}"), str::to_owned);
                stats.push(ordered(&[
                    ("stat", json!(stat).to_string()),
                    ("value", f32_text(value)),
                    ("unlabelled", label.is_none().to_string()),
                ]));
            }
        }
        Ok(ordered(&[
            ("ability", self.fqn(raw)),
            ("name", name),
            ("stats", array(stats)),
        ]))
    }

    /// A talent's stat deltas, `{member: value}` in its records' order.
    fn talent_stats(&self, raw: &Value) -> String {
        let Some(fqn) = guid_of(raw).and_then(|g| self.fqns.get(&g)) else {
            return "{}".to_owned();
        };
        // Each record that gave both a selector and a value, by its number.
        let mut records: BTreeMap<usize, (Option<i64>, Option<f64>)> = BTreeMap::new();
        for (name, value) in self.facts.of(fqn) {
            let Some((n, what)) = name.strip_prefix("stat.").and_then(|r| r.split_once('.')) else {
                continue;
            };
            let Ok(n) = n.parse() else { continue };
            let record = records.entry(n).or_default();
            match what {
                "stat" => record.0 = value.as_i64(),
                "value" => record.1 = value.as_f64(),
                _ => {}
            }
        }
        object(records.into_values().filter_map(|record| match record {
            (Some(selector), Some(value)) => {
                Some((self.member_key(STAT, selector), f32_text(value)))
            }
            _ => None,
        }))
    }

    /// A crew member's facts.
    fn crew(
        &mut self,
        thing: &str,
        ships: &[Ship],
        served: &HashSet<u64>,
    ) -> Vec<(String, String, String)> {
        let mut out = Records::new(thing);
        let crew_key: Option<u64> = thing.strip_prefix(CREW).and_then(|k| k.parse().ok());
        if let Some(companion) = self.facts.get(thing, "companion") {
            out.push("companion", self.fqn(companion));
        }
        let faction = crew_key.and_then(|k| self.crew_faction(k, ships));
        if let Some(faction) = faction {
            out.push("faction", json!(faction).to_string());
        }
        let facts = self.facts.of(thing).to_vec();
        let positions = facts
            .iter()
            .filter(|(n, _)| n.starts_with("position."))
            .filter_map(|(_, v)| v.as_i64())
            .map(|v| self.member(CREW_POSITION, v));
        out.push("positions", array(positions.collect::<Vec<_>>()));
        let passives = facts
            .iter()
            .filter(|(n, _)| n.starts_with("passive."))
            .map(|(_, v)| self.fqn(v));
        out.push("passives", array(passives.collect::<Vec<_>>()));
        if let Some((_, active)) = facts.iter().find(|(n, _)| n.starts_with("active.")) {
            out.push("active", self.fqn(active));
        }
        if let Some(cost) = self.facts.get(thing, "experience_cost") {
            out.push("experience_cost", cost.to_string());
        }
        let mut defaults = Vec::new();
        for package in self.facts.starting(CREW_PACKAGE) {
            if !package
                .strip_prefix(CREW_PACKAGE)
                .and_then(|p| p.parse::<u64>().ok())
                .is_some_and(|p| served.contains(&p))
            {
                continue;
            }
            for (name, value) in self.facts.of(package) {
                if key(value) != crew_key {
                    continue;
                }
                let Some(position) = name.rsplit_once('.').and_then(|(_, p)| p.parse().ok()) else {
                    continue;
                };
                defaults.push(ordered(&[
                    ("package", json!(package).to_string()),
                    ("position", self.member(CREW_POSITION, position)),
                ]));
            }
        }
        out.push("default_in", array(defaults));
        out.0
    }

    /// The faction of the crew member `crew`: that of the ships whose scFFShipFaction keys the
    /// by-faction list that holds it.
    fn crew_faction(&self, crew: u64, ships: &[Ship]) -> Option<String> {
        let list = self
            .facts
            .starting(BY_FACTION)
            .into_iter()
            .find(|t| self.facts.of(t).iter().any(|(_, v)| key(v) == Some(crew)))?;
        let hash: u64 = list.strip_prefix(BY_FACTION)?.parse().ok()?;
        let factions: BTreeSet<&String> = ships
            .iter()
            .filter(|s| s.hash.map(i64::cast_unsigned) == Some(hash))
            .filter_map(|s| s.faction.as_ref())
            .collect();
        (factions.len() == 1).then(|| factions.into_iter().next().cloned())?
    }

    /// A GUID as JSON text: its object's FQN, or not in the build.
    fn fqn(&self, raw: &Value) -> String {
        match guid_of(raw).and_then(|g| self.fqns.get(&g)) {
            Some(fqn) => json!(fqn).to_string(),
            None => not_in_build(raw),
        }
    }

    /// The name of the talent or ability whose GUID is `raw`, as JSON text: the en-us text of its
    /// NAME retriever, null when it has none.
    fn name_of(&mut self, raw: &Value) -> rusqlite::Result<String> {
        let Some(fqn) = guid_of(raw).and_then(|g| self.fqns.get(&g).cloned()) else {
            return Ok("null".to_owned());
        };
        let (Some(id), Some(table)) = (
            self.facts.get(&fqn, "name").cloned(),
            self.facts
                .get(&fqn, "name_table")
                .and_then(Value::as_str)
                .map(str::to_owned),
        ) else {
            return Ok("null".to_owned());
        };
        self.text(&table, &id)
    }

    /// The en-us text of the string id `raw` in the table `table`, as JSON text, or not in the
    /// build when the build holds no such id; a read that fails gives its error.
    fn text(&mut self, table: &str, raw: &Value) -> rusqlite::Result<String> {
        let Some(id) = raw.as_i64() else {
            return Ok(not_in_build(raw));
        };
        let cache = (table.to_owned(), id);
        if !self.texts.contains_key(&cache) {
            let found = self.lookup(table, id)?;
            self.texts.insert(cache.clone(), found);
        }
        Ok(match &self.texts[&cache] {
            Some(text) => json!(text).to_string(),
            None => not_in_build(raw),
        })
    }

    /// The en-us text of the string id `id` in the build's tables named `table`, those tables
    /// read once per name.
    fn lookup(&mut self, table: &str, id: i64) -> rusqlite::Result<Option<String>> {
        if !self.tables.contains_key(table) {
            let contents = self
                .conn
                .prepare(&format!(
                    "SELECT content FROM spice_stb WHERE table_name = ?2 AND locale = 'en-us' \
                     AND content IN {UNITS} ORDER BY content"
                ))?
                .query_map(rusqlite::params![self.build, table], |r| r.get(0))?
                .collect::<rusqlite::Result<_>>()?;
            self.tables.insert(table.to_owned(), contents);
        }
        let (id1, id2) = (id & 0xFFFF_FFFF, (id >> 32) & 0xFFFF_FFFF);
        let mut text = self.conn.prepare_cached(
            "SELECT text FROM spice_string WHERE content = ?1 AND id1 = ?2 AND id2 = ?3 AND kind = ?4",
        )?;
        for content in &self.tables[table] {
            let found: Option<String> = text
                .query_row(rusqlite::params![content, id1, id2, TEXT], |r| r.get(0))
                .optional()?;
            if found.is_some() {
                return Ok(found);
            }
        }
        Ok(None)
    }

    /// The member of the enum `id` whose value is `value` (members counted from 1), as JSON text,
    /// or not in the build.
    fn member(&self, id: u64, value: i64) -> String {
        self.members
            .get(&(id, value - 1))
            .map_or_else(|| not_in_build(&json!(value)), |m| json!(m).to_string())
    }

    /// The member of the enum `id` whose value is `value`, as an object key: its name, or the
    /// value's decimal when the build lacks it.
    fn member_key(&self, id: u64, value: i64) -> String {
        self.members
            .get(&(id, value - 1))
            .cloned()
            .unwrap_or_else(|| value.to_string())
    }
}

/// A ship row as the step reads it before writing.
struct Ship {
    thing: String,
    key: u64,
    package: Option<String>,
    hash: Option<i64>,
    faction: Option<String>,
}

/// A tier's choice: the raw GUIDs of its passive talent and active ability.
#[derive(Default, Clone)]
struct Choice {
    talent: Option<Value>,
    ability: Option<Value>,
}

/// One thing's recorded facts: thing, column and value as JSON text.
struct Records(Vec<(String, String, String)>, String);

impl Records {
    fn new(thing: &str) -> Self {
        Self(Vec::new(), thing.to_owned())
    }

    fn push(&mut self, column: &str, value: String) {
        self.0.push((self.1.clone(), column.to_owned(), value));
    }
}

/// Whether `thing` is a component: an object, no singleton row, whose FQN holds `_scs.` (R
/// claim 2).
pub(crate) fn is_component(thing: &str) -> bool {
    !thing.contains('#') && thing.contains("_scs.")
}

/// The faction a component's FQN names: `imp` or `rep` after `_scs.` and an optional `premium.`
/// (R claim 2).
fn faction_of(fqn: &str) -> Option<&str> {
    let rest = fqn.split_once("_scs.")?.1;
    let rest = rest.strip_prefix("premium.").unwrap_or(rest);
    let faction = rest.split_once('_')?.0;
    matches!(faction, "imp" | "rep").then_some(faction)
}

/// `{"not_in_build": raw}` as JSON text.
fn not_in_build(raw: &Value) -> String {
    json!({ "not_in_build": raw }).to_string()
}

/// A real the client stores as an f32, written in the shortest decimal that reads back as that
/// f32 (Rust's f32 Display), or null when it is not finite.
fn f32_text(value: f64) -> String {
    #[allow(clippy::cast_possible_truncation)]
    let value = value as f32;
    if value.is_finite() {
        format!("{value}")
    } else {
        "null".to_owned()
    }
}

/// A JSON object of `pairs`, each key written as text, in the order given.
fn object(pairs: impl Iterator<Item = (String, String)>) -> String {
    let mut out = String::from("{");
    for (n, (k, v)) in pairs.enumerate() {
        if n > 0 {
            out.push(',');
        }
        let _ = write!(out, "{}:{v}", json!(k));
    }
    out.push('}');
    out
}

/// A JSON object of `pairs`, in the order given.
fn ordered(pairs: &[(&str, String)]) -> String {
    object(pairs.iter().map(|(k, v)| ((*k).to_owned(), v.clone())))
}

/// A JSON array of `items`, each JSON text.
fn array(items: impl IntoIterator<Item = String>) -> String {
    let items: Vec<String> = items.into_iter().collect();
    format!("[{}]", items.join(","))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_string_table_that_does_not_read_fails_the_lookup() {
        // A spice with no string tables at all: the read fails, and is no id the build lacks.
        let conn = Connection::open_in_memory().unwrap();
        let mut resolve = Resolve {
            conn: &conn,
            build: "live:1:1",
            facts: Facts::default(),
            fqns: HashMap::new(),
            members: HashMap::new(),
            texts: HashMap::new(),
            tables: HashMap::new(),
        };
        assert!(resolve.text(COMPONENT_STRINGS, &json!(5)).is_err());
        assert!(resolve.texts.is_empty());
    }

    #[test]
    fn a_stat_is_the_shortest_decimal_of_its_f32() {
        assert_eq!(f32_text(1525.0), "1525");
        assert_eq!(f32_text(f64::from(0.05_f32)), "0.05");
        assert_eq!(f32_text(f64::from(-0.1_f32)), "-0.1");
        assert_eq!(f32_text(f64::NAN), "null");
    }

    #[test]
    fn keys_are_written_in_the_order_given() {
        let written = ordered(&[
            ("tier", "1".to_owned()),
            ("cost", "null".to_owned()),
            ("choices", array(Vec::new())),
        ]);
        assert_eq!(written, r#"{"tier":1,"cost":null,"choices":[]}"#);
    }

    #[test]
    fn a_component_fqn_names_its_faction() {
        let rycer = "pweap_imp_striker_rapid_fire_scs.imp_striker.fighter_a";
        assert_eq!(faction_of(rycer), Some("imp"));
        let premium = "pweap_rep_gunship_x_scs.premium.rep_gunship.skirmisher_2";
        assert_eq!(faction_of(premium), Some("rep"));
        assert_eq!(faction_of("tal.spvp.laser.x"), None);
    }
}
