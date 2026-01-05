//! Input event handling and conversion.
//!
//! This module handles input events from winit and converts them to editor actions:
//! - Mouse movement, clicks, and wheel events
//! - Keyboard input and shortcuts
//! - Camera navigation (Alt+mouse orbit/pan/zoom)
//! - Cursor management

use glam::Vec2;
use winit::{
    dpi::PhysicalPosition,
    event::{ElementState, KeyEvent, MouseButton as WinitMouseButton, MouseScrollDelta},
    keyboard::PhysicalKey,
};

use vibe_ui::event::{ButtonState, Modifiers as UiModifiers, MouseButton, UiEvent};
use winit::window::CursorIcon;

use crate::gizmo::GizmoMode;

use super::event_handler;
use super::EditorApp;

impl EditorApp {
    /// Handles cursor moved events.
    pub(crate) fn handle_cursor_moved(&mut self, position: PhysicalPosition<f64>) {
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

        // Forward to context menu for submenu hover effects
        self.forward_context_menu_event(&event);

        // Handle menu events first (for hover effects on dropdown)
        self.handle_menu_event(&event);
        self.ui.handle_event(&event);

        // Update cursor based on current state (gizmo, camera, or UI)
        self.update_cursor();
    }

    /// Handles mouse input (button press/release) events.
    pub(crate) fn handle_mouse_input(&mut self, state: ElementState, button: WinitMouseButton) {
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

        // Handle menu events first (menus need to capture clicks outside their widget rect)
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
    pub(crate) fn handle_mouse_wheel(&mut self, delta: MouseScrollDelta) {
        let scroll_delta = match delta {
            MouseScrollDelta::LineDelta(x, y) => Vec2::new(x * 20.0, y * 20.0),
            MouseScrollDelta::PixelDelta(p) => Vec2::new(p.x as f32, p.y as f32),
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
    pub(crate) fn handle_keyboard_input(&mut self, event: &KeyEvent) {
        let key = match event.physical_key {
            PhysicalKey::Code(code) => event_handler::convert_key_code(code),
            _ => vibe_ui::event::KeyCode::Unknown,
        };

        let modifiers = vibe_ui::event::Modifiers::default(); // TODO: Track modifiers

        // Handle keyboard shortcuts
        if event.state == ElementState::Pressed {
            self.handle_keyboard_shortcut(event);
        }

        let ui_event = if event.state == ElementState::Pressed {
            UiEvent::KeyDown { key, modifiers }
        } else {
            UiEvent::KeyUp { key, modifiers }
        };
        self.ui.handle_event(&ui_event);
    }

    /// Handles keyboard shortcuts.
    fn handle_keyboard_shortcut(&mut self, event: &KeyEvent) {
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
                    self.new_scene();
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

    /// Checks if a point is inside the viewport bounds.
    pub(crate) fn is_point_in_viewport(&self, point: Vec2) -> bool {
        if let Some(bounds) = self.find_viewport_bounds() {
            point.x >= bounds.x
                && point.x <= bounds.x + bounds.width
                && point.y >= bounds.y
                && point.y <= bounds.y + bounds.height
        } else {
            false
        }
    }

    /// Checks if Alt key is held.
    pub(crate) fn is_alt_held(&self) -> bool {
        self.keyboard_modifiers.state().alt_key()
    }

    /// Checks if camera navigation is active (Alt + any mouse button in viewport).
    pub(crate) fn is_camera_navigating(&self) -> bool {
        self.mouse_in_viewport
            && self.is_alt_held()
            && (self.left_mouse_held || self.middle_mouse_held || self.right_mouse_held)
    }

    /// Handles camera input from mouse movement.
    ///
    /// Camera controls (Unity/Unreal style):
    /// - Alt+LMB: Orbit around target
    /// - Alt+MMB: Pan camera
    /// - Alt+RMB: Zoom in/out
    /// - Scroll wheel: Zoom (no modifier needed)
    pub(crate) fn handle_camera_input(&mut self, delta: Vec2) {
        // Only process camera input if Alt is held
        if !self.is_alt_held() {
            return;
        }

        // Sensitivity values
        const ORBIT_SENSITIVITY: f32 = 0.01;
        const PAN_SENSITIVITY: f32 = 0.05;
        const ZOOM_SENSITIVITY: f32 = 0.02;

        if let Some(viewport) = &mut self.viewport {
            if self.left_mouse_held {
                // Orbit: Alt + LMB drag
                viewport
                    .camera_mut()
                    .orbit(delta.x, -delta.y, ORBIT_SENSITIVITY);
            } else if self.middle_mouse_held {
                // Pan: Alt + MMB drag
                viewport
                    .camera_mut()
                    .pan(-delta.x, delta.y, PAN_SENSITIVITY);
            } else if self.right_mouse_held {
                // Zoom: Alt + RMB drag (vertical movement)
                viewport.camera_mut().zoom(delta.y, ZOOM_SENSITIVITY);
            }
        }
    }

    /// Handles camera zoom from scroll wheel.
    pub(crate) fn handle_camera_zoom(&mut self, delta: f32) {
        const ZOOM_SENSITIVITY: f32 = 0.1;

        if let Some(viewport) = &mut self.viewport {
            viewport.camera_mut().zoom(delta, ZOOM_SENSITIVITY);
        }
    }

    /// Sets the window cursor icon.
    ///
    /// This provides visual feedback during camera navigation and gizmo operations.
    pub(crate) fn set_cursor(&self, cursor: CursorIcon) {
        if let Some(window) = &self.window {
            window.set_cursor(cursor);
        }
    }

    /// Updates the cursor icon based on current interaction state.
    ///
    /// Called when mouse button state changes or gizmo drag state changes.
    pub(crate) fn update_cursor(&self) {
        let cursor = if self.is_gizmo_dragging() {
            // Show move cursor during gizmo drag
            CursorIcon::Move
        } else if self.is_camera_navigating() {
            // Camera navigation active (Alt + mouse button)
            if self.left_mouse_held {
                // Alt+LMB orbit - show grab cursor
                CursorIcon::Grab
            } else if self.middle_mouse_held {
                // Alt+MMB pan - show grabbing cursor
                CursorIcon::Grabbing
            } else if self.right_mouse_held {
                // Alt+RMB zoom - show zoom cursor (NS resize for vertical)
                CursorIcon::NsResize
            } else {
                CursorIcon::Default
            }
        } else {
            // Check UI cursor (for SplitPanel splitters, etc.)
            match self.ui.cursor() {
                vibe_ui::CursorIcon::ResizeHorizontal => CursorIcon::EwResize,
                vibe_ui::CursorIcon::ResizeVertical => CursorIcon::NsResize,
                vibe_ui::CursorIcon::Text => CursorIcon::Text,
                vibe_ui::CursorIcon::Pointer => CursorIcon::Pointer,
                vibe_ui::CursorIcon::Move => CursorIcon::Move,
                vibe_ui::CursorIcon::Grab => CursorIcon::Grab,
                vibe_ui::CursorIcon::Grabbing => CursorIcon::Grabbing,
                vibe_ui::CursorIcon::NotAllowed => CursorIcon::NotAllowed,
                vibe_ui::CursorIcon::Crosshair => CursorIcon::Crosshair,
                vibe_ui::CursorIcon::Default => CursorIcon::Default,
            }
        };
        self.set_cursor(cursor);
    }

    /// Focuses the camera on the selected entity or origin.
    pub(crate) fn focus_camera_on_selection(&mut self) {
        let focus_position = if self.state.selection().is_empty() {
            glam::Vec3::ZERO
        } else {
            // Try to get the position of the first selected entity
            if let Some(scene) = self.state.scene() {
                let first_selected = self.state.selection()[0];
                if let Some(entity) = scene.entities.iter().find(|e| e.id == first_selected) {
                    entity.transform.position
                } else {
                    glam::Vec3::ZERO
                }
            } else {
                glam::Vec3::ZERO
            }
        };

        if let Some(viewport) = &mut self.viewport {
            viewport.camera_mut().focus_on(focus_position);
        }
    }

    /// Resets the camera to the default position.
    pub(crate) fn reset_camera(&mut self) {
        if let Some(viewport) = &mut self.viewport {
            viewport.camera_mut().reset();
        }
    }
}
