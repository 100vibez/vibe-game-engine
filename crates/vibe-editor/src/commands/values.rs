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

/// Sets the values of an entity, and puts back the old ones on undo.
///
/// Commands that carry the same drag id, on the same entity, merge into one undo step: the
/// frames of one drag on a field are one change for the user.
pub struct SetEntityValuesCommand {
    description: String,
    entity_id: Uuid,
    before: EntityValues,
    after: EntityValues,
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
        Self {
            description,
            entity_id,
            before,
            after,
            drag,
        }
    }

    fn set(&self, scene: &mut SceneDocument, values: &EntityValues) -> bool {
        let Some(entity) = scene.get_entity_mut(self.entity_id) else {
            log::warn!(
                "SetEntityValuesCommand: entity {} not found",
                self.entity_id
            );
            return false;
        };
        values.apply_to(entity);
        true
    }
}

impl Command for SetEntityValuesCommand {
    fn description(&self) -> &str {
        &self.description
    }

    fn execute(&mut self, scene: &mut SceneDocument) -> bool {
        self.set(scene, &self.after)
    }

    fn undo(&mut self, scene: &mut SceneDocument) -> bool {
        self.set(scene, &self.before)
    }

    fn can_merge(&self, other: &dyn Command) -> bool {
        let Some(other) = other.as_any().downcast_ref::<Self>() else {
            return false;
        };
        self.drag.is_some() && self.drag == other.drag && self.entity_id == other.entity_id
    }

    fn merge(&mut self, other: Box<dyn Command>) {
        if let Some(other) = other.as_any().downcast_ref::<Self>() {
            self.after = other.after.clone();
        }
    }

    fn entity_id(&self) -> Option<Uuid> {
        Some(self.entity_id)
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}
