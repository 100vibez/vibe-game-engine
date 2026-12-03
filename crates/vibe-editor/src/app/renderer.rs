//! 3D viewport rendering and frame loop.
//!
//! This module contains the main render loop and helper functions for
//! 3D rendering operations.

use crate::gizmo::GizmoMode;

use super::{EditorApp, RenderState};

/// Clears the screen with the editor background color.
pub fn clear_screen(
    render_state: &RenderState,
    encoder: &mut wgpu::CommandEncoder,
    view: &wgpu::TextureView,
) {
    let _clear_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("Clear Pass"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(wgpu::Color {
                    r: 0.118, // #1e1e1e - editor background
                    g: 0.118,
                    b: 0.118,
                    a: 1.0,
                }),
                store: wgpu::StoreOp::Store,
            },
            depth_slice: None,
        })],
        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
            view: &render_state.depth_view,
            depth_ops: Some(wgpu::Operations {
                load: wgpu::LoadOp::Clear(1.0),
                store: wgpu::StoreOp::Store,
            }),
            stencil_ops: None,
        }),
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
}

/// Renders the 3D viewport content (grid, entities, gizmo).
pub fn render_3d_viewport(
    render_state: &RenderState,
    encoder: &mut wgpu::CommandEncoder,
    view: &wgpu::TextureView,
    viewport_bounds: &vibe_ui::widget::Rect,
    scale_factor: f32,
) {
    let mut render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("Viewport 3D Render Pass"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Load,
                store: wgpu::StoreOp::Store,
            },
            depth_slice: None,
        })],
        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
            view: &render_state.depth_view,
            depth_ops: Some(wgpu::Operations {
                load: wgpu::LoadOp::Load,
                store: wgpu::StoreOp::Store,
            }),
            stencil_ops: None,
        }),
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });

    // Set viewport and scissor for the viewport panel area
    let scale = scale_factor;
    render_pass.set_viewport(
        viewport_bounds.x * scale,
        viewport_bounds.y * scale,
        viewport_bounds.width * scale,
        viewport_bounds.height * scale,
        0.0,
        1.0,
    );
    render_pass.set_scissor_rect(
        (viewport_bounds.x * scale) as u32,
        (viewport_bounds.y * scale) as u32,
        (viewport_bounds.width * scale) as u32,
        (viewport_bounds.height * scale) as u32,
    );

    // Render grid
    render_state.grid_renderer.render(&mut render_pass);

    // Render scene entities
    render_state.entity_renderer.render(&mut render_pass);

    // Render gizmo (on top of entities)
    render_state.gizmo_renderer.render(&mut render_pass);
}

/// Renders the UI layer.
pub fn render_ui(
    render_state: &mut RenderState,
    encoder: &mut wgpu::CommandEncoder,
    view: &wgpu::TextureView,
) {
    let mut render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("Editor UI Render Pass"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Load,
                store: wgpu::StoreOp::Store,
            },
            depth_slice: None,
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });

    // Render UI shapes
    render_state.ui_pipeline.render(&mut render_pass);

    // Render text
    render_state
        .text_renderer
        .render(&mut render_pass)
        .expect("Failed to render text");
}

impl EditorApp {
    /// Renders a frame.
    ///
    /// This is the main render loop that:
    /// 1. Handles UI events (tree, property grid, buttons, console)
    /// 2. Syncs panel state with editor state
    /// 3. Layouts and draws the UI
    /// 4. Prepares renderer data (entities, gizmo)
    /// 5. Executes render passes (clear, viewport, UI)
    pub(crate) fn render(&mut self) {
        // Handle tree selection events before rendering
        self.handle_tree_events();

        // Handle property grid events
        self.handle_property_events();

        // Handle tool button events
        self.handle_tool_button_events();

        // Handle console panel events
        self.handle_console_events();

        // Handle scene tab events (switching/closing tabs)
        self.handle_scene_tab_events();

        // Sync scene tabs with SceneManager
        self.sync_scene_tabs();

        // Handle asset browser events
        self.handle_asset_browser_events();

        // Handle context menu events
        self.handle_context_menu_events();

        // Poll thumbnail cache for ready thumbnails
        self.poll_thumbnail_cache();

        // Handle play mode button events
        self.handle_play_mode_buttons();

        // Handle menu bar events
        self.handle_menu_bar_events();

        // Check for Create Project dialog results
        self.check_create_project_result();

        // Check for Confirm Save dialog results
        self.check_confirm_save_result();

        // Handle Project Browser dialog events
        self.handle_project_browser_events();

        // Update Edit menu undo/redo availability
        self.update_edit_menu_state();

        // Check for autosave
        self.check_autosave();

        // Sync inspector panel with selection
        self.sync_inspector_panel();

        // Update status bar with current info (selection, entity count, camera, FPS)
        self.update_status_bar();

        // Get screen size first (physical pixels)
        let (physical_width, physical_height) = if let Some(rs) = &self.render_state {
            (rs.config.width, rs.config.height)
        } else {
            return;
        };

        // Convert to logical pixels for UI layout (account for HiDPI scaling)
        let logical_width = physical_width as f32 / self.scale_factor as f32;
        let logical_height = physical_height as f32 / self.scale_factor as f32;

        // Layout UI using logical pixels
        let size = vibe_ui::widget::Size::new(logical_width, logical_height);
        self.ui.layout(size);

        // Find viewport bounds for 3D rendering (before borrowing render_state)
        let viewport_bounds = self.find_viewport_bounds();

        // Draw UI to draw list
        self.ui.draw();

        // Draw "No Scene" overlay if no scene is loaded
        self.draw_no_scene_overlay();

        // Draw menu bar overlay (dropdown menus)
        self.draw_menu_bar_overlay();

        // Draw drag overlay if asset is being dragged
        self.draw_drag_overlay();

        // Draw dialog overlay (dialogs are on top of everything)
        self.draw_dialog_overlay();

        // Draw Create Project dialog (specialized dialog)
        self.draw_create_project_dialog();

        // Draw Project Browser dialog (specialized dialog)
        self.draw_project_browser_dialog();

        // Draw Confirm Save dialog (specialized dialog)
        self.draw_confirm_save_dialog();

        // Get viewport camera matrices (before borrowing render_state)
        let view_proj = if let Some(viewport) = &self.viewport {
            let aspect = if let Some(bounds) = &viewport_bounds {
                bounds.width / bounds.height.max(1.0)
            } else {
                viewport.aspect_ratio()
            };
            viewport.camera().view_projection_matrix(aspect)
        } else {
            glam::Mat4::IDENTITY
        };

        // Get scene and selection for entity rendering (clone scene to avoid borrow issues)
        let scene_clone = self.active_scene().cloned();
        let selection = self.active_selection().to_vec();

        let render_state = match &mut self.render_state {
            Some(rs) => rs,
            None => return,
        };

        // Get surface texture
        let output = match render_state.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(t)
            | wgpu::CurrentSurfaceTexture::Suboptimal(t) => t,
            wgpu::CurrentSurfaceTexture::Lost | wgpu::CurrentSurfaceTexture::Outdated => {
                // Reconfigure surface
                render_state
                    .surface
                    .configure(&render_state.device, &render_state.config);
                return;
            }
            e => {
                log::error!("Surface error: {e:?}");
                return;
            }
        };

