//! Drawing: the unlit pipeline, the camera and one draw per body.

use glam::camera::rh::{proj::directx, view::look_at_mat4};
use vibe_engine::advanced::{CameraUniform, GpuMesh, MeshData, UnlitPipeline};
use vibe_engine::prelude::*;
use vibe_engine::renderer::{RenderContext, UnlitModelUniform};
use wgpu::util::DeviceExt;

use super::{MeshType, PhysicsRenderable};

/// Resource to hold render state
pub(crate) struct RenderState {
    context: RenderContext,
    pipeline: UnlitPipeline,
    camera_buffer: wgpu::Buffer,
    camera_bind_group: wgpu::BindGroup,
    model_buffer: wgpu::Buffer,
    model_bind_group: wgpu::BindGroup,
    cube_mesh: GpuMesh,
    sphere_mesh: GpuMesh,
    depth_texture: wgpu::TextureView,
}

impl RenderState {
    /// The size of the surface in pixels.
    pub(crate) fn size(&self) -> (u32, u32) {
        (
            self.context.surface_config.width,
            self.context.surface_config.height,
        )
    }
}

/// Initialize the renderer
pub(crate) fn initialize_renderer(window: &winit::window::Window) -> Result<RenderState, String> {
    let context = pollster::block_on(RenderContext::new(window))
        .map_err(|e| format!("Failed to create render context: {e}"))?;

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
            label: Some("Camera Buffer"),
            contents: bytemuck::cast_slice(&[camera_uniform]),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });

    let camera_bind_group = context
        .device
        .create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Camera Bind Group"),
            layout: &pipeline.camera_bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: camera_buffer.as_entire_binding(),
            }],
        });

    // Create model buffer
    let model_uniform = UnlitModelUniform::new();
    let model_buffer = context
        .device
        .create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Model Buffer"),
            contents: bytemuck::cast_slice(&[model_uniform]),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });

    let model_bind_group = context
        .device
        .create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Model Bind Group"),
            layout: &pipeline.model_bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: model_buffer.as_entire_binding(),
            }],
        });

    // Create meshes
    let cube_mesh = GpuMesh::from_mesh_data(&context.device, &MeshData::cube());
    let sphere_mesh = GpuMesh::from_mesh_data(&context.device, &MeshData::sphere_default());

    // Create depth texture
    let depth_texture = create_depth_texture(
        &context.device,
        context.surface_config.width,
        context.surface_config.height,
    );

    Ok(RenderState {
        context,
        pipeline,
        camera_buffer,
        camera_bind_group,
        model_buffer,
        model_bind_group,
        cube_mesh,
        sphere_mesh,
        depth_texture,
    })
}

/// Create a depth texture for proper 3D rendering
fn create_depth_texture(device: &wgpu::Device, width: u32, height: u32) -> wgpu::TextureView {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Depth Texture"),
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
        texture_binding_view_dimension: None,
    });
    texture.create_view(&wgpu::TextureViewDescriptor::default())
}

/// Handle window resize
pub(crate) fn handle_resize(world: &mut World, last_size: &mut (u32, u32)) {
    let Some(render_state) = world.get_resource::<RenderState>() else {
        return;
    };
    let new_size = (
        render_state.context.surface_config.width,
        render_state.context.surface_config.height,
    );

    if new_size != *last_size {
        *last_size = new_size;
        let depth_texture =
            create_depth_texture(&render_state.context.device, new_size.0, new_size.1);
        let _ = render_state; // Drop reference before getting mutable reference
        if let Some(mut rs) = world.get_resource_mut::<RenderState>() {
            rs.depth_texture = depth_texture;
        }
    }
}

/// Render a frame
pub(crate) fn render_frame(world: &mut World) {
    // Collect render data first (to avoid borrow conflicts)
    let entities_to_render: Vec<(Transform, PhysicsRenderable)> = {
        let mut query = world.query::<(&Transform, &PhysicsRenderable)>();
        query.iter(world).map(|(t, r)| (*t, r.clone())).collect()
    };

    let Some(render_state) = world.get_resource::<RenderState>() else {
        return;
    };

    let output = match render_state.context.get_current_texture() {
        Ok(output) => output,
        Err(
            vibe_engine::renderer::SurfaceError::Lost
            | vibe_engine::renderer::SurfaceError::Outdated,
        ) => return,
        Err(e) => {
            log::error!("Surface error: {e:?}");
            return;
        }
    };

    let view = output
        .texture
        .create_view(&wgpu::TextureViewDescriptor::default());

    // Update camera
    let aspect = render_state.context.surface_config.width as f32
        / render_state.context.surface_config.height as f32;
    let projection = directx::perspective(45.0_f32.to_radians(), aspect, 0.1, 100.0);
    // From beyond the path, so that the platform, the path and the walk all show; +x is right
    let view_matrix = look_at_mat4(
        Vec3::new(0.0, 14.0, 30.0),
        Vec3::new(0.0, 0.0, 3.0),
        Vec3::Y,
    );

    let camera_uniform = CameraUniform {
        view_proj: (projection * view_matrix).to_cols_array_2d(),
    };
    render_state.context.queue.write_buffer(
        &render_state.camera_buffer,
        0,
        bytemuck::cast_slice(&[camera_uniform]),
    );

    // Render each entity
    let mut is_first = true;

    for (transform, renderable) in &entities_to_render {
        let model_matrix = Mat4::from_scale_rotation_translation(
            renderable.half_extents * 2.0,
            transform.rotation,
            transform.position,
        );

        // Create model uniform with base color from renderable
        let model_uniform =
            UnlitModelUniform::with_color(renderable.color).with_model(model_matrix);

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
                    label: Some("Render Encoder"),
                });

        {
            // Determine load operations before modifying is_first
            let (load_op, depth_load) = if is_first {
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
                label: Some("Main Render Pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: load_op,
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

            let mesh = match renderable.mesh_type {
                MeshType::Cube => &render_state.cube_mesh,
                MeshType::Sphere => &render_state.sphere_mesh,
            };

            render_pass.set_vertex_buffer(0, mesh.vertex_buffer.slice(..));
            render_pass.set_index_buffer(mesh.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
            render_pass.draw_indexed(0..mesh.num_indices, 0, 0..1);
        }

        render_state
            .context
            .queue
            .submit(std::iter::once(encoder.finish()));
    }

    // Handle empty scene - still need to clear
    if entities_to_render.is_empty() {
        let mut encoder =
            render_state
                .context
                .device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("Clear Encoder"),
                });

        {
            let _render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Clear Pass"),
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

    render_state.context.queue.present(output);
}
