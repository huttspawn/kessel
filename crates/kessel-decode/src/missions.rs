//! The missions domain (FR-KESSEL-072): a quest object's facts, the reward map of the singleton
//! qstRewardsInfoPrototype, and the quests a conversation grants, ends, progresses or changes, as
//! named facts with raw values.
//!
//! Ported from the oracle branch: the faction and planet a quest's FQN gives (kessel/src/quest.rs,
//! its `detect_faction` and `extract_planet` as written), and its branches, steps and tasks, each
//! numbered by its place in its list, with each task's text slot, map notes and hook
//! (kessel/src/db/quest.rs, `quest_tasks_from_fields`). The kind is claim 46's, by the design's
//! rule for #465. The rest is read as the quest research proved it: the name (claim 10's slot 88
//! of the quest's string id), icon (claim 23), minimum level, difficulty and Command XP (claims 20
//! and 34), each task's count (claim 71), its hook's name (claim 15: the signed FNV-1a 64 of the
//! upper-cased name) and the name of the hook-list entry it refers to (claim 16), the requirement
//! expression and condition (claims 17 to 19 and 27), the bonus missions (claim 41), live 8.0's
//! reward map (toy 01a28d77-27f7; claims 32 and 39, the condition at 1a7c1f02), and a
//! conversation's quest roles (claim 60). Fields are matched by their low 32 bits, as the oracle
//! decoder matches them.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Value, json};

use crate::decode::{Held, Kind, Node, decode, integer};
use crate::{Decoded, Error, Fact, Undecoded, guid, text_at};

/// A quest's fields, by their low 32 bits.
const STRING_ID: u32 = 0x2c1f_e412;
const ICON: u32 = 0xe459_61b0;
const MIN_LEVEL: u32 = 0x2b8c_1cef;
const DIFFICULTY: u32 = 0xb0e9_baf2;
const COMMAND_XP: u32 = 0xc802_3d79;
const BRANCHES: u32 = 0x05a2_a6d3;
const STEPS: u32 = 0x05a2_a6d1;
const TASKS: u32 = 0x05a2_a6d0;
const TASK_TEXT: u32 = 0x2b8c_1db4;
const TASK_MAP_NOTES: u32 = 0xbce1_f1c6;
const TASK_HOOK_REF: u32 = 0xd449_4960;
const TASK_HOOK_ID: u32 = 0x6428_7098;
const TASK_COUNT: u32 = 0x0862_14f0;
const TASK_BONUS: u32 = 0xdc01_e9d4;
const BONUS_QUEST: u32 = 0x7860_fc07;
const HOOK_LIST: u32 = 0xad64_0052;
const HOOK_KEY: u32 = 0xb21e_56a4;
const HOOK_NAME: u32 = 0x2ade_c3c7;
const REQ_EXPRESSION: u32 = 0xbc12_6755;
const REQ_CONDITION: u32 = 0x3b32_6b48;

/// The quest fields a fact gives.
const DECODED: [u32; 9] = [
    STRING_ID,
    ICON,
    MIN_LEVEL,
    DIFFICULTY,
    COMMAND_XP,
    BRANCHES,
    HOOK_LIST,
    REQ_EXPRESSION,
    REQ_CONDITION,
];

/// The slot of a quest's string id that holds its title (claim 10).
const TITLE: i64 = 88;

/// qstRewardsInfoPrototype's live 8.0 reward map (quest, branch, list of set keys) and its sets.
const REWARD_MAP: u32 = 0x43ff_41e0;
const REWARD_SETS: u32 = 0x4990_53b2;
/// A reward row's fields (claims 32 and 39).
const ROW_ITEM: u32 = 0xd9f3_5ee6;
const ROW_QUANTITY: u32 = 0x0795_8075;
const ROW_ALWAYS: u32 = 0xd9f3_5ee5;
const ROW_LEVEL_MIN: u32 = 0xb300_6cb8;
const ROW_LEVEL_MAX: u32 = 0xb300_6cb9;
const ROW_CLASSES: u32 = 0xd9f3_5ee9;
const ROW_CONDITION: u32 = 0x1a7c_1f02;
const ROW_DIFFICULTY: u32 = 0xc788_0469;
const ROW_DECODED: [u32; 8] = [
    ROW_ITEM,
    ROW_QUANTITY,
    ROW_ALWAYS,
    ROW_LEVEL_MIN,
    ROW_LEVEL_MAX,
    ROW_CLASSES,
    ROW_CONDITION,
    ROW_DIFFICULTY,
];

