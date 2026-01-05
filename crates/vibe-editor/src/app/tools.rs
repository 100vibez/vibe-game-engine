//! Tool state and gizmo operations.
//!
//! This module handles:
//! - Gizmo mode (Select, Translate, Rotate, Scale)
//! - Tool button UI updates
//! - Gizmo hover detection and drag operations
//! - Entity picking in the viewport

use glam::Vec2;
use uuid::Uuid;
use vibe_ui::prelude::*;

use crate::commands::TransformChangeCommand;
use crate::gizmo::GizmoMode;
use crate::picking;

use super::EditorApp;

impl EditorApp {
    /// Sets the current gizmo mode and updates the UI.
    pub(crate) fn set_gizmo_mode(&mut self, mode: GizmoMode) {
        if self.gizmo_mode == mode {
            return; // No change needed
        }

        self.gizmo_mode = mode;
        self.update_tool_button_highlighting();
        self.update_tool_mode_text();

        log::info!("Gizmo mode: {mode:?}");
    }

    /// Updates the viewport overlay text to show the current tool mode.
    pub(crate) fn update_tool_mode_text(&mut self) {
        if let Some(handle) = self.tool_mode_text {
            if let Some(text) = self.ui.get_mut::<Text>(handle) {
                let mode_text = format!(
                    "{} ({})",
                    self.gizmo_mode.display_name(),
                    self.gizmo_mode.shortcut()
                );
                text.set_text(&mode_text);
            }
        }
    }

    /// Updates the tool button highlighting based on the current gizmo mode.
    pub(crate) fn update_tool_button_highlighting(&mut self) {
        use vibe_ui::theme::Color;

        let active_bg = Color::from_hex("#0078d4").expect("valid hex"); // Accent blue
        let inactive_bg = Color::from_hex("#3c3c3c").expect("valid hex"); // Dark gray

        // Update Select button
        if let Some(handle) = self.select_tool_button {
            if let Some(button) = self.ui.get_mut::<Button>(handle) {
                button.background = Some(if self.gizmo_mode == GizmoMode::Select {
                    active_bg
                } else {
                    inactive_bg
                });
            }
        }

        // Update Move button
        if let Some(handle) = self.move_tool_button {
            if let Some(button) = self.ui.get_mut::<Button>(handle) {
                button.background = Some(if self.gizmo_mode == GizmoMode::Translate {
                    active_bg
                } else {
                    inactive_bg
                });
            }
        }

        // Update Rotate button
        if let Some(handle) = self.rotate_tool_button {
            if let Some(button) = self.ui.get_mut::<Button>(handle) {
                button.background = Some(if self.gizmo_mode == GizmoMode::Rotate {
                    active_bg
                } else {
                    inactive_bg
                });
            }
        }

        // Update Scale button
        if let Some(handle) = self.scale_tool_button {
            if let Some(button) = self.ui.get_mut::<Button>(handle) {
                button.background = Some(if self.gizmo_mode == GizmoMode::Scale {
                    active_bg
                } else {
                    inactive_bg
                });
            }
        }
    }

    /// Creates a ray from viewport screen position.
    pub(crate) fn create_viewport_ray(&self, screen_pos: Vec2) -> Option<(picking::Ray, f32)> {
        let viewport_bounds = self.find_viewport_bounds()?;

        // Check if position is inside viewport
        if screen_pos.x < viewport_bounds.x
            || screen_pos.x > viewport_bounds.x + viewport_bounds.width
            || screen_pos.y < viewport_bounds.y
            || screen_pos.y > viewport_bounds.y + viewport_bounds.height
        {
            return None;
        }

        // Calculate position relative to viewport
        let viewport_x = screen_pos.x - viewport_bounds.x;
        let viewport_y = screen_pos.y - viewport_bounds.y;

        // Get view-projection matrix
        let viewport = self.viewport.as_ref()?;
        let aspect = viewport_bounds.width / viewport_bounds.height.max(1.0);
        let view_proj = viewport.camera().view_projection_matrix(aspect);
        let camera_distance = viewport.camera().distance;

        let ray = picking::screen_to_ray(
            viewport_x,
            viewport_y,
            viewport_bounds.width,
            viewport_bounds.height,
            view_proj,
        );

        Some((ray, camera_distance))
    }

    /// Handles gizmo hover detection on mouse move.
    pub(crate) fn handle_gizmo_hover(&mut self, screen_pos: Vec2) {
        let (ray, camera_distance) = match self.create_viewport_ray(screen_pos) {
            Some(r) => r,
            None => return,
        };

        if let Some(render_state) = &mut self.render_state {
            let (axis, _point) = render_state.gizmo_renderer.pick_axis(&ray, camera_distance);
            render_state.gizmo_renderer.set_hovered_axis(axis);
        }
    }

