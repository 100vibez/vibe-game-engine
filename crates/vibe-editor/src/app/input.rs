//! Camera and input handling for the editor.
//!
//! Handles viewport navigation (orbit, pan, zoom) and cursor management.

use glam::Vec2;
use std::time::Instant;
use winit::window::CursorIcon;

use vibe_ui::prelude::*;

use crate::panels::LogLevel;
use crate::session::NoticeLevel;

use super::EditorApp;

impl EditorApp {
    /// Checks if a point is inside the viewport bounds.
    pub(super) fn is_point_in_viewport(&self, point: Vec2) -> bool {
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
    pub(super) fn is_alt_held(&self) -> bool {
        self.keyboard_modifiers.state().alt_key()
    }

    /// Checks if camera navigation is active (Alt + any mouse button in viewport).
    pub(super) fn is_camera_navigating(&self) -> bool {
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
    pub(super) fn handle_camera_input(&mut self, delta: Vec2) {
        // Only process camera input if Alt is held
        if !self.is_alt_held() {
            return;
        }

        // Sensitivity values
        const ORBIT_SENSITIVITY: f32 = 0.01;
        const PAN_SENSITIVITY: f32 = 0.05;
        const ZOOM_SENSITIVITY: f32 = 0.02;

        let camera = &mut self.session.camera;
        if self.left_mouse_held {
            // Orbit: Alt + LMB drag
            camera.orbit(delta.x, -delta.y, ORBIT_SENSITIVITY);
        } else if self.middle_mouse_held {
            // Pan: Alt + MMB drag
            camera.pan(-delta.x, delta.y, PAN_SENSITIVITY);
        } else if self.right_mouse_held {
            // Zoom: Alt + RMB drag (vertical movement)
            camera.zoom(delta.y, ZOOM_SENSITIVITY);
        }
    }

    /// Handles camera zoom from scroll wheel.
    pub(super) fn handle_camera_zoom(&mut self, delta: f32) {
        const ZOOM_SENSITIVITY: f32 = 0.1;

        self.session.camera.zoom(delta, ZOOM_SENSITIVITY);
    }

    /// Sets the window cursor icon.
    ///
    /// This provides visual feedback during camera navigation and gizmo operations.
    pub(super) fn set_cursor(&self, cursor: CursorIcon) {
        if let Some(window) = &self.window {
            window.set_cursor(cursor);
        }
    }

    /// Updates the cursor icon based on current interaction state.
    ///
    /// Called when mouse button state changes or gizmo drag state changes.
    pub(super) fn update_cursor(&self) {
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
    pub(super) fn focus_camera_on_selection(&mut self) {
        let focus_position = if !self.active_selection().is_empty() {
            // Try to get the position of the first selected entity
            if let Some(scene) = self.active_scene() {
                let first_selected = self.active_selection()[0];
                if let Some(entity) = scene.entities.iter().find(|e| e.id == first_selected) {
                    entity.transform.position
                } else {
                    glam::Vec3::ZERO
                }
            } else {
                glam::Vec3::ZERO
            }
        } else {
            glam::Vec3::ZERO
        };

        self.session.camera.focus_on(focus_position);
    }

    /// Resets the camera to the default position.
    pub(super) fn reset_camera(&mut self) {
        self.session.camera.reset();
    }

    /// Toggles the console panel visibility.
    pub(super) fn toggle_console(&mut self) {
        self.show_console = !self.show_console;
        log::info!(
            "Console {}",
            if self.show_console { "shown" } else { "hidden" }
        );

        // Update console container visibility
        if let Some(container) = self.console_panel_container {
            if let Some(widget) = self.ui.widget_mut(container) {
                widget.base_mut().visible = self.show_console;
            }
        }

        // Request redraw
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }

    /// Updates the status bar with current information.
    ///
    /// This should be called each frame to display:
    /// - Selection info (number of selected entities)
    /// - Total entity count in the scene
    /// - Camera position
    /// - Frame time and FPS
    pub(super) fn update_status_bar(&mut self) {
        // Calculate frame time
        let now = Instant::now();
        if let Some(last_time) = self.last_frame_time {
            let frame_time_ms = last_time.elapsed().as_secs_f32() * 1000.0;
            // Exponential moving average for smooth FPS display
            self.smoothed_frame_time_ms = self.smoothed_frame_time_ms * 0.9 + frame_time_ms * 0.1;
        }
        self.last_frame_time = Some(now);

        // Calculate status text values first (to avoid borrow conflicts with ui.get_mut)
        let selection_text = {
            let selection = self.active_selection();
            let selection_count = selection.len();
            if selection_count == 0 {
                "No selection".to_string()
            } else if selection_count == 1 {
                // Get the name of the selected entity
                let entity_id = selection[0];
                self.active_scene()
                    .and_then(|scene| scene.get_entity(entity_id))
                    .map_or_else(
                        || "1 entity selected".to_string(),
                        |entity| format!("Selected: {}", entity.name),
                    )
            } else {
                format!("{} entities selected", selection_count)
            }
        };

        let entity_count = self.active_scene().map_or(0, |s| s.entities.len());

        // Update selection info
        if let Some(handle) = self.status_selection_text {
            if let Some(text) = self.ui.get_mut::<Text>(handle) {
                text.set_text(&selection_text);
            }
        }

        // Update entity count
        if let Some(handle) = self.status_entity_count_text {
            if let Some(text) = self.ui.get_mut::<Text>(handle) {
                text.set_text(format!("Entities: {entity_count}"));
            }
        }

        // Update camera position
        if let Some(handle) = self.status_camera_text {
            if let Some(text) = self.ui.get_mut::<Text>(handle) {
                let pos = self.session.camera.position();
                text.set_text(format!("Cam: ({:.1}, {:.1}, {:.1})", pos.x, pos.y, pos.z));
            }
        }

        // Update frame time / FPS
        if let Some(handle) = self.status_fps_text {
            if let Some(text) = self.ui.get_mut::<Text>(handle) {
                let fps = if self.smoothed_frame_time_ms > 0.0 {
                    1000.0 / self.smoothed_frame_time_ms
                } else {
                    0.0
                };
                text.set_text(format!(
                    "{:.1}ms ({:.0} FPS)",
                    self.smoothed_frame_time_ms, fps
                ));
            }
        }
    }

    /// Logs a message to the console panel.
    pub(super) fn log_to_console(&mut self, level: LogLevel, message: &str) {
        if let Some(console_handle) = self.console_panel {
            if let Some(console) = self
                .ui
                .get_mut::<crate::panels::ConsolePanel>(console_handle)
            {
                match level {
                    LogLevel::Debug => console.debug(message),
                    LogLevel::Info => console.info(message),
                    LogLevel::Warn => console.warn(message),
                    LogLevel::Error => console.error(message),
                }
            }
        }
    }

    /// Shows the messages of the session's last operations in the console.
    pub(super) fn flush_notices(&mut self) {
        for notice in self.session.take_notices() {
            let level = match notice.level {
                NoticeLevel::Info => LogLevel::Info,
                NoticeLevel::Warn => LogLevel::Warn,
                NoticeLevel::Error => LogLevel::Error,
            };
            self.log_to_console(level, &notice.message);
        }
    }

    /// Updates the window title based on project name, scene name, and dirty state.
    ///
    /// Title format:
    /// - No project: "Vibe Editor"
    /// - Project only: "Vibe Editor - \[ProjectName\]"
    /// - Project + Scene: "Vibe Editor - \[ProjectName\] - \[SceneName\]*"
    pub(super) fn update_window_title(&self) {
        if let Some(window) = &self.window {
            let title = match (self.session.project.as_ref(), self.active_scene()) {
                // Project and scene loaded
                (Some(project), Some(scene)) => {
                    let dirty_marker = if self.is_active_scene_dirty() {
                        "*"
                    } else {
                        ""
                    };
                    format!(
                        "Vibe Editor - {} - {}{}",
                        project.name(),
                        scene.name,
                        dirty_marker
                    )
                }
                // Only project loaded (no scene)
                (Some(project), None) => {
                    format!("Vibe Editor - {}", project.name())
                }
                // Only scene loaded (no project - legacy mode)
                (None, Some(scene)) => {
                    let dirty_marker = if self.is_active_scene_dirty() {
                        "*"
                    } else {
                        ""
                    };
                    format!("Vibe Editor - {}{}", scene.name, dirty_marker)
                }
                // Nothing loaded
                (None, None) => "Vibe Editor".to_string(),
            };
            window.set_title(&title);
        }
    }
}
