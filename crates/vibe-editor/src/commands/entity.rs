//! Entity lifecycle commands.
//!
//! Commands for creating, deleting, and renaming entities.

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

