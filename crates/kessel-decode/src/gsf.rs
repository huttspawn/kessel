//! The GSF domain (FR-KESSEL-077): Galactic Starfighter's ships, components, upgrades and crew as
//! named facts with raw values, one function per source unit.
//!
//! Each function reads one unit's bytes as `decode_stream` takes them and gives its facts, the
//! fields it left undecoded and the things it could not decode. A singleton's things are its rows,
//! each named by its row name (FR-KESSEL-071): the singleton's FQN, the map's field id as 16
//! hexadecimal digits and the row's key as an unsigned decimal, joined by '#'. An object's thing
//! is its FQN. A string id, an integer, an enum value and a row key are JSON numbers (a key as the
//! signed i64 the stream holds), a GUID is 16 upper-case hexadecimal digits, a real is the f32 the
//! client stores widened to an f64, and a string table's name is its text.
//!
//! The readers port the oracle branch's GSF decoders and the readers the GSF research proved
//! (RESEARCH 01a1c273, cited R): the ships of scFFShipsDataPrototype (R claim 1), the ship prices
//! of scFFShipCostPrototype (R claim 6), the default loadouts and the components each ship can
//! take per slot (R claim 3; the oracle's `gsf_loadout.rs` read slot templates, which the research
//! replaced with these two singletons), the component objects (R claim 2), the upgrade packages'
//! tier maps (toy 01a28d76-f32b), the component costs (R claim 4; the oracle's `gsf_costs.rs`,
//! read here through the field stream), the class packages' chassis stats (the ledger's O1), the
//! talents' stat records as A claim 56 reads them, the abilities' base stats (the oracle's
//! `gsf_ability.rs`, with `gsf_stat_dictionary.rs`'s ability labels) and the crew (R claim 7). A
//! talent's or an ability's name is its locTextRetrieverMap entry keyed fnv1a64("NAME") (A claim
//! 84). The oracle's `gsf_talent.rs` `decode_gsf_stats` is not used.

mod scan;

use std::collections::BTreeMap;

use serde_json::{Value, json};

use crate::decode::{Held, Kind, Node, decode};
use crate::object::stream;
use crate::{Decoded, Error, Fact, Undecoded, text_at};

/// scFFShipsDataPrototype's map of ships, keyed by ship hash.
const SHIPS: u64 = 0x4000_004c_d38c_b78a;
/// scFFShipCostPrototype's map of ship prices, keyed by ship hash.
const SHIP_COSTS: u64 = 0x4000_0041_953b_9c75;
/// scFFShipDefaultLoadoutsPrototype's map of default loadouts: ship, slot, then components.
const DEFAULTS: u64 = 0x4000_004d_3914_62d0;
/// scFFShipDefaultLoadoutsPrototype's map of each ship's component positions.
const POSITIONS: u64 = 0x4000_004d_519a_0120;
/// `MasterComponentMap`'s map of the components each ship can take: ship, slot, then components.
const MASTER: u64 = 0x4000_0041_a313_4ff0;
/// scFFComponentUpgradePackagesPrototype's map of packages, keyed by package id.
const PACKAGES: u64 = 0x4000_0041_6c37_e315;
/// A package's tier map: tier, choice, then the choice's object.
const TIERS: u64 = 0x4000_0041_69cd_7275;
/// A choice's passive talent and active ability.
const TALENT: u64 = 0x4000_0041_6c37_e317;
const ABILITY: u64 = 0x4000_0041_6c37_e316;
/// scFFComponentsCostPrototype's map of unlock prices, keyed by scFFComponentId.
const UNLOCKS: u64 = 0x4000_0041_953b_9c77;
/// scFFComponentUpgradesCostPrototype's map of tier prices, keyed by scFFComponentId.
const UPGRADES: u64 = 0x4000_0041_983f_b4e0;
/// A price's fleet requisition, ship requisition and Cartel Market (MTX) purchase flag.
const FLEET_REQUISITION: u64 = 0x4000_0041_953b_9c71;
const SHIP_REQUISITION: u64 = 0x4000_0041_953b_9c72;
const MTX_PURCHASE: u64 = 0x4000_0041_953b_9c74;
/// A class package's STAT-keyed chassis stats (O1).
const CHASSIS: u64 = 0x4000_004c_e133_970d;
/// A talent's effect list, each effect's stat records, and a record's STAT selector and value
/// (A claim 56).
const EFFECTS: u64 = 0x4000_0040_d954_fb09;
const RECORDS: u64 = 0x4000_0040_d954_fb05;
const SELECTOR: u64 = 0x4000_0040_d954_fb02;
const MAGNITUDE: u64 = 0x4000_0040_d954_fb03;
/// locTextRetrieverMap, and a retriever's string id and table (A claim 84).
const RETRIEVERS: u64 = 0x4000_0013_a787_ee87;
const STRING_ID: u64 = 0x4000_0011_5ce8_7488;
const STRING_TABLE: u64 = 0x4000_0011_5ce8_7489;
/// The retriever key of a name: fnv1a64("NAME").
const NAME: u64 = fnv1a64(b"NAME");
/// scffCrewPrototype's map of crew members and its by-faction lists of them.
const CREW: u64 = 0x4000_0041_9332_5efa;
const BY_FACTION: u64 = 0x4000_0041_9929_0345;
/// A crew member's companion, experience cost, positions, passive talents and active abilities.
const COMPANION: u64 = 0x4000_0041_9332_5ef4;
const EXPERIENCE: u64 = 0x4000_0041_9332_5ef5;
const CREW_POSITIONS: u64 = 0x4000_0041_9332_5ef6;
const PASSIVES: u64 = 0x4000_0041_9332_5ef7;
const ACTIVES: u64 = 0x4000_0041_9332_5ef8;
/// scffCrewPackagesPrototype's map of packages: package, faction, position, then crew member.
const CREW_PACKAGES: u64 = 0x4000_004d_3f98_ef2a;
/// A component's slots (a list of conSlot values).
const SLOTS: u64 = 0x4000_004c_d02f_5bc1;

