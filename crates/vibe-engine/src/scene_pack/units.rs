//! The units of each part of a pack of scenes (REQ-SCENE-055): how many there are, how
//! many entities they have, and where the largest one comes from. A unit appears whole in
//! one frame (REQ-SCENE-039, REQ-SCENE-044), so the largest unit is what an author makes
//! smaller.

use std::collections::{HashMap, HashSet};

use uuid::Uuid;
use vibe_core::Transform;
use vibe_scene::{Cell, RuntimeEntity, RuntimeScene, SceneError};

/// Which part of a pack a [`PartUnits`] is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnitPart {
    /// A scene that is not a world.
    Scene,
    /// The part of a world that is always loaded.
    AlwaysLoaded,
    /// The content of a cell of a world.
    Cell {
        /// The cell: its level, x and z.
        cell: Cell,
        /// The layer, by its place among the layers of the header, or `None` for the
        /// content that is in no layer.
        layer: Option<u32>,
    },
}

/// The units of one part of a pack: a scene, the part of a world that is always loaded,
/// or the content of a cell of a world. The units are those that
/// [`RuntimeScene::into_units`] gives for the part.
#[derive(Clone, Debug, PartialEq)]
pub struct PartUnits {
    /// The name in the pack of the scene or of the world.
    pub scene: String,
    /// The name in the pack of the part: the name of the scene, or that of a part of the
    /// world.
    pub entry: String,
    /// Which part it is.
    pub part: UnitPart,
    /// The number of units.
    pub units: usize,
    /// The number of entities of the part, each entity of an instance counted once.
    pub entities: usize,
    /// The number of entities of the largest unit.
    pub largest: usize,
    /// Where the first of the largest units comes from. `None` for a part without
    /// entities.
    pub largest_unit: Option<LargestUnit>,
}

/// Where a unit comes from: the trees that it has, and the references that join them.
#[derive(Clone, Debug, PartialEq)]
pub struct LargestUnit {
    /// Each entity of the unit that has no parent in the part, in the order of the part,
    /// with the number of entities under it and itself.
    pub roots: Vec<UnitRoot>,
    /// Each pair of the part's [`RuntimeScene::together`] that joins two trees of the
    /// unit, in the order of the part.
    pub joins: Vec<UnitJoin>,
}

/// An entity that a [`LargestUnit`] names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnitEntity {
    /// Its id. For an entity of an instance it is the derived id.
    pub id: Uuid,
    /// Its name.
    pub name: String,
    /// For an entity of an instance, the ids on the way to it, as
    /// [`RuntimeEntity::source_ids`] has them; empty otherwise. Two instances of one scene
    /// have entities of the same names, and other ways.
    pub source_ids: Vec<Uuid>,
}

/// A tree of a unit: an entity without a parent in the part, with everything under it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnitRoot {
    /// The entity at the top of the tree.
    pub entity: UnitEntity,
    /// The number of entities of the tree, before references join it to others.
    pub tree: usize,
}

/// A reference that joins two trees of a unit: a component of `from` names `to`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnitJoin {
    /// The entity whose component names the other.
    pub from: UnitEntity,
    /// The entity that is named.
    pub to: UnitEntity,
    /// The id of the root of the tree of `from`.
    pub from_root: Uuid,
    /// The id of the root of the tree of `to`.
    pub to_root: Uuid,
}

/// The units of the part `entry` of the scene or world `scene`.
///
/// # Errors
///
/// Those of [`RuntimeScene::into_units`]. A part that the build step made has none.
pub(super) fn part_units(
    scene: &str,
    entry: String,
    part: UnitPart,
    runtime: &RuntimeScene,
) -> Result<PartUnits, SceneError> {
    let units = unit_ids(runtime)?;
    let largest = first_largest(&units);
    let largest_unit = largest.map(|unit| describe(runtime, unit));
    Ok(PartUnits {
        scene: scene.to_owned(),
        entry,
        part,
        units: units.len(),
        entities: runtime.entities.len(),
        largest: largest.map_or(0, Vec::len),
        largest_unit,
    })
}

