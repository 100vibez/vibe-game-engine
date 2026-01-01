//! Auto-render system for scene-driven games.
//!
//! This module provides automatic rendering for entities with Mesh, Material,
//! and Transform components. It handles GPU initialization and renders all
//! visible entities each frame.

use crate::core::WindowHandle;
use bevy_ecs::prelude::*;
use glam::{Mat4, Vec3};
use vibe_renderer::{
    Camera, CameraUniform, GpuMesh, Material, Mesh, MeshData, MeshSource, ModelUniform,
    PrimitiveType, RenderContext, UnlitPipeline,
};
use wgpu::util::DeviceExt;

/// Resource that holds the auto-render state.
#[derive(Resource)]
pub struct AutoRenderState {
    pub context: RenderContext,
    pub pipeline: UnlitPipeline,
    pub camera_buffer: wgpu::Buffer,
    pub camera_bind_group: wgpu::BindGroup,
    pub model_buffer: wgpu::Buffer,
    pub model_bind_group: wgpu::BindGroup,
    pub depth_texture: wgpu::TextureView,
    /// Cached GPU meshes
    pub cube_mesh: GpuMesh,
    pub sphere_mesh: GpuMesh,
    pub plane_mesh: GpuMesh,
}

impl AutoRenderState {
    /// Creates a new auto-render state from a window.
    pub fn new(window: &winit::window::Window) -> Result<Self, String> {
        let context = pollster::block_on(RenderContext::new(window))
            .map_err(|e| format!("Failed to create render context: {}", e))?;

        let pipeline = UnlitPipeline::new_with_depth(
            &context.device,
            context.surface_format(),
            Some(wgpu::TextureFormat::Depth32Float),
        );

        // Create camera buffer
        let camera_uniform = CameraUniform::new();
        let camera_buffer = context
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Auto-Render Camera Buffer"),
                contents: bytemuck::cast_slice(&[camera_uniform]),
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            });

        let camera_bind_group = context
            .device
            .create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Auto-Render Camera Bind Group"),
                layout: &pipeline.camera_bind_group_layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: camera_buffer.as_entire_binding(),
                }],
            });

        // Create model buffer
        let model_uniform = ModelUniform::new();
        let model_buffer = context
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Auto-Render Model Buffer"),
                contents: bytemuck::cast_slice(&[model_uniform]),
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            });

        let model_bind_group = context
            .device
            .create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Auto-Render Model Bind Group"),
                layout: &pipeline.model_bind_group_layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: model_buffer.as_entire_binding(),
                }],
            });

        // Create depth texture
        let depth_texture = create_depth_texture(
            &context.device,
            context.surface_config.width,
            context.surface_config.height,
        );

        // Pre-create common meshes
        let cube_mesh = GpuMesh::from_mesh_data(&context.device, &MeshData::cube());
        let sphere_mesh = GpuMesh::from_mesh_data(&context.device, &MeshData::sphere_default());
        let plane_mesh = GpuMesh::from_mesh_data(&context.device, &MeshData::plane());

        Ok(Self {
            context,
            pipeline,
            camera_buffer,
            camera_bind_group,
            model_buffer,
            model_bind_group,
            depth_texture,
            cube_mesh,
            sphere_mesh,
            plane_mesh,
        })
    }

    /// Resizes the depth texture when window size changes.
    pub fn resize(&mut self, width: u32, height: u32) {
        self.depth_texture = create_depth_texture(&self.context.device, width, height);
    }

    /// Gets the GPU mesh for a given mesh source.
    pub fn get_mesh_for_source(&self, source: &MeshSource) -> Option<&GpuMesh> {
        match source {
            MeshSource::Primitive(prim) => match prim {
                PrimitiveType::Cube => Some(&self.cube_mesh),
                PrimitiveType::Plane => Some(&self.plane_mesh),
                PrimitiveType::Sphere { .. } => Some(&self.sphere_mesh),
                PrimitiveType::Capsule { .. } => None, // Not yet supported
                PrimitiveType::Cylinder { .. } => None, // Not yet supported
            },
            MeshSource::Asset(_) => None, // Not yet supported
        }
    }
}

fn create_depth_texture(device: &wgpu::Device, width: u32, height: u32) -> wgpu::TextureView {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Auto-Render Depth Texture"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Depth32Float,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    texture.create_view(&wgpu::TextureViewDescriptor::default())
}

/// Data needed to render an entity.
#[derive(Clone)]
struct RenderableEntity {
    transform: vibe_core::Transform,
    material_color: [f32; 4],
    mesh_source: MeshSource,
}

