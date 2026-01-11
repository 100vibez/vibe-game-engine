//! Context menu support for the Vibe Editor.
//!
//! This module provides context menu functionality for various parts of the editor,
//! including the hierarchy panel, viewport, and asset browser.

#![allow(dead_code)]

use glam::Vec2;
use std::path::PathBuf;
use uuid::Uuid;
use vibe_scene::EntityData;
use vibe_ui::widgets::menu::MenuItem;

/// Identifies which context menu is currently being displayed.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum ContextMenuKind {
    /// No context menu is open.
    #[default]
    None,
    /// Context menu for the hierarchy panel.
    Hierarchy(HierarchyContextTarget),
    /// Context menu for the viewport.
    Viewport(ViewportContextTarget),
    /// Context menu for the asset browser.
    AssetBrowser(AssetBrowserContextTarget),
}

/// Target for hierarchy panel context menu.
#[derive(Debug, Clone, PartialEq)]
pub enum HierarchyContextTarget {
    /// Right-clicked on empty space (no entity).
    Empty,
    /// Right-clicked on a specific entity.
    Entity(Uuid),
}

/// Target for viewport context menu.
#[derive(Debug, Clone, PartialEq)]
pub enum ViewportContextTarget {
    /// Right-clicked on empty space (no entity).
    Empty,
    /// Right-clicked on a specific entity.
    Entity(Uuid),
}

/// Target for asset browser context menu.
#[derive(Debug, Clone, PartialEq)]
pub enum AssetBrowserContextTarget {
    /// Right-clicked on empty space.
    Empty,
    /// Right-clicked on a folder.
    Folder(PathBuf),
    /// Right-clicked on a file/asset.
    File(PathBuf),
}

/// State for managing context menus.
#[derive(Debug, Default)]
pub struct ContextMenuState {
    /// Whether a context menu is currently open.
    pub is_open: bool,
    /// Position where the context menu should be displayed.
    pub position: Vec2,
    /// What kind of context menu is being shown.
    pub kind: ContextMenuKind,
    /// The menu items to display.
    pub items: Vec<MenuItem>,
    /// Entities that were copied (for paste operations).
    /// These are clones of the original entities' data.
    clipboard: Vec<EntityData>,
}

impl ContextMenuState {
    /// Creates a new context menu state.
    pub fn new() -> Self {
        Self::default()
    }

    /// Opens the context menu at the given position.
    pub fn open(&mut self, position: Vec2, kind: ContextMenuKind) {
        self.is_open = true;
        self.position = position;
        self.kind = kind.clone();
        self.items = build_menu_items(&kind, !self.clipboard.is_empty());
        log::debug!("Context menu opened at {position:?} with kind {kind:?}");
    }

    /// Closes the context menu.
    pub fn close(&mut self) {
        self.is_open = false;
        self.kind = ContextMenuKind::None;
        self.items.clear();
        log::debug!("Context menu closed");
    }

    /// Returns true if the context menu is open.
    pub fn is_open(&self) -> bool {
        self.is_open
    }

    /// Returns the context menu position.
    pub fn position(&self) -> Vec2 {
        self.position
    }

    /// Returns the context menu kind.
    pub fn kind(&self) -> &ContextMenuKind {
        &self.kind
    }

    /// Returns the menu items.
    pub fn items(&self) -> &[MenuItem] {
        &self.items
    }

    /// Sets the clipboard contents (copies entities).
    pub fn set_clipboard(&mut self, entities: Vec<EntityData>) {
        self.clipboard = entities;
        if !self.clipboard.is_empty() {
            log::info!("Copied {} entities to clipboard", self.clipboard.len());
        }
    }

    /// Returns the clipboard contents.
    pub fn clipboard(&self) -> &[EntityData] {
        &self.clipboard
    }

    /// Returns true if the clipboard has content.
    pub fn has_clipboard(&self) -> bool {
        !self.clipboard.is_empty()
    }

    /// Clears the clipboard.
    pub fn clear_clipboard(&mut self) {
        self.clipboard.clear();
    }

    // Legacy compatibility methods
    /// Sets the copied entity (legacy - copies single entity by ID).
    #[deprecated(note = "Use set_clipboard instead")]
    pub fn set_copied_entity(&mut self, _entity_id: Option<Uuid>) {
        let _ = self; // Deprecated no-op method
                      // This is now a no-op since we need EntityData, not just Uuid
                      // The actual copy is done in EditorApp::copy_selected_entities()
    }

    /// Returns the copied entity (legacy - returns first copied entity ID).
    #[deprecated(note = "Use clipboard instead")]
    pub fn copied_entity(&self) -> Option<Uuid> {
        self.clipboard.first().map(|e| e.id)
    }
}