    /// Attempts to start a gizmo drag. Returns true if drag started.
    pub(crate) fn try_start_gizmo_drag(&mut self, screen_pos: Vec2) -> bool {
        if self.gizmo_mode == GizmoMode::Select {
            return false;
        }

        let selection = self.state.selection();
        if selection.is_empty() {
            return false;
        }

        let (ray, camera_distance) = match self.create_viewport_ray(screen_pos) {
            Some(r) => r,
            None => return false,
        };

        // Get selected entity's transform
        let entity_id = selection[0];
        let scene = match self.state.scene() {
            Some(s) => s,
            None => return false,
        };
        let entity = match scene.get_entity(entity_id) {
            Some(e) => e,
            None => return false,
        };
        let entity_position = entity.transform.position;

        if let Some(render_state) = &mut self.render_state {
            let (axis, point) = render_state.gizmo_renderer.pick_axis(&ray, camera_distance);
            if axis != crate::gizmo::GizmoAxis::None {
                if let Some(hit_point) = point {
                    render_state.gizmo_renderer.start_drag(
                        axis,
                        entity_position,
                        entity.transform.rotation,
                        entity.transform.scale,
                        screen_pos,
                        hit_point,
                    );
                    return true;
                }
            }
        }

        false
    }

    /// Handles gizmo drag during mouse move.
    pub(crate) fn handle_gizmo_drag(&mut self, screen_pos: Vec2) {
        let (ray, _camera_distance) = match self.create_viewport_ray(screen_pos) {
            Some(r) => r,
            None => return,
        };

        // Get camera position for delta calculations
        let camera_pos = match &self.viewport {
            Some(v) => v.camera().position(),
            None => return,
        };

        // Get first selected entity ID
        let selection = self.state.selection();
        if selection.is_empty() {
            return;
        }
        let entity_id = selection[0];

        // Calculate transform delta based on gizmo mode
        let render_state = match &mut self.render_state {
            Some(rs) => rs,
            None => return,
        };

        if !render_state.gizmo_renderer.is_dragging() {
            return;
        }

        match self.gizmo_mode {
            GizmoMode::Translate => {
                if let Some(new_position) = render_state
                    .gizmo_renderer
                    .calculate_translate_delta(&ray, camera_pos)
                {
                    // Update entity position in scene
                    if let Some(scene) = self.state.scene_mut() {
                        if let Some(entity) = scene.get_entity_mut(entity_id) {
                            entity.transform.position = new_position;
                        }
                    }
                    // Update gizmo position to follow entity
                    render_state
                        .gizmo_renderer
                        .set_transform(new_position, glam::Quat::IDENTITY);
                }
            }
            GizmoMode::Rotate => {
                if let Some(new_rotation) = render_state
                    .gizmo_renderer
                    .calculate_rotate_delta(&ray, camera_pos)
                {
                    // Update entity rotation in scene
                    if let Some(scene) = self.state.scene_mut() {
                        if let Some(entity) = scene.get_entity_mut(entity_id) {
                            entity.transform.rotation = new_rotation;
                        }
                    }
                }
            }
            GizmoMode::Scale => {
                if let Some(new_scale) = render_state
                    .gizmo_renderer
                    .calculate_scale_delta(&ray, camera_pos)
                {
                    // Update entity scale in scene
                    if let Some(scene) = self.state.scene_mut() {
                        if let Some(entity) = scene.get_entity_mut(entity_id) {
                            entity.transform.scale = new_scale;
                        }
                    }
                }
            }
            GizmoMode::Select => {}
        }
    }

