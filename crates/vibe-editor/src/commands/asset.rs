//! Asset-related commands.
//!
//! Commands for adding assets to scenes (models, textures, etc.).

use std::path::PathBuf;

use uuid::Uuid;
use vibe_scene::{ComponentData, EntityData, SceneDocument};

use super::Command;

pub enum DroppedAssetKind {
    /// GLTF/GLB 3D model - creates entity with Mesh component.
    Mesh,
    /// PNG/JPG/WebP texture - creates entity with textured plane.
    Texture,
    /// Vibe scene file - imports scene hierarchy.
    Scene,
}

impl DroppedAssetKind {
    /// Determines the asset kind from a file extension.
    pub fn from_extension(ext: &str) -> Option<Self> {
        match ext.to_lowercase().as_str() {
            "gltf" | "glb" => Some(DroppedAssetKind::Mesh),
            "png" | "jpg" | "jpeg" | "webp" => Some(DroppedAssetKind::Texture),
            "vibe" => Some(DroppedAssetKind::Scene),
            _ => None,
        }
    }
}

/// Command to add an asset to the scene by dropping it.
///
/// This creates an entity (or hierarchy for scenes) at the specified position
/// based on the type of asset being dropped.
pub struct AddAssetToSceneCommand {
    description: String,
    /// Path to the asset being added.
    asset_path: std::path::PathBuf,
    /// Kind of asset.
    asset_kind: DroppedAssetKind,
    /// Position in world space where the entity should be placed.
    position: [f32; 3],
    /// Created entity data (stored after execution for undo).
    /// For scene imports, this includes all imported entities.
    created_entities: Vec<EntityData>,
}

impl AddAssetToSceneCommand {
    /// Creates a new command to add an asset to the scene.
    ///
    /// # Arguments
    ///
    /// * `asset_path` - Path to the asset file
    /// * `asset_kind` - Type of asset (Mesh, Texture, Scene)
    /// * `position` - World space position to place the entity
    pub fn new(
        asset_path: std::path::PathBuf,
        asset_kind: DroppedAssetKind,
        position: [f32; 3],
    ) -> Self {
        let asset_name = asset_path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Asset")
            .to_string();

        let description = match asset_kind {
            DroppedAssetKind::Mesh => format!("Add mesh '{}'", asset_name),
            DroppedAssetKind::Texture => format!("Add texture plane '{}'", asset_name),
            DroppedAssetKind::Scene => format!("Import scene '{}'", asset_name),
        };

        Self {
            description,
            asset_path,
            asset_kind,
            position,
            created_entities: Vec::new(),
        }
    }

    /// Returns the IDs of the created entities, if execution succeeded.
    pub fn created_entity_ids(&self) -> Vec<Uuid> {
        self.created_entities.iter().map(|e| e.id).collect()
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

    /// Creates an entity for a texture (as a plane).
    fn create_texture_plane_entity(&self) -> EntityData {
        let name = self
            .asset_path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Texture")
            .to_string();

        let mut entity = EntityData::new(&name);
        entity.transform.position =
            glam::Vec3::new(self.position[0], self.position[1], self.position[2]);

        // Add Sprite/TexturePlane component with texture path
        let sprite_data = ComponentData::from_value(&serde_json::json!({
            "texture": self.asset_path.to_string_lossy(),
            "width": 1.0,
            "height": 1.0
        }))
        .unwrap_or_else(|_| ComponentData::from(serde_json::json!({})));

        entity.components.insert("Sprite".to_string(), sprite_data);

        // Also add a Material component so the entity renders with a visible color
        // (The current entity renderer uses Material for coloring)
        let material_data = ComponentData::from_value(&serde_json::json!({
            "color": [0.8, 0.6, 0.2, 1.0]  // Orange tint to indicate texture placeholder
        }))
        .unwrap_or_else(|_| ComponentData::from(serde_json::json!({})));

        entity
            .components
            .insert("Material".to_string(), material_data);

        entity
    }

    /// Loads and imports a scene file.
    fn import_scene(&self) -> Result<Vec<EntityData>, String> {
        // Read the scene file
        let content = std::fs::read_to_string(&self.asset_path)
            .map_err(|e| format!("Failed to read scene file: {}", e))?;

        // Parse the scene document
        let imported_scene: SceneDocument =
            serde_json::from_str(&content).map_err(|e| format!("Failed to parse scene: {}", e))?;

        if imported_scene.entities.is_empty() {
            return Err("Scene file contains no entities".to_string());
        }

        // Generate new UUIDs for all entities and build mapping
        let mut uuid_mapping: std::collections::HashMap<Uuid, Uuid> =
            std::collections::HashMap::new();
        for entity in &imported_scene.entities {
            uuid_mapping.insert(entity.id, Uuid::new_v4());
        }

        // Clone entities with new UUIDs and updated parent references
        let mut new_entities: Vec<EntityData> = Vec::new();
        let position_offset = glam::Vec3::new(self.position[0], self.position[1], self.position[2]);

        for entity in &imported_scene.entities {
            let new_id = uuid_mapping[&entity.id];
            let new_parent = entity
                .parent
                .and_then(|old_parent| uuid_mapping.get(&old_parent).copied());

            let mut new_entity = EntityData::with_id(new_id, &entity.name);
            new_entity.parent = new_parent;
            new_entity.transform = entity.transform.clone();
            new_entity.components = entity.components.clone();
            new_entity.enabled = entity.enabled;
            new_entity.tags = entity.tags.clone();

            // Apply position offset to root entities
            if new_parent.is_none() {
                new_entity.transform.position += position_offset;
            }

            new_entities.push(new_entity);
        }

        Ok(new_entities)
    }
}

impl Command for AddAssetToSceneCommand {
    fn description(&self) -> &str {
        &self.description
    }

