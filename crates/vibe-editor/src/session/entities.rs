//! Entity operations on the active scene: create, delete, rename, copy and paste.

use std::collections::HashMap;

use uuid::Uuid;
use vibe_scene::EntityData;

use crate::commands::{
    CreateEntityCommand, DeleteEntityCommand, PasteEntitiesCommand, RenameEntityCommand,
};

use super::EditorSession;

impl EditorSession {
    /// Creates an empty entity in the active scene. Returns `true` when it was created.
    pub fn create_entity(&mut self, name: &str) -> bool {
        if self.active_document().is_none() {
            log::warn!(
                "Cannot create entity: no active scene. Create a new scene first (File > New)"
            );
            return false;
        }
        let created = self.execute_command(Box::new(CreateEntityCommand::new(name.to_string())));
        if created {
            log::info!("Created entity '{name}'");
        } else {
            log::error!("Failed to execute create entity command");
        }
        created
    }

    /// Deletes the selected entities and clears the selection.
    ///
    /// Each deletion is its own undo step. Returns how many entities were deleted.
    pub fn delete_selected(&mut self) -> usize {
        let selection = self.selection().to_vec();
        let mut deleted = 0;
        // In reverse order, so that a child selected after its parent goes first.
        for entity_id in selection.into_iter().rev() {
            let name = self
                .active_document()
                .and_then(|document| document.get_entity(entity_id))
                .map_or_else(|| "Unknown".to_string(), |entity| entity.name.clone());
            if self.execute_command(Box::new(DeleteEntityCommand::new(entity_id, &name))) {
                deleted += 1;
                log::info!("Deleted entity '{name}' ({entity_id})");
            }
        }
        if deleted > 0 {
            self.clear_selection();
        }
        deleted
    }

    /// Renames an entity. Returns `true` when the name changed.
    pub fn rename_entity(&mut self, entity_id: Uuid, old_name: String, new_name: String) -> bool {
        if old_name == new_name {
            return false;
        }
        let command = RenameEntityCommand::new(entity_id, old_name.clone(), new_name.clone());
        let renamed = self.execute_command(Box::new(command));
        if renamed {
            log::info!("Renamed entity '{old_name}' to '{new_name}'");
        }
        renamed
    }

    /// Copies the selected entities to the clipboard. Returns how many were copied.
    pub fn copy_selected(&mut self) -> usize {
        let Some(document) = self.active_document() else {
            return 0;
        };
        let entities: Vec<EntityData> = self
            .selection()
            .iter()
            .filter_map(|&id| document.get_entity(id).cloned())
            .collect();
        if entities.is_empty() {
            return 0;
        }
        log::info!("Copied {} entities", entities.len());
        self.clipboard = entities;
        self.clipboard.len()
    }

    /// The entities on the clipboard.
    #[must_use]
    pub fn clipboard(&self) -> &[EntityData] {
        &self.clipboard
    }

    /// Pastes the clipboard into the active scene and selects the new entities.
    ///
    /// The copies get new identifiers, the suffix " (Copy)" and a small offset. A copy keeps
    /// its parent only when the parent was copied too. Returns how many were pasted.
    pub fn paste(&mut self) -> usize {
        if self.clipboard.is_empty() {
            return 0;
        }
        let new_ids: HashMap<Uuid, Uuid> = self
            .clipboard
            .iter()
            .map(|entity| (entity.id, Uuid::new_v4()))
            .collect();
        let copies: Vec<EntityData> = self
            .clipboard
            .iter()
            .map(|entity| {
                let mut transform = entity.transform;
                transform.position.x += 1.0;
                transform.position.z += 1.0;
                EntityData {
                    id: new_ids[&entity.id],
                    name: format!("{} (Copy)", entity.name),
                    parent: entity.parent.and_then(|old| new_ids.get(&old).copied()),
                    transform,
                    components: entity.components.clone(),
                    enabled: entity.enabled,
                    tags: entity.tags.clone(),
                }
            })
            .collect();
        let ids: Vec<Uuid> = copies.iter().map(|entity| entity.id).collect();
        if !self.execute_command(Box::new(PasteEntitiesCommand::new(copies))) {
            return 0;
        }
        log::info!("Pasted {} entities", ids.len());
        let count = ids.len();
        self.set_selection(ids);
        count
    }
}
