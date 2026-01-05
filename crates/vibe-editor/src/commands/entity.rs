//! Entity lifecycle commands.
//!
//! Commands for creating, deleting, and renaming entities.

#![allow(dead_code)]

use uuid::Uuid;
use vibe_scene::{EntityData, SceneDocument};

use super::Command;

// ----------------------------------------------------------------------------
// CreateEntityCommand
// ----------------------------------------------------------------------------

/// Command to create a new entity in the scene.
pub struct CreateEntityCommand {
    description: String,
    /// The name for the new entity.
    entity_name: String,
    /// The parent entity ID, if any.
    parent_id: Option<Uuid>,
    /// The created entity data (stored after execution for undo).
    created_entity: Option<EntityData>,
}

impl CreateEntityCommand {
    /// Creates a new command to create an entity.
    pub fn new(name: String) -> Self {
        Self {
            description: format!("Create entity '{}'", name),
            entity_name: name,
            parent_id: None,
            created_entity: None,
        }
    }

    /// Creates a new command to create a child entity.
    pub fn with_parent(name: String, parent_id: Uuid) -> Self {
        Self {
            description: format!("Create child entity '{}'", name),
            entity_name: name,
            parent_id: Some(parent_id),
            created_entity: None,
        }
    }

    /// Returns the ID of the created entity, if it has been created.
    pub fn created_entity_id(&self) -> Option<Uuid> {
        self.created_entity.as_ref().map(|e| e.id)
    }
}

impl Command for CreateEntityCommand {
    fn description(&self) -> &str {
        &self.description
    }

    fn execute(&mut self, scene: &mut SceneDocument) -> bool {
        let entity = if let Some(parent_id) = self.parent_id {
            EntityData::new(&self.entity_name).with_parent(parent_id)
        } else {
            EntityData::new(&self.entity_name)
        };

        let created = entity.clone();
        scene.add_entity(entity);
        self.created_entity = Some(created);

        log::info!("Created entity: {}", self.entity_name);
        true
    }

    fn undo(&mut self, scene: &mut SceneDocument) -> bool {
        if let Some(ref entity) = self.created_entity {
            scene.remove_entity(entity.id);
            log::info!("Undid create entity: {}", self.entity_name);
            true
        } else {
            log::warn!("Cannot undo CreateEntityCommand: no entity was created");
            false
        }
    }

