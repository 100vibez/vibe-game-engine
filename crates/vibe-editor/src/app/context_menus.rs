//! Context menu handling for the editor.
//!
//! Handles right-click context menus in viewport and hierarchy panel.

use glam::Vec2;
use uuid::Uuid;

use vibe_ui::prelude::*;

use crate::context_menu::{
    process_menu_action, ContextMenuEvent, ContextMenuKind, HierarchyContextTarget,
    ViewportContextTarget,
};
use crate::panels::AssetBrowser;

use super::EditorApp;

impl EditorApp {
    /// Opens a context menu at the given position.
    pub(super) fn open_context_menu(&mut self, position: Vec2) {
        // Don't open context menu if no scene is loaded
        if self.active_scene().is_none() {
            return;
        }

        // Close any existing context menu first
        self.close_context_menu();

        // Determine what we right-clicked on
        let kind = if self.mouse_in_viewport {
            // Right-click in viewport - check if there's an entity under cursor
            if let Some(entity_id) = self.active_selection().first().copied() {
                // Check if click is near the selected entity (simplified check)
                ContextMenuKind::Viewport(ViewportContextTarget::Entity(entity_id))
            } else {
                ContextMenuKind::Viewport(ViewportContextTarget::Empty)
            }
        } else {
            // Check if we're over the hierarchy panel
            if let Some(tree_handle) = self.hierarchy_tree {
                if let Some(tree) = self.ui.get::<Tree>(tree_handle) {
                    let tree_rect = tree.base().rect;
                    if tree_rect.contains(position) {
                        // Right-click on hierarchy panel
                        if let Some(entity_id) = self.active_selection().first().copied() {
                            return self.open_context_menu_with_kind(
                                position,
                                ContextMenuKind::Hierarchy(HierarchyContextTarget::Entity(
                                    entity_id,
                                )),
                            );
                        } else {
                            return self.open_context_menu_with_kind(
                                position,
                                ContextMenuKind::Hierarchy(HierarchyContextTarget::Empty),
                            );
                        }
                    }
                }
            }
            // Not over any special area
            return;
        };

        self.open_context_menu_with_kind(position, kind);
    }

    /// Opens a context menu with the specified kind.
    pub(super) fn open_context_menu_with_kind(&mut self, position: Vec2, kind: ContextMenuKind) {
        self.context_menu.open(position, kind);

        // Create and add the menu widget
        let items = self.context_menu.items().to_vec();
        let item_count = items.len();
        if items.is_empty() {
            self.context_menu.close();
            return;
        }

        // Create a Menu widget at the click position
        use vibe_ui::layout::{Dimension, LayoutStyle, LengthPercentageAuto, TaffyAuto};
        use vibe_ui::widgets::menu::Menu;

        // Calculate menu size accounting for separators (8px) vs regular items (24px)
        let row_height = 24.0;
        let separator_height = 8.0;
        let menu_width = 180.0;
        let menu_height: f32 = items
            .iter()
            .map(|item| {
                if item.is_separator() {
                    separator_height
                } else {
                    row_height
                }
            })
            .sum();

        // Use absolute positioning with fixed size
        let layout = LayoutStyle::new()
            .absolute()
            .width(Dimension::length(menu_width))
            .height(Dimension::length(menu_height))
            .inset(
                LengthPercentageAuto::length(position.y),
                LengthPercentageAuto::AUTO,
                LengthPercentageAuto::AUTO,
                LengthPercentageAuto::length(position.x),
            );

        // Style the menu to match editor theme
        let menu_bg = vibe_ui::theme::Color::from_hex("#2d2d2d")
            .unwrap_or(vibe_ui::theme::Color::new(0.18, 0.18, 0.18, 1.0));
        let menu_hover = vibe_ui::theme::Color::from_hex("#094771")
            .unwrap_or(vibe_ui::theme::Color::new(0.04, 0.28, 0.44, 1.0));

        let mut menu = Menu::new()
            .with_items(items)
            .with_layout(layout)
            .with_background(menu_bg)
            .with_hover_color(menu_hover);
        menu.show();

        // Set the rect immediately so event handling works before layout pass
        use vibe_ui::widget::{Rect, Widget};
        menu.base_mut().rect = Rect::new(position.x, position.y, menu_width, menu_height);

        // Add the menu as a child of the root so it renders
        let root = self.ui.root();
        let handle = self.ui.add_child(root, menu);
        self.context_menu_widget = Some(handle);

        log::info!(
            "Context menu opened at {:?} with {} items",
            position,
            item_count
        );
    }

