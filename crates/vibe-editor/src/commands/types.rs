//! Command types for scene modifications.
//!
//! This module defines the `Command` trait and concrete command implementations
//! for various scene operations like entity creation, deletion, and modification.

use uuid::Uuid;
use vibe_scene::{ComponentData, EntityData, SceneDocument};

/// A reversible command that can be executed and undone.
///
/// Commands capture enough state to both apply a change and reverse it.
/// Each command should be independent and not rely on external state
/// beyond what is passed to execute/undo.
pub trait Command: Send + Sync + 'static {
    /// Returns a human-readable description of this command.
    ///
    /// This is displayed in the UI for undo/redo menu items.
    fn description(&self) -> &str;

    /// Executes the command, applying the change to the scene.
    ///
    /// # Arguments
    ///
    /// * `scene` - The scene document to modify
    ///
    /// # Returns
    ///
    /// `true` if the command was executed successfully, `false` otherwise.
    fn execute(&mut self, scene: &mut SceneDocument) -> bool;

    /// Undoes the command, reversing the change.
    ///
    /// # Arguments
    ///
    /// * `scene` - The scene document to modify
    ///
    /// # Returns
    ///
    /// `true` if the command was undone successfully, `false` otherwise.
    fn undo(&mut self, scene: &mut SceneDocument) -> bool;

    /// Returns `true` if this command can be merged with another command.
    ///
    /// Merging is useful for batching rapid changes (e.g., dragging transforms).
    fn can_merge(&self, _other: &dyn Command) -> bool {
        false
    }

    /// Merges another command into this one.
    ///
    /// This is called when `can_merge` returns `true`.
    fn merge(&mut self, _other: Box<dyn Command>) {
        // Default implementation does nothing
    }

    /// Returns the entity ID this command affects, if any.
    ///
    /// Used for determining if commands can be merged.
    fn entity_id(&self) -> Option<Uuid> {
        None
    }

    /// Returns this command as an Any reference for downcasting.
    fn as_any(&self) -> &dyn std::any::Any;
}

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

// ----------------------------------------------------------------------------
// RenameEntityCommand
// ----------------------------------------------------------------------------

/// Command to rename an entity.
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

// ----------------------------------------------------------------------------
// AddComponentCommand
// ----------------------------------------------------------------------------

/// Command to add a component to an entity.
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

// ----------------------------------------------------------------------------
// ReparentEntityCommand
// ----------------------------------------------------------------------------

/// Command to change the parent of an entity (reparenting).
///
/// Used by drag-drop in the hierarchy panel to reorganize the scene tree.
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
        let new_parent_desc = new_parent.map(|_| "another entity").unwrap_or("root");
        Self {
            description: format!("Reparent '{}' to {}", entity_name, new_parent_desc),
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
                log::warn!("Failed to reparent entity: {}", e);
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
                log::warn!("Failed to undo reparent: {}", e);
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
            format!("Paste 1 entity")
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

// ----------------------------------------------------------------------------
// AddAssetToSceneCommand
// ----------------------------------------------------------------------------

/// The type of asset being added to the scene.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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
        entity
    }

    /// Loads and imports a scene file.
    fn import_scene(&self) -> Result<Vec<EntityData>, String> {
        // Read the scene file
        let content = std::fs::read_to_string(&self.asset_path)
            .map_err(|e| format!("Failed to read scene file: {}", e))?;

        // Parse the scene document
        let imported_scene: SceneDocument = serde_json::from_str(&content)
            .map_err(|e| format!("Failed to parse scene: {}", e))?;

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
        let position_offset =
            glam::Vec3::new(self.position[0], self.position[1], self.position[2]);

        for entity in &imported_scene.entities {
            let new_id = uuid_mapping[&entity.id];
            let new_parent = entity.parent.and_then(|old_parent| uuid_mapping.get(&old_parent).copied());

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
