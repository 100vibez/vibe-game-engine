//! The command recorded by a gizmo drag.

use uuid::Uuid;
use vibe_core::Transform;
use vibe_scene::SceneDocument;

use super::Command;

/// Sets one entity's transform from its value before a drag to its value after it.
///
/// It never merges with another command, so that each drag is one undo step.
pub struct TransformDragCommand {
    description: String,
    entity_id: Uuid,
    before: Transform,
    after: Transform,
}

impl TransformDragCommand {
    /// Creates the command for a drag of `entity_id` (called `entity_name`) that changed its
    /// transform from `before` to `after`.
    pub fn new(entity_id: Uuid, entity_name: &str, before: Transform, after: Transform) -> Self {
        Self {
            description: format!("Transform '{entity_name}'"),
            entity_id,
            before,
            after,
        }
    }

    /// Gives the entity `transform`. Returns `false` when the entity does not exist.
    fn set(&self, scene: &mut SceneDocument, transform: Transform) -> bool {
        let Some(entity) = scene.get_entity_mut(self.entity_id) else {
            log::warn!("TransformDragCommand: entity {} not found", self.entity_id);
            return false;
        };
        entity.transform = transform;
        true
    }
}

impl Command for TransformDragCommand {
    fn description(&self) -> &str {
        &self.description
    }

    fn execute(&mut self, scene: &mut SceneDocument) -> bool {
        self.set(scene, self.after)
    }

    fn undo(&mut self, scene: &mut SceneDocument) -> bool {
        self.set(scene, self.before)
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}