/// Action IDs for context menu items.
pub mod action {
    // Hierarchy panel actions
    pub const CREATE_EMPTY: &str = "hierarchy.create_empty";
    pub const CREATE_CUBE: &str = "hierarchy.create_cube";
    pub const CREATE_PLANE: &str = "hierarchy.create_plane";
    pub const CREATE_SPHERE: &str = "hierarchy.create_sphere";
    pub const DUPLICATE: &str = "hierarchy.duplicate";
    pub const DELETE: &str = "hierarchy.delete";
    pub const COPY: &str = "hierarchy.copy";
    pub const PASTE: &str = "hierarchy.paste";

    // Viewport actions
    pub const VIEWPORT_FOCUS: &str = "viewport.focus";
    pub const VIEWPORT_DUPLICATE: &str = "viewport.duplicate";
    pub const VIEWPORT_DELETE: &str = "viewport.delete";
    pub const VIEWPORT_COPY: &str = "viewport.copy";

    // Asset browser actions
    pub const ASSET_OPEN_EXPLORER: &str = "asset.open_explorer";
    pub const ASSET_RENAME: &str = "asset.rename";
    pub const ASSET_DELETE: &str = "asset.delete";
    pub const ASSET_REFRESH: &str = "asset.refresh";
}

/// Builds the menu items for a given context menu kind.
fn build_menu_items(kind: &ContextMenuKind, has_copied_entity: bool) -> Vec<MenuItem> {
    match kind {
        ContextMenuKind::None => Vec::new(),
        ContextMenuKind::Hierarchy(target) => build_hierarchy_menu_items(target, has_copied_entity),
        ContextMenuKind::Viewport(target) => build_viewport_menu_items(target),
        ContextMenuKind::AssetBrowser(target) => build_asset_browser_menu_items(target),
    }
}

/// Builds menu items for the hierarchy panel context menu.
fn build_hierarchy_menu_items(
    target: &HierarchyContextTarget,
    has_copied_entity: bool,
) -> Vec<MenuItem> {
    let mut items = Vec::new();

    // Create submenu - always available
    let create_items = vec![
        MenuItem::action(action::CREATE_EMPTY, "Empty Entity"),
        MenuItem::separator(),
        MenuItem::action(action::CREATE_CUBE, "Cube"),
        MenuItem::action(action::CREATE_PLANE, "Plane"),
        MenuItem::action(action::CREATE_SPHERE, "Sphere"),
    ];
    items.push(MenuItem::submenu("create", "Create", create_items));

    items.push(MenuItem::separator());

    match target {
        HierarchyContextTarget::Empty => {
            // Paste (only if something is copied)
            items.push(MenuItem::action(action::PASTE, "Paste").with_enabled(has_copied_entity));
        }
        HierarchyContextTarget::Entity(_) => {
            // Entity-specific actions
            items.push(MenuItem::action(action::DUPLICATE, "Duplicate"));
            items.push(MenuItem::action(action::DELETE, "Delete"));
            items.push(MenuItem::separator());
            items.push(MenuItem::action(action::COPY, "Copy"));
            items.push(MenuItem::action(action::PASTE, "Paste").with_enabled(has_copied_entity));
        }
    }

    items
}

/// Builds menu items for the viewport context menu.
fn build_viewport_menu_items(target: &ViewportContextTarget) -> Vec<MenuItem> {
    match target {
        ViewportContextTarget::Empty => {
            // No entity under cursor - show create menu
            let create_items = vec![
                MenuItem::action(action::CREATE_EMPTY, "Empty Entity"),
                MenuItem::separator(),
                MenuItem::action(action::CREATE_CUBE, "Cube"),
                MenuItem::action(action::CREATE_PLANE, "Plane"),
                MenuItem::action(action::CREATE_SPHERE, "Sphere"),
            ];
            vec![MenuItem::submenu("create", "Create", create_items)]
        }
        ViewportContextTarget::Entity(_) => {
            vec![
                MenuItem::action(action::VIEWPORT_FOCUS, "Focus"),
                MenuItem::separator(),
                MenuItem::action(action::VIEWPORT_DUPLICATE, "Duplicate"),
                MenuItem::action(action::VIEWPORT_DELETE, "Delete"),
                MenuItem::separator(),
                MenuItem::action(action::VIEWPORT_COPY, "Copy"),
            ]
        }
    }
}

