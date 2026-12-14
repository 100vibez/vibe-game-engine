//! The command that changes the values of an entity: its Enabled flag, its transform, its
//! tags and its components.

use uuid::Uuid;
use vibe_core::Transform;
use vibe_scene::{Components, EntityData, SceneDocument};

use super::Command;

/// The values of an entity that [`SetEntityValuesCommand`] changes.
#[derive(Debug, Clone)]
pub struct EntityValues {
    /// Whether the entity is enabled.
    pub enabled: bool,
    /// The local transform.
    pub transform: Transform,
    /// The tags, in their order.
    pub tags: Vec<String>,
    /// The components, keyed by name.
    pub components: Components,
}

impl EntityValues {
    /// The values of `entity`.
    pub fn of(entity: &EntityData) -> Self {
        Self {
            enabled: entity.enabled,
            transform: entity.transform,
            tags: entity.tags.clone(),
            components: entity.components.clone(),
        }
    }

    /// Whether both hold the same values.
    pub fn same_as(&self, other: &Self) -> bool {
        let (a, b) = (&self.transform, &other.transform);
        self.enabled == other.enabled
            && self.tags == other.tags
            && a.position == b.position
            && a.rotation == b.rotation
            && a.scale == b.scale
            && self.components.len() == other.components.len()
            && self.components.iter().all(|(name, data)| {
                other
                    .components
                    .get(name)
                    .is_some_and(|other| other.0 == data.0)
            })
    }

    fn apply_to(&self, entity: &mut EntityData) {
        entity.enabled = self.enabled;
        entity.transform = self.transform;
        entity.tags.clone_from(&self.tags);
        entity.components.clone_from(&self.components);
    }
}

/// The values of one entity before and after a [`SetEntityValuesCommand`].
#[derive(Debug, Clone)]
struct EntityChange {
    entity_id: Uuid,
    before: EntityValues,
    after: EntityValues,
}

/// Sets the values of one entity or of several, and puts back the old ones on undo. A change
/// of several entities, as the Inspector makes for a selection of several, is one undo step.
///
/// Commands that carry the same drag id, on the same entities, merge into one undo step: the
/// frames of one drag on a field are one change for the user.
pub struct SetEntityValuesCommand {
    description: String,
    changes: Vec<EntityChange>,
    drag: Option<Uuid>,
}

impl SetEntityValuesCommand {
    /// Creates the command that changes the values of `entity_id` from `before` to `after`.
    pub fn new(
        description: String,
        entity_id: Uuid,
        before: EntityValues,
        after: EntityValues,
        drag: Option<Uuid>,
    ) -> Self {
        Self::of_entities(description, vec![(entity_id, before, after)], drag)
    }

    /// Creates the command that changes the values of each entity of `changes`, given as its
    /// id, its values before and its values after.
    pub fn of_entities(
        description: String,
        changes: Vec<(Uuid, EntityValues, EntityValues)>,
        drag: Option<Uuid>,
    ) -> Self {
        let changes = changes
            .into_iter()
            .map(|(entity_id, before, after)| EntityChange {
                entity_id,
                before,
                after,
            })
            .collect();
        Self {
            description,
            changes,
            drag,
        }
    }

    fn set(&self, scene: &mut SceneDocument, after: bool) -> bool {
        let mut all = true;
        for change in &self.changes {
            let Some(entity) = scene.get_entity_mut(change.entity_id) else {
                log::warn!(
                    "SetEntityValuesCommand: entity {} not found",
                    change.entity_id
                );
                all = false;
                continue;
            };
            let values = if after { &change.after } else { &change.before };
            values.apply_to(entity);
        }
        all
    }

    fn same_entities(&self, other: &Self) -> bool {
        self.changes.len() == other.changes.len()
            && self
                .changes
                .iter()
                .zip(&other.changes)
                .all(|(a, b)| a.entity_id == b.entity_id)
    }
}

impl Command for SetEntityValuesCommand {
    fn description(&self) -> &str {
        &self.description
    }

    fn execute(&mut self, scene: &mut SceneDocument) -> bool {
        self.set(scene, true)
    }

    fn undo(&mut self, scene: &mut SceneDocument) -> bool {
        self.set(scene, false)
    }

    fn can_merge(&self, other: &dyn Command) -> bool {
        let Some(other) = other.as_any().downcast_ref::<Self>() else {
            return false;
        };
        self.drag.is_some() && self.drag == other.drag && self.same_entities(other)
    }

    fn merge(&mut self, other: Box<dyn Command>) {
        let Some(other) = other.as_any().downcast_ref::<Self>() else {
            return;
        };
        for (own, new) in self.changes.iter_mut().zip(&other.changes) {
            own.after = new.after.clone();
        }
    }

    /// The entity changed, when the command changes one.
    fn entity_id(&self) -> Option<Uuid> {
        match self.changes.as_slice() {
            [one] => Some(one.entity_id),
            _ => None,
        }
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}
