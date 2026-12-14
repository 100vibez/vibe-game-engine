//! Entity operations on the active scene: create, delete, rename, copy and paste.

use std::collections::HashMap;

use uuid::Uuid;
use vibe_scene::{Components, EntityData, SceneBuilderExt, SceneDocument};

use crate::commands::{
    CreateEntityCommand, DeleteEntityCommand, MoveEntityCommand, PasteEntitiesCommand,
    RenameEntityCommand, ReparentEntityCommand,
};

use super::EditorSession;

/// What the Create menus can add to a scene.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NewEntity {
    /// An entity with no components.
    Empty,
    /// A cube, as `spawn_cube` of the scene builder makes it.
    Cube,
    /// A plane, as `spawn_plane` of the scene builder makes it.
    Plane,
    /// A sphere, as `spawn_sphere` of the scene builder makes it.
    Sphere,
}

impl NewEntity {
    /// Every choice, in the order of the Create menus.
    pub const ALL: [Self; 4] = [Self::Empty, Self::Cube, Self::Plane, Self::Sphere];

    /// The text of the choice in a Create menu.
    pub fn label(self) -> &'static str {
        match self {
            Self::Empty => "Empty Entity",
            Self::Cube => "Cube",
            Self::Plane => "Plane",
            Self::Sphere => "Sphere",
        }
    }

    /// The name and the components of the new entity. The shapes come from the scene builder,
    /// so that the editor and code that builds a scene write the same data.
    fn template(self) -> (String, Components) {
        let mut scratch = SceneDocument::new("");
        let id = match self {
            Self::Empty => return ("New Entity".to_string(), Components::new()),
            Self::Cube => scratch.spawn_cube().build(),
            Self::Plane => scratch.spawn_plane().build(),
            Self::Sphere => scratch.spawn_sphere().build(),
        };
        scratch
            .get_entity(id)
            .map(|entity| (entity.name.clone(), entity.components.clone()))
            .unwrap_or_default()
    }
}

impl EditorSession {
    /// Creates an empty entity in the active scene. Returns `true` when it was created.
    pub fn create_entity(&mut self, name: &str) -> bool {
        self.create_with(name, Components::new())
    }

    /// Adds what a Create menu offers to the active scene, as one undo step. Returns `true`
    /// when the entity was created.
    pub fn create(&mut self, kind: NewEntity) -> bool {
        let (name, components) = kind.template();
        self.create_with(&name, components)
    }

    fn create_with(&mut self, name: &str, components: Components) -> bool {
        if self.active_document().is_none() {
            log::warn!(
                "Cannot create entity: no active scene. Create a new scene first (File > New)"
            );
            return false;
        }
        let command = CreateEntityCommand::new(name.to_string()).with_components(components);
        let created = self.execute_command(Box::new(command));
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
    ///
    /// Spaces around the new name are dropped; an empty name is refused.
    pub fn rename_entity(&mut self, entity_id: Uuid, old_name: String, new_name: String) -> bool {
        let new_name = new_name.trim().to_string();
        if new_name.is_empty() || old_name == new_name {
            return false;
        }
        let command = RenameEntityCommand::new(entity_id, old_name.clone(), new_name.clone());
        let renamed = self.execute_command(Box::new(command));
        if renamed {
            log::info!("Renamed entity '{old_name}' to '{new_name}'");
        }
        renamed
    }

    /// Adds an entity to the selection, or removes it when it is selected.
    pub fn toggle_selection(&mut self, entity_id: Uuid) {
        let mut selection = self.selection().to_vec();
        match selection.iter().position(|&id| id == entity_id) {
            Some(index) => {
                selection.remove(index);
            }
            None => selection.push(entity_id),
        }
        self.set_selection(selection);
    }

    /// Makes `new_parent` the parent of the entities, or makes them roots when it is `None`.
    ///
    /// An entity is skipped when it already has that parent, when the new parent is the
    /// entity itself or one of its descendants, or when one of its ancestors is moved too
    /// (it follows that ancestor). Each move is its own undo step. Returns how many entities
    /// were moved.
    pub fn reparent(&mut self, entity_ids: &[Uuid], new_parent: Option<Uuid>) -> usize {
        let mut moved = 0;
        for &entity_id in entity_ids {
            let Some(document) = self.active_document() else {
                return moved;
            };
            let Some(entity) = document.get_entity(entity_id) else {
                continue;
            };
            let follows_an_ancestor =
                ancestors(document, entity_id).any(|ancestor| entity_ids.contains(&ancestor));
            if entity.parent == new_parent || follows_an_ancestor {
                continue;
            }
            let command =
                ReparentEntityCommand::new(entity_id, &entity.name, entity.parent, new_parent);
            if self.execute_command(Box::new(command)) {
                moved += 1;
            }
        }
        moved
    }

    /// Puts the entities under `parent`, or makes them roots when it is `None`, before the
    /// entity `before` among the children of `parent`, or after them all when `before` is
    /// `None` (REQ-EDITOR-115). The entities keep the order of `entity_ids`.
    ///
    /// An entity is skipped when it is `before`, when `parent` is the entity itself or one of
    /// its descendants, when one of its ancestors is moved too, or when it is already at that
    /// place. Each move is its own undo step. Returns how many entities were moved.
    pub fn move_entities(
        &mut self,
        entity_ids: &[Uuid],
        parent: Option<Uuid>,
        before: Option<Uuid>,
    ) -> usize {
        let mut moved = 0;
        for &entity_id in entity_ids {
            let Some(document) = self.active_document() else {
                return moved;
            };
            let follows_an_ancestor =
                ancestors(document, entity_id).any(|ancestor| entity_ids.contains(&ancestor));
            if follows_an_ancestor || is_at(document, entity_id, parent, before) {
                continue;
            }
            let Some(command) = MoveEntityCommand::new(document, entity_id, parent, before) else {
                continue;
            };
            if self.execute_command(Box::new(command)) {
                moved += 1;
            }
        }
        moved
    }

    /// Copies the selected entities and pastes the copies, which become the selection.
    ///
    /// The clipboard then holds the copied entities. Returns how many were duplicated.
    pub fn duplicate_selected(&mut self) -> usize {
        if self.copy_selected() == 0 {
            return 0;
        }
        self.paste()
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
                    instance: entity.instance.clone(),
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

/// The parent of `entity_id`, its parent, and so on up to the root.
fn ancestors(document: &SceneDocument, entity_id: Uuid) -> impl Iterator<Item = Uuid> + '_ {
    let parent_of = move |id: Uuid| document.get_entity(id).and_then(|entity| entity.parent);
    std::iter::successors(parent_of(entity_id), move |&id| parent_of(id))
}

/// Whether `entity_id` is a child of `parent` (a root for `None`) that comes just before
/// `before` among its siblings, or is the last of them when `before` is `None`.
fn is_at(
    document: &SceneDocument,
    entity_id: Uuid,
    parent: Option<Uuid>,
    before: Option<Uuid>,
) -> bool {
    let entities = &document.entities;
    let Some(index) = entities.iter().position(|entity| entity.id == entity_id) else {
        return false;
    };
    if entities[index].parent != parent {
        return false;
    }
    let next = entities[index + 1..]
        .iter()
        .find(|entity| entity.parent == parent)
        .map(|entity| entity.id);
    next == before
}
