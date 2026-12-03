//! Asset-related commands.
//!
//! The command that adds a model to a scene.

use uuid::Uuid;
use vibe_scene::{ComponentData, EntityData, SceneDocument};

use super::Command;

/// Command to add a model to the scene by dropping its file.
///
/// It creates an entity with a `Mesh` component that names the file, at the given position.
pub struct AddAssetToSceneCommand {
    description: String,
    /// Path to the asset being added.
    asset_path: std::path::PathBuf,
    /// Position in world space where the entity should be placed.
    position: [f32; 3],
    /// Created entity data (stored after execution for undo).
    created_entities: Vec<EntityData>,
}

impl AddAssetToSceneCommand {
    /// Creates a command that adds the model file `asset_path` at `position` in world space.
    pub fn new(asset_path: std::path::PathBuf, position: [f32; 3]) -> Self {
        let asset_name = asset_path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Asset")
            .to_string();

        Self {
            description: format!("Add mesh '{asset_name}'"),
            asset_path,
            position,
            created_entities: Vec::new(),
        }
    }

    /// Creates an entity for a mesh asset.
    fn create_mesh_entity(&self) -> EntityData {
        let name = self
            .asset_path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Mesh")
            .to_string();

        let mut entity = EntityData::new(&name);
        entity.transform.position =
            glam::Vec3::new(self.position[0], self.position[1], self.position[2]);

        // Add Mesh component with asset path reference
        let mesh_data = ComponentData::from_value(&serde_json::json!({
            "path": self.asset_path.to_string_lossy()
        }))
        .unwrap_or_else(|_| ComponentData::from(serde_json::json!({})));

        entity.components.insert("Mesh".to_string(), mesh_data);

        // Add a Material component so the entity renders with a visible color
        // (The current entity renderer uses Material for coloring - mesh loading TBD)
        let material_data = ComponentData::from_value(&serde_json::json!({
            "color": [0.2, 0.6, 0.8, 1.0]  // Blue tint to indicate mesh placeholder
        }))
        .unwrap_or_else(|_| ComponentData::from(serde_json::json!({})));

        entity
            .components
            .insert("Material".to_string(), material_data);

        entity
    }
}

impl Command for AddAssetToSceneCommand {
    fn description(&self) -> &str {
        &self.description
    }

    fn execute(&mut self, scene: &mut SceneDocument) -> bool {
        let entities = vec![self.create_mesh_entity()];

        // Add all entities to the scene
        for entity in &entities {
            scene.add_entity(entity.clone());
        }

        self.created_entities = entities;
        log::info!(
            "Added {} entities from asset '{}'",
            self.created_entities.len(),
            self.asset_path.display()
        );
        true
    }

    fn undo(&mut self, scene: &mut SceneDocument) -> bool {
        if self.created_entities.is_empty() {
            log::warn!("Cannot undo AddAssetToSceneCommand: no entities were created");
            return false;
        }

        // Remove all created entities in reverse order
        for entity in self.created_entities.iter().rev() {
            scene.remove_entity(entity.id);
        }

        log::info!(
            "Undid add asset: removed {} entities",
            self.created_entities.len()
        );
        true
    }