/// A conversation's fields that name a quest, with the role each gives it (claim 60):
/// cnvNodeQuestGrants, Ends and Progress, and cnvActionQuest.
const ROLES: [(u32, &str); 4] = [
    (0xc458_52d0, "grants"),
    (0xc458_52d1, "ends"),
    (0xc458_52d2, "progresses"),
    (0xb21f_4106, "changes"),
];

/// The kinds the load's record counts fields under.
const MISSIONS: &str = "missions";
const REWARD_ROWS: &str = "mission reward rows";

/// The operators of a requirement expression (RESEARCH 01a1c2f6 claim 8).
const OPERATORS: [(i64, &str); 3] = [(8, "AND"), (9, "OR"), (10, "NOT")];

/// The facts of the quest object `bytes`, as `decode_stream` takes them, under its FQN: `kind`
/// from the FQN, and `faction` and `planet` where the FQN names them; `name`, the string id of its
/// title;
/// `icon`, `min_level`, `difficulty` (the stored value) and `command_xp` where its bytes carry
/// them; and always `branches`, `requirements` and `bonus_missions`. A string id or an integer is
/// a JSON number, a GUID 16 upper-case hexadecimal digits. Every field the quest carries that no
/// fact gives is counted under `missions`, and a quest whose fields do not read as those facts
/// gives no fact and is named, with why, among the failed.
///
/// # Errors
/// [`Error`] when the bytes are not a GOM object whose field stream decodes.
pub fn missions(bytes: &[u8]) -> Result<Decoded, Error> {
    let (fqn, _) = text_at(bytes, 42, "name")?;
    let root = decode(bytes, "object")?;
    let mut decoded = Decoded::default();
    let carried: BTreeSet<u64> = root
        .facts
        .iter()
        .filter_map(|f| f.field)
        .filter(|&f| !DECODED.contains(&low(f)))
        .collect();
    decoded.undecoded = carried
        .into_iter()
        .map(|field| Undecoded {
            kind: MISSIONS.to_owned(),
            field,
            objects: 1,
        })
        .collect();
    match quest(&fqn, &root) {
        Ok(facts) => decoded.facts = facts,
        Err(why) => decoded.failed.push((fqn, why)),
    }
    Ok(decoded)
}

/// The facts of the quest `fqn` whose tree is `root`.
fn quest(fqn: &str, root: &Node) -> Result<Vec<Fact>, String> {
    let mut facts = Vec::new();
    let mut fact = |name: &str, value: Value| {
        facts.push(Fact {
            thing: fqn.to_owned(),
            name: name.to_owned(),
            value,
        });
    };
    fact("kind", json!(kind(fqn)));
    if let Some(faction) = faction(fqn) {
        fact("faction", json!(faction));
    }
    if let Some(planet) = planet(fqn) {
        fact("planet", json!(planet));
    }
    let string_id = int_at(root, STRING_ID)?.map(high);
    if let Some(id) = string_id {
        fact("name", json!((id << 32) | TITLE));
    }
    if let Some(icon) = field(root, ICON) {
        let icon = text(icon).ok_or_else(|| format!("field {ICON:08x} holds no text"))?;
        fact("icon", json!(icon));
    }
    for (name, id) in [
        ("min_level", MIN_LEVEL),
        ("difficulty", DIFFICULTY),
        ("command_xp", COMMAND_XP),
    ] {
        if let Some(int) = int_at(root, id)? {
            fact(name, json!(int));
        }
    }
    let (branches, bonus) = branches(root, string_id)?;
    fact("branches", branches);
    fact("requirements", requirements(root)?);
    fact("bonus_missions", json!(bonus));
    Ok(facts)
}

