//! Panel state synchronization.
//!
//! This module handles synchronizing state between the editor and UI panels:
//! - Hierarchy tree ↔ scene entities
//! - Inspector ↔ selected entity properties
//! - Event handling for panel widgets

#![allow(dead_code)]

// Submodules
mod asset_browser;
mod hierarchy;
mod inspector;
mod scene_tabs;

use vibe_ui::prelude::*;
use vibe_ui::theme::Color;
use vibe_ui::widget::Rect;

use crate::panels::{ConsolePanel, ConsolePanelEvent};

use super::EditorApp;

impl EditorApp {
    /// Handles console panel events.
    pub(crate) fn handle_console_events(&mut self) {
        let console_handle = match self.console_panel {
            Some(handle) => handle,
            None => return,
        };

        // Take events from the console panel
        let events = if let Some(console) = self.ui.get_mut::<ConsolePanel>(console_handle) {
            console.take_events()
        } else {
            return;
        };

        // Process events
        for event in events {
            match event {
                ConsolePanelEvent::Clear => {
                    log::info!("Console cleared");
                }
                ConsolePanelEvent::FilterChanged(filter) => {
                    log::debug!("Console filter changed: {filter:?}");
                }
                ConsolePanelEvent::MessageClicked(index) => {
                    log::debug!("Console message clicked: {index}");
                }
            }
        }
    }

    /// Handles tool button clicks from the toolbar.
    pub(crate) fn handle_tool_button_events(&mut self) {
        use crate::gizmo::GizmoMode;

        // Check Select button
        if let Some(handle) = self.select_tool_button {
            if let Some(button) = self.ui.get_mut::<Button>(handle) {
                if button.was_clicked() {
                    self.set_gizmo_mode(GizmoMode::Select);
                }
            }
        }

        // Check Move button
        if let Some(handle) = self.move_tool_button {
            if let Some(button) = self.ui.get_mut::<Button>(handle) {
                if button.was_clicked() {
                    self.set_gizmo_mode(GizmoMode::Translate);
                }
            }
        }

        // Check Rotate button
        if let Some(handle) = self.rotate_tool_button {
            if let Some(button) = self.ui.get_mut::<Button>(handle) {
                if button.was_clicked() {
                    self.set_gizmo_mode(GizmoMode::Rotate);
                }
            }
        }

        // Check Scale button
        if let Some(handle) = self.scale_tool_button {
            if let Some(button) = self.ui.get_mut::<Button>(handle) {
                if button.was_clicked() {
                    self.set_gizmo_mode(GizmoMode::Scale);
                }
            }
        }
    }

    /// Draws the menu bar dropdown overlay on top of all UI elements.
    ///
    /// This populates the separate `overlay_draw_list` which gets rendered
    /// after the main UI to ensure menus appear on top of everything.
    pub(crate) fn draw_menu_bar_overlay(&mut self) {
        use vibe_ui::draw::DrawContext;
        use vibe_ui::widgets::menu::MenuBar;

        // Clear the overlay draw list
        self.overlay_draw_list.clear();

        let menu_bar_handle = match self.menu_bar {
            Some(h) => h,
            None => return,
        };

        // Draw menu overlay to the separate overlay draw list
        let theme = self.ui.theme().clone();
        if let Some(menu_bar) = self.ui.get::<MenuBar>(menu_bar_handle) {
            if menu_bar.is_menu_open() {
                let mut ctx = DrawContext::new(&mut self.overlay_draw_list, &theme);
                menu_bar.draw_overlay(&mut ctx);
            }
        }
    }

    /// Returns a reference to the overlay draw list.
    pub(crate) fn overlay_draw_list(&self) -> &vibe_ui::draw::DrawList {
        &self.overlay_draw_list
    }