    fn entity_id(&self) -> Option<Uuid> {
        self.created_entities.first().map(|e| e.id)
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{
        CreateEntityCommand, DeleteEntityCommand, PasteEntitiesCommand, RenameEntityCommand,
    };

    #[test]
    fn test_create_entity_command() {
        let mut scene = SceneDocument::new("Test Scene");
        let mut cmd = CreateEntityCommand::new("TestEntity".to_string());

        // Execute
        assert!(cmd.execute(&mut scene));
        assert_eq!(scene.entity_count(), 1);
        assert!(cmd.entity_id().is_some());

        let entity_id = cmd.entity_id().unwrap();
        assert!(scene.get_entity(entity_id).is_some());
        assert_eq!(scene.get_entity(entity_id).unwrap().name, "TestEntity");

        // Undo
        assert!(cmd.undo(&mut scene));
        assert_eq!(scene.entity_count(), 0);
        assert!(scene.get_entity(entity_id).is_none());
    }

    #[test]
    fn test_delete_entity_command() {
        let mut scene = SceneDocument::new("Test Scene");
        let entity_id = scene.create_entity("ToDelete");

        let mut cmd = DeleteEntityCommand::new(entity_id, "ToDelete");

        // Execute
        assert!(cmd.execute(&mut scene));
        assert_eq!(scene.entity_count(), 0);

        // Undo
        assert!(cmd.undo(&mut scene));
        assert_eq!(scene.entity_count(), 1);
        assert!(scene.get_entity(entity_id).is_some());
    }

    #[test]
    fn test_delete_entity_with_children() {
        let mut scene = SceneDocument::new("Test Scene");
        let parent_id = scene.create_entity("Parent");
        let _child1 = scene.create_child_entity(parent_id, "Child1").unwrap();
        let _child2 = scene.create_child_entity(parent_id, "Child2").unwrap();

        assert_eq!(scene.entity_count(), 3);

        let mut cmd = DeleteEntityCommand::new(parent_id, "Parent");

        // Execute - should delete parent and children
        assert!(cmd.execute(&mut scene));
        assert_eq!(scene.entity_count(), 0);

        // Undo - should restore all three
        assert!(cmd.undo(&mut scene));
        assert_eq!(scene.entity_count(), 3);
    }

    #[test]
    fn test_rename_entity_command() {
        let mut scene = SceneDocument::new("Test Scene");
        let entity_id = scene.create_entity("OldName");

        let mut cmd =
            RenameEntityCommand::new(entity_id, "OldName".to_string(), "NewName".to_string());

        // Execute
        assert!(cmd.execute(&mut scene));
        assert_eq!(scene.get_entity(entity_id).unwrap().name, "NewName");

        // Undo
        assert!(cmd.undo(&mut scene));
        assert_eq!(scene.get_entity(entity_id).unwrap().name, "OldName");
    }

    #[test]
    fn test_paste_entities_command() {
        let mut scene = SceneDocument::new("Test Scene");

        // Create entities to paste
        let entity1 = EntityData::new("PastedEntity1");
        let entity1_id = entity1.id;
        let entity2 = EntityData::new("PastedEntity2");
        let entity2_id = entity2.id;

        let mut cmd = PasteEntitiesCommand::new(vec![entity1, entity2]);

        // Execute
        assert!(cmd.execute(&mut scene));
        assert_eq!(scene.entity_count(), 2);
        assert!(scene.get_entity(entity1_id).is_some());
        assert!(scene.get_entity(entity2_id).is_some());
        assert_eq!(scene.get_entity(entity1_id).unwrap().name, "PastedEntity1");

        // Undo
        assert!(cmd.undo(&mut scene));
        assert_eq!(scene.entity_count(), 0);
        assert!(scene.get_entity(entity1_id).is_none());
        assert!(scene.get_entity(entity2_id).is_none());
    }

    #[test]
    fn test_paste_entities_with_hierarchy() {
        let mut scene = SceneDocument::new("Test Scene");

        // Create parent and child entities
        let parent = EntityData::new("Parent");
        let parent_id = parent.id;
        let child = EntityData::new("Child").with_parent(parent_id);
        let child_id = child.id;

        let mut cmd = PasteEntitiesCommand::new(vec![parent, child]);

        // Execute
        assert!(cmd.execute(&mut scene));
        assert_eq!(scene.entity_count(), 2);

        // Verify hierarchy is preserved
        let child_entity = scene.get_entity(child_id).unwrap();
        assert_eq!(child_entity.parent, Some(parent_id));

        // Undo
        assert!(cmd.undo(&mut scene));
        assert_eq!(scene.entity_count(), 0);
    }

    #[test]
    fn test_paste_empty_entities() {
        let mut scene = SceneDocument::new("Test Scene");
        let mut cmd = PasteEntitiesCommand::new(vec![]);

        // Execute with empty entities should fail
        assert!(!cmd.execute(&mut scene));
        assert_eq!(scene.entity_count(), 0);
    }
}