    /// Closes the current context menu if open.
    pub(super) fn close_context_menu(&mut self) {
        if self.context_menu.is_open() {
            self.context_menu.close();
            if let Some(handle) = self.context_menu_widget.take() {
                self.ui.remove_widget(handle);
            }
            log::debug!("Context menu closed");
        }
    }

    /// Handles context menu item selection.
    pub(super) fn handle_context_menu_selection(&mut self, item_id: &str) {
        let kind = self.context_menu.kind().clone();
        if let Some(event) = process_menu_action(item_id, &kind) {
            self.handle_context_menu_event(event);
        }
        self.close_context_menu();
    }

    /// Handles a context menu event.
    pub(super) fn handle_context_menu_event(&mut self, event: ContextMenuEvent) {
        match event {
            ContextMenuEvent::CreateEmptyEntity => {
                log::info!("Creating empty entity");
                self.create_entity("New Entity");
            }
            ContextMenuEvent::CreateCube => {
                log::info!("Creating cube");
                self.create_entity("Cube");
            }
            ContextMenuEvent::CreatePlane => {
                log::info!("Creating plane");
                self.create_entity("Plane");
            }
            ContextMenuEvent::CreateSphere => {
                log::info!("Creating sphere");
                self.create_entity("Sphere");
            }
            ContextMenuEvent::DuplicateEntity(id) => {
                log::info!("Duplicating entity: {:?}", id);
                // TODO: Implement duplicate
            }
            ContextMenuEvent::DeleteEntity(id) => {
                log::info!("Deleting entity: {:?}", id);
                self.delete_selected_entity();
            }
            ContextMenuEvent::CopyEntity(_id) => {
                // Copy all selected entities (not just the one right-clicked)
                self.copy_selected_entities();
            }
            ContextMenuEvent::PasteEntity => {
                self.paste_entities();
            }
            ContextMenuEvent::FocusOnEntity(id) => {
                log::info!("Focusing on entity: {:?}", id);
                self.focus_on_entity(id);
            }
            ContextMenuEvent::OpenInExplorer(path) => {
                log::info!("Opening in explorer: {:?}", path);
                #[cfg(target_os = "macos")]
                {
                    let _ = std::process::Command::new("open")
                        .arg("-R")
                        .arg(&path)
                        .spawn();
                }
                #[cfg(target_os = "windows")]
                {
                    let _ = std::process::Command::new("explorer")
                        .arg("/select,")
                        .arg(&path)
                        .spawn();
                }
                #[cfg(target_os = "linux")]
                {
                    let _ = std::process::Command::new("xdg-open")
                        .arg(path.parent().unwrap_or(&path))
                        .spawn();
                }
            }
            ContextMenuEvent::RenameAsset(_path) => {
                log::info!("Rename asset not implemented yet");
            }
            ContextMenuEvent::DeleteAsset(_path) => {
                log::info!("Delete asset not implemented yet");
            }
            ContextMenuEvent::RefreshAssets => {
                log::info!("Refreshing assets");
                if let Some(handle) = self.asset_browser {
                    if let Some(browser) = self.ui.get_mut::<AssetBrowser>(handle) {
                        browser.refresh();
                    }
                }
            }
        }
    }

    /// Focuses the viewport camera on the given entity.
    pub(super) fn focus_on_entity(&mut self, entity_id: Uuid) {
        // Get entity position first to avoid borrow conflict with viewport
        let position = self
            .active_scene()
            .and_then(|scene| scene.get_entity(entity_id))
            .map(|entity| entity.transform.position);

        if let Some(pos) = position {
            if let Some(viewport) = &mut self.viewport {
                viewport.camera_mut().focus_on(pos);
                log::info!("Focused on entity at {:?}", pos);
            }
        }
    }
}