        let view = output
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());

        // Update UI pipeline screen size (logical pixels for coords, physical for scissor)
        render_state
            .ui_pipeline
            .set_screen_size(logical_width, logical_height);
        render_state
            .ui_pipeline
            .set_physical_size(physical_width, physical_height);
        render_state.ui_pipeline.prepare(
            &render_state.device,
            &render_state.queue,
            self.ui.draw_list(),
        );

        // Update text renderer screen size (physical pixels), scale factor, and prepare
        render_state
            .text_renderer
            .set_screen_size(physical_width, physical_height);
        render_state
            .text_renderer
            .set_scale_factor(self.scale_factor as f32);
        render_state.text_renderer.prepare(
            &render_state.device,
            &render_state.queue,
            self.ui.draw_list(),
        );

        // Update grid camera uniform
        render_state
            .grid_renderer
            .update_camera(&render_state.queue, view_proj);

        // Update entity renderer camera uniform
        render_state
            .entity_renderer
            .update_camera(&render_state.queue, view_proj);

        // Prepare entity data for rendering (must be done BEFORE the render pass)
        if let Some(ref scene) = scene_clone {
            render_state
                .entity_renderer
                .prepare(&render_state.queue, scene, &selection);
        }

        // Prepare gizmo for rendering
        let camera_distance = if let Some(viewport) = &self.viewport {
            viewport.camera().distance
        } else {
            10.0
        };

        // Set gizmo mode and visibility based on selection
        render_state.gizmo_renderer.set_mode(self.gizmo_mode);

        if !selection.is_empty() && self.gizmo_mode != GizmoMode::Select {
            // Get first selected entity's position
            if let Some(ref scene) = scene_clone {
                if let Some(entity) = scene.get_entity(selection[0]) {
                    let position = entity.transform.position;
                    let rotation = entity.transform.rotation;
                    render_state
                        .gizmo_renderer
                        .set_transform(position, rotation);
                    render_state.gizmo_renderer.set_visible(true);
                } else {
                    render_state.gizmo_renderer.set_visible(false);
                }
            } else {
                render_state.gizmo_renderer.set_visible(false);
            }
        } else {
            render_state.gizmo_renderer.set_visible(false);
        }

        // Prepare gizmo geometry (must be done BEFORE the render pass)
        render_state
            .gizmo_renderer
            .prepare(&render_state.queue, view_proj, camera_distance);

        // Create encoder
        let mut encoder =
            render_state
                .device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("Editor Render Encoder"),
                });

        // Clear pass - always clear the entire screen first
        clear_screen(render_state, &mut encoder, &view);

        // 3D Viewport render pass (render grid and entities in viewport area)
        // Grid always renders; entities only when there's a scene
        if let Some(bounds) = &viewport_bounds {
            render_3d_viewport(
                render_state,
                &mut encoder,
                &view,
                bounds,
                self.scale_factor as f32,
            );
        }

        // UI Render pass
        render_ui(render_state, &mut encoder, &view);

        // Submit main UI commands BEFORE preparing overlay
        // (overlay prepare overwrites GPU buffers, so main UI must be submitted first)
        render_state.queue.submit(std::iter::once(encoder.finish()));

        // Overlay render pass (menu dropdowns on top of everything)
        if !self.overlay_draw_list.is_empty() {
            // Create new encoder for overlay
            let mut overlay_encoder =
                render_state
                    .device
                    .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                        label: Some("Overlay Render Encoder"),
                    });

            // Prepare overlay
            render_state.ui_pipeline.prepare(
                &render_state.device,
                &render_state.queue,
                &self.overlay_draw_list,
            );
            render_state.text_renderer.prepare(
                &render_state.device,
                &render_state.queue,
                &self.overlay_draw_list,
            );

            // Render overlay
            render_ui(render_state, &mut overlay_encoder, &view);

            // Submit overlay commands
            render_state
                .queue
                .submit(std::iter::once(overlay_encoder.finish()));
        }

        // Trim text atlas to free unused glyphs
        render_state.text_renderer.trim();

        render_state.queue.present(output);
    }
}
