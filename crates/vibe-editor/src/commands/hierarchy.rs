//! Hierarchy modification commands.
//!
//! Commands for reparenting entities and pasting copied entities.

use uuid::Uuid;
use vibe_scene::{EntityData, SceneDocument};

use super::Command;

/// Command to give an entity another parent, or none.
pub struct ReparentEntityCommand {
    description: String,
    /// The entity being reparented.
    target_entity_id: Uuid,
    /// The old parent (None for root entities).
    old_parent: Option<Uuid>,
    /// The new parent (None to make root).
    new_parent: Option<Uuid>,
}

impl ReparentEntityCommand {
    /// Creates a new reparent command.
    ///
    /// # Arguments
    ///
    /// * `entity_id` - The entity to reparent
    /// * `entity_name` - Display name for undo description
    /// * `old_parent` - The entity's current parent (None if root)
    /// * `new_parent` - The new parent (None to make root)
    pub fn new(
        entity_id: Uuid,
        entity_name: &str,
        old_parent: Option<Uuid>,
        new_parent: Option<Uuid>,
    ) -> Self {
        let new_parent_desc = new_parent.map_or("root", |_| "another entity");
        Self {
            description: format!("Reparent '{entity_name}' to {new_parent_desc}"),
            target_entity_id: entity_id,
            old_parent,
            new_parent,
        }
    }
}

impl Command for ReparentEntityCommand {
    fn description(&self) -> &str {
        &self.description
    }

    fn execute(&mut self, scene: &mut SceneDocument) -> bool {
        match scene.reparent_entity(self.target_entity_id, self.new_parent) {
            Ok(()) => {
                log::info!(
                    "Reparented entity {:?} to {:?}",
                    self.target_entity_id,
                    self.new_parent
                );
                true
            }
            Err(e) => {
                log::warn!("Failed to reparent entity: {e}");
                false
            }
        }
    }

    fn undo(&mut self, scene: &mut SceneDocument) -> bool {
        match scene.reparent_entity(self.target_entity_id, self.old_parent) {
            Ok(()) => {
                log::info!(
                    "Undid reparent: entity {:?} back to {:?}",
                    self.target_entity_id,
                    self.old_parent
                );
                true
            }
            Err(e) => {
                log::warn!("Failed to undo reparent: {e}");
                false
            }
        }
    }

    fn entity_id(&self) -> Option<Uuid> {
        Some(self.target_entity_id)
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

// ----------------------------------------------------------------------------
// PasteEntitiesCommand
// ----------------------------------------------------------------------------

/// Command to paste entities from the clipboard.
///
/// This command adds a set of pre-prepared entities to the scene.
/// The entities should already have new UUIDs and updated parent references.
pub struct PasteEntitiesCommand {
    description: String,
    /// The entities to paste.
    entities: Vec<EntityData>,
    /// Whether the entities have been added (for undo).
    added: bool,
}

impl PasteEntitiesCommand {
    /// Creates a new paste command with the prepared entities.
    ///
    /// The entities should already have:
    /// - New unique UUIDs
    /// - Updated parent references (pointing to new UUIDs)
    /// - Position offsets applied (if desired)
    pub fn new(entities: Vec<EntityData>) -> Self {
        let count = entities.len();
        let description = if count == 1 {
            "Paste 1 entity".to_string()
        } else {
            format!("Paste {} entities", count)
        };

        Self {
            description,
            entities,
            added: false,
        }
    }

    /// Returns the IDs of the entities that will be/were pasted.
    #[allow(dead_code)] // Unused; unused editor code is removed by issue #48
    pub fn pasted_entity_ids(&self) -> Vec<Uuid> {
        self.entities.iter().map(|e| e.id).collect()
    }
}

impl Command for PasteEntitiesCommand {
    fn description(&self) -> &str {
        &self.description
    }

    fn execute(&mut self, scene: &mut SceneDocument) -> bool {
        if self.entities.is_empty() {
            log::warn!("PasteEntitiesCommand: no entities to paste");
            return false;
        }

        // Add all entities to the scene
        for entity in &self.entities {
            scene.add_entity(entity.clone());
        }

        self.added = true;
        log::info!("Pasted {} entities", self.entities.len());
        true
    }

    fn undo(&mut self, scene: &mut SceneDocument) -> bool {
        if !self.added {
            log::warn!("Cannot undo PasteEntitiesCommand: entities were not added");
            return false;
        }

        // Remove all pasted entities (in reverse order to handle hierarchies properly)
        for entity in self.entities.iter().rev() {
            scene.remove_entity(entity.id);
        }

        self.added = false;
        log::info!("Undid paste of {} entities", self.entities.len());
        true
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}