/// Builds menu items for the asset browser context menu.
fn build_asset_browser_menu_items(target: &AssetBrowserContextTarget) -> Vec<MenuItem> {
    match target {
        AssetBrowserContextTarget::Empty => {
            vec![MenuItem::action(action::ASSET_REFRESH, "Refresh")]
        }
        AssetBrowserContextTarget::Folder(_) => {
            vec![
                MenuItem::action(action::ASSET_OPEN_EXPLORER, "Show in Explorer"),
                MenuItem::separator(),
                MenuItem::action(action::ASSET_RENAME, "Rename"),
                MenuItem::action(action::ASSET_DELETE, "Delete"),
            ]
        }
        AssetBrowserContextTarget::File(_) => {
            vec![
                MenuItem::action(action::ASSET_OPEN_EXPLORER, "Show in Explorer"),
                MenuItem::separator(),
                MenuItem::action(action::ASSET_RENAME, "Rename"),
                MenuItem::action(action::ASSET_DELETE, "Delete"),
            ]
        }
    }
}

/// Event representing a context menu action.
#[derive(Debug, Clone)]
pub enum ContextMenuEvent {
    /// Create an empty entity.
    CreateEmptyEntity,
    /// Create a cube primitive.
    CreateCube,
    /// Create a plane primitive.
    CreatePlane,
    /// Create a sphere primitive.
    CreateSphere,
    /// Duplicate the selected entity.
    DuplicateEntity(Uuid),
    /// Delete the selected entity.
    DeleteEntity(Uuid),
    /// Copy the selected entity.
    CopyEntity(Uuid),
    /// Paste the copied entity.
    PasteEntity,
    /// Focus on the selected entity in the viewport.
    FocusOnEntity(Uuid),
    /// Open the asset in the system file explorer.
    OpenInExplorer(PathBuf),
    /// Rename an asset.
    RenameAsset(PathBuf),
    /// Delete an asset.
    DeleteAsset(PathBuf),
    /// Refresh the asset browser.
    RefreshAssets,
}

