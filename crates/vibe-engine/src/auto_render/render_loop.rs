//! Main render loop for the auto-render system.
//!
//! This module contains the frame rendering logic including shadow pass,
//! skybox pass, PBR pass, and post-processing.

use bevy_ecs::prelude::*;
use glam::{Mat4, Vec3};
use vibe_renderer::{
    apply_jitter_to_projection,
    fog::{FogSettings, FogUniform},
    shadow::{ShadowLightUniform, ShadowModelUniform},
    skybox::{Skybox, SkyboxUniform},
    ShadowDataUniform, SsrCameraUniform,
};

use super::extraction::{
    build_lighting_uniform, calculate_shadow_settings, collect_camera_data, collect_lights,
    collect_renderable_entities, default_camera, find_shadow_casting_light, get_camera_near_far,
    RenderableEntity,
};
use super::overlay::render_debug_overlay;
use super::state::AutoRenderState;
use super::uniforms::{PbrCameraUniform, PbrLightingUniform, PbrModelUniform};

/// Renders a frame with all Mesh+Material entities using PBR lighting.
#[allow(clippy::too_many_lines)]
pub(crate) fn render_frame(world: &mut World) {
    // Collect camera data
    let camera_data = collect_camera_data(world);

    // Default camera if none in scene
    let (view_matrix, projection, camera_position) =
        camera_data.unwrap_or_else(|| default_camera(world));

    // Collect lights from the world
    let lights = collect_lights(world);
    let lighting_uniform = build_lighting_uniform(&lights);

    // Find shadow-casting directional light and calculate light view-projection
    let (light_view_proj, shadow_bias, shadow_resolution) = calculate_shadow_settings(&lights);

    // Collect renderable entities
    let entities_to_render = collect_renderable_entities(world);

    // Check if there's a skybox in the scene
    let skybox_intensity: Option<f32> = {
        let mut query = world.query::<&Skybox>();
        query.iter(world).next().map(|s| s.intensity)
    };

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
            log::error!("Surface error: {e:?}");
            return;
        }
    };

    let view = output
        .texture
        .create_view(&wgpu::TextureViewDescriptor::default());

    // === SHADOW PASS ===
    render_shadow_pass(world, &entities_to_render, &lights, light_view_proj);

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
        #[allow(clippy::cast_precision_loss)] // dimensions fit in f32
        let width = render_state.context.surface_config.width as f32;
        #[allow(clippy::cast_precision_loss)] // dimensions fit in f32
        let height = render_state.context.surface_config.height as f32;
        apply_jitter_to_projection(&mut jittered_projection, jitter, width, height);
    }

    // Update uniforms
    update_frame_uniforms(
        render_state,
        view_matrix,
        jittered_projection,
        camera_position,
        &lighting_uniform,
        light_view_proj,
        shadow_resolution,
        shadow_bias,
    );

    // Update fog uniform from scene resource (or use default if not present)
    let fog_settings = world
        .get_resource::<FogSettings>()
        .copied()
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
    let Some(render_state) = world.get_resource::<AutoRenderState>() else {
        return;
    };

    render_pbr_pass(render_state, &entities_to_render, is_first);

    // Handle empty scene - clear the HDR target
    if entities_to_render.is_empty() && skybox_intensity.is_none() {
        render_clear_pass(render_state);
    }

    // === POST-PROCESSING PASS ===
    let (near, far) = get_camera_near_far(world);

    if let Some(mut render_state) = world.get_resource_mut::<AutoRenderState>() {
        render_post_process_pass(
            &mut render_state,
            &view,
            view_matrix,
            projection,
            camera_position,
            near,
            far,
        );
    }

    // === DEBUG OVERLAY PASS ===
    render_debug_overlay(world, &view);

    output.present();
}