    /// Handles menu events directly (for dropdown interaction).
    ///
    /// Returns true if the event was handled by the menu system.
    pub(crate) fn handle_menu_event(&mut self, event: &vibe_ui::event::UiEvent) -> bool {
        use vibe_ui::event::{ButtonState, MouseButton, UiEvent};
        use vibe_ui::widgets::menu::MenuBar;

        let menu_bar_handle = match self.menu_bar {
            Some(h) => h,
            None => return false,
        };

        // Check if a menu is open
        let is_menu_open = if let Some(menu_bar) = self.ui.get::<MenuBar>(menu_bar_handle) {
            menu_bar.is_menu_open()
        } else {
            return false;
        };

        if !is_menu_open {
            return false;
        }

        // Get theme and menu bar rect for calculations
        let theme = self.ui.theme().clone();
        let font_size = theme.font_size;

        let (menu_bar_rect, active_idx, dropdown_pos, _dropdown_rect) = {
            if let Some(menu_bar) = self.ui.get::<MenuBar>(menu_bar_handle) {
                let rect = menu_bar.base().rect;
                let active_idx = menu_bar.active_menu();

                if let Some(idx) = active_idx {
                    // Calculate dropdown position
                    let char_width = font_size * 0.6;
                    let mut dropdown_x = menu_bar.title_spacing();
                    for (i, (title, _)) in menu_bar.menus().iter().enumerate() {
                        if i == idx {
                            break;
                        }
                        let title_width =
                            title.len() as f32 * char_width + menu_bar.title_padding() * 2.0;
                        dropdown_x += title_width + menu_bar.title_spacing();
                    }
                    let pos = glam::Vec2::new(rect.x + dropdown_x, rect.y + menu_bar.bar_height());

                    // Get dropdown rect
                    let dropdown_rect = menu_bar
                        .menus()
                        .get(idx)
                        .map(|(_, menu)| menu.dropdown_rect_at(pos, font_size));

                    (rect, Some(idx), Some(pos), dropdown_rect)
                } else {
                    (rect, None, None, None)
                }
            } else {
                return false;
            }
        };

        match event {
            UiEvent::MouseMove { position: _ } => {
                // Forward hover to dropdown menu
                if let (Some(idx), Some(pos)) = (active_idx, dropdown_pos) {
                    if let Some(menu_bar) = self.ui.get_mut::<MenuBar>(menu_bar_handle) {
                        if let Some((_, menu)) = menu_bar.menus_mut().get_mut(idx) {
                            menu.handle_event_at(event, pos, &theme);
                        }
                    }
                }
                false // Don't consume move events - let UI also handle them
            }

            UiEvent::MouseButton {
                button: MouseButton::Left,
                state: ButtonState::Pressed,
                position,
                modifiers: _,
            } => {
                // Always forward click to menu if one is open - let it handle submenu clicks too
                if let (Some(idx), Some(pos)) = (active_idx, dropdown_pos) {
                    if let Some(menu_bar) = self.ui.get_mut::<MenuBar>(menu_bar_handle) {
                        if let Some((_, menu)) = menu_bar.menus_mut().get_mut(idx) {
                            if menu.handle_event_at(event, pos, &theme) {
                                // Menu item clicked (including submenu items) - close menu
                                menu_bar.close_menu();
                                return true;
                            }
                        }
                    }
                }

                // Check if click is in menu bar
                if menu_bar_rect.contains(*position) {
                    // Let the normal UI handle menu bar clicks
                    return false;
                }

                // Click outside menu dropdown and submenu - close menu
                if let Some(menu_bar) = self.ui.get_mut::<MenuBar>(menu_bar_handle) {
                    menu_bar.close_menu();
                }
                true // Consume the event
            }

            _ => false,
        }
    }

