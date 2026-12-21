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
    let device = &context.device;
    let camera_buffer = uniform_buffer(device, "Camera Buffer", &[CameraUniform::new()]);
    let camera_bind_group = bind_group(
        device,
        "Camera Bind Group",
        &pipeline.camera_bind_group_layout,
        &camera_buffer,
    );
    let model_buffer = uniform_buffer(device, "Model Buffer", &[UnlitModelUniform::new()]);
    let model_bind_group = bind_group(
        device,
        "Model Bind Group",
        &pipeline.model_bind_group_layout,
        &model_buffer,
    );
    let cube_mesh = GpuMesh::from_mesh_data(device, &MeshData::cube());
    let sphere_mesh = GpuMesh::from_mesh_data(device, &MeshData::sphere_default());
    let (width, height) = (context.surface_config.width, context.surface_config.height);
    let depth_texture = create_depth_texture(device, width, height);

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

/// A uniform buffer that starts with `contents` and can be written again.
fn uniform_buffer<T: bytemuck::Pod>(
    device: &wgpu::Device,
    label: &str,
    contents: &[T],
) -> wgpu::Buffer {
    device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some(label),
        contents: bytemuck::cast_slice(contents),
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
    })
}

/// A bind group of one uniform buffer at binding 0.
fn bind_group(
    device: &wgpu::Device,
    label: &str,
    layout: &wgpu::BindGroupLayout,
    buffer: &wgpu::Buffer,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some(label),
        layout,
        entries: &[wgpu::BindGroupEntry {
            binding: 0,
            resource: buffer.as_entire_binding(),
        }],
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

/// The colour behind the bodies.
const BACKGROUND: wgpu::Color = wgpu::Color {
    r: 0.1,
    g: 0.1,
    b: 0.15,
    a: 1.0,
};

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
    write_camera(render_state);

    // The first draw clears the picture; an empty scene is still cleared
    for (i, (transform, renderable)) in entities_to_render.iter().enumerate() {
        draw(render_state, &view, (transform, renderable), i == 0);
    }
    if entities_to_render.is_empty() {
        submit_pass(render_state, &view, true, |_| {});
    }

    render_state.context.queue.present(output);
}

/// Writes the camera, which looks at the platform and the path.
fn write_camera(render_state: &RenderState) {
    let (width, height) = render_state.size();
    let aspect = width as f32 / height as f32;
    let projection = directx::perspective(45.0_f32.to_radians(), aspect, 0.1, 100.0);
    // From beyond the path, so that the platform, the path and the walk all show; +x is right
    let eye = Vec3::new(0.0, 14.0, 30.0);
    let view_matrix = look_at_mat4(eye, Vec3::new(0.0, 0.0, 3.0), Vec3::Y);
    let camera_uniform = CameraUniform {
        view_proj: (projection * view_matrix).to_cols_array_2d(),
    };
    render_state.context.queue.write_buffer(
        &render_state.camera_buffer,
        0,
        bytemuck::cast_slice(&[camera_uniform]),
    );
}

/// Draws one body in a pass of its own, clearing the picture first when `clear` is set.
fn draw(
    render_state: &RenderState,
    view: &wgpu::TextureView,
    (transform, renderable): (&Transform, &PhysicsRenderable),
    clear: bool,
) {
    let model_matrix = Mat4::from_scale_rotation_translation(
        renderable.half_extents * 2.0,
        transform.rotation,
        transform.position,
    );
    let model_uniform = UnlitModelUniform::with_color(renderable.color).with_model(model_matrix);
    render_state.context.queue.write_buffer(
        &render_state.model_buffer,
        0,
        bytemuck::cast_slice(&[model_uniform]),
    );
    let mesh = match renderable.mesh_type {
        MeshType::Cube => &render_state.cube_mesh,
        MeshType::Sphere => &render_state.sphere_mesh,
    };
    submit_pass(render_state, view, clear, |render_pass| {
        render_pass.set_pipeline(&render_state.pipeline.pipeline);
        render_pass.set_bind_group(0, &render_state.camera_bind_group, &[]);
        render_pass.set_bind_group(1, &render_state.model_bind_group, &[]);
        render_pass.set_vertex_buffer(0, mesh.vertex_buffer.slice(..));
        render_pass.set_index_buffer(mesh.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
        render_pass.draw_indexed(0..mesh.num_indices, 0, 0..1);
    });
}

/// Records one pass with `record` and submits it, clearing colour and depth when `clear` is
/// set and keeping them otherwise.
fn submit_pass(
    render_state: &RenderState,
    view: &wgpu::TextureView,
    clear: bool,
    record: impl FnOnce(&mut wgpu::RenderPass<'_>),
) {
    let device = &render_state.context.device;
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("Render Encoder"),
    });
    let (load, depth_load) = if clear {
        (wgpu::LoadOp::Clear(BACKGROUND), wgpu::LoadOp::Clear(1.0))
    } else {
        (wgpu::LoadOp::Load, wgpu::LoadOp::Load)
    };
    {
        let mut render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Main Render Pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                resolve_target: None,
                ops: wgpu::Operations {
                    load,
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
        record(&mut render_pass);
    }
    render_state
        .context
        .queue
        .submit(std::iter::once(encoder.finish()));
}