/// Processes a menu item selection and returns the corresponding event.
pub fn process_menu_action(item_id: &str, kind: &ContextMenuKind) -> Option<ContextMenuEvent> {
    match item_id {
        // Hierarchy actions
        action::CREATE_EMPTY => Some(ContextMenuEvent::CreateEmptyEntity),
        action::CREATE_CUBE => Some(ContextMenuEvent::CreateCube),
        action::CREATE_PLANE => Some(ContextMenuEvent::CreatePlane),
        action::CREATE_SPHERE => Some(ContextMenuEvent::CreateSphere),
        action::DUPLICATE => {
            if let ContextMenuKind::Hierarchy(HierarchyContextTarget::Entity(id)) = kind {
                Some(ContextMenuEvent::DuplicateEntity(*id))
            } else {
                None
            }
        }
        action::DELETE => {
            if let ContextMenuKind::Hierarchy(HierarchyContextTarget::Entity(id)) = kind {
                Some(ContextMenuEvent::DeleteEntity(*id))
            } else {
                None
            }
        }
        action::COPY => {
            if let ContextMenuKind::Hierarchy(HierarchyContextTarget::Entity(id)) = kind {
                Some(ContextMenuEvent::CopyEntity(*id))
            } else {
                None
            }
        }
        action::PASTE => Some(ContextMenuEvent::PasteEntity),

        // Viewport actions
        action::VIEWPORT_FOCUS => {
            if let ContextMenuKind::Viewport(ViewportContextTarget::Entity(id)) = kind {
                Some(ContextMenuEvent::FocusOnEntity(*id))
            } else {
                None
            }
        }
        action::VIEWPORT_DUPLICATE => {
            if let ContextMenuKind::Viewport(ViewportContextTarget::Entity(id)) = kind {
                Some(ContextMenuEvent::DuplicateEntity(*id))
            } else {
                None
            }
        }
        action::VIEWPORT_DELETE => {
            if let ContextMenuKind::Viewport(ViewportContextTarget::Entity(id)) = kind {
                Some(ContextMenuEvent::DeleteEntity(*id))
            } else {
                None
            }
        }
        action::VIEWPORT_COPY => {
            if let ContextMenuKind::Viewport(ViewportContextTarget::Entity(id)) = kind {
                Some(ContextMenuEvent::CopyEntity(*id))
            } else {
                None
            }
        }

        // Asset browser actions
        action::ASSET_OPEN_EXPLORER => match kind {
            ContextMenuKind::AssetBrowser(AssetBrowserContextTarget::Folder(path))
            | ContextMenuKind::AssetBrowser(AssetBrowserContextTarget::File(path)) => {
                Some(ContextMenuEvent::OpenInExplorer(path.clone()))
            }
            _ => None,
        },
        action::ASSET_RENAME => match kind {
            ContextMenuKind::AssetBrowser(AssetBrowserContextTarget::Folder(path))
            | ContextMenuKind::AssetBrowser(AssetBrowserContextTarget::File(path)) => {
                Some(ContextMenuEvent::RenameAsset(path.clone()))
            }
            _ => None,
        },
        action::ASSET_DELETE => match kind {
            ContextMenuKind::AssetBrowser(AssetBrowserContextTarget::Folder(path))
            | ContextMenuKind::AssetBrowser(AssetBrowserContextTarget::File(path)) => {
                Some(ContextMenuEvent::DeleteAsset(path.clone()))
            }
            _ => None,
        },
        action::ASSET_REFRESH => Some(ContextMenuEvent::RefreshAssets),

        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_context_menu_state_new() {
        let state = ContextMenuState::new();
        assert!(!state.is_open());
        assert_eq!(state.position(), Vec2::ZERO);
        assert_eq!(state.kind(), &ContextMenuKind::None);
        assert!(state.items().is_empty());
    }

    #[test]
    fn test_context_menu_state_open_close() {
        let mut state = ContextMenuState::new();

        state.open(
            Vec2::new(100.0, 200.0),
            ContextMenuKind::Hierarchy(HierarchyContextTarget::Empty),
        );

        assert!(state.is_open());
        assert_eq!(state.position(), Vec2::new(100.0, 200.0));
        assert!(!state.items().is_empty());

        state.close();

        assert!(!state.is_open());
        assert!(state.items().is_empty());
    }

    #[test]
    fn test_context_menu_hierarchy_empty() {
        let items = build_hierarchy_menu_items(&HierarchyContextTarget::Empty, false);
        // Should have Create submenu, separator, and disabled Paste
        assert!(!items.is_empty());
        // First item should be the Create submenu
        assert!(items[0].is_submenu());
    }

    #[test]
    fn test_context_menu_hierarchy_entity() {
        let entity_id = Uuid::new_v4();
        let items = build_hierarchy_menu_items(&HierarchyContextTarget::Entity(entity_id), false);
        // Should have Create submenu, separator, Duplicate, Delete, separator, Copy, Paste
        assert!(!items.is_empty());
        // Should have Duplicate and Delete actions
        let has_duplicate = items.iter().any(|item| item.id == action::DUPLICATE);
        let has_delete = items.iter().any(|item| item.id == action::DELETE);
        assert!(has_duplicate);
        assert!(has_delete);
    }

    #[test]
    fn test_context_menu_viewport_entity() {
        let entity_id = Uuid::new_v4();
        let items = build_viewport_menu_items(&ViewportContextTarget::Entity(entity_id));
        assert!(!items.is_empty());
        // Should have Focus action
        let has_focus = items.iter().any(|item| item.id == action::VIEWPORT_FOCUS);
        assert!(has_focus);
    }

    #[test]
    fn test_context_menu_asset_browser() {
        let path = PathBuf::from("/test/file.gltf");
        let items = build_asset_browser_menu_items(&AssetBrowserContextTarget::File(path));
        assert!(!items.is_empty());
        // Should have Open in Explorer action
        let has_open = items
            .iter()
            .any(|item| item.id == action::ASSET_OPEN_EXPLORER);
        assert!(has_open);
    }

    #[test]
    fn test_process_menu_action_create() {
        let event = process_menu_action(
            action::CREATE_EMPTY,
            &ContextMenuKind::Hierarchy(HierarchyContextTarget::Empty),
        );
        assert!(matches!(event, Some(ContextMenuEvent::CreateEmptyEntity)));
    }

    #[test]
    fn test_process_menu_action_delete() {
        let entity_id = Uuid::new_v4();
        let event = process_menu_action(
            action::DELETE,
            &ContextMenuKind::Hierarchy(HierarchyContextTarget::Entity(entity_id)),
        );
        assert!(matches!(event, Some(ContextMenuEvent::DeleteEntity(id)) if id == entity_id));
    }

    #[test]
    fn test_clipboard() {
        let mut state = ContextMenuState::new();
        assert!(!state.has_clipboard());
        assert!(state.clipboard().is_empty());

        // Create a test entity
        let entity = EntityData {
            id: Uuid::new_v4(),
            name: "TestEntity".to_string(),
            parent: None,
            transform: vibe_core::Transform::default(),
            components: std::collections::HashMap::new(),
            enabled: true,
            tags: Vec::new(),
        };

        // Copy to clipboard
        state.set_clipboard(vec![entity.clone()]);
        assert!(state.has_clipboard());
        assert_eq!(state.clipboard().len(), 1);
        assert_eq!(state.clipboard()[0].name, "TestEntity");

        // Clear clipboard
        state.clear_clipboard();
        assert!(!state.has_clipboard());
        assert!(state.clipboard().is_empty());
    }
}
