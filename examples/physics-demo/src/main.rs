//! Physics Demo - Showcasing Rapier physics integration with Vibe engine.
//!
//! This example demonstrates:
//! - Dynamic rigid bodies (falling cubes)
//! - Static rigid bodies (ground plane)
//! - Collider shapes (boxes, spheres)
//! - Physics stepping and transform sync
//! - Spawning entities at runtime
//!
//! Controls:
//! - SPACE: Spawn a random cube
//! - S: Spawn a sphere
//! - R: Reset scene
//! - UP/DOWN: Adjust gravity
//! - ESC: Quit

use bevy_ecs::prelude::*;
use glam::{Quat, Vec3};
use rand::Rng;
use vibe_engine::prelude::*;
use vibe_physics::prelude::*;
use wgpu::util::DeviceExt;

/// Mesh type for rendering
#[derive(Clone, Copy, PartialEq, Eq)]
enum MeshType {
    Cube,
    Sphere,
}

/// Marker component for physics entities we want to render
#[derive(Component, Clone)]
struct PhysicsRenderable {
    color: [f32; 4],
    half_extents: Vec3,
    mesh_type: MeshType,
}

/// Resource to track spawned entity count
#[derive(Resource, Default)]
struct SpawnCount(u32);

/// Resource to hold render state
#[derive(Resource)]
struct RenderState {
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
    });
    texture.create_view(&wgpu::TextureViewDescriptor::default())
}

fn main() {
    env_logger::init();
    log::info!("Physics Demo starting...");

    let mut app = App::new();

    app.add_plugin(CorePlugin)
        .add_plugin(PhysicsPlugin)
        .insert_resource(WindowConfig {
            title: "Physics Demo - Vibe Engine".to_string(),
            width: 1280,
            height: 720,
            resizable: true,
            vsync: true,
        })
        .insert_resource(SpawnCount::default())
        .add_system(spawn_system)
        .add_system(gravity_control_system)
        .add_system(update_title_system)
        // Physics systems in order:
        // 1. Sync new bodies/colliders from ECS to Rapier
        .add_system(sync_new_bodies)
        .add_system(sync_new_colliders)
        // 2. Step the physics simulation
        .add_system(physics_step)
        // 3. Sync transforms back from Rapier to ECS
        .add_system(sync_transforms_to_ecs);

    // Create initial scene
    setup_scene(&mut app);

    let mut render_initialized = false;
    let mut last_width = 0u32;
    let mut last_height = 0u32;

    app.set_render_callback(move |world| {
        // Initialize rendering on first frame
        if !render_initialized {
            if let Some(window_handle) = world.get_resource::<WindowHandle>() {
                log::info!("Initializing renderer...");

                let window = window_handle.window();
                let context = pollster::block_on(RenderContext::new(window))
                    .expect("Failed to create render context");

                let pipeline = UnlitPipeline::new_with_depth(
                    &context.device,
                    context.surface_format(),
                    Some(wgpu::TextureFormat::Depth32Float),
                );

                // Create camera buffer
                let camera_uniform = CameraUniform::new();
                let camera_buffer =
                    context
                        .device
                        .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                            label: Some("Camera Buffer"),
                            contents: bytemuck::cast_slice(&[camera_uniform]),
                            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                        });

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

                // Create model buffer
                let model_uniform = ModelUniform::new();
                let model_buffer =
                    context
                        .device
                        .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                            label: Some("Model Buffer"),
                            contents: bytemuck::cast_slice(&[model_uniform]),
                            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                        });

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

                // Create meshes
                let cube_data = MeshData::cube();
                let cube_mesh = GpuMesh::from_mesh_data(&context.device, &cube_data);

                let sphere_data = MeshData::sphere_default();
                let sphere_mesh = GpuMesh::from_mesh_data(&context.device, &sphere_data);

                // Create depth texture
                let depth_texture = create_depth_texture(
                    &context.device,
                    context.surface_config.width,
                    context.surface_config.height,
                );

                last_width = context.surface_config.width;
                last_height = context.surface_config.height;

                world.insert_resource(RenderState {
                    context,
                    pipeline,
                    camera_buffer,
                    camera_bind_group,
                    model_buffer,
                    model_bind_group,
                    cube_mesh,
                    sphere_mesh,
                    depth_texture,
                });

                log::info!("Renderer initialized!");
                render_initialized = true;
            }
            return;
        }

        // Check for resize
        {
            let render_state = world.get_resource::<RenderState>().unwrap();
            let new_width = render_state.context.surface_config.width;
            let new_height = render_state.context.surface_config.height;

            if new_width != last_width || new_height != last_height {
                last_width = new_width;
                last_height = new_height;

                let depth_texture =
                    create_depth_texture(&render_state.context.device, new_width, new_height);

                let _ = render_state;
                if let Some(mut rs) = world.get_resource_mut::<RenderState>() {
                    rs.depth_texture = depth_texture;
                }
            }
        }

        // Collect render data first (to avoid borrow conflicts)
        let entities_to_render: Vec<(Transform, PhysicsRenderable)> = {
            let mut query = world.query::<(&Transform, &PhysicsRenderable)>();
            query
                .iter(world)
                .map(|(t, r)| (t.clone(), r.clone()))
                .collect()
        };

        // Render
        let render_state = world.get_resource::<RenderState>().unwrap();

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
        let projection = glam::Mat4::perspective_rh(45.0_f32.to_radians(), aspect, 0.1, 100.0);
        let view_matrix = glam::Mat4::look_at_rh(
            Vec3::new(15.0, 12.0, 15.0), // Camera position
            Vec3::new(0.0, 2.0, 0.0),    // Look at
            Vec3::Y,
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

        // Render each entity with its own command buffer submission
        // This ensures buffer updates are visible for each draw
        let is_first = std::cell::Cell::new(true);

        for (transform, renderable) in &entities_to_render {
            // Create model matrix with scale
            let model_matrix = glam::Mat4::from_scale_rotation_translation(
                renderable.half_extents * 2.0, // Full size from half extents
                transform.rotation,
                transform.position,
            );

            let model_uniform = ModelUniform {
                model: model_matrix.to_cols_array_2d(),
                color: renderable.color,
            };

            // Write model data
            render_state.context.queue.write_buffer(
                &render_state.model_buffer,
                0,
                bytemuck::cast_slice(&[model_uniform]),
            );

            let mut encoder = render_state
                .context
                .device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("Render Encoder"),
                });

            {
                // Clear only on first entity, load on subsequent
                let first = is_first.get();
                if first {
                    is_first.set(false);
                }

                let load_op = if first {
                    wgpu::LoadOp::Clear(wgpu::Color {
                        r: 0.1,
                        g: 0.1,
                        b: 0.15,
                        a: 1.0,
                    })
                } else {
                    wgpu::LoadOp::Load
                };

                let depth_load = if first {
                    wgpu::LoadOp::Clear(1.0)
                } else {
                    wgpu::LoadOp::Load
                };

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

                // Select mesh based on type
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

        // Handle case where there are no entities - still need to clear
        if entities_to_render.is_empty() {
            let mut encoder = render_state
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

        output.present();
    });

    app.run();
}