/// A quest's branches, steps and tasks, each numbered by its place in its list from 0, as the
/// oracle's `quest_tasks_from_fields` numbers them, and the bonus missions its tasks list, each
/// once, in the order listed.
fn branches(root: &Node, string_id: Option<i64>) -> Result<(Value, Vec<Value>), String> {
    let hooks: Vec<(i64, Option<String>)> = list(root, HOOK_LIST)?
        .into_iter()
        .filter_map(|hook| {
            let node = child(hook)?;
            let key = field(node, HOOK_KEY).and_then(integer)?;
            Some((key, field(node, HOOK_NAME).and_then(text)))
        })
        .collect();
    let mut bonus: Vec<Value> = Vec::new();
    let mut out = Vec::new();
    for (b, branch) in list(root, BRANCHES)?.into_iter().enumerate() {
        let branch = child(branch).ok_or("a branch is not an object")?;
        let mut steps = Vec::new();
        for (s, step) in list(branch, STEPS)?.into_iter().enumerate() {
            let step = child(step).ok_or("a step is not an object")?;
            let mut tasks = Vec::new();
            for (t, task) in list(step, TASKS)?.into_iter().enumerate() {
                let task = child(task).ok_or("a task is not an object")?;
                tasks.push(self::task(t, task, string_id, &hooks)?);
                for entry in list(task, TASK_BONUS)? {
                    let quest = child(entry)
                        .and_then(|e| field(e, BONUS_QUEST))
                        .and_then(integer)
                        .ok_or("a bonus entry names no quest")?;
                    let quest = guid(quest);
                    if !bonus.contains(&quest) {
                        bonus.push(quest);
                    }
                }
            }
            steps.push(json!({ "step": s, "tasks": tasks }));
        }
        out.push(json!({ "branch": b, "steps": steps }));
    }
    Ok((Value::Array(out), bonus))
}

/// The task at place `t` of its step: its text id when it is a slot of the quest's own string id
/// `string_id` (the oracle drops any other), its count, its hooks and its map notes.
fn task(
    t: usize,
    task: &Node,
    string_id: Option<i64>,
    hooks: &[(i64, Option<String>)],
) -> Result<Value, String> {
    let text_id = int_at(task, TASK_TEXT)?.filter(|&id| string_id == Some(high(id)));
    let mut task_hooks = Vec::new();
    if let Some(id) = int_at(task, TASK_HOOK_ID)? {
        task_hooks.push(json!({ "id": id, "name": hook_name(id) }));
    }
    if let Some(reference) = int_at(task, TASK_HOOK_REF)?
        && let Some((key, name)) = hooks.iter().find(|(key, _)| *key == reference)
    {
        task_hooks.push(json!({ "id": key, "name": name }));
    }
    let notes: Vec<String> = list(task, TASK_MAP_NOTES)?
        .into_iter()
        .filter_map(text)
        .collect();
    Ok(json!({
        "task": t,
        "text": text_id,
        "count": int_at(task, TASK_COUNT)?,
        "hooks": task_hooks,
        "map_notes": notes,
    }))
}

/// A quest's requirements: its postfix expression, each token an operator, a mission and the
/// state it needs (a slot below 16), or a mission's variable at its slot (16 and above), the
/// mission named by the GUID whose low 48 bits are the token's prefix (claim 17); and the
/// conditions it requires.
fn requirements(root: &Node) -> Result<Value, String> {
    let mut expression = Vec::new();
    for token in list(root, REQ_EXPRESSION)? {
        let token = integer(token).ok_or("a requirement token is no integer")?;
        expression.push(self::token(token)?);
    }
    let conditions: Vec<Value> = int_at(root, REQ_CONDITION)?.map(guid).into_iter().collect();
    Ok(json!({ "expression": expression, "conditions": conditions }))
}

