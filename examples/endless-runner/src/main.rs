//! Endless Runner - Demo game using the Vibe game engine.
//!
//! This example demonstrates:
//! - Window creation and game loop with DefaultPlugins
//! - ECS with Transform components
//! - Textured rendering with a spinning cube
//! - Keyboard input for controlling rotation
//! - Loading textures from files
//!
//! Controls:
//! - LEFT/A: Rotate counter-clockwise
//! - RIGHT/D: Rotate clockwise
//! - SPACE: Reset rotation

use std::path::Path;
use vibe_engine::prelude::*;

// Advanced imports for custom textured rendering
use vibe_engine::advanced::{CameraUniform, GpuMesh, MeshData, TexturedPipeline};
use vibe_engine::core::WindowHandle;
use vibe_engine::renderer::{ModelUniform, RenderContext};
use wgpu::util::DeviceExt;

/// Resource to track rotation angle
#[derive(Resource, Default)]
struct RotationAngle(f32);

/// Resource to hold render state
#[derive(Resource)]
struct RenderState {
    context: RenderContext,
    pipeline: TexturedPipeline,
    camera_buffer: wgpu::Buffer,
    camera_bind_group: wgpu::BindGroup,
    model_buffer: wgpu::Buffer,
    model_bind_group: wgpu::BindGroup,
    texture_bind_group: wgpu::BindGroup,
    cube_mesh: GpuMesh,
}

fn main() {
    env_logger::init();
    log::info!("Endless Runner Example v{}", env!("CARGO_PKG_VERSION"));

    // Create app with default plugins (Core + Render + Physics)
    let mut app = App::new();

    app.add_plugin(DefaultPlugins)
        .insert_resource(WindowConfig {
            title: "Endless Runner - Textured Cube".to_string(),
            width: 1280,
            height: 720,
            resizable: true,
            vsync: true,
        })
        .insert_resource(RotationAngle::default())
        .add_system(rotate_cube_system);

    // Set up custom textured render callback
    // Note: This manual rendering will be replaced by auto-render in future versions
    let mut render_initialized = false;

    app.set_render_callback(move |world| {
        if !render_initialized {
            if let Some(window_handle) = world.get_resource::<WindowHandle>() {
                match initialize_renderer(window_handle.window()) {
                    Ok(state) => {
                        world.insert_resource(state);
                        render_initialized = true;
                        log::info!("Renderer initialized successfully!");
                    }
                    Err(e) => {
                        log::error!("Failed to initialize renderer: {}", e);
                        return;
                    }
                }
            }
            return;
        }

        render_frame(world);
    });

    app.run();
}

/// Initialize the renderer with textured pipeline
fn initialize_renderer(window: &winit::window::Window) -> Result<RenderState, String> {
    let context = pollster::block_on(RenderContext::new(window))
        .map_err(|e| format!("Failed to create render context: {}", e))?;

    let pipeline = TexturedPipeline::new(&context.device, context.surface_format());

    // Create camera uniform buffer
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

    // Create model uniform buffer
    let model_uniform = ModelUniform::new();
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

    // Load wood texture from file
    let texture_path = Path::new("assets/textures/Wood051_1K-PNG_Color.png");
    let (_texture, texture_view, sampler) =
        load_texture(&context.device, &context.queue, texture_path)?;
    let texture_bind_group =
        pipeline.create_texture_bind_group(&context.device, &texture_view, &sampler);

    // Create cube mesh
    let cube_data = MeshData::cube();
    let cube_mesh = GpuMesh::from_mesh_data(&context.device, &cube_data);

    Ok(RenderState {
        context,
        pipeline,
        camera_buffer,
        camera_bind_group,
        model_buffer,
        model_bind_group,
        texture_bind_group,
        cube_mesh,
    })
}

