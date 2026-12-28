//! Where a build's things stand (FR-KESSEL-080): its areas, their rooms, and each instance a room
//! places that names an object of the build, with the links between them and to the objects, and
//! each placement's world position.
//!
//! An area's and a room's tree is found by its file's path, hashed, among the build's files. Rooms
//! are read one area at a time, from spice's rows.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::error::Error;

use rusqlite::Connection;

use crate::graph::{Link, Named};
use crate::lookup3;

/// The folder of the areas a value names.
const AREAS: &str = "/resources/world/areas/";
/// The areas no value names, each with its folder.
const LISTED: &str = include_str!("../data/areas.json");
/// An area's id that a value holds is above this.
const ABOVE: u64 = 0x4000_0000_0000_0000;

/// The fields of an area's tree: a room's name, and an asset's id and path.
const ROOM: i64 = 0x9fe3_a7c2_de72_9c39_u64.cast_signed();
const ID: i64 = 0xf0c4_1934_05cf_f297_u64.cast_signed();
const PATH: i64 = 0x1ba2_02d4_cec1_1f29;
/// The fields of a room's tree: an instance, its id and its asset's id.
const INSTANCE: i64 = 0xdf98_fc42_4916_227b_u64.cast_signed();
const INSTANCE_ID: i64 = 0x1aee_ee4c_266c_e4a1;
const ASSET_ID: i64 = 0x7191_6db1_2386_b1e8;
/// An instance's properties: its parent's instance id, or 0; its position, local to its parent;
/// and its rotation in degrees, whose y is its yaw.
const PARENT: i64 = 0x4086_5e7f;
const POSITION: i64 = 0x4f77_e269;
const ROTATION: i64 = 0x8c64_af1e;
/// The properties whose text names a phase without the first segment of its FQN: how the client
/// marks a phase's door and the space it covers.
const PHASES: [i64; 3] = [0xd84f_b395, 0x2e1e_ad2b, 0x3980_1eba];
/// The property that holds a volume's type, which tells a phase's gateway (4) from its region (3).
const VOLUME: i64 = 0x80af_3c1a;

/// The areas of a build, and the tree of each of its area and room files by the file's key.
pub(crate) struct Areas {
    files: HashMap<i64, Option<i64>>,
    held: Vec<Area>,
    by_id: HashMap<u64, usize>,
}

/// An area: its id, its files' folder and its file's tree.
struct Area {
    id: u64,
    folder: String,
    tree: Option<i64>,
}

/// A thing that is a place: its name, its file's tree, and a placement's world position and yaw,
/// and its volume type.
#[derive(Debug, PartialEq)]
pub(crate) struct Place {
    pub(crate) name: String,
    pub(crate) tree: Option<i64>,
    pub(crate) stands: Option<[f64; 4]>,
    pub(crate) volume: Option<i64>,
}

/// A fact of an area's or a room's tree that holds a value: its node, its field's 64-bit id and
/// its value's integer, with what the value holds when the field is one read here.
#[derive(Debug, Clone, Default)]
pub(crate) struct Fact {
    node: i64,
    field: i64,
    value: i64,
    int: Option<i64>,
    text: Option<String>,
    xyz: [f64; 3],
}

/// An instance: its id, the place of its room, its parent, where it stands local to that parent
/// with its yaw, its volume type, and each object it names, by the field that names it.
struct Instance {
    id: i64,
    room: usize,
    parent: i64,
    local: [f64; 4],
    volume: Option<i64>,
    names: Vec<(i64, usize)>,
}

impl Areas {
    /// The areas listed whose files `files` holds: a build's area and room files, each tree by
    /// its file's key.
    pub(crate) fn new(files: HashMap<i64, Option<i64>>) -> Result<Self, String> {
        let listed: HashMap<u64, &str> =
            serde_json::from_str(LISTED).map_err(|e| format!("areas.json: {e}"))?;
        let mut areas = Self {
            files,
            held: Vec::new(),
            by_id: HashMap::new(),
        };
        for (id, folder) in listed {
            areas.add(id, folder);
        }
        Ok(areas)
    }

    /// The place among the areas of the one whose id is `int`, kept when it is new.
    pub(crate) fn named(&mut self, int: i64) -> Option<usize> {
        let id = int.cast_unsigned();
        match self.by_id.get(&id) {
            Some(&at) => Some(at),
            None if id > ABOVE => self.add(id, AREAS),
            None => None,
        }
    }