/// A requirement token as its expression gives it.
fn token(token: i64) -> Result<Value, String> {
    if (0..4096).contains(&token) {
        return OPERATORS
            .iter()
            .find(|(op, _)| *op == token)
            .map(|(_, name)| json!(name))
            .ok_or_else(|| format!("requirement token {token} is no operator"));
    }
    let bits = token.cast_unsigned();
    let slot = bits & 0xFFFF;
    let mission = guid((0xE000_u64 << 48 | bits >> 16).cast_signed());
    Ok(if slot < 16 {
        json!({ "mission": mission, "state": slot })
    } else {
        json!({ "variable": { "mission": mission, "slot": slot } })
    })
}

/// The `rewards` facts of the singleton qstRewardsInfoPrototype, whose unit's bytes are `bytes`,
/// each about the quest its reward map keys, by that quest's GUID: per branch, in the order
/// listed, each set the branch lists, in order, with each of the set's rows: its item (a GUID),
/// quantity, whether it is always granted, level band, classes (GUIDs), condition (a GUID) and
/// the difficulty it requires, each null where the row does not carry it, and `name` null for
/// the item's name. Every row field no fact gives is counted under `mission reward rows`, and a
/// quest whose branch lists a set the map does not hold is named among the failed.
///
/// # Errors
/// [`Error`] when the bytes are not a GOM object whose field stream decodes, or its stream holds
/// no reward map or no map of sets.
pub fn mission_rewards(bytes: &[u8]) -> Result<Decoded, Error> {
    let (fqn, _) = text_at(bytes, 42, "name")?;
    let root = decode(bytes, "object")?;
    let map = |id: u32| {
        field(&root, id)
            .and_then(child)
            .filter(|n| n.kind == Kind::Map)
            .ok_or_else(|| Error::Layout(format!("{fqn} holds no map at field {id:08x}")))
    };
    let (quests, sets) = (map(REWARD_MAP)?, map(REWARD_SETS)?);
    let mut decoded = Decoded::default();
    let mut rows_of: BTreeMap<i64, Vec<Value>> = BTreeMap::new();
    let mut carried: BTreeMap<u64, usize> = BTreeMap::new();
    for set in &sets.facts {
        let key = set.key.as_ref().and_then(|k| k.int);
        let rows = match (&set.held, key) {
            (Held::Child(list), Some(key)) if list.kind == Kind::List => (key, list),
            _ => return Err(Error::Layout(format!("{fqn}: a reward set does not read"))),
        };
        let mut out = Vec::new();
        for row in &rows.1.facts {
            let row = child(&row.held)
                .ok_or_else(|| Error::Layout(format!("{fqn}: a reward row is no object")))?;
            for f in row.facts.iter().filter_map(|f| f.field) {
                if !ROW_DECODED.contains(&low(f)) {
                    *carried.entry(f).or_default() += 1;
                }
            }
            out.push(reward_row(row));
        }
        rows_of.insert(rows.0, out);
    }
    decoded.undecoded = carried
        .into_iter()
        .map(|(field, objects)| Undecoded {
            kind: REWARD_ROWS.to_owned(),
            field,
            objects,
        })
        .collect();
    for quest in &quests.facts {
        let Some(id) = quest.key.as_ref().and_then(|k| k.int) else {
            return Err(Error::Layout(format!("{fqn}: a reward map key is no GUID")));
        };
        let thing = guid(id).as_str().unwrap_or_default().to_owned();
        match branches_of(&quest.held, &rows_of) {
            Ok(value) => decoded.facts.push(Fact {
                thing,
                name: "rewards".to_owned(),
                value,
            }),
            Err(why) => decoded.failed.push((thing, why)),
        }
    }
    Ok(decoded)
}

