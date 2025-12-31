//! Transform change command.
//!
//! Command for modifying entity transforms with merge support.

use uuid::Uuid;
use vibe_scene::SceneDocument;

use super::Command;

pub struct TransformChangeCommand {
    description: String,
    /// The entity being modified.
    target_entity_id: Uuid,
    /// Original position before the change.
    old_position: [f32; 3],
    /// Original rotation before the change (quaternion: x, y, z, w).
    old_rotation: [f32; 4],
    /// Original scale before the change.
    old_scale: [f32; 3],
    /// New position after the change.
    new_position: [f32; 3],
    /// New rotation after the change (quaternion: x, y, z, w).
    new_rotation: [f32; 4],
    /// New scale after the change.
    new_scale: [f32; 3],
}

impl TransformChangeCommand {
    /// Creates a new transform change command.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        entity_id: Uuid,
        entity_name: &str,
        old_position: [f32; 3],
        old_rotation: [f32; 4],
        old_scale: [f32; 3],
        new_position: [f32; 3],
        new_rotation: [f32; 4],
        new_scale: [f32; 3],
    ) -> Self {
        Self {
            description: format!("Transform '{}'", entity_name),
            target_entity_id: entity_id,
            old_position,
            old_rotation,
            old_scale,
            new_position,
            new_rotation,
            new_scale,
        }
    }

    /// Creates a command for just position change.
    pub fn position_change(
        entity_id: Uuid,
        entity_name: &str,
        old_position: [f32; 3],
        new_position: [f32; 3],
        current_rotation: [f32; 4],
        current_scale: [f32; 3],
    ) -> Self {
        Self::new(
            entity_id,
            entity_name,
            old_position,
            current_rotation,
            current_scale,
            new_position,
            current_rotation,
            current_scale,
        )
    }

    /// Creates a command for just rotation change.
    pub fn rotation_change(
        entity_id: Uuid,
        entity_name: &str,
        current_position: [f32; 3],
        old_rotation: [f32; 4],
        new_rotation: [f32; 4],
        current_scale: [f32; 3],
    ) -> Self {
        Self::new(
            entity_id,
            entity_name,
            current_position,
            old_rotation,
            current_scale,
            current_position,
            new_rotation,
            current_scale,
        )
    }

    /// Creates a command for just scale change.
    pub fn scale_change(
        entity_id: Uuid,
        entity_name: &str,
        current_position: [f32; 3],
        current_rotation: [f32; 4],
        old_scale: [f32; 3],
        new_scale: [f32; 3],
    ) -> Self {
        Self::new(
            entity_id,
            entity_name,
            current_position,
            current_rotation,
            old_scale,
            current_position,
            current_rotation,
            new_scale,
        )
    }
}

impl Command for TransformChangeCommand {
    fn description(&self) -> &str {
        &self.description
    }

    fn execute(&mut self, scene: &mut SceneDocument) -> bool {
        if let Some(entity) = scene.get_entity_mut(self.target_entity_id) {
            entity.transform.position = glam::Vec3::new(
                self.new_position[0],
                self.new_position[1],
                self.new_position[2],
            );
            entity.transform.rotation = glam::Quat::from_xyzw(
                self.new_rotation[0],
                self.new_rotation[1],
                self.new_rotation[2],
                self.new_rotation[3],
            );
            entity.transform.scale =
                glam::Vec3::new(self.new_scale[0], self.new_scale[1], self.new_scale[2]);

            log::debug!(
                "Applied transform to entity {:?}: pos={:?}, rot={:?}, scale={:?}",
                self.target_entity_id,
                self.new_position,
                self.new_rotation,
                self.new_scale
            );
            true
        } else {
            log::warn!(
                "TransformChangeCommand: entity {:?} not found",
                self.target_entity_id
            );
            false
        }
    }

    fn undo(&mut self, scene: &mut SceneDocument) -> bool {
        if let Some(entity) = scene.get_entity_mut(self.target_entity_id) {
            entity.transform.position = glam::Vec3::new(
                self.old_position[0],
                self.old_position[1],
                self.old_position[2],
            );
            entity.transform.rotation = glam::Quat::from_xyzw(
                self.old_rotation[0],
                self.old_rotation[1],
                self.old_rotation[2],
                self.old_rotation[3],
            );
            entity.transform.scale =
                glam::Vec3::new(self.old_scale[0], self.old_scale[1], self.old_scale[2]);

            log::debug!(
                "Undid transform on entity {:?}: pos={:?}, rot={:?}, scale={:?}",
                self.target_entity_id,
                self.old_position,
                self.old_rotation,
                self.old_scale
            );
            true
        } else {
            log::warn!(
                "TransformChangeCommand undo: entity {:?} not found",
                self.target_entity_id
            );
            false
        }
    }

    fn can_merge(&self, other: &dyn Command) -> bool {
        // Can merge if it's the same type and same entity
        if let Some(other_entity_id) = other.entity_id() {
            other_entity_id == self.target_entity_id && other.description().starts_with("Transform")
        } else {
            false
        }
    }

    fn merge(&mut self, other: Box<dyn Command>) {
        // When merging, we keep the original "old" values but take the new "new" values
        // This is safe because we check can_merge first
        if let Some(other_transform) = other.as_any().downcast_ref::<TransformChangeCommand>() {
            self.new_position = other_transform.new_position;
            self.new_rotation = other_transform.new_rotation;
            self.new_scale = other_transform.new_scale;
        }
    }

    fn entity_id(&self) -> Option<Uuid> {
        Some(self.target_entity_id)
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

