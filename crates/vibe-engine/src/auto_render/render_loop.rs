//! Main render loop logic for auto-render.
//!
//! This module contains the `render_frame` function and the setup callback
//! for integrating auto-render with the game engine.

use bevy_ecs::prelude::*;
use glam::{Mat4, Vec2};
use vibe_core::PendingResize;
use vibe_renderer::{
    apply_jitter_to_projection,
    fog::{FogSettings, FogUniform},
    shadow::{ShadowLightUniform, ShadowModelUniform},
    skybox::SkyboxUniform,
    ShadowDataUniform,
};
use vibe_ui::draw::DrawList;

use crate::core::WindowHandle;

use super::extraction::{
    build_lighting_uniform, calculate_shadow_settings, collect_camera_data, collect_lights,
    collect_renderable_entities, find_shadow_casting_light, get_skybox_intensity, RenderableEntity,
};
use super::overlay::DebugOverlay;
use super::state::AutoRenderState;
use super::uniforms::{PbrCameraUniform, PbrModelUniform};

/// Sets up the auto-render callback for the Game builder.
pub fn setup_auto_render(app: &mut crate::core::App) {
    let mut render_initialized = false;

    app.set_render_callback(move |world| {
        // Initialize renderer on first frame
        if !render_initialized {
            if let Some(window_handle) = world.get_resource::<WindowHandle>() {
                match AutoRenderState::new(window_handle.window()) {
                    Ok(state) => {
                        world.insert_resource(state);
                        render_initialized = true;
                        log::info!("Auto-render initialized with PBR lighting");
                    }
                    Err(e) => {
                        log::error!("Failed to initialize auto-render: {}", e);
                        return;
                    }
                }
            }
            return;
        }

        // Handle resize from window events
        if let Some(pending_resize) = world.get_resource::<PendingResize>().copied() {
            let (width, height) = (pending_resize.0, pending_resize.1);
            if width > 0 && height > 0 {
                if let Some(mut state) = world.get_resource_mut::<AutoRenderState>() {
                    log::debug!("Handling resize to {}x{}", width, height);
                    state.context.resize(width, height);
                    state.resize(width, height);
                }
            }
            world.remove_resource::<PendingResize>();
        }

        // Render frame
        render_frame(world);
    });
}

