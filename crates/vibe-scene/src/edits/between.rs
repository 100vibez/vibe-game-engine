//! The comparison of a scene before and after a change, entity by entity by id.

use std::collections::{HashMap, HashSet};

use uuid::Uuid;
use vibe_core::Transform;

use super::{merge_patch, EntityEdit, SceneEdit};
use crate::{EntityData, SceneDocument};

/// What changed in a scene between two versions of it, as the running game sees it: the
/// entities that it spawns (enabled, with every ancestor enabled, REQ-SCENE-005).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SceneChanges {
    /// The changes of the entities that are spawned before and after.
    pub edit: SceneEdit,
    /// The entities that are spawned after and not before: new, enabled, put under an
    /// enabled parent, or an instance of another scene. In the order of the document after.
    pub added: Vec<Uuid>,
    /// The entities that are spawned before and not after: deleted, disabled, put under a
    /// disabled parent, or an instance of another scene. In the order of the document
    /// before.
    pub removed: Vec<Uuid>,
}

impl SceneChanges {
    /// Compares the scene `before` with the scene `after`. Both have to be valid: no id twice
    /// and no entity under itself ([`SceneDocument::validate`]).
    #[must_use]
    pub fn between(before: &SceneDocument, after: &SceneDocument) -> Self {
        let old: HashMap<Uuid, &EntityData> = spawned(before);
        let mut changes = Self {
            edit: SceneEdit {
                scene: after.id,
                changed: Vec::new(),
            },
            ..Self::default()
        };
        let mut kept = HashSet::new();
        for entity in after.spawned_entities() {
            let Some(old) = old.get(&entity.id) else {
                changes.added.push(entity.id);
                continue;
            };
            if old.instance != entity.instance {
                // The entities of the instance are others: the game spawns it again.
                changes.added.push(entity.id);
                continue;
            }
            kept.insert(entity.id);
            changes
                .edit
                .changed
                .extend(EntityEdit::between(old, entity));
        }
        let gone = before.spawned_entities().into_iter();
        changes.removed = gone
            .map(|entity| entity.id)
            .filter(|id| !kept.contains(id))
            .collect();
        changes
    }

    /// Whether nothing changed.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.edit.is_empty() && self.added.is_empty() && self.removed.is_empty()
    }
}

/// The entities that the spawner spawns of `scene`, by id.
fn spawned(scene: &SceneDocument) -> HashMap<Uuid, &EntityData> {
    let entities = scene.spawned_entities().into_iter();
    entities.map(|entity| (entity.id, entity)).collect()
}

impl EntityEdit {
    /// The changes of an entity from `before` to `after`, two versions of the same entity;
    /// `None` when none of the parts of an [`EntityEdit`] changed. Whether it is enabled,
    /// and the scene of an instance, are not parts of it: they add or remove entities in the
    /// running game ([`SceneChanges`]).
    #[must_use]
    pub fn between(before: &EntityData, after: &EntityData) -> Option<Self> {
        let mut edit = Self::new(after.id);
        edit.name = (before.name != after.name).then(|| after.name.clone());
        edit.parent = (before.parent != after.parent).then_some(after.parent);
        edit.tags = (before.tags != after.tags).then(|| after.tags.clone());
        edit.set_transform(&before.transform, &after.transform);
        for (name, data) in &after.components {
            let patch = match before.components.get(name) {
                Some(old) if old == data => continue,
                Some(old) => merge_patch(old.as_json(), data.as_json()),
                None => data.as_json().clone(),
            };
            edit.set.insert(name.clone(), patch);
        }
        let removed = before.components.keys();
        let removed = removed.filter(|name| !after.components.contains_key(*name));
        edit.remove = removed.cloned().collect();
        (!edit.is_empty()).then_some(edit)
    }

    /// The edit of the entity `id` whose transform went from `before` to `after`; `None`
    /// when it is the same.
    #[must_use]
    pub fn of_transform(id: Uuid, before: &Transform, after: &Transform) -> Option<Self> {
        let mut edit = Self::new(id);
        edit.set_transform(before, after);
        edit.moves().then_some(edit)
    }

    /// Takes the parts of the transform that differ between `before` and `after`.
    fn set_transform(&mut self, before: &Transform, after: &Transform) {
        self.position = (before.position != after.position).then_some(after.position);
        self.rotation = (before.rotation != after.rotation).then_some(after.rotation);
        self.scale = (before.scale != after.scale).then_some(after.scale);
    }
}
