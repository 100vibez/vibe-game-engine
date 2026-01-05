//! Component modification commands.
//!
//! Commands for adding and removing components from entities.

#![allow(dead_code)]

use uuid::Uuid;
use vibe_scene::{ComponentData, SceneDocument};

use super::Command;

pub struct AddComponentCommand {
    description: String,
    /// The entity to add the component to.
    target_entity_id: Uuid,
    /// The component name (type name).
    component_name: String,
    /// The component data.
    component_data: ComponentData,
}

impl AddComponentCommand {
    /// Creates a new add component command.
    pub fn new(
        entity_id: Uuid,
        entity_name: &str,
        component_name: String,
        component_data: ComponentData,
    ) -> Self {
        Self {
            description: format!("Add {} to '{}'", component_name, entity_name),
            target_entity_id: entity_id,
            component_name,
            component_data,
        }
    }
}

impl Command for AddComponentCommand {
    fn description(&self) -> &str {
        &self.description
    }

    fn execute(&mut self, scene: &mut SceneDocument) -> bool {
        if let Some(entity) = scene.get_entity_mut(self.target_entity_id) {
            entity
                .components
                .insert(self.component_name.clone(), self.component_data.clone());
            log::info!(
                "Added component '{}' to entity {:?}",
                self.component_name,
                self.target_entity_id
            );
            true
        } else {
            log::warn!(
                "AddComponentCommand: entity {:?} not found",
                self.target_entity_id
            );
            false
        }
    }

    fn undo(&mut self, scene: &mut SceneDocument) -> bool {
        if let Some(entity) = scene.get_entity_mut(self.target_entity_id) {
            entity.components.remove(&self.component_name);
            log::info!(
                "Undid add component '{}' from entity {:?}",
                self.component_name,
                self.target_entity_id
            );
            true
        } else {
            log::warn!(
                "AddComponentCommand undo: entity {:?} not found",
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

// ----------------------------------------------------------------------------
// RemoveComponentCommand
// ----------------------------------------------------------------------------

/// Command to remove a component from an entity.
pub struct RemoveComponentCommand {
    description: String,
    /// The entity to remove the component from.
    target_entity_id: Uuid,
    /// The component name (type name).
    component_name: String,
    /// The removed component data (stored for undo).
    removed_data: Option<ComponentData>,
}

impl RemoveComponentCommand {
    /// Creates a new remove component command.
    pub fn new(entity_id: Uuid, entity_name: &str, component_name: String) -> Self {
        Self {
            description: format!("Remove {} from '{}'", component_name, entity_name),
            target_entity_id: entity_id,
            component_name,
            removed_data: None,
        }
    }
}

impl Command for RemoveComponentCommand {
    fn description(&self) -> &str {
        &self.description
    }

    fn execute(&mut self, scene: &mut SceneDocument) -> bool {
        if let Some(entity) = scene.get_entity_mut(self.target_entity_id) {
            if let Some(data) = entity.components.remove(&self.component_name) {
                self.removed_data = Some(data);
                log::info!(
                    "Removed component '{}' from entity {:?}",
                    self.component_name,
                    self.target_entity_id
                );
                true
            } else {
                log::warn!(
                    "RemoveComponentCommand: component '{}' not found on entity {:?}",
                    self.component_name,
                    self.target_entity_id
                );
                false
            }
        } else {
            log::warn!(
                "RemoveComponentCommand: entity {:?} not found",
                self.target_entity_id
            );
            false
        }
    }

    fn undo(&mut self, scene: &mut SceneDocument) -> bool {
        if let Some(data) = self.removed_data.take() {
            if let Some(entity) = scene.get_entity_mut(self.target_entity_id) {
                entity.components.insert(self.component_name.clone(), data);
                log::info!(
                    "Undid remove component '{}' on entity {:?}",
                    self.component_name,
                    self.target_entity_id
                );
                return true;
            }
        }
        log::warn!(
            "RemoveComponentCommand undo: could not restore component '{}'",
            self.component_name
        );
        false
    }

    fn entity_id(&self) -> Option<Uuid> {
        Some(self.target_entity_id)
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}