    fn execute(&mut self, scene: &mut SceneDocument) -> bool {
        let entities = match self.asset_kind {
            DroppedAssetKind::Mesh => {
                vec![self.create_mesh_entity()]
            }
            DroppedAssetKind::Texture => {
                vec![self.create_texture_plane_entity()]
            }
            DroppedAssetKind::Scene => match self.import_scene() {
                Ok(entities) => entities,
                Err(e) => {
                    log::error!("Failed to import scene: {}", e);
                    return false;
                }
            },
        };

        if entities.is_empty() {
            log::warn!("AddAssetToSceneCommand: no entities to add");
            return false;
        }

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
        AddComponentCommand, CreateEntityCommand, DeleteEntityCommand, PasteEntitiesCommand,
        RemoveComponentCommand, RenameEntityCommand, TransformChangeCommand,
    };

    #[test]
    fn test_create_entity_command() {
        let mut scene = SceneDocument::new("Test Scene");
        let mut cmd = CreateEntityCommand::new("TestEntity".to_string());

        // Execute
        assert!(cmd.execute(&mut scene));
        assert_eq!(scene.entity_count(), 1);
        assert!(cmd.created_entity_id().is_some());

        let entity_id = cmd.created_entity_id().unwrap();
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
    fn test_transform_change_command() {
        let mut scene = SceneDocument::new("Test Scene");
        let entity_id = scene.create_entity("Entity");

        let old_pos = [0.0, 0.0, 0.0];
        let old_rot = [0.0, 0.0, 0.0, 1.0];
        let old_scale = [1.0, 1.0, 1.0];
        let new_pos = [1.0, 2.0, 3.0];
        let new_rot = [0.0, 0.0, 0.0, 1.0];
        let new_scale = [2.0, 2.0, 2.0];

        let mut cmd = TransformChangeCommand::new(
            entity_id, "Entity", old_pos, old_rot, old_scale, new_pos, new_rot, new_scale,
        );

        // Execute
        assert!(cmd.execute(&mut scene));
        let entity = scene.get_entity(entity_id).unwrap();
        assert_eq!(entity.transform.position.x, 1.0);
        assert_eq!(entity.transform.position.y, 2.0);
        assert_eq!(entity.transform.position.z, 3.0);
        assert_eq!(entity.transform.scale.x, 2.0);

        // Undo
        assert!(cmd.undo(&mut scene));
        let entity = scene.get_entity(entity_id).unwrap();
        assert_eq!(entity.transform.position.x, 0.0);
        assert_eq!(entity.transform.scale.x, 1.0);
    }

    #[test]
    fn test_add_component_command() {
        let mut scene = SceneDocument::new("Test Scene");
        let entity_id = scene.create_entity("Entity");

        let component_data = ComponentData::from_value(&serde_json::json!({
            "value": 42
        }))
        .unwrap();

        let mut cmd = AddComponentCommand::new(
            entity_id,
            "Entity",
            "TestComponent".to_string(),
            component_data,
        );

        // Execute
        assert!(cmd.execute(&mut scene));
        let entity = scene.get_entity(entity_id).unwrap();
        assert!(entity.has_component("TestComponent"));

        // Undo
        assert!(cmd.undo(&mut scene));
        let entity = scene.get_entity(entity_id).unwrap();
        assert!(!entity.has_component("TestComponent"));
    }

    #[test]
    fn test_remove_component_command() {
        let mut scene = SceneDocument::new("Test Scene");
        let entity_id = scene.create_entity("Entity");

        // Add a component first
        let component_data = ComponentData::from_value(&serde_json::json!({
            "value": 42
        }))
        .unwrap();
        scene
            .get_entity_mut(entity_id)
            .unwrap()
            .components
            .insert("TestComponent".to_string(), component_data);

        let mut cmd = RemoveComponentCommand::new(entity_id, "Entity", "TestComponent".to_string());

        // Execute
        assert!(cmd.execute(&mut scene));
        let entity = scene.get_entity(entity_id).unwrap();
        assert!(!entity.has_component("TestComponent"));

        // Undo
        assert!(cmd.undo(&mut scene));
        let entity = scene.get_entity(entity_id).unwrap();
        assert!(entity.has_component("TestComponent"));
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

    #[test]
    fn test_paste_entities_pasted_entity_ids() {
        let entity1 = EntityData::new("Entity1");
        let entity1_id = entity1.id;
        let entity2 = EntityData::new("Entity2");
        let entity2_id = entity2.id;

        let cmd = PasteEntitiesCommand::new(vec![entity1, entity2]);
        let ids = cmd.pasted_entity_ids();

        assert_eq!(ids.len(), 2);
        assert!(ids.contains(&entity1_id));
        assert!(ids.contains(&entity2_id));
    }
}
