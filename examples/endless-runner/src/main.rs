//! Endless Runner - Demo game using the Vibe game engine.
//!
//! This example demonstrates:
//! - Window creation and game loop
//! - ECS with Transform components
//! - Textured rendering with a spinning cube
//! - Keyboard input for controlling rotation
//! - Loading HQ textures from files

use bevy_ecs::prelude::Resource;
use glam::{Quat, Vec3};
use std::path::Path;
use vibe_engine::prelude::*;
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

/// Loads a texture from a PNG file
fn load_texture_from_file(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    path: &Path,
) -> Result<(wgpu::Texture, wgpu::TextureView, wgpu::Sampler), String> {
    // Load the image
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
        mag_filter: wgpu::FilterMode::Linear, // Smooth filtering
        min_filter: wgpu::FilterMode::Linear,
        mipmap_filter: wgpu::MipmapFilterMode::Linear,
        ..Default::default()
    });

    Ok((texture, view, sampler))
}

fn main() {
    // Initialize logging
    env_logger::init();

    log::info!("Vibe Engine starting...");
    log::info!("Endless Runner Example v{}", env!("CARGO_PKG_VERSION"));

    // Create and configure the app
    let mut app = App::new();

    app.add_plugin(CorePlugin)
        .insert_resource(WindowConfig {
            title: "Endless Runner - Textured Cube".to_string(),
            width: 1280,
            height: 720,
            resizable: true,
            vsync: true,
        })
        .insert_resource(RotationAngle::default())
        .add_system(rotate_cube_system);

    // Set up render callback
    let mut render_initialized = false;

    app.set_render_callback(move |world| {
        // Initialize rendering on first frame (after window is created)
        if !render_initialized {
            if let Some(window_handle) = world.get_resource::<WindowHandle>() {
                log::info!("Initializing renderer...");

                // Create render context (blocking on async)
                let window = window_handle.window();
                let context = pollster::block_on(RenderContext::new(window))
                    .expect("Failed to create render context");

                // Create the textured pipeline
                let pipeline = TexturedPipeline::new(&context.device, context.surface_format());

                // Create camera uniform buffer
                let camera_uniform = CameraUniform::new();
                let camera_buffer =
                    context
                        .device
                        .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                            label: Some("Camera Buffer"),
                            contents: bytemuck::cast_slice(&[camera_uniform]),
                            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                        });

                // Create camera bind group
                let camera_bind_group =
                    context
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
                let model_buffer =
                    context
                        .device
                        .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                            label: Some("Model Buffer"),
                            contents: bytemuck::cast_slice(&[model_uniform]),
                            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                        });

                // Create model bind group
                let model_bind_group =
                    context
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
                log::info!("Loading texture from {:?}...", texture_path);
                let (_texture, texture_view, sampler) =
                    load_texture_from_file(&context.device, &context.queue, texture_path)
                        .expect("Failed to load texture");

                // Create texture bind group
                let texture_bind_group =
                    pipeline.create_texture_bind_group(&context.device, &texture_view, &sampler);

                // Create cube mesh
                let cube_data = MeshData::cube();
                let cube_mesh = GpuMesh::from_mesh_data(&context.device, &cube_data);

                // Store render state
                world.insert_resource(RenderState {
                    context,
                    pipeline,
                    camera_buffer,
                    camera_bind_group,
                    model_buffer,
                    model_bind_group,
                    texture_bind_group,
                    cube_mesh,
                });

                log::info!("Renderer initialized successfully!");
                render_initialized = true;
            }
            return;
        }

        // Get resources for rendering
        let Some(render_state) = world.get_resource::<RenderState>() else {
            return;
        };

        let rotation = world
            .get_resource::<RotationAngle>()
            .map(|r| r.0)
            .unwrap_or(0.0);

        // Get the current frame
        let output = match render_state.context.get_current_texture() {
            Ok(output) => output,
            Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) => {
                // Reconfigure surface on next frame
                return;
            }
            Err(e) => {
                log::error!("Surface error: {:?}", e);
                return;
            }
        };

        let view = output
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());

        // Update camera uniform (simple perspective looking at origin)
        let aspect = render_state.context.surface_config.width as f32
            / render_state.context.surface_config.height as f32;
        let projection = glam::Mat4::perspective_rh(60.0_f32.to_radians(), aspect, 0.1, 100.0);
        let view_matrix = glam::Mat4::look_at_rh(
            Vec3::new(0.0, 2.0, 4.0), // Camera position
            Vec3::ZERO,               // Look at origin
            Vec3::Y,                  // Up vector
        );
        let view_proj = projection * view_matrix;

        let camera_uniform = CameraUniform {
            view_proj: view_proj.to_cols_array_2d(),
        };
        render_state.context.queue.write_buffer(
            &render_state.camera_buffer,
            0,
            bytemuck::cast_slice(&[camera_uniform]),
        );

        // Update model uniform (rotating cube)
        let rotation_quat = Quat::from_rotation_y(rotation);
        let model_matrix = glam::Mat4::from_rotation_translation(rotation_quat, Vec3::ZERO);

        let model_uniform = ModelUniform {
            model: model_matrix.to_cols_array_2d(),
            color: [1.0, 1.0, 1.0, 1.0], // White (lets texture show through)
        };
        render_state.context.queue.write_buffer(
            &render_state.model_buffer,
            0,
            bytemuck::cast_slice(&[model_uniform]),
        );

        // Create command encoder and render pass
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

        // Submit commands and present
        render_state
            .context
            .queue
            .submit(std::iter::once(encoder.finish()));
        output.present();
    });

    // Run the game
    app.run();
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
    if angle.0 > std::f32::consts::TAU {
        angle.0 -= std::f32::consts::TAU;
    } else if angle.0 < -std::f32::consts::TAU {
        angle.0 += std::f32::consts::TAU;
    }
}