/// Renders a frame with all Mesh+Material entities using PBR lighting.
pub(crate) fn render_frame(world: &mut World) {
    // Collect camera data
    let (view_matrix, projection, camera_position) = collect_camera_data(world);

    // Collect lights from the world
    let lights = collect_lights(world);
    let lighting_uniform = build_lighting_uniform(&lights);

    // Find shadow-casting directional light and calculate light view-projection
    let shadow_light = find_shadow_casting_light(&lights);
    let (light_view_proj, shadow_bias, shadow_resolution) = calculate_shadow_settings(&lights);

    // Collect renderable entities
    let entities_to_render = collect_renderable_entities(world);

    // Check if there's a skybox in the scene
    let skybox_intensity = get_skybox_intensity(world);

    // Pre-create all material bind groups (needs mutable access)
    {
        if let Some(mut render_state) = world.get_resource_mut::<AutoRenderState>() {
            for entity in &entities_to_render {
                // This will load textures and create bind groups as needed
                let _ = render_state.get_or_create_material_bind_group(&entity.material);
            }
        }
    }

    let Some(render_state) = world.get_resource::<AutoRenderState>() else {
        return;
    };

    let output = match render_state.context.get_current_texture() {
        Ok(output) => output,
        Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) => return,
        Err(e) => {
            log::error!("Surface error: {:?}", e);
            return;
        }
    };

    let view = output
        .texture
        .create_view(&wgpu::TextureViewDescriptor::default());

    // === SHADOW PASS ===
    render_shadow_pass(
        world,
        shadow_light.is_some(),
        &entities_to_render,
        light_view_proj,
    );

    // Store the light view-projection matrix for potential use in PBR pass
    if let Some(mut state) = world.get_resource_mut::<AutoRenderState>() {
        state.shadow_light_view_proj = light_view_proj;
    }

    // Re-acquire render_state after the mutable borrow
    let Some(render_state) = world.get_resource::<AutoRenderState>() else {
        return;
    };

    // Get TAA jitter offset for sub-pixel sampling
    let jitter = render_state.post_process.get_taa_jitter();

    // Apply jitter to projection matrix for TAA
    let mut jittered_projection = projection;
    if render_state.post_process.is_taa_enabled() {
        let width = render_state.context.surface_config.width as f32;
        let height = render_state.context.surface_config.height as f32;
        apply_jitter_to_projection(&mut jittered_projection, jitter, width, height);
    }

    // Update PBR camera uniform with jittered projection
    let mut camera_uniform = PbrCameraUniform::new();
    camera_uniform.update(view_matrix, jittered_projection, camera_position);
    render_state.context.queue.write_buffer(
        &render_state.pbr_camera_buffer,
        0,
        bytemuck::cast_slice(&[camera_uniform]),
    );

    // Update lighting uniform
    render_state.context.queue.write_buffer(
        &render_state.lighting_buffer,
        0,
        bytemuck::cast_slice(&[lighting_uniform]),
    );

    // Update shadow data uniform for PBR shader using light's settings
    let shadow_data =
        ShadowDataUniform::from_components(light_view_proj, shadow_resolution, shadow_bias);
    render_state.context.queue.write_buffer(
        &render_state.shadow_data_buffer,
        0,
        bytemuck::cast_slice(&[shadow_data]),
    );

    // Update fog uniform from scene resource (or use default if not present)
    let fog_settings = world
        .get_resource::<FogSettings>()
        .cloned()
        .unwrap_or_default();
    let fog_uniform = FogUniform::from(&fog_settings);
    render_state.context.queue.write_buffer(
        &render_state.fog_buffer,
        0,
        bytemuck::cast_slice(&[fog_uniform]),
    );

    // === SKYBOX PASS ===
    let mut is_first = true;
    if let Some(intensity) = skybox_intensity {
        render_skybox_pass(
            render_state,
            view_matrix,
            jittered_projection,
            camera_position,
            intensity,
        );
        is_first = false;
    }

    // === PBR PASS ===
    render_pbr_pass(world, &entities_to_render, &mut is_first);

    // Handle empty scene - clear the HDR target
    if entities_to_render.is_empty() && skybox_intensity.is_none() {
        render_clear_pass(world);
    }

    // === POST-PROCESSING PASS ===
    render_post_process_pass(world, &view);

    // === DEBUG OVERLAY PASS ===
    render_debug_overlay_pass(world, &view);

    output.present();
}

/// Renders the shadow pass for all entities.
fn render_shadow_pass(
    world: &mut World,
    has_shadow_light: bool,
    entities: &[RenderableEntity],
    light_view_proj: Mat4,
) {
    if !has_shadow_light || entities.is_empty() {
        return;
    }

    let Some(render_state) = world.get_resource::<AutoRenderState>() else {
        return;
    };

    // Update shadow light uniform (shared across all entities)
    let shadow_light_uniform = ShadowLightUniform::new(light_view_proj);
    render_state.context.queue.write_buffer(
        &render_state.shadow_light_buffer,
        0,
        bytemuck::cast_slice(&[shadow_light_uniform]),
    );

    let mut is_first_shadow = true;

    for entity in entities {
        // Calculate model matrix for this entity
        let model_matrix = Mat4::from_scale_rotation_translation(
            entity.transform.scale,
            entity.transform.rotation,
            entity.transform.position,
        );

        // Update shadow model uniform
        let shadow_model_uniform = ShadowModelUniform::new(model_matrix);
        render_state.context.queue.write_buffer(
            &render_state.shadow_model_buffer,
            0,
            bytemuck::cast_slice(&[shadow_model_uniform]),
        );

        // Create encoder for this entity
        let mut shadow_encoder =
            render_state
                .context
                .device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("Shadow Pass Encoder"),
                });

        {
            let mut shadow_pass = shadow_encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Shadow Render Pass"),
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &render_state.shadow_map.view,
                    depth_ops: Some(wgpu::Operations {
                        // Clear only on first entity, then load for subsequent
                        load: if is_first_shadow {
                            wgpu::LoadOp::Clear(1.0)
                        } else {
                            wgpu::LoadOp::Load
                        },
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });

            shadow_pass.set_pipeline(&render_state.shadow_pipeline.pipeline);
            shadow_pass.set_bind_group(0, &render_state.shadow_light_bind_group, &[]);
            shadow_pass.set_bind_group(1, &render_state.shadow_model_bind_group, &[]);

            // Draw the mesh
            if let Some(gpu_mesh) = render_state.get_mesh_for_source(&entity.mesh_source) {
                shadow_pass.set_vertex_buffer(0, gpu_mesh.vertex_buffer.slice(..));
                shadow_pass
                    .set_index_buffer(gpu_mesh.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                shadow_pass.draw_indexed(0..gpu_mesh.num_indices, 0, 0..1);
            }
        }

        render_state
            .context
            .queue
            .submit(std::iter::once(shadow_encoder.finish()));

        is_first_shadow = false;
    }

    log::debug!("Shadow pass rendered {} entities", entities.len());
}