/// A quest's reward branches: each branch key, in the order the map lists them, with each set
/// its list names, in order, and the set's rows.
fn branches_of(held: &Held, rows_of: &BTreeMap<i64, Vec<Value>>) -> Result<Value, String> {
    let branches = child(held)
        .filter(|n| n.kind == Kind::Map)
        .ok_or("its rewards are no map of branches")?;
    let mut out = Vec::new();
    for branch in &branches.facts {
        let key = branch
            .key
            .as_ref()
            .and_then(|k| k.int)
            .ok_or("a branch key is no integer")?;
        let list = child(&branch.held)
            .filter(|n| n.kind == Kind::List)
            .ok_or("a branch lists no sets")?;
        let mut sets = Vec::new();
        for set in &list.facts {
            let set = integer(&set.held).ok_or("a set key is no integer")?;
            let rows = rows_of
                .get(&set)
                .ok_or_else(|| format!("set {set} is not in qstRewardsSetMap"))?;
            sets.push(json!({ "set": set, "rows": rows }));
        }
        out.push(json!({ "branch": key, "sets": sets }));
    }
    Ok(Value::Array(out))
}

/// A reward row's fields, raw.
fn reward_row(row: &Node) -> Value {
    let int = |id| field(row, id).and_then(integer);
    let classes: Vec<Value> = field(row, ROW_CLASSES)
        .and_then(child)
        .map(|map| {
            map.facts
                .iter()
                .filter_map(|f| f.key.as_ref().and_then(|k| k.int))
                .map(guid)
                .collect()
        })
        .unwrap_or_default();
    let condition = field(row, ROW_CONDITION)
        .and_then(child)
        .and_then(|list| list.facts.first())
        .and_then(|f| integer(&f.held))
        .map(guid);
    json!({
        "item": int(ROW_ITEM).map(guid),
        "name": null,
        "quantity": int(ROW_QUANTITY),
        "always": int(ROW_ALWAYS).is_some_and(|v| v != 0),
        "level_min": int(ROW_LEVEL_MIN),
        "level_max": int(ROW_LEVEL_MAX),
        "classes": classes,
        "condition": condition,
        "difficulty": int(ROW_DIFFICULTY),
    })
}

/// The facts of the conversation `bytes`, a PROT node unit as `decode_stream` takes it: for each
/// quest its nodes grant, end or progress (cnvNodeQuestGrants, Ends, Progress) or whose state an
/// action changes (cnvActionQuest), a fact about that quest, by its GUID, named by the role,
/// `grants`, `ends`, `progresses` or `changes`, whose value is the conversation's FQN, in the order
/// read; a quest and role the conversation names more than once gives a fact each time.
///
/// # Errors
/// [`Error`] when the bytes are not a conversation whose content decodes.
pub fn mission_conversations(bytes: &[u8]) -> Result<Decoded, Error> {
    let (fqn, _) = text_at(bytes, 0x14, "name")?;
    let root = decode(bytes, "node")?;
    let mut found: Vec<(i64, &str)> = Vec::new();
    roles(&root, None, &mut found);
    let facts = found
        .into_iter()
        .map(|(quest, role)| Fact {
            thing: guid(quest).as_str().unwrap_or_default().to_owned(),
            name: role.to_owned(),
            value: json!(fqn),
        })
        .collect();
    Ok(Decoded {
        facts,
        ..Decoded::default()
    })
}

/// Every GUID under `node` that a role's field holds, its key or its value, with the role.
fn roles<'r>(node: &Node, role: Option<&'r str>, found: &mut Vec<(i64, &'r str)>) {
    for fact in &node.facts {
        let role = fact
            .field
            .and_then(|f| ROLES.iter().find(|(id, _)| *id == low(f)))
            .map(|(_, name)| *name)
            .or(role);
        let Some(role) = role else {
            if let Held::Child(child) = &fact.held {
                roles(child, None, found);
            }
            continue;
        };
        for int in [fact.key.as_ref().and_then(|k| k.int), integer(&fact.held)]
            .into_iter()
            .flatten()
        {
            if int.cast_unsigned() >> 48 == 0xE000 {
                found.push((int, role));
            }
        }
        if let Held::Child(child) = &fact.held {
            roles(child, Some(role), found);
        }
    }
}

