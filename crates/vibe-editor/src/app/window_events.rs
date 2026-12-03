//! Window event handling for the editor.
//!
//! Contains the `ApplicationHandler` implementation for `EditorApp`.

use glam::Vec2;
use winit::{
    application::ApplicationHandler,
    dpi::LogicalSize,
    event::{ElementState, MouseButton as WinitMouseButton, WindowEvent},
    event_loop::ActiveEventLoop,
    keyboard::PhysicalKey,
    window::{Window, WindowId},
};

use std::sync::Arc;

use vibe_ui::event::{ButtonState, Modifiers as UiModifiers, MouseButton};
use vibe_ui::prelude::*;

use super::event_handler;
use super::EditorApp;
use crate::gizmo::GizmoMode;

impl ApplicationHandler for EditorApp {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }

        // Create window with saved size from preferences (or defaults)
        let window_attrs = Window::default_attributes()
            .with_title("Vibe Editor")
            .with_inner_size(LogicalSize::new(
                self.session.preferences.window_width as f64,
                self.session.preferences.window_height as f64,
            ));

        let window = Arc::new(
            event_loop
                .create_window(window_attrs)
                .expect("Failed to create window"),
        );
        self.window = Some(window.clone());

        // Get scale factor for HiDPI support
        self.scale_factor = window.scale_factor();
        log::info!("Window scale factor: {}", self.scale_factor);

        // Initialize render state
        self.init_render_state(window);

        log::info!("Editor window created");

        // Handle startup (auto-load project or show project browser)
        self.handle_startup();
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        match event {
            WindowEvent::CloseRequested => {
                log::info!("Close requested, checking for unsaved changes...");
                self.save_preferences();

                // Check for unsaved changes before closing
                let screen_size = self.ui.size();
                if self.request_exit_with_save_check(screen_size) {
                    // No unsaved changes, exit immediately
                    event_loop.exit();
                }
                // If there are unsaved changes, the dialog is now showing
                // and exit_requested will be set when the user responds
            }

            WindowEvent::Resized(size) => {
                self.resize(size);
            }

            WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                log::info!(
                    "Scale factor changed: {} -> {}",
                    self.scale_factor,
                    scale_factor
                );
                self.scale_factor = scale_factor;

                // Get new physical size from the window
                if let Some(window) = &self.window {
                    let new_size = window.inner_size();
                    self.resize(new_size);
                }
            }

            WindowEvent::RedrawRequested => {
                self.render();

                // Check if exit was requested (e.g., from menu)
                if self.exit_requested {
                    event_loop.exit();
                    return;
                }

                // Request another frame
                if let Some(window) = &self.window {
                    window.request_redraw();
                }
            }

            WindowEvent::CursorMoved { position, .. } => {
                self.handle_cursor_moved(position);
            }

            WindowEvent::MouseInput { state, button, .. } => {
                self.handle_mouse_input(state, button);
            }

            WindowEvent::MouseWheel { delta, .. } => {
                self.handle_mouse_wheel(delta);
            }

            WindowEvent::ModifiersChanged(modifiers) => {
                self.keyboard_modifiers = modifiers;
            }

            WindowEvent::KeyboardInput { event, .. } => {
                self.handle_keyboard_input(&event);
            }

            _ => {}
        }
    }
}

