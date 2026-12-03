//! Physics Demo - Showcasing Rapier physics integration with Vibe engine.
//!
//! This example demonstrates:
//! - Dynamic rigid bodies (falling cubes and spheres)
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
//! - G: Reset gravity to default

use rand::Rng;
use vibe_engine::prelude::*;

// Physics systems need to be imported from the physics module
use vibe_engine::physics::{
    physics_step, sync_new_bodies, sync_new_colliders, sync_transforms_to_ecs, Collider,
    PhysicsConfig, Velocity,
};

// Advanced imports for custom rendering
use vibe_engine::advanced::{CameraUniform, GpuMesh, MeshData, UnlitPipeline};
use vibe_engine::core::WindowHandle;
use vibe_engine::renderer::{RenderContext, UnlitModelUniform};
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

fn main() {
    env_logger::init();
    log::info!("Physics Demo starting...");

    let mut app = App::new();

    // Use DefaultPlugins for convenience (includes Core, Render, Physics)
    app.add_plugin(DefaultPlugins)
        .insert_resource(WindowConfig {
            title: "Physics Demo - Vibe Engine".to_string(),
            width: 1280,
            height: 720,
            resizable: true,
            vsync: true,
        })
        .insert_resource(SpawnCount::default())
        // Game systems
        .add_system(spawn_system)
        .add_system(gravity_control_system)
        .add_system(update_title_system)
        // Physics systems in order
        .add_system(sync_new_bodies)
        .add_system(sync_new_colliders)
        .add_system(physics_step)
        .add_system(sync_transforms_to_ecs);

    // Create initial scene
    setup_scene(&mut app);

    // Set up render callback
    let mut render_initialized = false;
    let mut last_size = (0u32, 0u32);

    app.set_render_callback(move |world| {
        if !render_initialized {
            if let Some(window_handle) = world.get_resource::<WindowHandle>() {
                match initialize_renderer(window_handle.window()) {
                    Ok(state) => {
                        last_size = (
                            state.context.surface_config.width,
                            state.context.surface_config.height,
                        );
                        world.insert_resource(state);
                        render_initialized = true;
                        log::info!("Renderer initialized!");
                    }
                    Err(e) => {
                        log::error!("Failed to initialize renderer: {e}");
                        return;
                    }
                }
            }
            return;
        }

        // Handle resize
        handle_resize(world, &mut last_size);
        render_frame(world);
    });

    app.run();
}

/// Initialize the renderer
fn initialize_renderer(window: &winit::window::Window) -> Result<RenderState, String> {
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
    });
    texture.create_view(&wgpu::TextureViewDescriptor::default())
}