/// Set up the initial scene with ground and some cubes
fn setup_scene(app: &mut App) {
    let world = app.world_mut();

    // Create ground (static body)
    world.spawn((
        Name::new("Ground"),
        Transform {
            position: Vec3::new(0.0, -0.5, 0.0),
            rotation: Quat::IDENTITY,
            scale: Vec3::ONE,
        },
        GlobalTransform::default(),
        RigidBodyType::Static,
        Collider::cuboid(10.0, 0.5, 10.0),
        PhysicsRenderable {
            color: [0.3, 0.5, 0.3, 1.0], // Green-gray ground
            half_extents: Vec3::new(10.0, 0.5, 10.0),
            mesh_type: MeshType::Cube,
        },
    ));

    // Spawn some initial cubes
    let mut rng = rand::thread_rng();
    for i in 0..5 {
        let x = rng.gen_range(-3.0..3.0);
        let z = rng.gen_range(-3.0..3.0);
        let y = 5.0 + i as f32 * 2.0;

        spawn_cube(world, Vec3::new(x, y, z), None);
    }

    log::info!("Scene created: ground + 5 cubes");
    log::info!("Controls: SPACE=spawn cube, S=spawn sphere, R=reset, UP/DOWN=gravity");
}

/// Spawn a cube at the given position
fn spawn_cube(world: &mut World, position: Vec3, color: Option<[f32; 4]>) -> Entity {
    let mut rng = rand::thread_rng();
    let color = color.unwrap_or([
        rng.gen_range(0.3..1.0),
        rng.gen_range(0.3..1.0),
        rng.gen_range(0.3..1.0),
        1.0,
    ]);

    let half_size = rng.gen_range(0.3..0.8);

    world.spawn((
        Name::new("Cube"),
        Transform {
            position,
            rotation: Quat::from_euler(
                glam::EulerRot::XYZ,
                rng.gen_range(0.0..std::f32::consts::TAU),
                rng.gen_range(0.0..std::f32::consts::TAU),
                rng.gen_range(0.0..std::f32::consts::TAU),
            ),
            scale: Vec3::ONE,
        },
        GlobalTransform::default(),
        RigidBodyType::Dynamic,
        Collider::cuboid(half_size, half_size, half_size)
            .with_restitution(0.3)
            .with_friction(0.5),
        Velocity::default(),
        PhysicsRenderable {
            color,
            half_extents: Vec3::splat(half_size),
            mesh_type: MeshType::Cube,
        },
    )).id()
}

/// Spawn a sphere at the given position
#[allow(dead_code)]
fn spawn_sphere(world: &mut World, position: Vec3) -> Entity {
    let mut rng = rand::thread_rng();
    let radius = rng.gen_range(0.3..0.6);

    world.spawn((
        Name::new("Sphere"),
        Transform {
            position,
            rotation: Quat::IDENTITY,
            scale: Vec3::ONE,
        },
        GlobalTransform::default(),
        RigidBodyType::Dynamic,
        Collider::sphere(radius)
            .with_restitution(0.6) // Bouncy!
            .with_friction(0.3),
        Velocity::default(),
        PhysicsRenderable {
            color: [
                rng.gen_range(0.5..1.0),
                rng.gen_range(0.2..0.5),
                rng.gen_range(0.5..1.0),
                1.0,
            ],
            half_extents: Vec3::splat(radius),
            mesh_type: MeshType::Sphere,
        },
    )).id()
}