/// Window event helper implementations for `EditorApp`.
impl EditorApp {
    /// Handles cursor moved events.
    pub(super) fn handle_cursor_moved(&mut self, position: winit::dpi::PhysicalPosition<f64>) {
        // Convert from physical pixels to logical pixels for UI
        let scale = self.scale_factor as f32;
        let new_position = Vec2::new(position.x as f32 / scale, position.y as f32 / scale);
        let delta = new_position - self.last_mouse_position;
        self.last_mouse_position = new_position;
        self.mouse_position = new_position;

        // Update whether mouse is in viewport
        self.mouse_in_viewport = self.is_point_in_viewport(new_position);

        // Handle gizmo drag if active
        if self.is_gizmo_dragging() {
            self.handle_gizmo_drag(new_position);
        } else if self.mouse_in_viewport {
            // Handle camera controls if Alt + mouse button is held
            if self.is_camera_navigating() {
                self.handle_camera_input(delta);
            } else if !self.left_mouse_held {
                // Update gizmo hover state (only when not dragging anything)
                self.handle_gizmo_hover(new_position);
            }
        }

        let event = UiEvent::MouseMove {
            position: self.mouse_position,
        };

        // Handle dialog events first (dialogs are modal)
        if self.handle_project_browser_event(&event) {
            // Event consumed by Project Browser dialog
        } else if self.handle_create_project_event(&event) {
            // Event consumed by Create Project dialog
        } else if self.handle_confirm_save_event(&event) {
            // Event consumed by Confirm Save dialog
        } else if !self.handle_dialog_event(&event) {
            // Forward to context menu for submenu hover effects
            self.forward_context_menu_event(&event);

            // Handle menu events first (for hover effects on dropdown)
            self.handle_menu_event(&event);
            self.ui.handle_event(&event);
        }

        // Update cursor based on current state (gizmo, camera, or UI)
        self.update_cursor();
    }

    /// Handles mouse input events.
    pub(super) fn handle_mouse_input(&mut self, state: ElementState, button: WinitMouseButton) {
        let ui_button = match button {
            WinitMouseButton::Left => MouseButton::Left,
            WinitMouseButton::Right => MouseButton::Right,
            WinitMouseButton::Middle => MouseButton::Middle,
            WinitMouseButton::Other(n) => MouseButton::Other(n as u8),
            _ => MouseButton::Other(0),
        };
        let ui_state = match state {
            ElementState::Pressed => ButtonState::Pressed,
            ElementState::Released => ButtonState::Released,
        };

        // Track mouse button state for camera controls (Unity/Unreal style: Alt + mouse)
        match button {
            WinitMouseButton::Left => {
                if state == ElementState::Pressed {
                    self.left_mouse_held = true;
                    // Reset last mouse position when starting potential camera control
                    self.last_mouse_position = self.mouse_position;
                    // NOTE: Don't close context menu here - wait until after event forwarding
                    // so submenu item clicks can be processed first
                    // Update cursor for Alt+LMB orbit mode
                    self.update_cursor();
                } else {
                    self.left_mouse_held = false;
                    // Restore default cursor
                    self.update_cursor();
                }
            }
            WinitMouseButton::Right => {
                if state == ElementState::Pressed {
                    self.right_mouse_held = true;
                    // Reset last mouse position when starting potential camera control
                    self.last_mouse_position = self.mouse_position;
                    // Update cursor for Alt+RMB zoom mode
                    self.update_cursor();
                } else {
                    // On release, check if we should open context menu
                    // (only if mouse didn't move much and Alt wasn't used for camera zoom)
                    let mouse_delta = (self.mouse_position - self.last_mouse_position).length();
                    let was_camera_navigation = mouse_delta > 5.0 && self.is_alt_held();
                    if !was_camera_navigation && mouse_delta < 5.0 {
                        self.open_context_menu(self.mouse_position);
                    }
                    self.right_mouse_held = false;
                    // Restore default cursor
                    self.update_cursor();
                }
            }
            WinitMouseButton::Middle => {
                self.middle_mouse_held = state == ElementState::Pressed;
                if self.middle_mouse_held {
                    self.last_mouse_position = self.mouse_position;
                }
                // Update cursor for Alt+MMB pan mode
                self.update_cursor();
            }
            _ => {}
        }

        // Convert winit modifiers to vibe_ui modifiers
        let mods = self.keyboard_modifiers.state();
        let ui_modifiers = UiModifiers {
            shift: mods.shift_key(),
            ctrl: mods.control_key(),
            alt: mods.alt_key(),
            logo: mods.super_key(),
        };

        let event = UiEvent::MouseButton {
            button: ui_button,
            state: ui_state,
            position: self.mouse_position,
            modifiers: ui_modifiers,
        };

        // Handle dialog events first (dialogs are modal and block everything)
        if self.handle_project_browser_event(&event) {
            // Event consumed by Project Browser dialog - skip all other handling
        } else if self.handle_create_project_event(&event) {
            // Event consumed by Create Project dialog - skip all other handling
        } else if self.handle_confirm_save_event(&event) {
            // Event consumed by Confirm Save dialog - skip all other handling
        } else if self.handle_dialog_event(&event) {
            // Event consumed by dialog - skip all other handling
        } else {
            // Handle menu events (menus need to capture clicks outside their widget rect)
            // Forward to context menu first for submenu handling
            let context_menu_was_open = self.context_menu.is_open();
            let context_menu_handled = self.forward_context_menu_event(&event);

            if context_menu_handled {
                // Context menu item clicked - process events immediately
                self.handle_context_menu_events();
                // Close context menu after processing the action
                self.close_context_menu();
            } else if context_menu_was_open
                && ui_button == MouseButton::Left
                && ui_state == ButtonState::Pressed
            {
                // User clicked outside context menu - close it
                self.close_context_menu();
            } else if !self.handle_menu_event(&event) {
                self.ui.handle_event(&event);
            }
        }

        // Handle gizmo and viewport interactions on left click
        // Skip if Alt is held (Alt+LMB is for camera orbit)
        if button == WinitMouseButton::Left && !self.is_alt_held() {
            if state == ElementState::Pressed {
                // Try to start gizmo drag first
                if self.mouse_in_viewport && self.try_start_gizmo_drag(self.mouse_position) {
                    // Gizmo drag started, update cursor
                    self.update_cursor();
                } else if self.mouse_in_viewport {
                    // If gizmo drag didn't start, do entity picking
                    self.handle_viewport_pick(self.mouse_position);
                }
            } else {
                // End gizmo drag on release
                let was_dragging = self.is_gizmo_dragging();
                self.end_gizmo_drag();
                if was_dragging {
                    // Restore cursor after gizmo drag
                    self.update_cursor();
                }
            }
        }
    }