    /// Ends gizmo drag operation and creates an undo/redo command.
    pub(crate) fn end_gizmo_drag(&mut self) {
        // Capture drag state before clearing it
        let drag_state = self
            .render_state
            .as_ref()
            .and_then(|rs| rs.gizmo_renderer.drag_state().cloned());

        let drag_state = match drag_state {
            Some(ds) => ds,
            None => return,
        };

        // Get the selected entity ID
        let selection = self.state.selection();
        if selection.is_empty() {
            if let Some(render_state) = &mut self.render_state {
                render_state.gizmo_renderer.end_drag();
            }
            return;
        }
        let entity_id = selection[0];

        // Get current (final) transform values from the scene
        let (entity_name, new_position, new_rotation, new_scale) = {
            let scene = if let Some(s) = self.state.scene() {
                s
            } else {
                if let Some(render_state) = &mut self.render_state {
                    render_state.gizmo_renderer.end_drag();
                }
                return;
            };
            let entity = if let Some(e) = scene.get_entity(entity_id) {
                e
            } else {
                if let Some(render_state) = &mut self.render_state {
                    render_state.gizmo_renderer.end_drag();
                }
                return;
            };
            (
                entity.name.clone(),
                entity.transform.position,
                entity.transform.rotation,
                entity.transform.scale,
            )
        };

        // End the drag in the renderer
        if let Some(render_state) = &mut self.render_state {
            render_state.gizmo_renderer.end_drag();
        }

        // Check if transform actually changed
        let position_changed =
            (drag_state.start_position - new_position).length_squared() > f32::EPSILON;
        let rotation_changed = drag_state.start_rotation != new_rotation;
        let scale_changed = (drag_state.start_scale - new_scale).length_squared() > f32::EPSILON;

        if position_changed || rotation_changed || scale_changed {
            // Create the transform change command
            let cmd = TransformChangeCommand::new(
                entity_id,
                &entity_name,
                drag_state.start_position.to_array(),
                [
                    drag_state.start_rotation.x,
                    drag_state.start_rotation.y,
                    drag_state.start_rotation.z,
                    drag_state.start_rotation.w,
                ],
                drag_state.start_scale.to_array(),
                new_position.to_array(),
                [
                    new_rotation.x,
                    new_rotation.y,
                    new_rotation.z,
                    new_rotation.w,
                ],
                new_scale.to_array(),
            );

            // Execute through command history (enables merging for rapid drags)
            if let Some(scene) = self.state.scene_mut() {
                self.command_history.execute(Box::new(cmd), scene);
                log::debug!(
                    "Created TransformChangeCommand for entity '{entity_name}' ({entity_id})"
                );
            }
        } else {
            log::debug!("Gizmo drag ended with no transform change");
        }

        // Sync inspector to show updated values
        self.sync_inspector_panel();
    }

    /// Checks if gizmo is currently being dragged.
    pub(crate) fn is_gizmo_dragging(&self) -> bool {
        self.render_state
            .as_ref()
            .is_some_and(|rs| rs.gizmo_renderer.is_dragging())
    }

    /// Handles entity picking when the user clicks in the viewport.
    ///
    /// This converts the screen position to a ray and tests against scene entities.
    pub(crate) fn handle_viewport_pick(&mut self, screen_pos: Vec2) {
        // Get viewport bounds
        let viewport_bounds = match self.find_viewport_bounds() {
            Some(bounds) => bounds,
            None => return,
        };

        // Check if click is inside viewport
        if screen_pos.x < viewport_bounds.x
            || screen_pos.x > viewport_bounds.x + viewport_bounds.width
            || screen_pos.y < viewport_bounds.y
            || screen_pos.y > viewport_bounds.y + viewport_bounds.height
        {
            return;
        }

        // Get scene
        let scene = if let Some(s) = self.state.scene() {
            s
        } else {
            log::debug!("No scene loaded, clearing selection");
            self.state.clear_selection();
            return;
        };

        // Calculate position relative to viewport
        let viewport_x = screen_pos.x - viewport_bounds.x;
        let viewport_y = screen_pos.y - viewport_bounds.y;

        // Get view-projection matrix
        let view_proj = match &self.viewport {
            Some(viewport) => {
                let aspect = viewport_bounds.width / viewport_bounds.height.max(1.0);
                viewport.camera().view_projection_matrix(aspect)
            }
            None => return,
        };

        // Convert screen position to ray
        let ray = picking::screen_to_ray(
            viewport_x,
            viewport_y,
            viewport_bounds.width,
            viewport_bounds.height,
            view_proj,
        );

        log::debug!(
            "Picking ray: origin={:?}, direction={:?}",
            ray.origin,
            ray.direction
        );

        // Pick entity
        if let Some(result) = picking::pick_entity(&ray, scene) {
            // Get entity name for logging
            let entity_name = scene
                .get_entity(result.entity_id)
                .map_or("Unknown", |e| e.name.as_str());

            log::info!(
                "Picked entity '{}' (id: {:?}) at distance {:.2}, hit point: {:?}",
                entity_name,
                result.entity_id,
                result.distance,
                result.hit_point
            );

            // Update selection
            self.state.set_selection(vec![result.entity_id]);
        } else {
            log::debug!("No entity under cursor, clearing selection");
            self.state.clear_selection();
        }
    }

    /// Focuses the viewport camera on the given entity.
    pub(crate) fn focus_on_entity(&mut self, entity_id: Uuid) {
        if let Some(scene) = self.state.scene() {
            if let Some(entity) = scene.get_entity(entity_id) {
                if let Some(viewport) = &mut self.viewport {
                    // Get entity position from transform
                    let position = entity.transform.position;
                    viewport.camera_mut().focus_on(position);
                    log::info!("Focused on entity at {position:?}");
                }
            }
        }
    }
}