/// Renders the skybox pass.
fn render_skybox_pass(
    render_state: &AutoRenderState,
    view_matrix: Mat4,
    projection: Mat4,
    camera_position: glam::Vec3,
    intensity: f32,
) {
    // Update skybox uniform (use jittered projection for TAA consistency)
    let mut skybox_uniform = SkyboxUniform::new();
    skybox_uniform.update(
        view_matrix,
        projection,
        camera_position,
        intensity,
        false, // use procedural sky
    );
    render_state.context.queue.write_buffer(
        &render_state.skybox_uniform_buffer,
        0,
        bytemuck::cast_slice(&[skybox_uniform]),
    );

    // Render skybox to HDR target
    let mut encoder =
        render_state
            .context
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("Skybox Render Encoder"),
            });

    {
        let hdr_target = render_state.post_process.hdr_target();
        let mut render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Skybox Render Pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &hdr_target.view,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color {
                        r: 0.1,
                        g: 0.1,
                        b: 0.15,
                        a: 1.0,
                    }),
                    store: wgpu::StoreOp::Store,
                },
                depth_slice: None,
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &hdr_target.depth_view,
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

        render_pass.set_pipeline(&render_state.skybox_pipeline.pipeline);
        render_pass.set_bind_group(0, &render_state.skybox_uniform_bind_group, &[]);
        render_pass.set_bind_group(1, &render_state.skybox_texture_bind_group, &[]);
        render_pass.draw(0..3, 0..1); // Full-screen triangle
    }

    render_state
        .context
        .queue
        .submit(std::iter::once(encoder.finish()));
}

/// Renders the PBR pass for all entities.
fn render_pbr_pass(world: &mut World, entities: &[RenderableEntity], is_first: &mut bool) {
    let Some(render_state) = world.get_resource::<AutoRenderState>() else {
        return;
    };

    for entity in entities {
        // Calculate model matrix
        let model_matrix = Mat4::from_scale_rotation_translation(
            entity.transform.scale,
            entity.transform.rotation,
            entity.transform.position,
        );

        // Create PBR model uniform
        let model_uniform =
            PbrModelUniform::from_material(&entity.material).with_transform(model_matrix);

        render_state.context.queue.write_buffer(
            &render_state.pbr_model_buffer,
            0,
            bytemuck::cast_slice(&[model_uniform]),
        );

        let mut encoder =
            render_state
                .context
                .device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("PBR Render Encoder"),
                });

        {
            let (color_load, depth_load) = if *is_first {
                (
                    wgpu::LoadOp::Clear(wgpu::Color {
                        r: 0.1,
                        g: 0.1,
                        b: 0.15,
                        a: 1.0,
                    }),
                    wgpu::LoadOp::Clear(1.0),
                )
            } else {
                (wgpu::LoadOp::Load, wgpu::LoadOp::Load)
            };
            *is_first = false;

            // Render to HDR target
            let hdr_target = render_state.post_process.hdr_target();
            let mut render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("PBR Render Pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &hdr_target.view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: color_load,
                        store: wgpu::StoreOp::Store,
                    },
                    depth_slice: None,
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &hdr_target.depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: depth_load,
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });

            // Use PBR pipeline with all six bind groups
            render_pass.set_pipeline(&render_state.pbr_pipeline.pipeline);
            render_pass.set_bind_group(0, &render_state.pbr_camera_bind_group, &[]);
            render_pass.set_bind_group(1, &render_state.lighting_bind_group, &[]);
            render_pass.set_bind_group(2, &render_state.pbr_model_bind_group, &[]);
            render_pass.set_bind_group(3, &render_state.shadow_bind_group, &[]);

            // Use per-material texture bind group (or default if no textures)
            let material_key = (
                entity.material.base_color_texture.clone(),
                entity.material.metallic_roughness_texture.clone(),
                entity.material.normal_texture.clone(),
            );
            let material_bind_group = render_state
                .material_bind_group_cache
                .get(&material_key)
                .unwrap_or(&render_state.material_texture_bind_group);
            render_pass.set_bind_group(4, material_bind_group, &[]);

            // Full IBL bind group for environment reflections (BRDF LUT + irradiance + prefilter)
            render_pass.set_bind_group(5, &render_state.ibl_bind_group, &[]);

            // Fog bind group for atmospheric effects
            render_pass.set_bind_group(6, &render_state.fog_bind_group, &[]);

            // Get mesh for this entity
            if let Some(gpu_mesh) = render_state.get_mesh_for_source(&entity.mesh_source) {
                render_pass.set_vertex_buffer(0, gpu_mesh.vertex_buffer.slice(..));
                render_pass
                    .set_index_buffer(gpu_mesh.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                render_pass.draw_indexed(0..gpu_mesh.num_indices, 0, 0..1);
            }
        }

        render_state
            .context
            .queue
            .submit(std::iter::once(encoder.finish()));
    }
}