/// How a field's value is given.
#[derive(Clone, Copy)]
enum Raw {
    /// A JSON number: a string id, an integer, an enum value or a row key.
    Number,
    /// 16 upper-case hexadecimal digits.
    Guid,
}

/// The fields of a ship row that give facts.
const SHIP_FIELDS: [(u64, &str, Raw); 7] = [
    (0x4000_004c_e133_9708, "name", Raw::Number),
    (0x4000_0041_9ab9_b560, "description", Raw::Number),
    (0x4000_0041_a92e_9340, "permission_bit", Raw::Number),
    (0x4000_004d_12cb_aa59, "stats_save_index", Raw::Number),
    (0x4000_004c_ed08_ead9, "faction", Raw::Number),
    (0x4000_004c_e133_970b, "stat_package", Raw::Guid),
    (0x4000_0041_9332_5f02, "crew_package", Raw::Number),
];

/// The fields of a component object that give facts, but its slots.
const COMPONENT_FIELDS: [(u64, &str, Raw); 7] = [
    (0x4000_004d_1fc8_6729, "ship", Raw::Number),
    (0x4000_004c_cf7d_e60b, "name", Raw::Number),
    (0x4000_004c_d02f_5bba, "description", Raw::Number),
    (0x4000_004c_cf7d_e60a, "type", Raw::Number),
    (0x4000_0041_6ca0_4181, "highest_tier", Raw::Number),
    (0x4000_004c_dbcf_e3eb, "component_id", Raw::Guid),
    (0x4000_0041_69cd_7276, "upgrade_package", Raw::Number),
];

/// fnv1a64 of `bytes`.
const fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    let mut i = 0;
    while i < bytes.len() {
        hash ^= bytes[i] as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
        i += 1;
    }
    hash
}

/// The ships of the singleton scFFShipsDataPrototype. Each ship row gives `name` and
/// `description` (string ids), `permission_bit`, `stats_save_index`, `faction` (its
/// scFFShipFaction hash), `stat_package` (the GUID of its class package) and `crew_package` (its
/// crew package's key), where it carries them; the fields it carries beside them are counted under
/// `ships`.
///
/// # Errors
/// [`Error`] when the bytes are not a GOM object whose stream decodes, or hold no map of ships.
pub fn ships(bytes: &[u8]) -> Result<Decoded, Error> {
    let unit = Unit::read(bytes)?;
    let mut out = Out::new("ships");
    for (thing, _, held) in unit.rows(SHIPS)? {
        let read = SHIP_FIELDS.map(|f| f.0);
        out.object(&thing, held, &read, |row, facts| {
            scalars(row, &SHIP_FIELDS, facts)
        });
    }
    out.top(&unit, &[SHIPS, 0x4000_0041_a931_a080]);
    Ok(out.done())
}

/// The ship prices of the singleton scFFShipCostPrototype, each row keyed by ship hash: its
/// `fleet_requisition` and `cartel_market` (`scFFPriceData_IsMTXPurchase`) where it carries them.
///
/// # Errors
/// [`Error`] when the bytes are not a GOM object whose stream decodes, or hold no map of prices.
pub fn ship_costs(bytes: &[u8]) -> Result<Decoded, Error> {
    let unit = Unit::read(bytes)?;
    let mut out = Out::new("ship prices");
    let fields = [
        (FLEET_REQUISITION, "fleet_requisition", Raw::Number),
        (MTX_PURCHASE, "cartel_market", Raw::Number),
    ];
    for (thing, _, held) in unit.rows(SHIP_COSTS)? {
        let read = fields.map(|f| f.0);
        out.object(&thing, held, &read, |row, facts| {
            scalars(row, &fields, facts)
        });
    }
    out.top(&unit, &[SHIP_COSTS]);
    Ok(out.done())
}

/// The default loadouts of the singleton scFFShipDefaultLoadoutsPrototype, or the components each
/// ship can take of the singleton `MasterComponentMap`. A default loadout row, keyed by ship hash,
/// gives `default.<slot>.<rank>`, the GUID of the component at that rank of that conSlot value,
/// and `position.<slot>.<rank>`, that component's position in the ship's position map. A
/// `MasterComponentMap` row gives `slot.<slot>.<rank>`, the GUID of each component the ship can take
/// in that slot, in the map's order. Ranks count from 1.
///
/// # Errors
/// [`Error`] when the bytes are not a GOM object whose stream decodes, are neither singleton, or
/// hold no map of ships.
pub fn loadouts(bytes: &[u8]) -> Result<Decoded, Error> {
    let unit = Unit::read(bytes)?;
    match unit.fqn.as_str() {
        "scFFShipDefaultLoadoutsPrototype" => {
            let mut out = Out::new("default loadouts");
            let positions: BTreeMap<i64, &Held> = unit
                .rows(POSITIONS)?
                .into_iter()
                .map(|(_, key, held)| (key, held))
                .collect();
            for (thing, key, held) in unit.rows(DEFAULTS)? {
                let placed = positions.get(&key).copied();
                out.thing(&thing, |facts| {
                    for (slot, rank, guid) in slotted(held)? {
                        facts.push((format!("default.{slot}.{rank}"), raw_guid(guid)));
                        let position = placed
                            .and_then(|p| child(p, Kind::Map))
                            .and_then(|map| map.facts.iter().find(|f| key_int(f) == Some(guid)))
                            .and_then(|f| integer(&f.held));
                        if let Some(position) = position {
                            facts.push((format!("position.{slot}.{rank}"), json!(position)));
                        }
                    }
                    Ok(())
                });
            }
            out.top(
                &unit,
                &[
                    DEFAULTS,
                    POSITIONS,
                    0x4000_004d_519a_0121,
                    0x4000_0041_9bb5_7a85,
                ],
            );
            Ok(out.done())
        }
        "MasterComponentMap" => {
            let mut out = Out::new("component maps");
            for (thing, _, held) in unit.rows(MASTER)? {
                out.thing(&thing, |facts| {
                    for (slot, rank, guid) in slotted(held)? {
                        facts.push((format!("slot.{slot}.{rank}"), raw_guid(guid)));
                    }
                    Ok(())
                });
            }
            out.top(&unit, &[MASTER]);
            Ok(out.done())
        }
        other => Err(Error::Layout(format!("{other} is no loadout singleton"))),
    }
}