    /// Keeps the area `id` when its path in `folder` is a file of the build, and gives its place.
    fn add(&mut self, id: u64, folder: &str) -> Option<usize> {
        let folder = format!("{folder}{id}/");
        let tree = *self.file(&folder, "area")?;
        let at = self.held.len();
        self.held.push(Area { id, folder, tree });
        self.by_id.insert(id, at);
        Some(at)
    }

    /// The tree of the file `name`.dat in `folder`, when the build holds it.
    fn file(&self, folder: &str, name: &str) -> Option<&Option<i64>> {
        let key = lookup3(&format!("{folder}{name}.dat")).cast_signed();
        self.files.get(&key)
    }
}

/// The tree of each area and room file of `build`, by its key.
pub(crate) fn files(conn: &Connection, build: &str) -> rusqlite::Result<HashMap<i64, Option<i64>>> {
    conn.prepare(
        "SELECT f.key, u.tree FROM spice_file f JOIN spice_unit u ON u.content = f.content \
         WHERE f.build = ?1 AND u.kind IN ('area', 'room')",
    )?
    .query_map([build], |r| Ok((r.get(0)?, r.get(1)?)))?
    .collect()
}

/// The facts that hold a value of the area's or room's tree it is given, by node; `ids` gives the
/// 64-bit id of each of spice's field integers.
pub(crate) fn facts(
    conn: &Connection,
    ids: &HashMap<i64, i64>,
) -> rusqlite::Result<impl FnMut(i64) -> rusqlite::Result<Vec<Fact>>> {
    // A value is looked up only for a field read here; a room holds many more.
    let fields = [
        ROOM,
        ID,
        PATH,
        INSTANCE_ID,
        ASSET_ID,
        PARENT,
        POSITION,
        ROTATION,
        VOLUME,
    ];
    let fields = [&fields[..], &PHASES].concat();
    let fields: Vec<String> = fields.iter().map(i64::to_string).collect();
    let fields = fields.join(", ");
    let mut facts = conn.prepare(&format!(
        "SELECT f.node, f.field, f.value, v.int, v.text, v.x, v.y, v.z FROM spice_fact f \
         LEFT JOIN spice_value v ON v.value = \
         CASE WHEN f.field IN (SELECT n FROM spice_id WHERE id IN ({fields})) THEN f.value END \
         WHERE f.tree = ?1 AND f.value IS NOT NULL ORDER BY f.node, f.slot"
    ))?;
    Ok(move |tree| {
        facts
            .query_map([tree], |r| {
                let real = |at| r.get(at).map(Option::<f64>::unwrap_or_default);
                Ok(Fact {
                    node: r.get(0)?,
                    field: ids[&r.get(1)?],
                    value: r.get(2)?,
                    int: r.get(3)?,
                    text: r.get(4)?,
                    xyz: [real(5)?, real(6)?, real(7)?],
                })
            })?
            .collect()
    })
}