    /// Draws the drag overlay when an asset is being dragged.
    ///
    /// This renders a visual preview of the dragged asset at the cursor position.
    pub(crate) fn draw_drag_overlay(&mut self) {
        use crate::panels::AssetBrowser;

        // Get drag state from asset browser
        let drag_info = if let Some(handle) = self.asset_browser {
            if let Some(browser) = self.ui.get::<AssetBrowser>(handle) {
                browser
                    .drag_state()
                    .map(|state| (state.name.clone(), state.asset_type, state.current_position))
            } else {
                None
            }
        } else {
            None
        };

        // If dragging, draw overlay
        if let Some((name, asset_type, position)) = drag_info {
            // Check viewport before borrowing draw_list mutably
            let is_over_viewport = self.is_point_in_viewport(position);

            let draw_list = self.ui.draw_list_mut();

            // Draw semi-transparent background
            let overlay_width = 150.0;
            let overlay_height = 24.0;
            let padding = 8.0;

            // Position overlay to the right and below cursor
            let overlay_x = position.x + 12.0;
            let overlay_y = position.y + 12.0;

            let overlay_rect = Rect::new(overlay_x, overlay_y, overlay_width, overlay_height);

            // Background with shadow effect
            let shadow_rect = Rect::new(
                overlay_x + 2.0,
                overlay_y + 2.0,
                overlay_width,
                overlay_height,
            );
            draw_list.rounded_rect(shadow_rect, Color::from_rgba8(0, 0, 0, 80), 4.0);

            // Main background
            draw_list.rounded_rect(overlay_rect, Color::from_rgba8(60, 60, 60, 230), 4.0);

            // Border
            draw_list.rounded_rect_outline(
                overlay_rect,
                Color::from_rgba8(100, 100, 100, 255),
                1.0,
                4.0,
            );

            // Icon
            let icon = asset_type.icon();
            draw_list.text(
                icon,
                glam::Vec2::new(overlay_x + padding, overlay_y + 4.0),
                14.0,
                Color::WHITE,
            );

            // Asset name (truncate if too long)
            let display_name = if name.len() > 15 {
                format!("{}...", &name[..12])
            } else {
                name
            };
            draw_list.text(
                display_name,
                glam::Vec2::new(overlay_x + padding + 20.0, overlay_y + 5.0),
                12.0,
                Color::WHITE,
            );

            // Draw drop indicator if over viewport
            if is_over_viewport {
                use crate::panels::AssetType;

                let indicator_size = 8.0;
                let indicator_rect = Rect::new(
                    overlay_x + overlay_width - indicator_size - 4.0,
                    overlay_y + (overlay_height - indicator_size) / 2.0,
                    indicator_size,
                    indicator_size,
                );

                // Green for droppable types (scenes, meshes), red for non-droppable (textures)
                let indicator_color = match asset_type {
                    AssetType::VibeScene | AssetType::Gltf | AssetType::Glb => {
                        Color::from_rgba8(80, 200, 80, 255) // Green
                    }
                    _ => Color::from_rgba8(200, 80, 80, 255), // Red
                };
                draw_list.rounded_rect(indicator_rect, indicator_color, 4.0);
            }
        }
    }

    /// Draws a "No Scene" overlay in the viewport when no scene is loaded.
    ///
    /// This helps users understand they need to create or open a scene first.
    pub(crate) fn draw_no_scene_overlay(&mut self) {
        // Only show if no scene is loaded
        if self.active_scene().is_some() {
            return;
        }

        // Get viewport bounds
        let viewport_bounds = self.find_viewport_bounds();
        let bounds = match viewport_bounds {
            Some(b) => b,
            None => return,
        };

        // Draw to the main UI draw list
        let draw_list = self.ui.draw_list_mut();

        // Semi-transparent dark overlay over the viewport
        let overlay_color = Color::from_rgba8(30, 30, 30, 200);
        draw_list.rect(bounds, overlay_color);

        // Calculate center position for text
        let center_x = bounds.x + bounds.width / 2.0;
        let center_y = bounds.y + bounds.height / 2.0;

        // Draw "No Scene" title
        let title = "No Scene Loaded";
        let title_width = title.len() as f32 * 10.0; // Approximate width
        draw_list.text(
            title,
            glam::Vec2::new(center_x - title_width / 2.0, center_y - 30.0),
            18.0,
            Color::from_rgba8(180, 180, 180, 255),
        );

        // Draw instructions
        let instruction = "File > New  or  Ctrl+N";
        let instruction_width = instruction.len() as f32 * 7.0;
        draw_list.text(
            instruction,
            glam::Vec2::new(center_x - instruction_width / 2.0, center_y + 5.0),
            14.0,
            Color::from_rgba8(140, 140, 140, 255),
        );
    }