/// A mission's kind from its FQN alone, one of claim 46's, by the design's rule for #465
/// (2026-12-21): the FQN's segments after `qst.` are tested in this order, the first match giving
/// the kind: a segment containing `weekly`; segments starting `location.pvp.starfighter` (gsf); a
/// segment `class`; a first segment `flashpoint` or a segment `flashpoint` or `flashpoints`; the
/// same for `operation`; a segment containing `heroic`; a segment `bonus`; a first segment
/// `daily_area` or a segment containing `daily`; a first segment `event` or `dynamic_events`; a
/// segment `world` or `world_arc` (planet); and `unknown` for every other.
fn kind(fqn: &str) -> &'static str {
    let segments: Vec<&str> = fqn.strip_prefix("qst.").unwrap_or(fqn).split('.').collect();
    let first = segments.first().copied().unwrap_or_default();
    let any = |test: &dyn Fn(&str) -> bool| segments.iter().any(|s| test(s));
    if any(&|s| s.contains("weekly")) {
        "weekly"
    } else if segments.starts_with(&["location", "pvp", "starfighter"]) {
        "gsf"
    } else if any(&|s| s == "class") {
        "class"
    } else if first == "flashpoint" || any(&|s| s == "flashpoint" || s == "flashpoints") {
        "flashpoint"
    } else if first == "operation" || any(&|s| s == "operation" || s == "operations") {
        "operation"
    } else if any(&|s| s.contains("heroic")) {
        "heroic"
    } else if any(&|s| s == "bonus") {
        "bonus"
    } else if first == "daily_area" || any(&|s| s.contains("daily")) {
        "daily"
    } else if first == "event" || first == "dynamic_events" {
        "event"
    } else if any(&|s| s == "world" || s == "world_arc") {
        "planet"
    } else {
        "unknown"
    }
}

/// The classes the oracle's `detect_faction` reads as Imperial and as Republic.
const EMPIRE_CLASSES: [&str; 6] = [
    "sith_warrior",
    "sith_sorcerer",
    "sith_inquisitor",
    "bounty_hunter",
    "spy",
    "agent",
];
const REPUBLIC_CLASSES: [&str; 5] = [
    "jedi_knight",
    "jedi_wizard",
    "jedi_consular",
    "smuggler",
    "trooper",
];

/// A mission's faction from its FQN, as the oracle's `detect_faction` gives it.
fn faction(fqn: &str) -> Option<&'static str> {
    let fqn = fqn.to_lowercase();
    if fqn.contains(".imperial") || fqn.contains(".empire") || fqn.contains("_imp.") {
        return Some("empire");
    }
    if fqn.contains(".republic") || fqn.contains("_rep.") {
        return Some("republic");
    }
    if EMPIRE_CLASSES
        .iter()
        .any(|c| fqn.contains(&format!(".{c}.")))
    {
        return Some("empire");
    }
    if REPUBLIC_CLASSES
        .iter()
        .any(|c| fqn.contains(&format!(".{c}.")))
    {
        return Some("republic");
    }
    None
}

/// A mission's planet from its FQN, as the oracle's `extract_planet` reads it: the first match of
/// `qst\.location\.([^.]+)\.`, else of `qst\.daily_area\.([^.]+)\.`, else of
/// `qst\.exp\.\d+\.([^.]+)\.`.
fn planet(fqn: &str) -> Option<String> {
    for prefix in ["qst.location.", "qst.daily_area."] {
        for (at, _) in fqn.match_indices(prefix) {
            if let Some(planet) = segment(&fqn[at + prefix.len()..]) {
                return Some(planet);
            }
        }
    }
    for (at, _) in fqn.match_indices("qst.exp.") {
        let rest = &fqn[at + "qst.exp.".len()..];
        let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
        if digits > 0
            && let Some(after) = rest[digits..].strip_prefix('.')
            && let Some(planet) = segment(after)
        {
            return Some(planet);
        }
    }
    None
}

/// The `[^.]+` that starts `rest` when a '.' follows it.
fn segment(rest: &str) -> Option<String> {
    let (segment, _) = rest.split_once('.')?;
    (!segment.is_empty()).then(|| segment.to_owned())
}

