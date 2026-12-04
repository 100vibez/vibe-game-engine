//! The command recorded by a gizmo drag.

use uuid::Uuid;
use vibe_core::Transform;
use vibe_scene::SceneDocument;

use super::Command;

/// The transform of one entity before a gizmo drag and after it.
#[derive(Debug, Clone, Copy)]
pub struct DraggedTransform {
    /// The entity.
    pub entity_id: Uuid,
    /// Its transform when the drag began.
    pub before: Transform,
    /// Its transform when the drag ended.
    pub after: Transform,
}

/// Sets the transforms of the entities of one gizmo drag from their values before the drag to
/// their values after it.
///
/// It never merges with another command, so that each drag is one undo step.
pub struct TransformDragCommand {
    description: String,
    changes: Vec<DraggedTransform>,
}

impl TransformDragCommand {
    /// Creates the command for a drag that made `changes`. `first_name` is the name of the
    /// first changed entity, for the description of a drag of one entity.
    pub fn new(first_name: &str, changes: Vec<DraggedTransform>) -> Self {
        let description = match changes.len() {
            1 => format!("Transform '{first_name}'"),
            count => format!("Transform {count} entities"),
        };
        Self {
            description,
            changes,
        }
    }

    /// Gives every entity the transform that `pick` chooses. Returns `false` when none of
    /// the entities exists.
    fn set(&self, scene: &mut SceneDocument, pick: fn(&DraggedTransform) -> Transform) -> bool {
        let mut any = false;
        for change in &self.changes {
            let Some(entity) = scene.get_entity_mut(change.entity_id) else {
                log::warn!(
                    "TransformDragCommand: entity {} not found",
                    change.entity_id
                );
                continue;
            };
            entity.transform = pick(change);
            any = true;
        }
        any
    }
}

impl Command for TransformDragCommand {
    fn description(&self) -> &str {
        &self.description
    }

    fn execute(&mut self, scene: &mut SceneDocument) -> bool {
        self.set(scene, |change| change.after)
    }

    fn undo(&mut self, scene: &mut SceneDocument) -> bool {
        self.set(scene, |change| change.before)
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

#[cfg(test)]
mod tests {
    use glam::Vec3;

    use super::*;

    fn moved(entity_id: Uuid) -> DraggedTransform {
        let after = Transform {
            position: Vec3::X,
            ..Transform::IDENTITY
        };
        DraggedTransform {
            entity_id,
            before: Transform::IDENTITY,
            after,
        }
    }

    #[test]
    fn the_description_names_one_entity_or_counts_several() {
        let (a, b) = (Uuid::new_v4(), Uuid::new_v4());
        let one = TransformDragCommand::new("Cube", vec![moved(a)]);
        assert_eq!(one.description(), "Transform 'Cube'");
        let two = TransformDragCommand::new("Cube", vec![moved(a), moved(b)]);
        assert_eq!(two.description(), "Transform 2 entities");
    }

    #[test]
    fn execute_and_undo_set_every_entity_that_still_exists() {
        let mut scene = SceneDocument::new("Test");
        let kept = scene.create_entity("Kept");
        let gone = Uuid::new_v4();
        let mut command = TransformDragCommand::new("Kept", vec![moved(gone), moved(kept)]);
        let position = |scene: &SceneDocument| {
            scene
                .get_entity(kept)
                .map(|entity| entity.transform.position)
        };

        assert!(command.execute(&mut scene));
        assert_eq!(position(&scene), Some(Vec3::X));
        assert!(command.undo(&mut scene));
        assert_eq!(position(&scene), Some(Vec3::ZERO));

        let mut none = TransformDragCommand::new("Gone", vec![moved(gone)]);
        assert!(!none.execute(&mut scene), "no entity exists");
    }
}