    /// Handles events from the context menu widget.
    ///
    /// This should be called each frame to process menu item selections.
    pub(crate) fn handle_context_menu_events(&mut self) {
        use vibe_ui::widgets::menu::Menu;

        let menu_handle = match self.context_menu_widget {
            Some(handle) => handle,
            None => return,
        };

        // Take events from the menu widget
        let events = if let Some(menu) = self.ui.get_mut::<Menu>(menu_handle) {
            menu.take_events()
        } else {
            return;
        };

        // Process events
        for event in events {
            log::debug!("Context menu item selected: {}", event.item_id);
            self.handle_context_menu_selection(&event.item_id);
        }
    }

    /// Forwards mouse events to the context menu for submenu handling.
    ///
    /// Returns true if the event was consumed (menu item clicked).
    pub(crate) fn forward_context_menu_event(&mut self, event: &UiEvent) -> bool {
        use vibe_ui::widgets::menu::Menu;

        let menu_handle = match self.context_menu_widget {
            Some(handle) => handle,
            None => return false,
        };

        if !self.context_menu.is_open() {
            return false;
        }

        // Get theme first to avoid borrow issues
        let theme = self.ui.theme().clone();
        let mouse_position = self.mouse_position;

        // Forward the event to the menu widget for submenu handling
        if let Some(menu) = self.ui.get_mut::<Menu>(menu_handle) {
            use vibe_ui::event::EventResponse;
            use vibe_ui::widget::EventContext;

            // Create a minimal event context
            let mut ctx = EventContext {
                target: menu_handle,
                focus: None,
                hover: Some(menu_handle),
                dragging: false,
                drag_start: None,
                mouse_position,
                theme: &theme,
            };

            let response = menu.handle_event(&mut ctx, event);

            // Check if menu generated any events (item was clicked)
            if !menu.pending_events().is_empty() {
                log::debug!(
                    "Context menu generated {} events",
                    menu.pending_events().len()
                );
                for evt in menu.pending_events() {
                    log::debug!("  Event item_id: {}", evt.item_id);
                }
                return true;
            }

            matches!(response, EventResponse::Handled)
        } else {
            false
        }
    }

    // =========================================================================
    // Dialog system integration
    // =========================================================================

    /// Updates the dialog manager's screen size.
    pub(crate) fn update_dialog_screen_size(&mut self) {
        let size = self.ui.size();
        self.dialog_manager.set_screen_size(size);
    }

    /// Handles events for active dialogs.
    /// Returns true if the event was consumed by a dialog.
    pub(crate) fn handle_dialog_event(&mut self, event: &vibe_ui::event::UiEvent) -> bool {
        self.dialog_manager.handle_event(event, &mut self.ui)
    }

    /// Draws the active dialog overlay.
    pub(crate) fn draw_dialog_overlay(&mut self) {
        use vibe_ui::draw::DrawContext;
        use vibe_ui::widgets::Dialog;

        if let Some(active) = self.dialog_manager.active_dialog() {
            let theme = self.ui.theme().clone();
            let screen_size = self.ui.size();
            let mut ctx = DrawContext::new(&mut self.overlay_draw_list, &theme);

            if let Some(dialog) = self.ui.get::<Dialog>(active) {
                dialog.draw_overlay(&mut ctx, screen_size);
            }
        }
    }

    /// Returns true if a dialog is currently open.
    pub(crate) fn has_active_dialog(&self) -> bool {
        self.dialog_manager.has_active_dialog()
            || self.create_project_dialog.is_visible()
            || self.project_browser.is_visible()
            || self.confirm_save_dialog.is_visible()
    }

    // ========================================
    // Project Dialog Operations
    // ========================================

    /// Shows the Create Project dialog.
    pub(crate) fn show_create_project_dialog(&mut self) {
        let screen_size = self.ui.size();
        self.create_project_dialog.show_centered(screen_size);
    }

    /// Shows the Open Project dialog (Project Browser).
    ///
    /// This will show a project browser dialog allowing the user to select
    /// an existing project to open, or create a new one.
    pub(crate) fn show_open_project_dialog(&mut self) {
        self.show_project_browser();
    }