/// Handle window resize
fn handle_resize(world: &mut World, last_size: &mut (u32, u32)) {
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
fn render_frame(world: &mut World) {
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
    let projection = Mat4::perspective_rh(45.0_f32.to_radians(), aspect, 0.1, 100.0);
    let view_matrix = Mat4::look_at_rh(
        Vec3::new(15.0, 12.0, 15.0),
        Vec3::new(0.0, 2.0, 0.0),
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

/// Set up the initial scene with ground and some cubes
fn setup_scene(app: &mut App) {
    let world = app.world_mut();

    // Create ground (static body)
    world.spawn((
        Name::new("Ground"),
        Transform::from_xyz(0.0, -0.5, 0.0),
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
    let mut rng = rand::rng();
    for i in 0..5 {
        let x = rng.random_range(-3.0..3.0);
        let z = rng.random_range(-3.0..3.0);
        let y = 5.0 + i as f32 * 2.0;
        spawn_cube(world, Vec3::new(x, y, z));
    }

    log::info!("Scene created: ground + 5 cubes");
    log::info!(
        "Controls: SPACE=spawn cube, S=spawn sphere, R=reset, UP/DOWN=gravity, G=reset gravity"
    );
}

/// Spawn a cube at the given position
fn spawn_cube(world: &mut World, position: Vec3) -> Entity {
    let mut rng = rand::rng();
    let half_size = rng.random_range(0.3..0.8);
    let color = [
        rng.random_range(0.3..1.0),
        rng.random_range(0.3..1.0),
        rng.random_range(0.3..1.0),
        1.0,
    ];

    world
        .spawn((
            Name::new("Cube"),
            Transform {
                position,
                rotation: Quat::from_euler(
                    glam::EulerRot::XYZ,
                    rng.random_range(0.0..std::f32::consts::TAU),
                    rng.random_range(0.0..std::f32::consts::TAU),
                    rng.random_range(0.0..std::f32::consts::TAU),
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
        ))
        .id()
}

/// System to spawn entities on key press
fn spawn_system(
    mut commands: Commands,
    keyboard: Res<Keyboard>,
    mut spawn_count: ResMut<SpawnCount>,
    query: Query<Entity, With<RigidBodyType>>,
) {
    let mut rng = rand::rng();

    // Spawn cube
    if keyboard.just_pressed(KeyCode::Space) {
        let position = Vec3::new(
            rng.random_range(-4.0..4.0),
            rng.random_range(8.0..12.0),
            rng.random_range(-4.0..4.0),
        );
        let half_size = 0.5;

        commands.spawn((
            Name::new(format!("Cube_{}", spawn_count.0)),
            Transform {
                position,
                rotation: Quat::from_euler(
                    glam::EulerRot::XYZ,
                    rng.random_range(0.0..std::f32::consts::TAU),
                    rng.random_range(0.0..std::f32::consts::TAU),
                    rng.random_range(0.0..std::f32::consts::TAU),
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
                color: [
                    rng.random_range(0.3..1.0),
                    rng.random_range(0.3..1.0),
                    rng.random_range(0.3..1.0),
                    1.0,
                ],
                half_extents: Vec3::splat(half_size),
                mesh_type: MeshType::Cube,
            },
        ));

        spawn_count.0 += 1;
        log::info!("Spawned cube #{}", spawn_count.0);
    }

    // Spawn sphere
    if keyboard.just_pressed(KeyCode::S) {
        let position = Vec3::new(
            rng.random_range(-4.0..4.0),
            rng.random_range(8.0..12.0),
            rng.random_range(-4.0..4.0),
        );
        let radius = rng.random_range(0.3..0.6);

        commands.spawn((
            Name::new(format!("Sphere_{}", spawn_count.0)),
            Transform::from_xyz(position.x, position.y, position.z),
            GlobalTransform::default(),
            RigidBodyType::Dynamic,
            Collider::sphere(radius)
                .with_restitution(0.6)
                .with_friction(0.3),
            Velocity::default(),
            PhysicsRenderable {
                color: [
                    rng.random_range(0.5..1.0),
                    rng.random_range(0.2..0.5),
                    rng.random_range(0.5..1.0),
                    1.0,
                ],
                half_extents: Vec3::splat(radius),
                mesh_type: MeshType::Sphere,
            },
        ));

        spawn_count.0 += 1;
        log::info!("Spawned sphere #{}", spawn_count.0);
    }

    // Reset scene (despawn all dynamic bodies except ground)
    if keyboard.just_pressed(KeyCode::R) {
        let entities: Vec<Entity> = query.iter().collect();
        for (i, entity) in entities.into_iter().enumerate() {
            if i > 0 {
                // Skip ground (first entity)
                commands.entity(entity).despawn();
            }
        }
        spawn_count.0 = 0;
        log::info!("Scene reset!");
    }
}

/// System to adjust gravity with keyboard
fn gravity_control_system(keyboard: Res<Keyboard>, mut config: ResMut<PhysicsConfig>) {
    if keyboard.just_pressed(KeyCode::ArrowUp) {
        config.gravity.y += 1.0;
        log::info!("Gravity: {:?}", config.gravity);
    }

    if keyboard.just_pressed(KeyCode::ArrowDown) {
        config.gravity.y -= 1.0;
        log::info!("Gravity: {:?}", config.gravity);
    }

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
            "Physics Demo | Entities: {} | Gravity: {:.1} | [SPACE] cube [S] sphere [R] reset [G] reset gravity",
            entity_count,
            config.gravity.y
        );
        handle.window().set_title(&title);
    }
}