    /// Handles mouse wheel events.
    pub(super) fn handle_mouse_wheel(&mut self, delta: winit::event::MouseScrollDelta) {
        let scroll_delta = match delta {
            winit::event::MouseScrollDelta::LineDelta(x, y) => Vec2::new(x * 20.0, y * 20.0),
            winit::event::MouseScrollDelta::PixelDelta(p) => Vec2::new(p.x as f32, p.y as f32),
        };

        // Handle camera zoom when mouse is in viewport
        if self.mouse_in_viewport {
            self.handle_camera_zoom(scroll_delta.y);
        }

        let event = UiEvent::MouseWheel {
            delta: scroll_delta,
            position: self.mouse_position,
        };
        self.ui.handle_event(&event);
    }

    /// Handles keyboard input events.
    pub(super) fn handle_keyboard_input(&mut self, event: &winit::event::KeyEvent) {
        let key = match event.physical_key {
            PhysicalKey::Code(code) => event_handler::convert_key_code(code),
            _ => vibe_ui::event::KeyCode::Unknown,
        };

        let modifiers = vibe_ui::event::Modifiers::default(); // TODO: Track modifiers

        // Handle keyboard shortcuts (skip if dialog is open - dialog handles its own keys)
        if event.state == ElementState::Pressed && !self.has_active_dialog() {
            use winit::keyboard::KeyCode as WK;

            // Check for modifier keys (Ctrl on Windows/Linux, Cmd on macOS)
            #[cfg(target_os = "macos")]
            let cmd_or_ctrl = self.keyboard_modifiers.state().super_key();
            #[cfg(not(target_os = "macos"))]
            let cmd_or_ctrl = self.keyboard_modifiers.state().control_key();

            let shift_held = self.keyboard_modifiers.state().shift_key();

            if let PhysicalKey::Code(code) = event.physical_key {
                // Handle global shortcuts first (they work everywhere)
                let handled = match code {
                    // Undo: Ctrl+Z / Cmd+Z
                    WK::KeyZ if cmd_or_ctrl && !shift_held => {
                        if self.undo() {
                            self.sync_hierarchy_tree();
                            self.sync_inspector_panel();
                        }
                        true
                    }
                    // Redo: Ctrl+Y or Ctrl+Shift+Z / Cmd+Y or Cmd+Shift+Z
                    WK::KeyY if cmd_or_ctrl => {
                        if self.redo() {
                            self.sync_hierarchy_tree();
                            self.sync_inspector_panel();
                        }
                        true
                    }
                    WK::KeyZ if cmd_or_ctrl && shift_held => {
                        if self.redo() {
                            self.sync_hierarchy_tree();
                            self.sync_inspector_panel();
                        }
                        true
                    }
                    // Open: Ctrl+O / Cmd+O
                    WK::KeyO if cmd_or_ctrl => {
                        self.show_open_dialog();
                        true
                    }
                    // Save: Ctrl+S / Cmd+S
                    WK::KeyS if cmd_or_ctrl && !shift_held => {
                        self.save_scene();
                        true
                    }
                    // Save As: Ctrl+Shift+S / Cmd+Shift+S
                    WK::KeyS if cmd_or_ctrl && shift_held => {
                        self.show_save_as_dialog();
                        true
                    }
                    // New Scene: Ctrl+N / Cmd+N
                    WK::KeyN if cmd_or_ctrl => {
                        let screen_size = self.ui.size();
                        if self.request_new_scene_with_save_check(screen_size) {
                            self.new_scene();
                        }
                        true
                    }
                    // Copy: Ctrl+C / Cmd+C
                    WK::KeyC if cmd_or_ctrl => {
                        self.copy_selected_entities();
                        true
                    }
                    // Paste: Ctrl+V / Cmd+V
                    WK::KeyV if cmd_or_ctrl => {
                        self.paste_entities();
                        true
                    }
                    _ => false,
                };

                // If not handled by undo/redo, check other shortcuts
                if !handled {
                    match code {
                        // Tool mode shortcuts (Q/W/E/R)
                        WK::KeyQ if self.mouse_in_viewport => {
                            self.set_gizmo_mode(GizmoMode::Select);
                        }
                        WK::KeyW if self.mouse_in_viewport => {
                            self.set_gizmo_mode(GizmoMode::Translate);
                        }
                        WK::KeyE if self.mouse_in_viewport => {
                            self.set_gizmo_mode(GizmoMode::Rotate);
                        }
                        WK::KeyR if self.mouse_in_viewport => {
                            self.set_gizmo_mode(GizmoMode::Scale);
                        }
                        WK::KeyF if self.mouse_in_viewport => {
                            // Focus on selected entity or origin
                            self.focus_camera_on_selection();
                        }
                        WK::Home if self.mouse_in_viewport => {
                            // Reset camera to default position
                            self.reset_camera();
                        }
                        WK::Backquote => {
                            // Toggle console visibility
                            self.toggle_console();
                        }
                        WK::Delete | WK::Backspace => {
                            // Delete selected entity
                            self.delete_selected_entity();
                        }
                        _ => {}
                    }
                }
            }
        }

        let ui_event = if event.state == ElementState::Pressed {
            UiEvent::KeyDown { key, modifiers }
        } else {
            UiEvent::KeyUp { key, modifiers }
        };

        // Handle dialog events first (dialogs are modal)
        if self.handle_project_browser_event(&ui_event) {
            // Event consumed by Project Browser dialog
        } else if self.handle_create_project_event(&ui_event) {
            // Event consumed by Create Project dialog
        } else if self.handle_confirm_save_event(&ui_event) {
            // Event consumed by Confirm Save dialog
        } else if !self.handle_dialog_event(&ui_event) {
            self.ui.handle_event(&ui_event);
        }

        // Also send CharInput events for text input (winit provides text in event.text)
        if event.state == ElementState::Pressed {
            if let Some(text) = &event.text {
                for c in text.chars() {
                    let char_event = UiEvent::CharInput { char: c };
                    // Route to dialogs first
                    if self.handle_project_browser_event(&char_event) {
                        // Consumed by Project Browser dialog
                    } else if self.handle_create_project_event(&char_event) {
                        // Consumed by Create Project dialog
                    } else if self.handle_confirm_save_event(&char_event) {
                        // Consumed by Confirm Save dialog
                    } else if !self.handle_dialog_event(&char_event) {
                        self.ui.handle_event(&char_event);
                    }
                }
            }
        }
    }
}