/// The hook names a task's hook id can be (claim 15), but `PROGRESS 1` to `PROGRESS 31`.
const HOOK_NAMES: [&str; 16] = [
    "ON START",
    "ON END",
    "ON HYDRA",
    "ON DEATH",
    "ON USE",
    "ON LOOT",
    "ON TIMER EXPIRED",
    "ON QUEST COMPLETE",
    "ON SURRENDER",
    "ON MACROBINOCULARS SCAN END",
    "ON REPEATABLE QUEST ENDED",
    "FORCECONVERSATION",
    "ON DECONSTRUCT",
    "ON CREFAC CLEARED",
    "ON VENDOR ITEM PURCHASED",
    "ON START ABANDONED",
];

/// The name of the hook whose id is `id`, the signed FNV-1a 64 of its upper-cased name: one of
/// claim 15's 47, `PROGRESS 1` to `PROGRESS 31` among them.
fn hook_name(id: i64) -> Option<String> {
    HOOK_NAMES
        .iter()
        .map(|n| (*n).to_owned())
        .chain((1..=31).map(|n| format!("PROGRESS {n}")))
        .find(|name| fnv1a64(name) == id)
}

/// The FNV-1a 64 of `text`'s bytes, as its bits in an i64.
fn fnv1a64(text: &str) -> i64 {
    text.bytes()
        .fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
        })
        .cast_signed()
}

/// The high 32 bits of a string id: the string's id2.
fn high(id: i64) -> i64 {
    (id.cast_unsigned() >> 32).cast_signed()
}

/// A field id's low 32 bits.
fn low(field: u64) -> u32 {
    (field & 0xFFFF_FFFF) as u32
}

/// What `node`'s field of low 32 bits `id` holds.
fn field(node: &Node, id: u32) -> Option<&Held> {
    node.facts
        .iter()
        .find(|f| f.field.is_some_and(|f| low(f) == id))
        .map(|f| &f.held)
}

/// The integer `node`'s field `id` holds, none when it carries no such field; an error when the
/// field holds no integer.
fn int_at(node: &Node, id: u32) -> Result<Option<i64>, String> {
    field(node, id)
        .map(|held| integer(held).ok_or_else(|| format!("field {id:08x} holds no integer")))
        .transpose()
}

/// The elements of the list `node`'s field `id` holds, in the order listed; none when it carries
/// no such field.
fn list(node: &Node, id: u32) -> Result<Vec<&Held>, String> {
    match field(node, id) {
        None => Ok(Vec::new()),
        Some(Held::Child(list)) if list.kind == Kind::List => {
            Ok(list.facts.iter().map(|f| &f.held).collect())
        }
        Some(_) => Err(format!("field {id:08x} holds no list")),
    }
}

fn child(held: &Held) -> Option<&Node> {
    match held {
        Held::Child(node) => Some(node),
        Held::Value(_) => None,
    }
}