/// The areas, rooms and placements of a build, the areas first and in the order of `areas`, and
/// the links from them, each once: a place's number is `objects`, how many objects the build
/// holds, more than its place here. `fqns` gives an object by its FQN and `named` the objects a
/// value names, and `facts` a tree's facts by node. Fails when two instances of the build, things
/// or not, share an id.
pub(crate) fn places(
    areas: &Areas,
    fqns: &HashMap<&str, usize>,
    named: &Named,
    objects: usize,
    mut facts: impl FnMut(i64) -> rusqlite::Result<Vec<Fact>>,
) -> Result<(Vec<Place>, Vec<Link>), Box<dyn Error>> {
    let file_of = |name, tree| Place {
        name,
        tree,
        stands: None,
        volume: None,
    };
    let mut places: Vec<Place> = (areas.held.iter())
        .map(|area| file_of(format!("area.{}", area.id), area.tree))
        .collect();
    let mut links = Vec::new();
    let mut ids = HashSet::new();
    for (at, area) in areas.held.iter().enumerate() {
        let file = area.tree.map_or(Ok(Vec::new()), &mut facts)?;
        let assets = assets(&file, fqns);
        let rooms = file.iter().filter(|fact| fact.field == ROOM);
        let rooms: BTreeSet<&str> = rooms.filter_map(|fact| fact.text.as_deref()).collect();
        let mut instances = Vec::new();
        for name in rooms {
            let Some(&tree) = (areas.file(&area.folder, name))
                .or_else(|| areas.file(&area.folder, &name.to_lowercase()))
            else {
                continue;
            };
            let room = objects + places.len();
            places.push(file_of(format!("room.{}.{name}", area.id), tree));
            links.push((objects + at, ROOM, room));
            let held = tree.map_or(Ok(Vec::new()), &mut facts)?;
            for node in held.chunk_by(|a, b| a.node == b.node) {
                let Some(mut one) = instance(node, room, &assets, fqns) else {
                    continue;
                };
                if !ids.insert(one.id) {
                    let id = one.id.cast_unsigned();
                    return Err(format!("the build places the instance {id} twice").into());
                }
                // A value may also name an area, which a placement does not link to.
                let properties = node.iter().flat_map(|fact| {
                    let named = named.get(&fact.value).into_iter().flatten();
                    named.map(|&object| (fact.field, object))
                });
                (one.names).extend(properties.filter(|&(_, object)| object < objects));
                instances.push(one);
            }
        }
        let by_id: HashMap<i64, usize> = (0..).zip(&instances).map(|(n, i)| (i.id, n)).collect();
        let mut numbers = HashMap::new();
        for one in instances.iter().filter(|one| !one.names.is_empty()) {
            numbers.insert(one.id, objects + places.len());
            places.push(Place {
                name: format!("placement.{}", one.id.cast_unsigned()),
                tree: None,
                stands: Some(stands(one, &instances, &by_id)),
                volume: one.volume,
            });
        }
        for one in instances.iter().filter(|one| !one.names.is_empty()) {
            let at = numbers[&one.id];
            links.push((one.room, INSTANCE, at));
            links.extend(one.names.iter().map(|&(field, object)| (at, field, object)));
            links.extend(numbers.get(&one.parent).map(|&parent| (at, PARENT, parent)));
        }
    }
    links.sort_unstable();
    links.dedup();
    Ok((places, links))
}

/// The object each asset of the area's facts `file` names by its path, by the asset's id.
fn assets(file: &[Fact], fqns: &HashMap<&str, usize>) -> HashMap<i64, usize> {
    let ids = file.iter().filter(|fact| fact.field == ID);
    let ids: HashMap<i64, i64> = ids.filter_map(|f| Some((f.node, f.int?))).collect();
    let paths = file.iter().filter(|fact| fact.field == PATH);
    paths
        .filter_map(|f| Some((*ids.get(&f.node)?, by_path(f.text.as_deref()?, fqns)?)))
        .collect()
}

/// The object an asset's path names: the one whose FQN is the longest tail of the path, its
/// folders joined by dots, its extension dropped and what stands before a colon dropped too.
fn by_path(path: &str, fqns: &HashMap<&str, usize>) -> Option<usize> {
    let path = path.split_once(':').map_or(path, |(_, after)| after);
    let path = match path.rsplit_once('.') {
        Some((stem, extension)) if !extension.contains('\\') => stem,
        _ => path,
    };
    let fqn = path.replace('\\', ".");
    let folders = path.match_indices('\\').map(|(at, _)| at + 1);
    std::iter::once(0)
        .chain(folders)
        .find_map(|at| fqns.get(&fqn[at..]).copied())
}

/// The instance whose facts are `node`, in the place `room`, naming the object of its asset in
/// `assets` and the phase in `fqns` each of [`PHASES`] names; None when they hold no instance id.
fn instance(
    node: &[Fact],
    room: usize,
    assets: &HashMap<i64, usize>,
    fqns: &HashMap<&str, usize>,
) -> Option<Instance> {
    let id = node.iter().find(|fact| fact.field == INSTANCE_ID)?.int?;
    let mut one = Instance {
        id,
        room,
        parent: 0,
        local: [0.0; 4],
        volume: None,
        names: Vec::new(),
    };
    for fact in node {
        match fact.field {
            ASSET_ID => {
                let object = fact.int.and_then(|asset| assets.get(&asset));
                one.names.extend(object.map(|&object| (ASSET_ID, object)));
            }
            PARENT => one.parent = fact.int.unwrap_or_default(),
            POSITION => one.local[..3].copy_from_slice(&fact.xyz),
            ROTATION => one.local[3] = fact.xyz[1],
            VOLUME => one.volume = fact.int,
            field if PHASES.contains(&field) => {
                let fqn = fact.text.as_ref().map(|text| format!("phs.{text}"));
                let phase = fqn.and_then(|fqn| fqns.get(fqn.as_str()));
                one.names.extend(phase.map(|&phase| (field, phase)));
            }
            _ => {}
        }
    }
    Some(one)
}