/// Renders the shadow pass for all entities.
fn render_shadow_pass(
    world: &mut World,
    entities: &[RenderableEntity],
    lights: &super::extraction::CollectedLights,
    light_view_proj: Mat4,
) {
    let shadow_light = find_shadow_casting_light(lights);
    if shadow_light.is_none() || entities.is_empty() {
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

/// Updates all per-frame uniforms.
#[allow(clippy::too_many_arguments)]
fn update_frame_uniforms(
    render_state: &AutoRenderState,
    view_matrix: Mat4,
    jittered_projection: Mat4,
    camera_position: Vec3,
    lighting_uniform: &PbrLightingUniform,
    light_view_proj: Mat4,
    shadow_resolution: u32,
    shadow_bias: f32,
) {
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
        bytemuck::cast_slice(&[*lighting_uniform]),
    );

    // Update shadow data uniform for PBR shader using light's settings
    let shadow_data =
        ShadowDataUniform::from_components(light_view_proj, shadow_resolution, shadow_bias);
    render_state.context.queue.write_buffer(
        &render_state.shadow_data_buffer,
        0,
        bytemuck::cast_slice(&[shadow_data]),
    );
}

/// Renders the skybox pass.
fn render_skybox_pass(
    render_state: &AutoRenderState,
    view_matrix: Mat4,
    jittered_projection: Mat4,
    camera_position: Vec3,
    intensity: f32,
) {
    // Update skybox uniform (use jittered projection for TAA consistency)
    let mut skybox_uniform = SkyboxUniform::new();
    skybox_uniform.update(
        view_matrix,
        jittered_projection,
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

        // First, clear the normal buffer separately since skybox pipeline doesn't output to it.
        {
            let _clear_normal_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Clear Normal Buffer Pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &hdr_target.normal_view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 0.5,
                            g: 0.5,
                            b: 1.0,
                            a: 1.0, // neutral normal + roughness 1.0 = no SSR
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                    depth_slice: None,
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            // Pass ends immediately, just clearing
        }

        // Now render skybox to HDR color and depth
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
fn render_pbr_pass(
    render_state: &AutoRenderState,
    entities: &[RenderableEntity],
    mut is_first: bool,
) {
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
            // Render to HDR target with MRT (color + normal buffer for SSR)
            let hdr_target = render_state.post_process.hdr_target();
            let (color_load, depth_load, normal_load) = if is_first {
                (
                    wgpu::LoadOp::Clear(wgpu::Color {
                        r: 0.1,
                        g: 0.1,
                        b: 0.15,
                        a: 1.0,
                    }),
                    wgpu::LoadOp::Clear(1.0),
                    // Clear normal buffer: neutral normal (0.5, 0.5, 1.0) + roughness 1.0
                    wgpu::LoadOp::Clear(wgpu::Color {
                        r: 0.5,
                        g: 0.5,
                        b: 1.0,
                        a: 1.0,
                    }),
                )
            } else {
                (wgpu::LoadOp::Load, wgpu::LoadOp::Load, wgpu::LoadOp::Load)
            };
            is_first = false;
            let mut render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("PBR Render Pass"),
                color_attachments: &[
                    // Location 0: HDR color + reflection mask
                    Some(wgpu::RenderPassColorAttachment {
                        view: &hdr_target.view,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: color_load,
                            store: wgpu::StoreOp::Store,
                        },
                        depth_slice: None,
                    }),
                    // Location 1: World-space normals + roughness (for SSR)
                    Some(wgpu::RenderPassColorAttachment {
                        view: &hdr_target.normal_view,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: normal_load,
                            store: wgpu::StoreOp::Store,
                        },
                        depth_slice: None,
                    }),
                ],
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

/// Renders a clear pass for empty scenes.
fn render_clear_pass(render_state: &AutoRenderState) {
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
            color_attachments: &[
                // Location 0: HDR color
                Some(wgpu::RenderPassColorAttachment {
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
                }),
                // Location 1: Normal buffer (clear to neutral normal + full roughness)
                Some(wgpu::RenderPassColorAttachment {
                    view: &hdr_target.normal_view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 0.5,
                            g: 0.5,
                            b: 1.0,
                            a: 1.0, // roughness 1.0 = no SSR
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                    depth_slice: None,
                }),
            ],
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

/// Renders the post-processing pass.
#[allow(clippy::too_many_arguments)]
fn render_post_process_pass(
    render_state: &mut AutoRenderState,
    view: &wgpu::TextureView,
    view_matrix: Mat4,
    projection: Mat4,
    camera_position: Vec3,
    near: f32,
    far: f32,
) {
    // Clone Arc references to avoid borrow conflicts
    let device = render_state.context.device.clone();
    let queue = render_state.context.queue.clone();

    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("Post-Processing Encoder"),
    });

    // Build SSR camera uniform with matrices and near/far planes
    let ssr_camera = SsrCameraUniform::new(view_matrix, projection, camera_position, near, far);

    // Apply post-processing with SSR support using internal HDR target buffers
    render_state.post_process.apply_with_ssr_from_hdr_target(
        &device,
        &queue,
        &mut encoder,
        view,
        &ssr_camera,
        None, // motion vectors (TODO: implement for TAA)
    );

    queue.submit(std::iter::once(encoder.finish()));
}