    fn entity_id(&self) -> Option<Uuid> {
        self.created_entity.as_ref().map(|e| e.id)
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

// ----------------------------------------------------------------------------
// DeleteEntityCommand
// ----------------------------------------------------------------------------

/// Command to delete an entity from the scene.
pub struct DeleteEntityCommand {
    description: String,
    /// The ID of the entity to delete.
    target_entity_id: Uuid,
    /// The deleted entity data (stored for undo).
    deleted_entities: Vec<EntityData>,
}

impl DeleteEntityCommand {
    /// Creates a new command to delete an entity and its children.
    pub fn new(entity_id: Uuid, entity_name: &str) -> Self {
        Self {
            description: format!("Delete entity '{}'", entity_name),
            target_entity_id: entity_id,
            deleted_entities: Vec::new(),
        }
    }
}

impl Command for DeleteEntityCommand {
    fn description(&self) -> &str {
        &self.description
    }

    fn execute(&mut self, scene: &mut SceneDocument) -> bool {
        // Remove the entity and all its descendants
        let removed = scene.remove_entity_recursive(self.target_entity_id);

        if removed.is_empty() {
            log::warn!(
                "DeleteEntityCommand: entity {:?} not found",
                self.target_entity_id
            );
            return false;
        }

        self.deleted_entities = removed;
        log::info!(
            "Deleted {} entities (root: {:?})",
            self.deleted_entities.len(),
            self.target_entity_id
        );
        true
    }

    fn undo(&mut self, scene: &mut SceneDocument) -> bool {
        if self.deleted_entities.is_empty() {
            log::warn!("Cannot undo DeleteEntityCommand: no entities were deleted");
            return false;
        }

        // Re-add entities in the order they were removed
        // (which preserves parent-child relationships since parents are listed first)
        for entity in self.deleted_entities.drain(..) {
            scene.add_entity(entity);
        }

        log::info!("Undid delete entity: {:?}", self.target_entity_id);
        true
    }

    fn entity_id(&self) -> Option<Uuid> {
        Some(self.target_entity_id)
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

// ----------------------------------------------------------------------------
// TransformChangeCommand
// ----------------------------------------------------------------------------

/// Command to change an entity's transform.
///
/// This command supports merging to batch rapid changes during dragging.
pub struct RenameEntityCommand {
    description: String,
    /// The entity being renamed.
    target_entity_id: Uuid,
    /// The old name.
    old_name: String,
    /// The new name.
    new_name: String,
}

impl RenameEntityCommand {
    /// Creates a new rename command.
    pub fn new(entity_id: Uuid, old_name: String, new_name: String) -> Self {
        Self {
            description: format!("Rename '{}' to '{}'", old_name, new_name),
            target_entity_id: entity_id,
            old_name,
            new_name,
        }
    }
}

impl Command for RenameEntityCommand {
    fn description(&self) -> &str {
        &self.description
    }

    fn execute(&mut self, scene: &mut SceneDocument) -> bool {
        if let Some(entity) = scene.get_entity_mut(self.target_entity_id) {
            entity.name = self.new_name.clone();
            log::info!(
                "Renamed entity {:?}: '{}' -> '{}'",
                self.target_entity_id,
                self.old_name,
                self.new_name
            );
            true
        } else {
            log::warn!(
                "RenameEntityCommand: entity {:?} not found",
                self.target_entity_id
            );
            false
        }
    }

    fn undo(&mut self, scene: &mut SceneDocument) -> bool {
        if let Some(entity) = scene.get_entity_mut(self.target_entity_id) {
            entity.name = self.old_name.clone();
            log::info!(
                "Undid rename on entity {:?}: '{}' -> '{}'",
                self.target_entity_id,
                self.new_name,
                self.old_name
            );
            true
        } else {
            log::warn!(
                "RenameEntityCommand undo: entity {:?} not found",
                self.target_entity_id
            );
            false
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

    #[test]
    fn test_create_entity_command() {
        let mut scene = SceneDocument::new("Test");
        let mut cmd = CreateEntityCommand::new("Player".to_string());

        assert!(cmd.execute(&mut scene));
        assert_eq!(scene.entity_count(), 1);

        let entity_id = cmd.created_entity_id().expect("should have entity id");
        let entity = scene.get_entity(entity_id).expect("should find entity");
        assert_eq!(entity.name, "Player");
    }

    #[test]
    fn test_create_entity_undo() {
        let mut scene = SceneDocument::new("Test");
        let mut cmd = CreateEntityCommand::new("Player".to_string());

        cmd.execute(&mut scene);
        assert_eq!(scene.entity_count(), 1);

        assert!(cmd.undo(&mut scene));
        assert_eq!(scene.entity_count(), 0);
    }

    #[test]
    fn test_create_entity_redo() {
        let mut scene = SceneDocument::new("Test");
        let mut cmd = CreateEntityCommand::new("Player".to_string());

        cmd.execute(&mut scene);
        let _entity_id = cmd.created_entity_id().unwrap();
        cmd.undo(&mut scene);
        assert_eq!(scene.entity_count(), 0);

        // Re-execute (redo)
        assert!(cmd.execute(&mut scene));
        assert_eq!(scene.entity_count(), 1);
    }

    #[test]
    fn test_create_entity_with_parent() {
        let mut scene = SceneDocument::new("Test");

        // Create parent first
        let mut parent_cmd = CreateEntityCommand::new("Parent".to_string());
        parent_cmd.execute(&mut scene);
        let parent_id = parent_cmd.created_entity_id().unwrap();

        // Create child with parent
        let mut child_cmd = CreateEntityCommand::with_parent("Child".to_string(), parent_id);
        child_cmd.execute(&mut scene);

        assert_eq!(scene.entity_count(), 2);
        let child_id = child_cmd.created_entity_id().unwrap();
        let child = scene.get_entity(child_id).unwrap();
        assert_eq!(child.parent, Some(parent_id));
    }

    #[test]
    fn test_delete_entity_command() {
        let mut scene = SceneDocument::new("Test");

        // Create an entity first
        let mut create_cmd = CreateEntityCommand::new("Target".to_string());
        create_cmd.execute(&mut scene);
        let entity_id = create_cmd.created_entity_id().unwrap();

        // Delete it
        let mut delete_cmd = DeleteEntityCommand::new(entity_id, "Target");
        assert!(delete_cmd.execute(&mut scene));
        assert_eq!(scene.entity_count(), 0);
    }

    #[test]
    fn test_delete_entity_undo() {
        let mut scene = SceneDocument::new("Test");

        let mut create_cmd = CreateEntityCommand::new("Target".to_string());
        create_cmd.execute(&mut scene);
        let entity_id = create_cmd.created_entity_id().unwrap();

        let mut delete_cmd = DeleteEntityCommand::new(entity_id, "Target");
        delete_cmd.execute(&mut scene);
        assert_eq!(scene.entity_count(), 0);

        // Undo the delete
        assert!(delete_cmd.undo(&mut scene));
        assert_eq!(scene.entity_count(), 1);

        let restored = scene
            .get_entity(entity_id)
            .expect("entity should be restored");
        assert_eq!(restored.name, "Target");
    }

    #[test]
    fn test_delete_nonexistent_entity() {
        let mut scene = SceneDocument::new("Test");
        let fake_id = Uuid::new_v4();

        let mut delete_cmd = DeleteEntityCommand::new(fake_id, "Fake");
        assert!(!delete_cmd.execute(&mut scene));
    }

    #[test]
    fn test_rename_entity_command() {
        let mut scene = SceneDocument::new("Test");

        let mut create_cmd = CreateEntityCommand::new("OldName".to_string());
        create_cmd.execute(&mut scene);
        let entity_id = create_cmd.created_entity_id().unwrap();

        let mut rename_cmd =
            RenameEntityCommand::new(entity_id, "OldName".to_string(), "NewName".to_string());
        assert!(rename_cmd.execute(&mut scene));

        let entity = scene.get_entity(entity_id).unwrap();
        assert_eq!(entity.name, "NewName");
    }

    #[test]
    fn test_rename_entity_undo() {
        let mut scene = SceneDocument::new("Test");

        let mut create_cmd = CreateEntityCommand::new("OldName".to_string());
        create_cmd.execute(&mut scene);
        let entity_id = create_cmd.created_entity_id().unwrap();

        let mut rename_cmd =
            RenameEntityCommand::new(entity_id, "OldName".to_string(), "NewName".to_string());
        rename_cmd.execute(&mut scene);
        assert!(rename_cmd.undo(&mut scene));

        let entity = scene.get_entity(entity_id).unwrap();
        assert_eq!(entity.name, "OldName");
    }

    #[test]
    fn test_rename_nonexistent_entity() {
        let mut scene = SceneDocument::new("Test");
        let fake_id = Uuid::new_v4();

        let mut rename_cmd =
            RenameEntityCommand::new(fake_id, "Old".to_string(), "New".to_string());
        assert!(!rename_cmd.execute(&mut scene));
    }

    #[test]
    fn test_command_descriptions() {
        let create_cmd = CreateEntityCommand::new("Player".to_string());
        assert!(create_cmd.description().contains("Player"));

        let delete_cmd = DeleteEntityCommand::new(Uuid::new_v4(), "Enemy");
        assert!(delete_cmd.description().contains("Enemy"));

        let rename_cmd =
            RenameEntityCommand::new(Uuid::new_v4(), "Old".to_string(), "New".to_string());
        assert!(rename_cmd.description().contains("Old"));
        assert!(rename_cmd.description().contains("New"));
    }
}
