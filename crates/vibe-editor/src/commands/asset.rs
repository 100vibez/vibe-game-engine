//! Asset-related commands.
//!
//! The command that adds a model to a scene.

use uuid::Uuid;
use vibe_assets::IdentityName;
use vibe_scene::{EntityData, SceneBuilderExt, SceneDocument};

use super::Command;

/// Command to add a model to the scene by dropping its file.
///
/// It creates an entity with a `Mesh` component whose source names the file, at the given
/// position. The entity gets no `Material`, so a game draws the model with the materials of
/// its file.
pub struct AddAssetToSceneCommand {
    description: String,
    /// The name of the model as the scene stores it: its identity, or its path relative to the
    /// project folder, with `/`.
    asset_path: String,
    /// Position in world space where the entity should be placed.
    position: [f32; 3],
    pub(crate) rotation: glam::Quat,
    /// The entities that the first execution created, for undo and for redo.
    created_entities: Vec<EntityData>,
}

impl AddAssetToSceneCommand {
    /// Creates a command that adds the model file `asset_path` at `position` in world space.
    ///
    /// `asset_path` is written to the scene as it is.
    pub fn new(asset_path: impl Into<String>, position: [f32; 3]) -> Self {
        let asset_path = asset_path.into();
        Self {
            description: format!("Add mesh '{}'", entity_name(&asset_path)),
            asset_path,
            position,
            rotation: glam::Quat::IDENTITY,
            created_entities: Vec::new(),
        }
    }

    /// Creates the entity of the model, in the form that the scene builder writes.
    fn create_mesh_entity(&self) -> Option<EntityData> {
        let [x, y, z] = self.position;
        let mut scratch = SceneDocument::new("");
        let id = scratch
            .spawn(entity_name(&self.asset_path))
            .mesh_asset(self.asset_path.as_str())
            .position(x, y, z)
            .build();
        let mut entity = scratch.get_entity(id)?.clone();
        entity.transform.rotation = self.rotation;
        Some(entity)
    }
}

/// The name of the entity for a model: the file name without its extension.
fn entity_name(asset_path: &str) -> String {
    let identity = IdentityName::parse(asset_path).and_then(Result::ok);
    let hint = identity.and_then(|identity| identity.hint);
    let path = hint.unwrap_or_else(|| asset_path.to_owned());
    let stem = std::path::Path::new(&path).file_stem();
    let stem = stem.and_then(|stem| stem.to_str());
    stem.unwrap_or("Mesh").to_owned()
}

impl Command for AddAssetToSceneCommand {
    fn description(&self) -> &str {
        &self.description
    }

    /// Creates the entities the first time; a redo adds the same entities again, with the
    /// same ids, so that the steps after it still find them (REQ-EDITOR-266).
    fn execute(&mut self, scene: &mut SceneDocument) -> bool {
        if self.created_entities.is_empty() {
            let Some(entity) = self.create_mesh_entity() else {
                return false;
            };
            self.created_entities = vec![entity];
        }
        for entity in &self.created_entities {
            scene.add_entity(entity.clone());
        }

        log::info!(
            "Added {} entities from asset '{}'",
            self.created_entities.len(),
            self.asset_path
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
    fn req_editor_266_redo_of_a_creation_adds_the_same_entity() {
        let mut scene = SceneDocument::new("Test Scene");
        let mut cmd = CreateEntityCommand::new("New".to_string());
        assert!(cmd.execute(&mut scene));
        let first = scene.entities[0].id;

        assert!(cmd.undo(&mut scene));
        assert!(cmd.execute(&mut scene), "redo");
        let ids: Vec<Uuid> = scene.entities.iter().map(|e| e.id).collect();
        assert_eq!(ids, [first]);
    }

    #[test]
    fn req_editor_266_redo_of_a_dropped_model_adds_the_same_entity() {
        let mut scene = SceneDocument::new("Test Scene");
        let mut cmd = AddAssetToSceneCommand::new("Content/Models/crate.glb", [1.0, 0.0, 2.0]);
        assert!(cmd.execute(&mut scene));
        let first = scene.entities[0].clone();

        assert!(cmd.undo(&mut scene));
        assert!(scene.entities.is_empty());
        assert!(cmd.execute(&mut scene), "redo");
        assert_eq!(scene.entities.len(), 1);
        assert_eq!(scene.entities[0].id, first.id);
        assert_eq!(scene.entities[0].components, first.components);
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