/// Sets up the auto-render callback for the Game builder.
pub fn setup_auto_render(app: &mut crate::core::App) {
    let mut render_initialized = false;
    let mut last_size = (0u32, 0u32);

    app.set_render_callback(move |world| {
        // Initialize renderer on first frame
        if !render_initialized {
            if let Some(window_handle) = world.get_resource::<WindowHandle>() {
                match AutoRenderState::new(window_handle.window()) {
                    Ok(state) => {
                        last_size = (
                            state.context.surface_config.width,
                            state.context.surface_config.height,
                        );
                        world.insert_resource(state);
                        render_initialized = true;
                        log::info!("Auto-render initialized");
                    }
                    Err(e) => {
                        log::error!("Failed to initialize auto-render: {}", e);
                        return;
                    }
                }
            }
            return;
        }

        // Handle resize
        {
            let state = world.get_resource::<AutoRenderState>().unwrap();
            let new_size = (
                state.context.surface_config.width,
                state.context.surface_config.height,
            );
            if new_size != last_size && new_size.0 > 0 && new_size.1 > 0 {
                last_size = new_size;
                let _ = state; // Drop reference before getting mutable access
                if let Some(mut state) = world.get_resource_mut::<AutoRenderState>() {
                    state.resize(new_size.0, new_size.1);
                }
            }
        }

        // Render frame
        render_frame(world);
    });
}

/// Renders a frame with all Mesh+Material entities.
fn render_frame(world: &mut World) {
    // Collect camera data
    let camera_data: Option<(Mat4, Mat4)> = {
        let mut query = world.query::<(&vibe_core::Transform, &Camera)>();
        query.iter(world).next().map(|(transform, camera)| {
            // Look at origin from camera position
            // TODO: Add a 'target' field to Camera component for proper look-at support
            let view = Mat4::look_at_rh(transform.position, Vec3::ZERO, Vec3::Y);
            let state = world.get_resource::<AutoRenderState>().unwrap();
            let aspect = state.context.surface_config.width as f32
                / state.context.surface_config.height as f32;
            let projection = match &camera.projection {
                vibe_renderer::Projection::Perspective { fov, near, far, .. } => {
                    // fov is already in radians from the Camera component
                    Mat4::perspective_rh(*fov, aspect, *near, *far)
                }
                vibe_renderer::Projection::Orthographic {
                    left,
                    right,
                    bottom,
                    top,
                    near,
                    far,
                } => Mat4::orthographic_rh(*left, *right, *bottom, *top, *near, *far),
            };
            (view, projection)
        })
    };

    // Default camera if none in scene
    let (view_matrix, projection) = camera_data.unwrap_or_else(|| {
        let state = world.get_resource::<AutoRenderState>().unwrap();
        let aspect =
            state.context.surface_config.width as f32 / state.context.surface_config.height as f32;
        let view = Mat4::look_at_rh(Vec3::new(0.0, 5.0, 10.0), Vec3::ZERO, Vec3::Y);
        let projection = Mat4::perspective_rh(60.0_f32.to_radians(), aspect, 0.1, 1000.0);
        (view, projection)
    });

    // Collect renderable entities
    let entities_to_render: Vec<RenderableEntity> = {
        let mut query = world.query::<(&vibe_core::Transform, &Mesh, &Material)>();
        let entities: Vec<_> = query
            .iter(world)
            .map(|(transform, mesh, material)| RenderableEntity {
                transform: *transform,
                material_color: material.color.into(),
                mesh_source: mesh.source.clone(),
            })
            .collect();
        log::debug!("Auto-render found {} renderable entities", entities.len());
        entities
    };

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

    // Update camera
    let camera_uniform = CameraUniform {
        view_proj: (projection * view_matrix).to_cols_array_2d(),
    };
    render_state.context.queue.write_buffer(
        &render_state.camera_buffer,
        0,
        bytemuck::cast_slice(&[camera_uniform]),
    );

    // Render each entity with separate command encoder (ensures buffer writes are applied)
    let mut is_first = true;

    for entity in &entities_to_render {
        // Update model uniform
        let model_matrix = Mat4::from_scale_rotation_translation(
            entity.transform.scale,
            entity.transform.rotation,
            entity.transform.position,
        );

        let model_uniform = ModelUniform {
            model: model_matrix.to_cols_array_2d(),
            color: entity.material_color,
        };

        render_state.context.queue.write_buffer(
            &render_state.model_buffer,
            0,
            bytemuck::cast_slice(&[model_uniform]),
        );

        let mut encoder =
            render_state
                .context
                .device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("Auto-Render Encoder"),
                });

        {
            let (color_load, depth_load) = if is_first {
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
            is_first = false;

            let mut render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Auto-Render Pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: color_load,
                        store: wgpu::StoreOp::Store,
                    },
                    depth_slice: None,
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &render_state.depth_texture,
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

            render_pass.set_pipeline(&render_state.pipeline.pipeline);
            render_pass.set_bind_group(0, &render_state.camera_bind_group, &[]);
            render_pass.set_bind_group(1, &render_state.model_bind_group, &[]);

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

    // Handle empty scene - clear the screen
    if entities_to_render.is_empty() {
        let mut encoder =
            render_state
                .context
                .device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("Auto-Render Clear Encoder"),
                });

        {
            let _render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Auto-Render Clear Pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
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
                    view: &render_state.depth_texture,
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

    output.present();
}