/// A component object (a `*_scs.*` object, R claim 2): its `ship` (ship hash), `name` and
/// `description` (string ids), `type` (an scFFComponent value), `slot.<n>` (each conSlot value it
/// lists, n counting from 1), `highest_tier`, `component_id` (its scFFComponentId, a GUID) and
/// `upgrade_package` (its scFFComponentUpgradePackageId), where it carries them; the fields it
/// carries beside them are counted under `components`.
///
/// # Errors
/// [`Error`] when the bytes are not a GOM object whose stream decodes.
pub fn component(bytes: &[u8]) -> Result<Decoded, Error> {
    let unit = Unit::read(bytes)?;
    let mut out = Out::new("components");
    let mut read: Vec<u64> = COMPONENT_FIELDS.iter().map(|f| f.0).collect();
    read.push(SLOTS);
    out.counted(&unit.root, &read);
    out.thing(&unit.fqn, |facts| {
        scalars(&unit.root, &COMPONENT_FIELDS, facts)?;
        if let Some(held) = field(&unit.root, SLOTS) {
            let list = child(held, Kind::List).ok_or("its slots are no list")?;
            for (n, slot) in list.facts.iter().enumerate() {
                let slot = integer(&slot.held).ok_or("a slot is no integer")?;
                facts.push((format!("slot.{}", n + 1), json!(slot)));
            }
        }
        Ok(())
    });
    Ok(out.done())
}

/// The upgrade packages of the singleton scFFComponentUpgradePackagesPrototype, each row keyed by
/// package id: for every choice of every tier of its tier map, `tier.<t>.<c>.talent` and
/// `tier.<t>.<c>.ability`, the GUIDs of the passive talent and the active ability the choice
/// names, null where it names none (toy 01a28d76-f32b). The fields a package or a choice carries
/// beside them are counted under `upgrade packages` and `upgrade choices`.
///
/// # Errors
/// [`Error`] when the bytes are not a GOM object whose stream decodes, or hold no map of packages.
pub fn upgrade_packages(bytes: &[u8]) -> Result<Decoded, Error> {
    let unit = Unit::read(bytes)?;
    let mut out = Out::new("upgrade packages");
    let mut choices = Out::new("upgrade choices");
    for (thing, _, held) in unit.rows(PACKAGES)? {
        out.object(&thing, held, &[TIERS], |package, facts| {
            let Some(tiers) = field(package, TIERS) else {
                return Ok(());
            };
            for tier in &child(tiers, Kind::Map)
                .ok_or("its tier map is no map")?
                .facts
            {
                let t = key_int(tier).ok_or("a tier has no integer key")?;
                let map = child(&tier.held, Kind::Map).ok_or("a tier is no map of choices")?;
                for choice in &map.facts {
                    let c = key_int(choice).ok_or("a choice has no integer key")?;
                    let object =
                        child(&choice.held, Kind::Object).ok_or("a choice is no object")?;
                    choices.counted(object, &[TALENT, ABILITY]);
                    for (id, name) in [(TALENT, "talent"), (ABILITY, "ability")] {
                        let value = match field(object, id) {
                            Some(held) => raw_guid(integer(held).ok_or("a choice holds no GUID")?),
                            None => Value::Null,
                        };
                        facts.push((format!("tier.{t}.{c}.{name}"), value));
                    }
                }
            }
            Ok(())
        });
    }
    out.top(&unit, &[PACKAGES]);
    let mut decoded = out.done();
    decoded.undecoded.extend(choices.done().undecoded);
    Ok(decoded)
}

