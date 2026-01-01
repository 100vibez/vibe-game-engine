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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::CreateEntityCommand;

    fn create_entity_with_transform(
        scene: &mut SceneDocument,
        name: &str,
        pos: [f32; 3],
    ) -> Uuid {
        let mut cmd = CreateEntityCommand::new(name.to_string());
        cmd.execute(scene);
        let id = cmd.created_entity_id().unwrap();

        // Set initial position
        if let Some(entity) = scene.get_entity_mut(id) {
            entity.transform.position = glam::Vec3::new(pos[0], pos[1], pos[2]);
        }
        id
    }

    #[test]
    fn test_transform_position_change() {
        let mut scene = SceneDocument::new("Test");
        let entity_id = create_entity_with_transform(&mut scene, "Player", [0.0, 0.0, 0.0]);

        let mut cmd = TransformChangeCommand::position_change(
            entity_id,
            "Player",
            [0.0, 0.0, 0.0],
            [5.0, 10.0, 15.0],
            [0.0, 0.0, 0.0, 1.0],
            [1.0, 1.0, 1.0],
        );

        assert!(cmd.execute(&mut scene));

        let entity = scene.get_entity(entity_id).unwrap();
        assert_eq!(entity.transform.position.x, 5.0);
        assert_eq!(entity.transform.position.y, 10.0);
        assert_eq!(entity.transform.position.z, 15.0);
    }

    #[test]
    fn test_transform_undo() {
        let mut scene = SceneDocument::new("Test");
        let entity_id = create_entity_with_transform(&mut scene, "Player", [1.0, 2.0, 3.0]);

        let mut cmd = TransformChangeCommand::position_change(
            entity_id,
            "Player",
            [1.0, 2.0, 3.0],
            [10.0, 20.0, 30.0],
            [0.0, 0.0, 0.0, 1.0],
            [1.0, 1.0, 1.0],
        );

        cmd.execute(&mut scene);
        assert!(cmd.undo(&mut scene));

        let entity = scene.get_entity(entity_id).unwrap();
        assert_eq!(entity.transform.position.x, 1.0);
        assert_eq!(entity.transform.position.y, 2.0);
        assert_eq!(entity.transform.position.z, 3.0);
    }

    #[test]
    fn test_transform_scale_change() {
        let mut scene = SceneDocument::new("Test");
        let entity_id = create_entity_with_transform(&mut scene, "Box", [0.0, 0.0, 0.0]);

        let mut cmd = TransformChangeCommand::scale_change(
            entity_id,
            "Box",
            [0.0, 0.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
            [1.0, 1.0, 1.0],
            [2.0, 3.0, 4.0],
        );

        assert!(cmd.execute(&mut scene));

        let entity = scene.get_entity(entity_id).unwrap();
        assert_eq!(entity.transform.scale.x, 2.0);
        assert_eq!(entity.transform.scale.y, 3.0);
        assert_eq!(entity.transform.scale.z, 4.0);
    }

    #[test]
    fn test_transform_merge() {
        let entity_id = Uuid::new_v4();

        let mut cmd1 = TransformChangeCommand::position_change(
            entity_id,
            "Player",
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
            [1.0, 1.0, 1.0],
        );

        let cmd2 = TransformChangeCommand::position_change(
            entity_id,
            "Player",
            [1.0, 0.0, 0.0],
            [5.0, 0.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
            [1.0, 1.0, 1.0],
        );

        // Should be able to merge
        assert!(cmd1.can_merge(&cmd2));

        // Merge
        cmd1.merge(Box::new(cmd2));

        // After merge, cmd1 should keep old values but take new values from cmd2
        assert_eq!(cmd1.old_position, [0.0, 0.0, 0.0]);
        assert_eq!(cmd1.new_position, [5.0, 0.0, 0.0]);
    }

    #[test]
    fn test_transform_no_merge_different_entities() {
        let entity1 = Uuid::new_v4();
        let entity2 = Uuid::new_v4();

        let cmd1 = TransformChangeCommand::position_change(
            entity1,
            "Player1",
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
            [1.0, 1.0, 1.0],
        );

        let cmd2 = TransformChangeCommand::position_change(
            entity2,
            "Player2",
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
            [1.0, 1.0, 1.0],
        );

        // Should NOT merge different entities
        assert!(!cmd1.can_merge(&cmd2));
    }

    #[test]
    fn test_transform_nonexistent_entity() {
        let mut scene = SceneDocument::new("Test");
        let fake_id = Uuid::new_v4();

        let mut cmd = TransformChangeCommand::position_change(
            fake_id,
            "Fake",
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
            [1.0, 1.0, 1.0],
        );

        assert!(!cmd.execute(&mut scene));
    }

    #[test]
    fn test_transform_full_change() {
        let mut scene = SceneDocument::new("Test");
        let entity_id = create_entity_with_transform(&mut scene, "Object", [0.0, 0.0, 0.0]);

        let mut cmd = TransformChangeCommand::new(
            entity_id,
            "Object",
            [0.0, 0.0, 0.0],         // old position
            [0.0, 0.0, 0.0, 1.0],    // old rotation
            [1.0, 1.0, 1.0],         // old scale
            [10.0, 20.0, 30.0],      // new position
            [0.0, 0.707, 0.0, 0.707], // new rotation (90 deg around Y)
            [2.0, 2.0, 2.0],         // new scale
        );

        assert!(cmd.execute(&mut scene));

        let entity = scene.get_entity(entity_id).unwrap();
        assert_eq!(entity.transform.position.x, 10.0);
        assert_eq!(entity.transform.position.y, 20.0);
        assert_eq!(entity.transform.position.z, 30.0);
        assert_eq!(entity.transform.scale.x, 2.0);
        assert_eq!(entity.transform.scale.y, 2.0);
        assert_eq!(entity.transform.scale.z, 2.0);
    }

    #[test]
    fn test_transform_description() {
        let cmd = TransformChangeCommand::position_change(
            Uuid::new_v4(),
            "MyEntity",
            [0.0, 0.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
            [1.0, 1.0, 1.0],
        );

        assert!(cmd.description().contains("MyEntity"));
        assert!(cmd.description().contains("Transform"));
    }
}