/// The ids of the entities of each unit, as [`RuntimeScene::into_units`] gives the units.
/// It is given a copy of the part without the components, which it does not read.
fn unit_ids(runtime: &RuntimeScene) -> Result<Vec<Vec<Uuid>>, SceneError> {
    let entities = runtime.entities.iter().map(|entity| RuntimeEntity {
        id: entity.id,
        source_ids: Vec::new(),
        name: String::new(),
        parent: entity.parent,
        transform: Transform::default(),
        tags: Vec::new(),
        components: Vec::new(),
        ids_in_text: Vec::new(),
    });
    let bare = RuntimeScene {
        id: runtime.id,
        name: String::new(),
        entities: entities.collect(),
        together: runtime.together.clone(),
    };
    let units = bare.into_units()?.into_iter();
    Ok(units
        .map(|unit| unit.into_iter().map(|entity| entity.id).collect())
        .collect())
}

/// The first unit with the most entities, or `None` when there is no unit.
fn first_largest(units: &[Vec<Uuid>]) -> Option<&Vec<Uuid>> {
    let mut largest: Option<&Vec<Uuid>> = None;
    for unit in units {
        if largest.is_none_or(|found| unit.len() > found.len()) {
            largest = Some(unit);
        }
    }
    largest
}

/// The roots of the unit `unit` of the part, and the references that join its trees.
fn describe(runtime: &RuntimeScene, unit: &[Uuid]) -> LargestUnit {
    let by_id: HashMap<Uuid, &RuntimeEntity> = runtime
        .entities
        .iter()
        .map(|entity| (entity.id, entity))
        .collect();
    let root_of = roots(runtime, &by_id);
    let mut trees: HashMap<Uuid, usize> = HashMap::new();
    for root in root_of.values() {
        *trees.entry(*root).or_default() += 1;
    }
    let in_unit: HashSet<Uuid> = unit.iter().copied().collect();
    let roots = unit
        .iter()
        .filter(|id| root_of[*id] == **id)
        .map(|id| UnitRoot {
            entity: unit_entity(by_id[id]),
            tree: trees[id],
        });
    let joining = runtime.together.iter().filter(|(from, to)| {
        in_unit.contains(from) && in_unit.contains(to) && root_of[from] != root_of[to]
    });
    let joins = joining.map(|(from, to)| UnitJoin {
        from: unit_entity(by_id[from]),
        to: unit_entity(by_id[to]),
        from_root: root_of[from],
        to_root: root_of[to],
    });
    LargestUnit {
        roots: roots.collect(),
        joins: joins.collect(),
    }
}

/// The root of the tree of each entity of the part: the entity at the top of its chain of
/// parents in the part. A parent that is not in the part ends the chain.
fn roots(runtime: &RuntimeScene, by_id: &HashMap<Uuid, &RuntimeEntity>) -> HashMap<Uuid, Uuid> {
    let mut root_of: HashMap<Uuid, Uuid> = HashMap::with_capacity(by_id.len());
    for entity in &runtime.entities {
        let mut chain = vec![entity.id];
        let mut current = entity;
        let root = loop {
            if let Some(root) = root_of.get(&current.id) {
                break *root;
            }
            match current.parent.and_then(|parent| by_id.get(&parent)) {
                Some(parent) => {
                    chain.push(parent.id);
                    current = parent;
                }
                None => break current.id,
            }
        };
        root_of.extend(chain.into_iter().map(|id| (id, root)));
    }
    root_of
}

fn unit_entity(entity: &RuntimeEntity) -> UnitEntity {
    UnitEntity {
        id: entity.id,
        name: entity.name.clone(),
        source_ids: entity.source_ids.clone(),
    }
}