/// The component prices of the singleton scFFComponentsCostPrototype, each row keyed by
/// scFFComponentId giving its unlock price's `ship_requisition`, or of the singleton
/// scFFComponentUpgradesCostPrototype, each row giving `tier.<t>.ship_requisition` for each tier
/// it prices (R claim 4).
///
/// # Errors
/// [`Error`] when the bytes are not a GOM object whose stream decodes, are neither singleton, or
/// hold no map of prices.
pub fn component_costs(bytes: &[u8]) -> Result<Decoded, Error> {
    let unit = Unit::read(bytes)?;
    let fields = [(SHIP_REQUISITION, "ship_requisition", Raw::Number)];
    match unit.fqn.as_str() {
        "scFFComponentsCostPrototype" => {
            let mut out = Out::new("component prices");
            for (thing, _, held) in unit.rows(UNLOCKS)? {
                out.object(&thing, held, &[SHIP_REQUISITION], |price, facts| {
                    scalars(price, &fields, facts)
                });
            }
            out.top(&unit, &[UNLOCKS]);
            Ok(out.done())
        }
        "scFFComponentUpgradesCostPrototype" => {
            let mut out = Out::new("upgrade prices");
            for (thing, _, held) in unit.rows(UPGRADES)? {
                let tiers = child(held, Kind::Map);
                for price in tiers.iter().flat_map(|m| &m.facts) {
                    if let Some(price) = child(&price.held, Kind::Object) {
                        out.counted(price, &[SHIP_REQUISITION]);
                    }
                }
                out.thing(&thing, |facts| {
                    for tier in &tiers.ok_or("its tiers are no map")?.facts {
                        let t = key_int(tier).ok_or("a tier has no integer key")?;
                        let price =
                            child(&tier.held, Kind::Object).ok_or("a price is no object")?;
                        let mut priced = Vec::new();
                        scalars(price, &fields, &mut priced)?;
                        for (name, value) in priced {
                            facts.push((format!("tier.{t}.{name}"), value));
                        }
                    }
                    Ok(())
                });
            }
            out.top(&unit, &[UPGRADES]);
            Ok(out.done())
        }
        other => Err(Error::Layout(format!(
            "{other} is no component price singleton"
        ))),
    }
}

/// A class package object (pkg.spvp.*, the ledger's O1): `stat.<value>`, the chassis stat of each
/// STAT value its map holds, a real; the fields it carries beside the map are counted under
/// `stat packages`.
///
/// # Errors
/// [`Error`] when the bytes are not a GOM object whose stream decodes.
pub fn stat_package(bytes: &[u8]) -> Result<Decoded, Error> {
    let unit = Unit::read(bytes)?;
    let mut out = Out::new("stat packages");
    out.counted(&unit.root, &[CHASSIS]);
    out.thing(&unit.fqn, |facts| {
        let Some(map) = field(&unit.root, CHASSIS) else {
            return Ok(());
        };
        for stat in &child(map, Kind::Map)
            .ok_or("its chassis stats are no map")?
            .facts
        {
            let member = key_int(stat).ok_or("a stat has no integer key")?;
            let value = real(&stat.held).ok_or("a stat is no real")?;
            facts.push((format!("stat.{member}"), json!(value)));
        }
        Ok(())
    });
    Ok(out.done())
}

/// A talent object (tal.spvp.*): its `name` and `name_table` (its NAME retriever's string id and
/// table), and for its n-th stat record (A claim 56: its effects' records, each a STAT selector and
/// a value; n counting from 1 over every record) `stat.<n>.stat`, the STAT value, and
/// `stat.<n>.value`, a real, where the record carries both. The fields it carries beside the
/// retrievers and the effects are counted under `talents`.
///
/// # Errors
/// [`Error`] when the bytes are not a GOM object whose stream decodes.
pub fn talent(bytes: &[u8]) -> Result<Decoded, Error> {
    let unit = Unit::read(bytes)?;
    let mut out = Out::new("talents");
    out.counted(&unit.root, &[RETRIEVERS, EFFECTS]);
    out.thing(&unit.fqn, |facts| {
        named(&unit.root, facts)?;
        let Some(effects) = field(&unit.root, EFFECTS) else {
            return Ok(());
        };
        let mut n = 0;
        for effect in &child(effects, Kind::List)
            .ok_or("its effects are no list")?
            .facts
        {
            let effect = child(&effect.held, Kind::Object).ok_or("an effect is no object")?;
            let Some(records) = field(effect, RECORDS) else {
                continue;
            };
            for record in &child(records, Kind::List)
                .ok_or("its records are no list")?
                .facts
            {
                n += 1;
                let record = child(&record.held, Kind::Object).ok_or("a record is no object")?;
                let selector = field(record, SELECTOR).and_then(integer);
                let value = field(record, MAGNITUDE).and_then(real);
                if let (Some(selector), Some(value)) = (selector, value) {
                    facts.push((format!("stat.{n}.stat"), json!(selector)));
                    facts.push((format!("stat.{n}.value"), json!(value)));
                }
            }
        }
        Ok(())
    });
    Ok(out.done())
}

/// An ability object (abl.spvp.*): its `name` and `name_table`, and its base stats as the
/// oracle's `gsf_ability.rs` reads them from its payload: for the n-th, `stat.<n>.id` (its two-byte
/// id), `stat.<n>.value` (a real) and, where the oracle's dictionary labels it as verified for this
/// ability, `stat.<n>.label`. The fields it carries beside the retrievers are counted under
/// `abilities`.
///
/// # Errors
/// [`Error`] when the bytes are not a GOM object whose stream decodes.
pub fn ability(bytes: &[u8]) -> Result<Decoded, Error> {
    let unit = Unit::read(bytes)?;
    let (payload, start) = stream(bytes)?;
    let mut out = Out::new("abilities");
    out.counted(&unit.root, &[RETRIEVERS]);
    out.thing(&unit.fqn, |facts| {
        named(&unit.root, facts)?;
        let stats = scan::stats(payload.get(start.unwrap_or(0)..).unwrap_or_default());
        for (n, (id, value)) in stats.into_iter().enumerate() {
            let n = n + 1;
            facts.push((format!("stat.{n}.id"), json!(id)));
            facts.push((format!("stat.{n}.value"), json!(f64::from(value))));
            if let Some(label) = scan::label(id, &unit.fqn) {
                facts.push((format!("stat.{n}.label"), json!(label)));
            }
        }
        Ok(())
    });
    Ok(out.done())
}