/// Where `one` stands in the world, with its yaw: each parent's yaw applied to what stands on it,
/// up the chain. An instance whose chain names a parent the area lacks, or loops, keeps its own.
fn stands(one: &Instance, instances: &[Instance], by_id: &HashMap<i64, usize>) -> [f64; 4] {
    let mut chain = vec![one.id];
    let (mut at, mut parent) = (one.local, one.parent);
    while parent != 0 {
        let Some(above) = by_id.get(&parent).filter(|_| !chain.contains(&parent)) else {
            return one.local;
        };
        chain.push(parent);
        let above = &instances[*above];
        let ([x, y, z, yaw], [px, py, pz, turn]) = (at, above.local);
        let (sin, cos) = turn.to_radians().sin_cos();
        at = [
            px + x * cos + z * sin,
            py + y,
            pz - x * sin + z * cos,
            turn + yaw,
        ];
        parent = above.parent;
    }
    at
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    /// An area's id a value names, and one the repository lists, with its folder.
    const NAMED: i64 = 4_611_686_019_802_841_877;
    const IN_SYSTEM: &str = "/resources/world/livecontent/systemgenerated/3758002374/area.dat";

    /// The area and room files at `paths`, whose trees are numbered from 0.
    fn files(paths: &[&str]) -> HashMap<i64, Option<i64>> {
        let key = |path| lookup3(path).cast_signed();
        (0..)
            .zip(paths)
            .map(|(n, path)| (key(path), Some(n)))
            .collect()
    }

    fn int(node: i64, field: i64, int: i64) -> Fact {
        let int = Some(int);
        Fact {
            node,
            field,
            int,
            ..Fact::default()
        }
    }

    fn text(node: i64, field: i64, text: &str) -> Fact {
        let text = Some(text.to_owned());
        Fact {
            node,
            field,
            text,
            ..Fact::default()
        }
    }

    /// The facts of the instance `id` in `node`: its asset, its parent, its position and its yaw.
    fn placed(node: i64, id: i64, asset: i64, parent: i64, at: [f64; 3], yaw: f64) -> Vec<Fact> {
        let vector = |field, xyz| Fact {
            node,
            field,
            xyz,
            ..Fact::default()
        };
        vec![
            int(node, INSTANCE_ID, id),
            int(node, ASSET_ID, asset),
            int(node, PARENT, parent),
            vector(POSITION, at),
            vector(ROTATION, [0.0, yaw, 0.0]),
        ]
    }

    /// What [`places`] gives for the area [`NAMED`], whose file names the rooms r and s and gives
    /// asset 1 a path that names the one object, spn.a, and asset 2 one that names none, when `r`
    /// and `s` are the rooms' instances and value 9 names the object.
    fn area(r: &[Vec<Fact>], s: &[Vec<Fact>]) -> (Vec<Place>, Vec<Link>) {
        tried(r, s).unwrap()
    }

    /// As [`area`], or why it fails.
    fn tried(r: &[Vec<Fact>], s: &[Vec<Fact>]) -> Result<(Vec<Place>, Vec<Link>), Box<dyn Error>> {
        let folder = format!("{AREAS}{NAMED}/");
        let paths = ["area", "r", "s"].map(|name| format!("{folder}{name}.dat"));
        let mut areas = Areas::new(files(&paths.each_ref().map(String::as_str))).unwrap();
        assert_eq!(areas.named(NAMED), Some(0));
        let file = vec![
            text(0, ROOM, "r"),
            text(0, ROOM, "s"),
            int(1, ID, 1),
            text(1, PATH, r"\spn\a.spn_c"),
            int(2, ID, 2),
            text(2, PATH, r"\art\a.gr2"),
        ];
        let trees = [file, r.concat(), s.concat()];
        let fqns = HashMap::from([("spn.a", 0)]);
        let named = Named::from([(9, vec![0])]);
        let facts = |tree: i64| Ok(trees[usize::try_from(tree).unwrap()].clone());
        places(&areas, &fqns, &named, 1, facts)
    }

    /// Where the placement `id` stands, to a millionth.
    fn at(places: &[Place], id: i64) -> [f64; 4] {
        let name = format!("placement.{id}");
        let place = places.iter().find(|p| p.name == name).unwrap();
        place.stands.unwrap().map(|n| (n * 1e6).round() / 1e6)
    }

    /// FR-KESSEL-080, 2756512ce31e.
    #[test]
    fn a_path_names_the_object_whose_fqn_is_its_longest_tail() {
        let fqns = ["mpn.a.b", "a.b", "enc.a.b", "spn.a.c"];
        let fqns: HashMap<&str, usize> = fqns.into_iter().zip(0..).collect();
        for (path, names) in [
            (r"\server\mpn\a\b.mpn", Some(0)),
            (r"\other\a\b.mpn", Some(1)),
            (r"\a:enc.a.b.spn_c", Some(2)),
            (r"\spn\a\c.spn_c", Some(3)),
            (r"\spn\a\c\d.spn_c", None),
            (r"\art\c.gr2", None),
        ] {
            assert_eq!(by_path(path, &fqns), names, "{path}");
        }
    }

    /// FR-KESSEL-080, 2757acb8bb17.
    #[test]
    fn an_instance_that_names_no_object_is_no_thing_and_places_its_children() {
        const SCRIPT: i64 = 0xd84f_b395;
        let art = placed(1, 10, 2, 0, [5.0, 1.0, 0.0], 90.0);
        let child = placed(2, 11, 1, 10, [1.0, 0.0, 0.0], 0.0);
        // One whose property's text, and not its asset, names the object.
        let mut by_text = placed(1, 12, 2, 0, [0.0; 3], 0.0);
        by_text.push(Fact {
            value: 9,
            ..text(1, SCRIPT, "spn.a")
        });
        let (places, links) = area(&[art, child], &[by_text]);
        let names: Vec<&str> = places.iter().map(|p| p.name.as_str()).collect();
        let (area, room) = (format!("area.{NAMED}"), |r| format!("room.{NAMED}.{r}"));
        let [r, s] = ["r", "s"].map(room);
        assert_eq!(names, [&*area, &*r, &*s, "placement.11", "placement.12"]);
        assert_eq!(at(&places, 11), [5.0, 1.0, -1.0, 90.0]);
        // The object is 0, and the places are numbered after it.
        let want = [
            (1, ROOM, 2),
            (1, ROOM, 3),
            (2, INSTANCE, 4),
            (3, INSTANCE, 5),
            (4, ASSET_ID, 0),
            (5, SCRIPT, 0),
        ];
        assert_eq!(links, want);
    }

    /// FR-KESSEL-080, 2758f2eb49b4.
    #[test]
    fn a_position_follows_the_parent_chain_across_rooms() {
        let r = [
            placed(1, 10, 1, 20, [1.0, 0.0, 0.0], 30.0),
            // A chain whose second parent is missing, then two that are each other's parent.
            placed(2, 11, 1, 12, [1.0, 2.0, 3.0], 4.0),
            placed(3, 12, 2, 99, [7.0, 7.0, 7.0], 90.0),
            placed(4, 13, 1, 14, [4.0, 5.0, 6.0], 7.0),
            placed(5, 14, 1, 13, [8.0, 9.0, 1.0], 2.0),
        ];
        let s = [
            placed(1, 20, 2, 21, [0.0, 0.0, 2.0], 90.0),
            placed(2, 21, 2, 0, [100.0, 10.0, 50.0], 90.0),
        ];
        let (places, _) = area(&r, &s);
        // 21 turns 20's (0, 0, 2) to (2, 0, 0), and the two turn 10's (1, 0, 0) to (-1, 0, 0).
        assert_eq!(at(&places, 10), [101.0, 10.0, 50.0, 210.0]);
        assert_eq!(at(&places, 11), [1.0, 2.0, 3.0, 4.0]);
        assert_eq!(at(&places, 13), [4.0, 5.0, 6.0, 7.0]);
        assert_eq!(at(&places, 14), [8.0, 9.0, 1.0, 2.0]);
    }

    /// Issue #474's Answers: the step fails on an instance id used twice, so that it is seen.
    #[test]
    fn an_art_instance_that_reuses_a_parents_id_fails_the_step() {
        let parent = placed(1, 10, 2, 0, [5.0, 0.0, 0.0], 0.0);
        let child = placed(2, 11, 1, 10, [1.0, 0.0, 0.0], 0.0);
        let again = placed(3, 10, 2, 0, [9.0, 0.0, 0.0], 0.0);
        let twice = "the build places the instance 10 twice";
        let one_room = [parent.clone(), child.clone(), again.clone()];
        let error = tried(&one_room, &[]).unwrap_err();
        assert_eq!(error.to_string(), twice);
        let error = tried(&[parent, child], &[again]).unwrap_err();
        assert_eq!(error.to_string(), twice);
    }

    /// Issue #474's Answers, across areas, and for two names of one room's file.
    #[test]
    fn an_instance_id_used_in_two_areas_or_by_two_room_names_fails_the_step() {
        // Each room's file places the art instance 10.
        let error = |paths: &[&str], rooms: &[&str]| {
            let mut areas = Areas::new(files(paths)).unwrap();
            for id in [NAMED, NAMED + 1] {
                areas.named(id);
            }
            let facts = |tree: i64| {
                let area = paths[usize::try_from(tree).unwrap()].ends_with("/area.dat");
                let names = rooms.iter().map(|room| text(0, ROOM, room)).collect();
                let art = placed(1, 10, 2, 0, [0.0; 3], 0.0);
                Ok(if area { names } else { art })
            };
            let placed = places(&areas, &HashMap::new(), &Named::new(), 0, facts);
            placed.unwrap_err().to_string()
        };
        let path = |id: i64, name: &str| format!("{AREAS}{id}/{name}.dat");
        let [a, r] = ["area", "r"].map(|name| path(NAMED, name));
        let [b, s] = ["area", "r"].map(|name| path(NAMED + 1, name));
        let twice = "the build places the instance 10 twice";
        assert_eq!(error(&[&a, &r, &b, &s], &["r"]), twice);
        assert_eq!(error(&[&a, &r], &["R", "r"]), twice);
    }

    /// FR-KESSEL-080, 27592a63ddfe.
    #[test]
    fn a_room_name_and_an_area_id_with_no_file_give_nothing() {
        let folder = format!("{AREAS}{NAMED}/");
        let paths = [format!("{folder}area.dat"), format!("{folder}lower.dat")];
        let mut areas = Areas::new(files(&paths.each_ref().map(String::as_str))).unwrap();
        assert_eq!(areas.named(NAMED + 1), None);
        assert_eq!(areas.named(NAMED), Some(0));
        let facts = |tree| {
            let rooms = vec![text(0, ROOM, "Lower"), text(0, ROOM, "gone")];
            Ok(if tree == 0 { rooms } else { Vec::new() })
        };
        let (places, links) = places(&areas, &HashMap::new(), &Named::new(), 0, facts).unwrap();
        let names: Vec<&str> = places.iter().map(|p| p.name.as_str()).collect();
        assert_eq!(
            names,
            [format!("area.{NAMED}"), format!("room.{NAMED}.Lower")]
        );
        assert_eq!(links, [(0, ROOM, 1)]);
    }

    /// FR-KESSEL-080, 8dfd57549c2b.
    #[test]
    fn a_text_in_a_phase_property_names_the_phase_it_leaves_phs_out_of() {
        let fqns = HashMap::from([("phs.made.door", 7)]);
        let names = |field, held| {
            let node = [int(1, INSTANCE_ID, 10), text(1, field, held)];
            instance(&node, 0, &HashMap::new(), &fqns).unwrap().names
        };
        for field in [0xd84f_b395, 0x2e1e_ad2b, 0x3980_1eba] {
            assert_eq!(names(field, "made.door"), [(field, 7)], "{field:#x}");
            assert_eq!(names(field, "made.gone"), [], "{field:#x}");
        }
        assert_eq!(names(0x2a88_7de0, "made.door"), []);
    }

    /// FR-KESSEL-080, 96b5d4d431bf: that a build which changes it alone writes a new row is
    /// kessel-spice's to keep, and tested there.
    #[test]
    fn a_placements_volume_type_is_its_property() {
        let mut volume = placed(1, 10, 1, 0, [0.0; 3], 0.0);
        volume.push(int(1, 0x80af_3c1a, 4));
        let other = placed(2, 11, 1, 10, [0.0; 3], 0.0);
        let (places, _) = area(&[volume, other], &[]);
        let placements = places.iter().filter(|place| place.stands.is_some());
        let volumes: Vec<Option<i64>> = placements.map(|place| place.volume).collect();
        assert_eq!(volumes, [Some(4), None]);
    }

    /// FR-KESSEL-080, 2cc974c58181.
    #[test]
    fn a_listed_area_is_one_when_the_build_holds_its_file() {
        let held = |paths: &[&str]| Areas::new(files(paths)).unwrap().held.len();
        assert_eq!(held(&[]), 0);
        assert_eq!(held(&["/resources/world/areas/3758002374/area.dat"]), 0);
        assert_eq!(held(&[IN_SYSTEM]), 1);
    }
}