/// Load a texture from a PNG file
fn load_texture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    path: &Path,
) -> Result<(wgpu::Texture, wgpu::TextureView, wgpu::Sampler), String> {
    let img = image::open(path)
        .map_err(|e| format!("Failed to load texture: {}", e))?
        .to_rgba8();

    let (width, height) = img.dimensions();
    let pixels = img.into_raw();
    log::info!("Loaded texture: {}x{} from {:?}", width, height, path);

    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Loaded Texture"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });

    queue.write_texture(
        wgpu::TexelCopyTextureInfo {
            texture: &texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        &pixels,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(4 * width),
            rows_per_image: Some(height),
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );

    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("Texture Sampler"),
        address_mode_u: wgpu::AddressMode::Repeat,
        address_mode_v: wgpu::AddressMode::Repeat,
        address_mode_w: wgpu::AddressMode::Repeat,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        mipmap_filter: wgpu::MipmapFilterMode::Linear,
        ..Default::default()
    });

    Ok((texture, view, sampler))
}

/// Render a frame
fn render_frame(world: &mut World) {
    let Some(render_state) = world.get_resource::<RenderState>() else {
        return;
    };
    let rotation = world
        .get_resource::<RotationAngle>()
        .map(|r| r.0)
        .unwrap_or(0.0);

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
    let aspect = render_state.context.surface_config.width as f32
        / render_state.context.surface_config.height as f32;
    let projection = Mat4::perspective_rh(60.0_f32.to_radians(), aspect, 0.1, 100.0);
    let view_matrix = Mat4::look_at_rh(Vec3::new(0.0, 2.0, 4.0), Vec3::ZERO, Vec3::Y);

    let camera_uniform = CameraUniform {
        view_proj: (projection * view_matrix).to_cols_array_2d(),
    };
    render_state.context.queue.write_buffer(
        &render_state.camera_buffer,
        0,
        bytemuck::cast_slice(&[camera_uniform]),
    );

    // Update model (rotating cube)
    let rotation_quat = Quat::from_rotation_y(rotation);
    let model_matrix = Mat4::from_rotation_translation(rotation_quat, Vec3::ZERO);

    let model_uniform = ModelUniform {
        model: model_matrix.to_cols_array_2d(),
        color: [1.0, 1.0, 1.0, 1.0], // White (lets texture show through)
    };
    render_state.context.queue.write_buffer(
        &render_state.model_buffer,
        0,
        bytemuck::cast_slice(&[model_uniform]),
    );

    // Render
    let mut encoder =
        render_state
            .context
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("Render Encoder"),
            });

    {
        let mut render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Render Pass"),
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
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });

        render_pass.set_pipeline(&render_state.pipeline.pipeline);
        render_pass.set_bind_group(0, &render_state.camera_bind_group, &[]);
        render_pass.set_bind_group(1, &render_state.model_bind_group, &[]);
        render_pass.set_bind_group(2, &render_state.texture_bind_group, &[]);
        render_pass.set_vertex_buffer(0, render_state.cube_mesh.vertex_buffer.slice(..));
        render_pass.set_index_buffer(
            render_state.cube_mesh.index_buffer.slice(..),
            wgpu::IndexFormat::Uint32,
        );
        render_pass.draw_indexed(0..render_state.cube_mesh.num_indices, 0, 0..1);
    }

    render_state
        .context
        .queue
        .submit(std::iter::once(encoder.finish()));
    output.present();
}

/// System to rotate the cube based on keyboard input
fn rotate_cube_system(time: Res<Time>, keyboard: Res<Keyboard>, mut angle: ResMut<RotationAngle>) {
    let rotation_speed = std::f32::consts::PI; // 180 degrees per second

    // Left/A rotates counter-clockwise
    if keyboard.pressed(KeyCode::ArrowLeft) || keyboard.pressed(KeyCode::A) {
        angle.0 -= time.delta_secs() * rotation_speed;
    }

    // Right/D rotates clockwise
    if keyboard.pressed(KeyCode::ArrowRight) || keyboard.pressed(KeyCode::D) {
        angle.0 += time.delta_secs() * rotation_speed;
    }

    // Space resets rotation
    if keyboard.just_pressed(KeyCode::Space) {
        angle.0 = 0.0;
        log::info!("Rotation reset!");
    }

    // Keep angle in reasonable range
    angle.0 = angle.0.rem_euclid(std::f32::consts::TAU);
}