/// The crew of the singleton scffCrewPrototype, or the crew packages of the singleton
/// scffCrewPackagesPrototype (R claim 7). A crew member's row gives `companion` (a GUID),
/// `experience_cost`, `position.<n>` (each position key its map holds), `passive.<n>` and
/// `active.<n>` (the GUIDs of its passive talents and active abilities); a row of the by-faction
/// map, keyed by scFFShipFaction hash, gives `member.<n>`, the key of each crew member it lists. A
/// crew package's row gives `default.<faction>.<position>`, the key of the crew member that is the
/// default for that faction (its hash as an unsigned decimal) and scffCrewPosition value. Every n
/// counts from 1.
///
/// # Errors
/// [`Error`] when the bytes are not a GOM object whose stream decodes, are neither singleton, or
/// hold no map of crew members or packages.
pub fn crew(bytes: &[u8]) -> Result<Decoded, Error> {
    let unit = Unit::read(bytes)?;
    match unit.fqn.as_str() {
        "scffCrewPrototype" => {
            let mut out = Out::new("crew members");
            let fields = [
                (COMPANION, "companion", Raw::Guid),
                (EXPERIENCE, "experience_cost", Raw::Number),
            ];
            for (thing, _, held) in unit.rows(CREW)? {
                let read = [COMPANION, EXPERIENCE, CREW_POSITIONS, PASSIVES, ACTIVES];
                out.object(&thing, held, &read, |member, facts| {
                    scalars(member, &fields, facts)?;
                    if let Some(positions) = field(member, CREW_POSITIONS) {
                        let map = child(positions, Kind::Map).ok_or("its positions are no map")?;
                        for (n, position) in map.facts.iter().enumerate() {
                            let key = key_int(position).ok_or("a position has no integer key")?;
                            facts.push((format!("position.{}", n + 1), json!(key)));
                        }
                    }
                    for (id, name) in [(PASSIVES, "passive"), (ACTIVES, "active")] {
                        let Some(list) = field(member, id) else {
                            continue;
                        };
                        let list = child(list, Kind::List).ok_or("an ability list is no list")?;
                        for (n, guid) in list.facts.iter().enumerate() {
                            let guid = integer(&guid.held).ok_or("an ability is no GUID")?;
                            facts.push((format!("{name}.{}", n + 1), raw_guid(guid)));
                        }
                    }
                    Ok(())
                });
            }
            for (thing, _, held) in unit.rows(BY_FACTION)? {
                out.thing(&thing, |facts| {
                    let list = child(held, Kind::List).ok_or("a faction's crew is no list")?;
                    for (n, key) in list.facts.iter().enumerate() {
                        let key = integer(&key.held).ok_or("a crew member's key is no integer")?;
                        facts.push((format!("member.{}", n + 1), json!(key)));
                    }
                    Ok(())
                });
            }
            out.top(
                &unit,
                &[
                    CREW,
                    BY_FACTION,
                    0x4000_0041_9335_4520,
                    0x4000_0041_9929_0346,
                    0x4000_0041_a05c_6d50,
                    0x4000_0041_a933_758c,
                ],
            );
            Ok(out.done())
        }
        "scffCrewPackagesPrototype" => {
            let mut out = Out::new("crew packages");
            for (thing, _, held) in unit.rows(CREW_PACKAGES)? {
                out.thing(&thing, |facts| {
                    let factions = child(held, Kind::Map).ok_or("a package is no map")?;
                    for faction in &factions.facts {
                        let hash = key_int(faction).ok_or("a faction has no integer key")?;
                        let map = child(&faction.held, Kind::Map).ok_or("a faction is no map")?;
                        for position in &map.facts {
                            let p = key_int(position).ok_or("a position has no integer key")?;
                            let key = integer(&position.held).ok_or("a default is no integer")?;
                            let name = format!("default.{}.{p}", hash.cast_unsigned());
                            facts.push((name, json!(key)));
                        }
                    }
                    Ok(())
                });
            }
            out.top(&unit, &[CREW_PACKAGES, 0x4000_0041_9332_5efd]);
            Ok(out.done())
        }
        other => Err(Error::Layout(format!("{other} is no crew singleton"))),
    }
}

/// A unit's FQN and the root of its field stream.
struct Unit {
    fqn: String,
    root: Node,
}

impl Unit {
    fn read(bytes: &[u8]) -> Result<Self, Error> {
        let (fqn, _) = text_at(bytes, 42, "name")?;
        let root = decode(bytes, "object")?;
        Ok(Self { fqn, root })
    }

    /// The rows of the singleton's map at `map`: each row's name, its key and what it holds.
    fn rows(&self, map: u64) -> Result<Vec<(String, i64, &Held)>, Error> {
        let fqn = &self.fqn;
        let rows = field(&self.root, map)
            .and_then(|held| child(held, Kind::Map))
            .ok_or_else(|| Error::Layout(format!("{fqn} holds no map at field {map:016x}")))?;
        rows.facts
            .iter()
            .map(|row| {
                let key = key_int(row).ok_or_else(|| {
                    Error::Layout(format!("a row of {fqn} {map:016x} has no integer key"))
                })?;
                let thing = format!("{fqn}#{map:016x}#{}", key.cast_unsigned());
                Ok((thing, key, &row.held))
            })
            .collect()
    }
}

/// A decoder's facts, failed things and counts of undecoded fields, under one kind.
struct Out {
    kind: &'static str,
    decoded: Decoded,
    carried: BTreeMap<u64, usize>,
}

impl Out {
    fn new(kind: &'static str) -> Self {
        Self {
            kind,
            decoded: Decoded::default(),
            carried: BTreeMap::new(),
        }
    }