/// System to spawn entities on key press
fn spawn_system(
    mut commands: Commands,
    keyboard: Res<Keyboard>,
    mut spawn_count: ResMut<SpawnCount>,
    query: Query<Entity, With<RigidBodyType>>,
) {
    // Spawn cube
    if keyboard.just_pressed(KeyCode::Space) {
        let mut rng = rand::thread_rng();
        let x = rng.gen_range(-4.0..4.0);
        let z = rng.gen_range(-4.0..4.0);
        let y = rng.gen_range(8.0..12.0);

        commands.spawn((
            Name::new(format!("Cube_{}", spawn_count.0)),
            Transform {
                position: Vec3::new(x, y, z),
                rotation: Quat::from_euler(
                    glam::EulerRot::XYZ,
                    rng.gen_range(0.0..std::f32::consts::TAU),
                    rng.gen_range(0.0..std::f32::consts::TAU),
                    rng.gen_range(0.0..std::f32::consts::TAU),
                ),
                scale: Vec3::ONE,
            },
            GlobalTransform::default(),
            RigidBodyType::Dynamic,
            Collider::cuboid(0.5, 0.5, 0.5)
                .with_restitution(0.3)
                .with_friction(0.5),
            Velocity::default(),
            PhysicsRenderable {
                color: [
                    rng.gen_range(0.3..1.0),
                    rng.gen_range(0.3..1.0),
                    rng.gen_range(0.3..1.0),
                    1.0,
                ],
                half_extents: Vec3::splat(0.5),
                mesh_type: MeshType::Cube,
            },
        ));

        spawn_count.0 += 1;
        log::info!("Spawned cube #{}", spawn_count.0);
    }

    // Spawn sphere
    if keyboard.just_pressed(KeyCode::S) {
        let mut rng = rand::thread_rng();
        let x = rng.gen_range(-4.0..4.0);
        let z = rng.gen_range(-4.0..4.0);
        let y = rng.gen_range(8.0..12.0);
        let radius = rng.gen_range(0.3..0.6);

        commands.spawn((
            Name::new(format!("Sphere_{}", spawn_count.0)),
            Transform {
                position: Vec3::new(x, y, z),
                rotation: Quat::IDENTITY,
                scale: Vec3::ONE,
            },
            GlobalTransform::default(),
            RigidBodyType::Dynamic,
            Collider::sphere(radius)
                .with_restitution(0.6)
                .with_friction(0.3),
            Velocity::default(),
            PhysicsRenderable {
                color: [
                    rng.gen_range(0.5..1.0),
                    rng.gen_range(0.2..0.5),
                    rng.gen_range(0.5..1.0),
                    1.0,
                ],
                half_extents: Vec3::splat(radius),
                mesh_type: MeshType::Sphere,
            },
        ));

        spawn_count.0 += 1;
        log::info!("Spawned sphere #{}", spawn_count.0);
    }

    // Reset scene (despawn all dynamic bodies)
    if keyboard.just_pressed(KeyCode::R) {
        let mut to_despawn = Vec::new();
        for entity in query.iter() {
            to_despawn.push(entity);
        }

        // Keep the ground (entity 0), despawn others
        for (i, entity) in to_despawn.into_iter().enumerate() {
            if i > 0 {
                // Skip ground
                commands.entity(entity).despawn();
            }
        }

        spawn_count.0 = 0;
        log::info!("Scene reset!");
    }
}

/// System to adjust gravity with keyboard
fn gravity_control_system(keyboard: Res<Keyboard>, mut config: ResMut<PhysicsConfig>) {
    let gravity_step = 1.0;

    if keyboard.just_pressed(KeyCode::ArrowUp) {
        config.gravity.y += gravity_step;
        log::info!("Gravity: {:?}", config.gravity);
    }

    if keyboard.just_pressed(KeyCode::ArrowDown) {
        config.gravity.y -= gravity_step;
        log::info!("Gravity: {:?}", config.gravity);
    }

    // Reset gravity
    if keyboard.just_pressed(KeyCode::G) {
        config.gravity = Vec3::new(0.0, -9.81, 0.0);
        log::info!("Gravity reset to default: {:?}", config.gravity);
    }
}

/// System to update window title with current stats
fn update_title_system(
    window_handle: Option<Res<WindowHandle>>,
    config: Res<PhysicsConfig>,
    query: Query<Entity, With<RigidBodyType>>,
) {
    if let Some(handle) = window_handle {
        let entity_count = query.iter().count();
        let title = format!(
            "Physics Demo | Entities: {} | Gravity: {:.1} | [SPACE] cube [S] sphere [R] reset [↑↓] gravity [G] reset gravity",
            entity_count,
            config.gravity.y
        );
        handle.window().set_title(&title);
    }
}
