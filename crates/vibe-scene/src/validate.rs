//! Checks a scene document before it is spawned, and finds the entities that are spawned.

use std::collections::{HashMap, HashSet};

use uuid::Uuid;

use crate::parts::EntityParts;
use crate::{EntityData, SceneDocument, SceneError};

/// The entities of a document by id.
type ById<'a, E = EntityData> = HashMap<Uuid, &'a E>;

/// Checks the whole document: every id is used once, every parent exists, and no entity is
/// its own ancestor. Disabled entities are checked like the others.
pub(crate) fn validate(scene: &SceneDocument) -> Result<(), SceneError> {
    check(&scene.entities)
}

/// Checks the entities of a scene, of a text scene or of a runtime scene: every id is used
/// once, every parent is one of the entities, and no entity is its own ancestor.
pub(crate) fn check<E: EntityParts>(entities: &[E]) -> Result<(), SceneError> {
    check_parents(entities, |entity, parent| {
        Err(SceneError::DanglingParent {
            entity: entity.id(),
            name: entity.name().to_owned(),
            parent,
        })
    })
}

/// Checks the entities of a part of a world, as [`check`] does. A parent that is not one
/// of the entities has to be in the world: `in_world` says whether it is.
pub(crate) fn check_part<E: EntityParts>(
    entities: &[E],
    in_world: impl Fn(Uuid) -> bool,
) -> Result<(), SceneError> {
    check_parents(entities, |entity, parent| {
        if in_world(parent) {
            return Ok(());
        }
        Err(SceneError::ParentNotInWorld {
            entity: entity.id(),
            name: entity.name().to_owned(),
            parent,
        })
    })
}

/// Checks that every id is used once and that no entity is its own ancestor. A parent that
/// is not one of the entities is given to `outside`, with the entity that names it.
fn check_parents<E: EntityParts>(
    entities: &[E],
    outside: impl Fn(&E, Uuid) -> Result<(), SceneError>,
) -> Result<(), SceneError> {
    let by_id = entities_by_id(entities)?;
    for entity in entities {
        let Some(parent) = entity.parent() else {
            continue;
        };
        if !by_id.contains_key(&parent) {
            outside(entity, parent)?;
        }
    }
    find_cycle(entities, &by_id)
}

impl SceneDocument {
    /// Checks the document as the spawner does before it spawns: every id is used once,
    /// every parent is in the scene, and no entity is its own ancestor (REQ-SCENE-001).
    ///
    /// # Errors
    ///
    /// The first of these that is found.
    pub fn validate(&self) -> Result<(), SceneError> {
        validate(self)
    }

    /// The entities that the spawner spawns, in the order of the document: those that are
    /// enabled and have no ancestor that is not enabled (REQ-SCENE-005).
    ///
    /// The document has to be valid, see [`SceneDocument::validate`]. An instance is given
    /// as its own entity; [`SceneDocument::without_instances`] puts the entities of its
    /// source in first.
    #[must_use]
    pub fn spawned_entities(&self) -> Vec<&EntityData> {
        spawned_entities(self)
    }
}

/// The entities that are spawned, in the order of the document: those that are enabled and
/// have no disabled ancestor.
///
/// The document has to be valid, see [`validate`].
pub(crate) fn spawned_entities(scene: &SceneDocument) -> Vec<&EntityData> {
    let by_id: ById = scene.entities.iter().map(|e| (e.id, e)).collect();
    let mut left_out: HashMap<Uuid, bool> = HashMap::with_capacity(scene.entities.len());
    scene
        .entities
        .iter()
        .filter(|entity| !is_left_out(entity, &by_id, &mut left_out))
        .collect()
}

fn entities_by_id<E: EntityParts>(entities: &[E]) -> Result<ById<'_, E>, SceneError> {
    let mut by_id = ById::with_capacity(entities.len());
    for entity in entities {
        if by_id.insert(entity.id(), entity).is_some() {
            return Err(SceneError::DuplicateEntity {
                entity: entity.id(),
                name: entity.name().to_owned(),
            });
        }
    }
    Ok(by_id)
}

/// Fails with the first of the entities that is its own ancestor.
fn find_cycle<E: EntityParts>(entities: &[E], by_id: &ById<E>) -> Result<(), SceneError> {
    // Entities whose chain of parents is known to end at a root.
    let mut ends_at_root: HashSet<Uuid> = HashSet::with_capacity(entities.len());
    for start in entities {
        let mut path: HashSet<Uuid> = HashSet::new();
        let mut current = Some(start);
        while let Some(entity) = current {
            if ends_at_root.contains(&entity.id()) {
                break;
            }
            if !path.insert(entity.id()) {
                return Err(SceneError::ParentCycle {
                    entity: entity.id(),
                    name: entity.name().to_owned(),
                });
            }
            let parent = entity.parent();
            current = parent.and_then(|parent| by_id.get(&parent).copied());
        }
        ends_at_root.extend(path);
    }
    Ok(())
}

/// Whether the entity or one of its ancestors is disabled. `known` keeps the answers.
fn is_left_out(entity: &EntityData, by_id: &ById, known: &mut HashMap<Uuid, bool>) -> bool {
    let mut path = Vec::new();
    let mut current = Some(entity);
    let mut answer = false;
    while let Some(entity) = current {
        if let Some(&found) = known.get(&entity.id) {
            answer = found;
            break;
        }
        path.push(entity.id);
        if !entity.enabled {
            answer = true;
            break;
        }
        current = entity.parent.and_then(|parent| by_id.get(&parent).copied());
    }
    known.extend(path.into_iter().map(|id| (id, answer)));
    answer
}