    /// The facts `read` gives `thing`, or, when it fails, no fact and `thing` named among the
    /// failed with why.
    fn thing(
        &mut self,
        thing: &str,
        read: impl FnOnce(&mut Vec<(String, Value)>) -> Result<(), String>,
    ) {
        let mut facts = Vec::new();
        match read(&mut facts) {
            Ok(()) => self
                .decoded
                .facts
                .extend(facts.into_iter().map(|(name, value)| Fact {
                    thing: thing.to_owned(),
                    name,
                    value,
                })),
            Err(why) => self.decoded.failed.push((thing.to_owned(), why)),
        }
    }

    /// As [`Out::thing`], for a row that must be an object; counts each field it carries that is
    /// not among `fields`.
    fn object(
        &mut self,
        thing: &str,
        held: &Held,
        fields: &[u64],
        read: impl FnOnce(&Node, &mut Vec<(String, Value)>) -> Result<(), String>,
    ) {
        if let Some(object) = child(held, Kind::Object) {
            self.counted(object, fields);
        }
        self.thing(thing, |facts| {
            let object = child(held, Kind::Object).ok_or("the row is no object")?;
            read(object, facts)
        });
    }

    /// Counts each field `object` carries that is not among `read`.
    fn counted(&mut self, object: &Node, read: &[u64]) {
        for field in object.facts.iter().filter_map(|f| f.field) {
            if !read.contains(&field) {
                *self.carried.entry(field).or_default() += 1;
            }
        }
    }

    /// Counts each field of a singleton's root that is not among `read`, and counts the fields of
    /// its map rows that are objects beside those the rows' facts give.
    fn top(&mut self, unit: &Unit, read: &[u64]) {
        let mut top = Self::new("");
        top.counted(&unit.root, read);
        self.decoded
            .undecoded
            .extend(top.carried.into_iter().map(|(field, objects)| Undecoded {
                kind: unit.fqn.clone(),
                field,
                objects,
            }));
    }

    fn done(mut self) -> Decoded {
        let kind = self.kind;
        self.decoded
            .undecoded
            .extend(self.carried.into_iter().map(|(field, objects)| Undecoded {
                kind: kind.to_owned(),
                field,
                objects,
            }));
        self.decoded
    }
}

/// The facts of `object`'s `fields`, named and given as each says, for the fields it carries.
fn scalars(
    object: &Node,
    fields: &[(u64, &str, Raw)],
    facts: &mut Vec<(String, Value)>,
) -> Result<(), String> {
    for &(id, name, raw) in fields {
        let Some(held) = field(object, id) else {
            continue;
        };
        let int = integer(held).ok_or_else(|| format!("field {id:016x} holds no integer"))?;
        facts.push((
            name.to_owned(),
            match raw {
                Raw::Number => json!(int),
                Raw::Guid => raw_guid(int),
            },
        ));
    }
    Ok(())
}

/// The `name` and `name_table` of `object`'s NAME retriever, if it has one.
fn named(object: &Node, facts: &mut Vec<(String, Value)>) -> Result<(), String> {
    let Some(map) = field(object, RETRIEVERS) else {
        return Ok(());
    };
    let map = child(map, Kind::Map).ok_or("its retrievers are no map")?;
    let Some(name) = map
        .facts
        .iter()
        .find(|f| key_int(f) == Some(NAME.cast_signed()))
    else {
        return Ok(());
    };
    let retriever = child(&name.held, Kind::Object).ok_or("its name is no object")?;
    if let Some(id) = field(retriever, STRING_ID).and_then(integer) {
        facts.push(("name".to_owned(), json!(id)));
    }
    if let Some(Held::Value(table)) = field(retriever, STRING_TABLE)
        && let Some(table) = &table.text
    {
        facts.push(("name_table".to_owned(), json!(table)));
    }
    Ok(())
}

/// Each component of a ship's slot map (conSlot value, then a list of components), with its slot
/// and its rank in the slot's list, counting from 1, in the map's order.
fn slotted(held: &Held) -> Result<Vec<(i64, usize, i64)>, String> {
    let slots = child(held, Kind::Map).ok_or("the row is no map of slots")?;
    let mut out = Vec::new();
    for slot in &slots.facts {
        let value = key_int(slot).ok_or("a slot has no integer key")?;
        let list = child(&slot.held, Kind::List).ok_or("a slot is no list")?;
        for (rank, component) in list.facts.iter().enumerate() {
            let guid = integer(&component.held).ok_or("a component is no GUID")?;
            out.push((value, rank + 1, guid));
        }
    }
    Ok(out)
}

/// What `node` holds at `field`.
fn field(node: &Node, field: u64) -> Option<&Held> {
    node.facts
        .iter()
        .find(|f| f.field == Some(field))
        .map(|f| &f.held)
}

/// The container `held` is, if it is one of `kind`.
fn child(held: &Held, kind: Kind) -> Option<&Node> {
    match held {
        Held::Child(node) if node.kind == kind => Some(node),
        _ => None,
    }
}

/// A map entry's integer key.
fn key_int(fact: &crate::decode::Fact) -> Option<i64> {
    fact.key.as_ref().and_then(|k| k.int)
}

/// The integer `held` holds, if it holds one.
fn integer(held: &Held) -> Option<i64> {
    match held {
        Held::Value(scalar) => scalar.int,
        Held::Child(_) => None,
    }
}

/// The real `held` holds, if it holds one.
fn real(held: &Held) -> Option<f64> {
    match held {
        Held::Value(scalar) => scalar.real,
        Held::Child(_) => None,
    }
}

