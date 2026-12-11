//! Checks a scene document before it is spawned, and finds the entities that are spawned.

use std::collections::{HashMap, HashSet};

use uuid::Uuid;

use crate::{EntityData, SceneDocument, SceneError};

/// The entities of a document by id.
type ById<'a> = HashMap<Uuid, &'a EntityData>;

/// Checks the whole document: every id is used once, every parent exists, and no entity is
/// its own ancestor. Disabled entities are checked like the others.
pub(crate) fn validate(scene: &SceneDocument) -> Result<(), SceneError> {
    let by_id = entities_by_id(scene)?;
    for entity in &scene.entities {
        let Some(parent) = entity.parent else {
            continue;
        };
        if !by_id.contains_key(&parent) {
            return Err(SceneError::DanglingParent {
                entity: entity.id,
                name: entity.name.clone(),
                parent,
            });
        }
    }
    find_cycle(scene, &by_id)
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

fn entities_by_id(scene: &SceneDocument) -> Result<ById<'_>, SceneError> {
    let mut by_id = ById::with_capacity(scene.entities.len());
    for entity in &scene.entities {
        if by_id.insert(entity.id, entity).is_some() {
            return Err(SceneError::DuplicateEntity {
                entity: entity.id,
                name: entity.name.clone(),
            });
        }
    }
    Ok(by_id)
}

/// Fails with the first entity of the document that is its own ancestor.
fn find_cycle(scene: &SceneDocument, by_id: &ById) -> Result<(), SceneError> {
    // Entities whose chain of parents is known to end at a root.
    let mut ends_at_root: HashSet<Uuid> = HashSet::with_capacity(scene.entities.len());
    for start in &scene.entities {
        let mut path: HashSet<Uuid> = HashSet::new();
        let mut current = Some(start);
        while let Some(entity) = current {
            if ends_at_root.contains(&entity.id) {
                break;
            }
            if !path.insert(entity.id) {
                return Err(SceneError::ParentCycle {
                    entity: entity.id,
                    name: entity.name.clone(),
                });
            }
            current = entity.parent.and_then(|parent| by_id.get(&parent).copied());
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