    /// Handles events for the Create Project dialog.
    /// Returns true if the event was consumed.
    pub(crate) fn handle_create_project_event(&mut self, event: &vibe_ui::event::UiEvent) -> bool {
        if !self.create_project_dialog.is_visible() {
            return false;
        }

        let screen_size = self.ui.size();
        let theme = self.ui.theme().clone();
        self.create_project_dialog
            .handle_event(event, screen_size, &theme)
    }

    /// Draws the Create Project dialog overlay.
    pub(crate) fn draw_create_project_dialog(&mut self) {
        use vibe_ui::draw::DrawContext;

        if !self.create_project_dialog.is_visible() {
            return;
        }

        let theme = self.ui.theme().clone();
        let screen_size = self.ui.size();
        let mut ctx = DrawContext::new(&mut self.overlay_draw_list, &theme);
        self.create_project_dialog
            .draw_overlay(&mut ctx, screen_size);
    }

    /// Checks for Create Project dialog results and handles them.
    ///
    /// When the user confirms the Create Project dialog, this method:
    /// 1. Creates the project directory structure
    /// 2. Initializes vibe.project.toml
    /// 3. Sets the project as current
    /// 4. Updates the asset browser to show project content
    /// 5. Creates a new empty scene
    pub(crate) fn check_create_project_result(&mut self) {
        use crate::project::ProjectState;

        let Some(result) = self.create_project_dialog.take_result() else {
            return;
        };

        log::info!(
            "Create Project: name='{}', path='{}'",
            result.name,
            result.path
        );

        // Build the full project path
        let project_path = std::path::PathBuf::from(&result.path).join(&result.name);

        // Create the project
        match ProjectState::create(&project_path, &result.name) {
            Ok(project) => {
                let project_name = project.name().to_string();

                // Update recent projects
                self.session
                    .recent_projects
                    .add_project(project_name.clone(), project_path.clone());
                self.session.save_recent_projects();

                // Update preferences with last project path
                self.session.preferences.project.last_project_path = Some(project_path.clone());
                if let Err(e) = self.session.save_preferences() {
                    log::warn!("Failed to save preferences after creating project: {e}");
                }

                // Store the project state
                self.session.project = Some(project);

                // Initialize asset registry (will be empty for new project)
                self.session.initialize_asset_registry();

                // Update asset browser to show project content
                self.update_asset_browser_for_project();

                // Update the window title
                self.update_window_title();

                // Create a new empty scene
                self.new_scene();

                // Log to console
                self.log_to_console(
                    crate::panels::LogLevel::Info,
                    &format!(
                        "Created project '{}' at {}",
                        project_name,
                        project_path.display()
                    ),
                );

                log::info!("Project created successfully: {}", project_path.display());
            }
            Err(e) => {
                log::error!("Failed to create project: {e}");
                self.log_to_console(
                    crate::panels::LogLevel::Error,
                    &format!("Failed to create project: {e}"),
                );
            }
        }
    }

    // ========================================
    // Confirm Save Dialog Operations
    // ========================================

    /// Handles events for the Confirm Save dialog.
    /// Returns true if the event was consumed.
    pub(crate) fn handle_confirm_save_event(&mut self, event: &vibe_ui::event::UiEvent) -> bool {
        if !self.confirm_save_dialog.is_visible() {
            return false;
        }

        let screen_size = self.ui.size();
        let theme = self.ui.theme().clone();
        self.confirm_save_dialog
            .handle_event(event, screen_size, &theme)
    }

    /// Draws the Confirm Save dialog overlay.
    pub(crate) fn draw_confirm_save_dialog(&mut self) {
        use vibe_ui::draw::DrawContext;

        if !self.confirm_save_dialog.is_visible() {
            return;
        }

        let theme = self.ui.theme().clone();
        let screen_size = self.ui.size();
        let mut ctx = DrawContext::new(&mut self.overlay_draw_list, &theme);
        self.confirm_save_dialog.draw_overlay(&mut ctx, screen_size);
    }

    /// Checks for Confirm Save dialog results and handles them.
    ///
    /// This method processes the dialog result and executes the pending action
    /// based on the user's choice (Save, Don't Save, or Cancel).
    pub(crate) fn check_confirm_save_result(&mut self) {
        let screen_size = self.ui.size();
        self.process_confirm_save_dialog(screen_size);
    }
}