/// A GUID as 16 upper-case hexadecimal digits.
fn raw_guid(int: i64) -> Value {
    json!(format!("{:016X}", int.cast_unsigned()))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    /// Units as cut from the live 8.0 build 27318942.
    const SHIPS_80: &[u8] = include_bytes!("../tests/fixtures/gsf/scFFShipsDataPrototype.obj");
    const COSTS_80: &[u8] = include_bytes!("../tests/fixtures/gsf/scFFShipCostPrototype.obj");
    const LOADOUTS_80: &[u8] =
        include_bytes!("../tests/fixtures/gsf/scFFShipDefaultLoadoutsPrototype.obj");
    const MASTER_80: &[u8] = include_bytes!("../tests/fixtures/gsf/MasterComponentMap.obj");
    const PACKAGES_80: &[u8] =
        include_bytes!("../tests/fixtures/gsf/scFFComponentUpgradePackagesPrototype.obj");
    const UNLOCKS_80: &[u8] =
        include_bytes!("../tests/fixtures/gsf/scFFComponentsCostPrototype.obj");
    const UPGRADES_80: &[u8] =
        include_bytes!("../tests/fixtures/gsf/scFFComponentUpgradesCostPrototype.obj");
    const CREW_80: &[u8] = include_bytes!("../tests/fixtures/gsf/scffCrewPrototype.obj");
    const CREW_PACKAGES_80: &[u8] =
        include_bytes!("../tests/fixtures/gsf/scffCrewPackagesPrototype.obj");
    const RAPID_FIRE: &[u8] = include_bytes!(
        "../tests/fixtures/gsf/pweap_imp_striker_rapid_fire_scs.imp_striker.fighter_a.obj"
    );
    const STRIKER: &[u8] = include_bytes!("../tests/fixtures/gsf/pkg.spvp.striker.obj");
    const TIER_4B: &[u8] =
        include_bytes!("../tests/fixtures/gsf/tal.spvp.laser.rapid_fire_laser.tier_4b.obj");
    const KOIOGRAN: &[u8] = include_bytes!("../tests/fixtures/gsf/abl.spvp.engine.koiogran.obj");

    /// The F-T6 Rycer's ship hash.
    const RYCER: u64 = 7_092_766_420_252_289_408;

    fn named<'d>(decoded: &'d Decoded, thing: &str, name: &str) -> Option<&'d Value> {
        decoded
            .facts
            .iter()
            .find(|f| f.thing == thing && f.name == name)
            .map(|f| &f.value)
    }

    fn things(decoded: &Decoded) -> usize {
        let mut things: Vec<&str> = decoded.facts.iter().map(|f| f.thing.as_str()).collect();
        things.sort_unstable();
        things.dedup();
        things.len()
    }

    #[test]
    fn name_is_fnv1a64_of_name() {
        assert_eq!(NAME, 15_685_385_242_400_905_286);
    }

    #[test]
    fn the_rycer_row_of_the_ships() {
        let decoded = ships(SHIPS_80).unwrap();
        assert!(decoded.failed.is_empty(), "{:?}", decoded.failed);
        assert_eq!(things(&decoded), 40);
        let rycer = format!("scFFShipsDataPrototype#4000004cd38cb78a#{RYCER}");
        let fact = |name| named(&decoded, &rycer, name).cloned();
        assert_eq!(fact("name"), Some(json!(3_282_759_468_450_055_i64)));
        assert_eq!(fact("permission_bit"), Some(json!(1683)));
        assert_eq!(fact("stats_save_index"), Some(json!(7)));
        assert_eq!(fact("stat_package"), Some(json!("E000663525018469")));
        assert_eq!(
            fact("crew_package"),
            Some(json!(2_475_229_072_990_610_453_i64))
        );
        // The fields beside those are counted, on all 40 ships.
        assert!(
            decoded
                .undecoded
                .iter()
                .any(|u| u.kind == "ships" && u.objects == 40)
        );
    }

    #[test]
    fn ship_prices_give_fleet_requisition_or_the_cartel_market() {
        let decoded = ship_costs(COSTS_80).unwrap();
        assert_eq!(things(&decoded), 40);
        let fleet = decoded
            .facts
            .iter()
            .filter(|f| f.name == "fleet_requisition")
            .count();
        let mtx = decoded
            .facts
            .iter()
            .filter(|f| f.name == "cartel_market")
            .count();
        assert_eq!((fleet, mtx), (30, 10));
    }

    #[test]
    fn the_rycer_default_loadout_and_slot_map() {
        let decoded = loadouts(LOADOUTS_80).unwrap();
        let row = format!("scFFShipDefaultLoadoutsPrototype#4000004d391462d0#{RYCER}");
        assert_eq!(
            named(&decoded, &row, "default.68.2"),
            Some(&json!("E0003771EC27324A"))
        );
        assert_eq!(named(&decoded, &row, "position.68.2"), Some(&json!(2)));
        assert_eq!(named(&decoded, &row, "position.79.1"), Some(&json!(1002)));
        let decoded = loadouts(MASTER_80).unwrap();
        let row = format!("MasterComponentMap#40000041a3134ff0#{RYCER}");
        let primaries = decoded
            .facts
            .iter()
            .filter(|f| f.thing == row && f.name.starts_with("slot.68."))
            .count();
        assert_eq!(primaries, 4);
        assert!(loadouts(STRIKER).is_err());
    }

    #[test]
    fn the_rapid_fire_laser_cannon() {
        let decoded = component(RAPID_FIRE).unwrap();
        let fqn = "pweap_imp_striker_rapid_fire_scs.imp_striker.fighter_a";
        let fact = |name| named(&decoded, fqn, name).cloned();
        assert_eq!(fact("ship"), Some(json!(RYCER)));
        assert_eq!(fact("type"), Some(json!(2)));
        assert_eq!(fact("slot.1"), Some(json!(68)));
        assert_eq!(fact("highest_tier"), Some(json!(5)));
        assert_eq!(fact("component_id"), Some(json!("E000D662B88F9861")));
        assert_eq!(
            fact("upgrade_package"),
            Some(json!(-860_593_600_238_224_625_i64))
        );
    }

    #[test]
    fn a_tier_map_gives_every_choice_and_nulls_what_it_does_not_name() {
        let decoded = upgrade_packages(PACKAGES_80).unwrap();
        assert!(decoded.failed.is_empty(), "{:?}", decoded.failed);
        assert_eq!(things(&decoded), 81);
        // Koiogran Turn's package: tier 0 its ability, tier 3 two talents.
        let row = "scFFComponentUpgradePackagesPrototype#400000416c37e315#10171177265804864663";
        assert_eq!(
            named(&decoded, row, "tier.0.1.ability"),
            Some(&json!("E000ED3048F84281"))
        );
        assert_eq!(named(&decoded, row, "tier.0.1.talent"), Some(&Value::Null));
        assert!(named(&decoded, row, "tier.3.2.talent").is_some_and(Value::is_string));
        assert!(
            decoded
                .undecoded
                .iter()
                .any(|u| u.kind == "upgrade choices" && u.field == 0x4000_0041_6c37_e318)
        );
    }

    #[test]
    fn component_prices_give_ship_requisition() {
        let unlocks = component_costs(UNLOCKS_80).unwrap();
        let id = 0xE000_D662_B88F_9861_u64;
        let row = format!("scFFComponentsCostPrototype#40000041953b9c77#{id}");
        assert_eq!(
            named(&unlocks, &row, "ship_requisition"),
            Some(&json!(1000))
        );
        let upgrades = component_costs(UPGRADES_80).unwrap();
        let row = format!("scFFComponentUpgradesCostPrototype#40000041983fb4e0#{id}");
        let costs: Vec<&Value> = (1..=5)
            .filter_map(|t| named(&upgrades, &row, &format!("tier.{t}.ship_requisition")))
            .collect();
        assert_eq!(
            costs,
            [
                &json!(500),
                &json!(1250),
                &json!(2500),
                &json!(5000),
                &json!(7500)
            ]
        );
    }

    #[test]
    fn the_striker_package_gives_its_chassis_stats() {
        let decoded = stat_package(STRIKER).unwrap();
        let stats = decoded
            .facts
            .iter()
            .filter(|f| f.name.starts_with("stat."))
            .count();
        assert_eq!(stats, 44);
        assert_eq!(
            named(&decoded, "pkg.spvp.striker", "stat.8"),
            Some(&json!(1525.0))
        );
    }

    #[test]
    fn a_talent_gives_its_name_and_stat_records() {
        let decoded = talent(TIER_4B).unwrap();
        let fqn = "tal.spvp.laser.rapid_fire_laser.tier_4b";
        assert_eq!(
            named(&decoded, fqn, "name"),
            Some(&json!(3_294_798_261_780_480_i64))
        );
        assert_eq!(named(&decoded, fqn, "name_table"), Some(&json!("str.tal")));
        assert_eq!(named(&decoded, fqn, "stat.1.stat"), Some(&json!(351)));
        assert_eq!(named(&decoded, fqn, "stat.2.stat"), Some(&json!(335)));
        let value = named(&decoded, fqn, "stat.2.value").and_then(Value::as_f64);
        assert_eq!(value, Some(f64::from(0.05_f32)));
    }

    #[test]
    fn koiogran_turn_gives_its_cooldown_and_its_unlabelled_stat() {
        let decoded = ability(KOIOGRAN).unwrap();
        let fqn = "abl.spvp.engine.koiogran";
        let stats: Vec<(Value, Value, Option<Value>)> = (1..)
            .map_while(|n| {
                let id = named(&decoded, fqn, &format!("stat.{n}.id"))?.clone();
                let value = named(&decoded, fqn, &format!("stat.{n}.value"))?.clone();
                let label = named(&decoded, fqn, &format!("stat.{n}.label")).cloned();
                Some((id, value, label))
            })
            .collect();
        assert!(stats.contains(&(json!(0x0402), json!(20.0), Some(json!("cooldown_seconds")))));
        assert!(stats.contains(&(json!(0x0403), json!(1.0), None)));
        assert_eq!(
            named(&decoded, fqn, "name"),
            Some(&json!(3_295_309_362_888_704_i64))
        );
    }

    #[test]
    fn the_crew_and_their_packages() {
        let decoded = crew(CREW_80).unwrap();
        assert!(decoded.failed.is_empty(), "{:?}", decoded.failed);
        let ashy = "scffCrewPrototype#4000004193325efa#2794945964843051730";
        let fact = |name| named(&decoded, ashy, name).cloned();
        assert_eq!(fact("experience_cost"), Some(json!(600)));
        assert_eq!(fact("position.1"), Some(json!(1)));
        assert_eq!(fact("position.2"), Some(json!(5)));
        assert!(fact("passive.2").is_some() && fact("active.1").is_some());
        let rep = "scffCrewPrototype#4000004199290345#1086966210362573345";
        let members = decoded.facts.iter().filter(|f| f.thing == rep).count();
        assert_eq!(members, 27);
        let packages = crew(CREW_PACKAGES_80).unwrap();
        assert_eq!(things(&packages), 5);
        let row = "scffCrewPackagesPrototype#4000004d3f98ef2a#2135799837273765091";
        assert_eq!(
            named(&packages, row, "default.1086966210362573345.1"),
            Some(&json!(2_794_945_964_843_051_730_i64))
        );
    }
}