/// Renders a clear pass when the scene is empty.
fn render_clear_pass(world: &mut World) {
    let Some(render_state) = world.get_resource::<AutoRenderState>() else {
        return;
    };

    let mut encoder =
        render_state
            .context
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("Auto-Render Clear Encoder"),
            });

    {
        let hdr_target = render_state.post_process.hdr_target();
        let _render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Auto-Render Clear Pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &hdr_target.view,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color {
                        r: 0.1,
                        g: 0.1,
                        b: 0.15,
                        a: 1.0,
                    }),
                    store: wgpu::StoreOp::Store,
                },
                depth_slice: None,
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &hdr_target.depth_view,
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

    render_state
        .context
        .queue
        .submit(std::iter::once(encoder.finish()));
}

/// Applies post-processing effects (bloom, tonemapping) from HDR target to swapchain.
fn render_post_process_pass(world: &mut World, view: &wgpu::TextureView) {
    if let Some(mut render_state) = world.get_resource_mut::<AutoRenderState>() {
        // Clone Arc references to avoid borrow conflicts
        let device = render_state.context.device.clone();
        let queue = render_state.context.queue.clone();

        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("Post-Processing Encoder"),
        });

        render_state
            .post_process
            .apply(&device, &queue, &mut encoder, view);

        queue.submit(std::iter::once(encoder.finish()));
    }
}

/// Renders the debug overlay if there are any lines to display.
fn render_debug_overlay_pass(world: &mut World, view: &wgpu::TextureView) {
    let overlay_lines: Option<Vec<String>> = world
        .get_resource::<DebugOverlay>()
        .filter(|d| !d.lines.is_empty())
        .map(|d| d.lines.clone());

    if let Some(lines) = overlay_lines {
        if let Some(mut render_state) = world.get_resource_mut::<AutoRenderState>() {
            let device = render_state.context.device.clone();
            let queue = render_state.context.queue.clone();

            // Build draw list from debug overlay lines
            let mut draw_list = DrawList::new();
            let font_size = 16.0;
            let line_height = 20.0;
            let padding = 10.0;

            for (i, line) in lines.iter().enumerate() {
                let y = padding + (i as f32) * line_height;
                draw_list.text(
                    line.clone(),
                    Vec2::new(padding, y),
                    font_size,
                    vibe_ui::theme::Color::new(1.0, 1.0, 1.0, 1.0),
                );
            }

            // Prepare text renderer
            render_state
                .text_renderer
                .prepare(&device, &queue, &draw_list);

            // Create render pass for overlay
            let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("Debug Overlay Encoder"),
            });

            {
                let mut render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("Debug Overlay Pass"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Load, // Don't clear, just overlay
                            store: wgpu::StoreOp::Store,
                        },
                        depth_slice: None,
                    })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });

                // Render text
                if let Err(e) = render_state.text_renderer.render(&mut render_pass) {
                    log::warn!("Failed to render debug overlay: {:?}", e);
                }
            }

            queue.submit(std::iter::once(encoder.finish()));
        }
    }
}