fn text(held: &Held) -> Option<String> {
    match held {
        Held::Value(scalar) => scalar.text.clone(),
        Held::Child(_) => None,
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_hook_id_is_named_by_the_fnv_1a_64_of_its_upper_cased_name() {
        assert_eq!(hook_name(8_572_565_631_771_144_812).unwrap(), "ON START");
        assert_eq!(hook_name(-3_973_526_218_951_927_179).unwrap(), "ON END");
        assert_eq!(hook_name(2_307_017_694_886_490_012).unwrap(), "ON HYDRA");
        assert_eq!(hook_name(4_652_755_957_192_867_296).unwrap(), "PROGRESS 2");
        assert_eq!(
            hook_name(-1_634_134_112_749_681_032).unwrap(),
            "ON TIMER EXPIRED"
        );
        assert_eq!(hook_name(1), None);
    }

    #[test]
    fn a_requirement_token_names_an_operator_a_state_or_a_variable() {
        assert_eq!(token(8).unwrap(), json!("AND"));
        assert_eq!(token(9).unwrap(), json!("OR"));
        assert_eq!(token(10).unwrap(), json!("NOT"));
        assert!(token(3).is_err());
        // Enemy Force's one token: High-Tech Savages (E000941AE7D5C4D8), state 2.
        assert_eq!(
            token(-7_774_646_901_385_199_614).unwrap(),
            json!({ "mission": "E000941AE7D5C4D8", "state": 2 })
        );
        let variable = (0x0000_1234_5678_9ABC_u64 << 16 | 0x102).cast_signed();
        assert_eq!(
            token(variable).unwrap(),
            json!({ "variable": { "mission": "E000123456789ABC", "slot": 258 } })
        );
        let state_3 = (0x0000_1234_5678_9ABC_u64 << 16 | 0x3).cast_signed();
        assert_eq!(
            token(state_3).unwrap(),
            json!({ "mission": "E000123456789ABC", "state": 3 })
        );
    }

    #[test]
    fn the_planet_is_read_as_the_oracle_extract_planet_reads_it() {
        assert_eq!(
            planet("qst.location.tython.class.jedi_knight.enemy_force").unwrap(),
            "tython"
        );
        assert_eq!(planet("qst.daily_area.yavin_4.patrol").unwrap(), "yavin_4");
        assert_eq!(planet("qst.exp.03.rishi.main_story").unwrap(), "rishi");
        assert_eq!(planet("qst.exp.seasons.01.ep_02"), None);
        assert_eq!(planet("qst.location.tython"), None);
        assert_eq!(planet("qst.alliance.utility.optional_mission_hidden"), None);
    }

    #[test]
    fn the_faction_is_read_as_the_oracle_detect_faction_reads_it() {
        assert_eq!(
            faction("qst.class.sith_warrior.act1.the_hunt"),
            Some("empire")
        );
        assert_eq!(faction("qst.class.jedi_knight.act1.test"), Some("republic"));
        assert_eq!(
            faction("qst.location.open_world.imperial.act_2.sith_warrior.ambush"),
            Some("empire")
        );
        assert_eq!(faction("qst.exp.05.ossus.daily"), None);
    }

    #[test]
    fn the_kind_is_the_first_rule_the_fqn_matches() {
        for (fqn, expected) in [
            ("qst.qtr.conquest.weekly", "weekly"),
            ("qst.location.pvp.starfighter.daily", "gsf"),
            ("qst.location.tython.class.jedi_knight.enemy_force", "class"),
            ("qst.flashpoint.hammer_station.main", "flashpoint"),
            ("qst.operation.eternity_vault.main", "operation"),
            ("qst.location.tatooine.world.heroic_2_the_jawa", "heroic"),
            ("qst.location.tython.bonus.solo.guardsoftheleader", "bonus"),
            ("qst.daily_area.yavin_4.patrol", "daily"),
            ("qst.event.rakghoul.one", "event"),
            ("qst.location.tython.world.hero_worship_no_reward", "planet"),
            ("qst.exp.seasons.01.ep_02", "unknown"),
            // Two rules match; the first, weekly, wins over daily.
            ("qst.daily_area.ossus.weekly_world_boss", "weekly"),
        ] {
            assert_eq!(kind(fqn), expected, "{fqn}");
        }
    }

    #[test]
    fn a_reward_singleton_without_live_8_0_s_reward_map_is_refused() {
        // Its sets at qstRewardsSetMap, but no reward map at 400003d443ff41e0, as 7.x keeps it.
        let singleton = crate::eras::tests::singleton_at(0x4000_0046_4990_53b2, &[]);
        let refused = mission_rewards(&singleton).unwrap_err().to_string();
        assert!(refused.contains("43ff41e0"), "{refused}");
    }

    #[test]
    fn bytes_that_are_not_a_quest_object_are_refused() {
        assert!(missions(&[0; 20]).is_err());
        assert!(mission_rewards(&[0; 20]).is_err());
        assert!(mission_conversations(&[0; 20]).is_err());
    }
}
