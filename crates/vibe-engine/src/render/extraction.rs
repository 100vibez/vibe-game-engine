//! Scene data extraction for rendering.
//!
//! This module contains functions for extracting renderable data from the ECS world,
//! including entities, lights, and camera data.

use std::collections::HashMap;
use std::sync::Arc;

use glam::{Mat4, Quat, Vec3};
use vibe_assets::AssetRoot;
use vibe_core::ecs::Tick;
use vibe_core::ecs::{DetectChanges, Entity, Ref, With, World};
use vibe_core::{GlobalTransform, Transform};
use vibe_renderer::{
    fog::FogSettings, AmbientLight, Camera, DirectionalLight, DirectionalLightUniform, LampUniform,
    Lighting, Material, Mesh, MeshSource, PointLight, SpotLight,
};

use super::asset_paths;

mod active_camera;
pub(crate) use active_camera::active_camera;

/// Data needed to render an entity.
///
/// The material and the mesh are shared with the frame before as long as their
/// components do not change, so that a comparison of the pointers finds changes.
#[derive(Clone)]
pub(crate) struct RenderableEntity {
    pub entity: Entity,
    /// World transform, with parent transforms applied.
    pub transform: Mat4,
    /// `None` for a model that is drawn with the materials of its file.
    pub material: Option<Arc<Material>>,
    pub mesh: Arc<MeshSource>,
}

/// Copies of the components of an entity, and when they were changed last.
struct ExtractedEntity {
    material: Option<(Tick, Arc<Material>)>,
    mesh: (Tick, Arc<MeshSource>),
    /// Frame in which the entity was seen last.
    frame: u64,
}

/// What was read from the world in the frame before.
#[derive(Default)]
struct ExtractionCache {
    entities: HashMap<Entity, ExtractedEntity>,
    frame: u64,
}
vibe_core::resource!(ExtractionCache);

/// Returns an entity's world transform, as `propagate_transforms` computed it in this
/// frame. An entity without one is at the origin.
fn world_transform(world: &World, entity: Entity) -> Mat4 {
    world
        .get::<GlobalTransform>(entity)
        .map_or(Mat4::IDENTITY, GlobalTransform::matrix)
}

/// Returns an entity's world rotation, without the scale.
fn world_rotation(world: &World, entity: Entity) -> Quat {
    world_transform(world, entity)
        .to_scale_rotation_translation()
        .1
}

/// Light data collected from the world, with positions and directions in world
/// space.
pub(crate) struct CollectedLights {
    pub ambient: Option<AmbientLight>,
    pub directional: Vec<DirectionalLight>,
    pub point: Vec<(Vec3, PointLight)>,
    pub spot: Vec<(Vec3, SpotLight)>,
}

/// Collects all lights from the world.
pub(crate) fn collect_lights(world: &mut World) -> CollectedLights {
    // Get ambient light resource
    let ambient = world.get_resource::<AmbientLight>().cloned();

    // Collect directional lights
    let directional: Vec<_> = {
        let mut query = world.query::<(Entity, &DirectionalLight)>();
        query
            .iter(world)
            .map(|(entity, light)| {
                let mut light = light.clone();
                light.direction = world_rotation(world, entity) * light.direction;
                light
            })
            .collect()
    };

    // Collect point lights with their positions
    let point: Vec<_> = {
        let mut query = world.query_filtered::<(Entity, &PointLight), With<Transform>>();
        query
            .iter(world)
            .map(|(entity, light)| {
                let position = world_transform(world, entity).w_axis.truncate();
                (position, light.clone())
            })
            .collect()
    };

    // Collect spot lights with their positions
    let spot: Vec<_> = {
        let mut query = world.query_filtered::<(Entity, &SpotLight), With<Transform>>();
        query
            .iter(world)
            .map(|(entity, light)| {
                let position = world_transform(world, entity).w_axis.truncate();
                let mut light = light.clone();
                light.direction = world_rotation(world, entity) * light.direction;
                (position, light)
            })
            .collect()
    };

    CollectedLights {
        ambient,
        directional,
        point,
        spot,
    }
}

/// Finds the first directional light that casts shadows.
pub(crate) fn find_shadow_casting_light(lights: &CollectedLights) -> Option<&DirectionalLight> {
    lights.directional.iter().find(|light| light.cast_shadows)
}

/// Describes the collected lights for the GPU.
pub(crate) fn build_lighting(lights: &CollectedLights) -> Lighting {
    let mut uniform = Lighting::new();

    // Set ambient light
    if let Some(ref ambient) = lights.ambient {
        uniform.set_ambient(ambient.color, ambient.intensity);
    } else {
        // Default ambient if none specified
        uniform.set_ambient(Vec3::new(0.1, 0.1, 0.1), 1.0);
    }

    // Add directional lights. The shader applies the shadow map to the first
    // one, so the light that casts it has to come first.
    let caster = find_shadow_casting_light(lights);
    let others = lights
        .directional
        .iter()
        .filter(|light| !caster.is_some_and(|caster| std::ptr::eq(caster, *light)));
    for light in caster.into_iter().chain(others) {
        let light_uniform = DirectionalLightUniform::from_component(light);
        uniform.add_directional_light(light_uniform);
    }

    // Point lights first, as `assign_local_shadows` expects.
    for (position, light) in &lights.point {
        uniform.add_lamp(LampUniform::from_point(light, *position));
    }
    for (position, light) in &lights.spot {
        uniform.add_lamp(LampUniform::from_spot(light, *position));
    }

    // If no lights in scene, add a default directional light
    if lights.directional.is_empty() && lights.point.is_empty() && lights.spot.is_empty() {
        // Add a default sun-like directional light
        let default_light = DirectionalLightUniform::from_components(
            Vec3::new(-0.3, -1.0, -0.5).normalize(),
            Vec3::ONE,
            1.0,
        );
        uniform.add_directional_light(default_light);
        log::debug!("No lights in scene, using default directional light");
    }

    uniform
}

/// Camera data extracted from the ECS world.
/// Added to the level of detail of material textures while frames are mixed. Each frame has
/// the derivatives of one sample, so a negative bias would let the mixed picture show finer
/// levels. Measured on `sponza-full` (#299), −0.5 and −1 make a still picture closer to one
/// with 16 samples for each pixel, but flicker 19% and 36% more in motion, so the bias stays 0
/// at full size. Temporal upscaling (#283) needs log2 of the render scale.
const TEXTURE_LOD_BIAS: f32 = 0.0;

#[derive(Clone, Copy)]
pub(crate) struct CameraData {
    pub view: Mat4,
    pub projection: Mat4,
    pub position: Vec3,
    pub near: f32,
    pub far: f32,
}

/// Collects the data of the camera that the frame is drawn from (see [`active_camera`]).
///
/// The `aspect` ratio is passed explicitly to avoid coupling with render state.
/// If no camera is active, returns a default camera looking at the origin.
pub(crate) fn collect_camera_data(world: &mut World, aspect: f32) -> CameraData {
    let camera_data: Option<CameraData> = {
        let entity = active_camera(world);
        entity.and_then(|entity| {
            let camera = world.get::<Camera>(entity)?;
            // The camera looks along its local -Z axis. Scale does not apply.
            let (_, rotation, position) =
                world_transform(world, entity).to_scale_rotation_translation();
            let view = Mat4::from_rotation_translation(rotation, position).inverse();
            let (projection, near, far) = match &camera.projection {
                vibe_renderer::Projection::Perspective { fov, near, far, .. } => {
                    (Mat4::perspective_rh(*fov, aspect, *near, *far), *near, *far)
                }
                vibe_renderer::Projection::Orthographic {
                    left,
                    right,
                    bottom,
                    top,
                    near,
                    far,
                } => (
                    Mat4::orthographic_rh(*left, *right, *bottom, *top, *near, *far),
                    *near,
                    *far,
                ),
            };
            Some(CameraData {
                view,
                projection,
                position,
                near,
                far,
            })
        })
    };

    // Default camera if none in scene
    camera_data.unwrap_or_else(|| {
        let camera_pos = Vec3::new(0.0, 5.0, 10.0);
        let view = Mat4::look_at_rh(camera_pos, Vec3::ZERO, Vec3::Y);
        let near = 0.1;
        let far = 1000.0;
        let projection = Mat4::perspective_rh(60.0_f32.to_radians(), aspect, near, far);
        CameraData {
            view,
            projection,
            position: camera_pos,
            near,
            far,
        }
    })
}

/// Collects all renderable entities from the world.
///
/// Models can be drawn without a material. Other meshes need one.
pub(crate) fn collect_renderable_entities(world: &mut World) -> Vec<RenderableEntity> {
    let mut cache = world
        .remove_resource::<ExtractionCache>()
        .unwrap_or_default();
    cache.frame += 1;
    let root = asset_paths::root_of(world);
    let mut query =
        world.query_filtered::<(Entity, Ref<Mesh>, Option<Ref<Material>>), With<Transform>>();
    let entities = query
        .iter(world)
        .filter(|(_, mesh, material)| {
            material.is_some() || matches!(mesh.source, MeshSource::Asset(_))
        })
        .map(|(entity, mesh, material)| {
            let known = cache
                .entities
                .entry(entity)
                .or_insert_with(|| ExtractedEntity {
                    material: None,
                    mesh: (
                        mesh.last_changed(),
                        Arc::new(asset_paths::mesh(&root, &mesh.source)),
                    ),
                    frame: 0,
                });
            known.frame = cache.frame;
            if known.mesh.0 != mesh.last_changed() {
                known.mesh = (
                    mesh.last_changed(),
                    Arc::new(asset_paths::mesh(&root, &mesh.source)),
                );
            }
            known.material =
                material.map(|material| copy_of_material(known.material.take(), &material, &root));
            RenderableEntity {
                entity,
                transform: world_transform(world, entity),
                material: known.material.as_ref().map(|(_, copy)| Arc::clone(copy)),
                mesh: Arc::clone(&known.mesh.1),
            }
        })
        .collect();
    let frame = cache.frame;
    cache.entities.retain(|_, known| known.frame == frame);
    // Changes from now on are newer than what was read. Systems do this on their own, and a
    // world without any would stand still.
    world.increment_change_tick();
    world.insert_resource(cache);
    entities
}

/// The copy of a material from the frame before, or a new one if the component was changed.
fn copy_of_material(
    known: Option<(Tick, Arc<Material>)>,
    material: &Ref<Material>,
    root: &AssetRoot,
) -> (Tick, Arc<Material>) {
    let changed = material.last_changed();
    match known {
        Some((tick, copy)) if tick == changed => (tick, copy),
        _ => (changed, Arc::new(asset_paths::material(root, material))),
    }
}

/// The sky of the scene, if it has one.
fn get_skybox(world: &mut World) -> Option<Skybox> {
    let root = asset_paths::root_of(world);
    let mut query = world.query::<&Skybox>();
    let sky = query.iter(world).next()?;
    Some(asset_paths::skybox(&root, sky))
}

// ============================================================================
// GPU Buffer Creation
// ============================================================================

use bytemuck::Zeroable;
use vibe_renderer::pass::LightBuffers;
use vibe_renderer::work::CountedDevice;
use vibe_renderer::{
    contact_shadows::ContactShadowUniform, CameraUniformPbr, LightClusters, RenderPipelineConfig,
    Skybox, SkyboxUniform,
};
use wgpu::{Buffer, Device};

/// Creates a GPU buffer containing the camera uniform data.
///
/// The buffer contains view, projection, view_proj matrices and camera position,
/// ready to be bound to the PBR shader's camera bind group.
pub(crate) fn create_camera_buffer(
    device: &Device,
    camera_data: &CameraData,
    mixes_frames: bool,
) -> Buffer {
    let mut uniform = CameraUniformPbr::from_matrices(
        camera_data.view,
        camera_data.projection,
        camera_data.position,
    );
    // The material shaders read the bias from the unused fourth part of the position.
    uniform.camera_position[3] = if mixes_frames { TEXTURE_LOD_BIAS } else { 0.0 };

    device.make_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("Camera Uniform Buffer"),
        contents: bytemuck::bytes_of(&uniform),
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
    })
}

/// Sends the lights to the GPU, sorted for a camera.
pub(crate) fn create_light_buffers(
    device: &Device,
    lighting: &Lighting,
    camera: &CameraData,
) -> LightBuffers {
    let clusters = LightClusters::new(
        &lighting.lamps,
        &camera.view,
        &camera.projection,
        camera.near,
    );
    let mut uniform = lighting.uniform;
    uniform.clusters = clusters.uniform;
    let create = |label, contents, usage| {
        Arc::new(device.make_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some(label),
            contents,
            usage,
        }))
    };
    // A buffer cannot be empty.
    let no_lamp = [LampUniform::zeroed()];
    let lamps = match lighting.lamps.as_slice() {
        [] => &no_lamp,
        lamps => lamps,
    };
    let storage = wgpu::BufferUsages::STORAGE;
    LightBuffers {
        lighting: create(
            "Lighting",
            bytemuck::bytes_of(&uniform),
            wgpu::BufferUsages::UNIFORM,
        ),
        lamps: create("Lamps", bytemuck::cast_slice(lamps), storage),
        lists: create("Lamp Lists", bytemuck::cast_slice(&clusters.lists), storage),
    }
}

/// Creates a GPU buffer containing contact shadow parameters.
pub(crate) fn create_contact_shadow_buffer(
    device: &Device,
    config: &RenderPipelineConfig,
) -> Buffer {
    let mut contact = ContactShadowUniform::from(&config.shadows.contact);
    contact.enabled = u32::from(config.features.shadows && config.features.contact_shadows);

    device.make_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("Contact Shadow Uniform Buffer"),
        contents: bytemuck::bytes_of(&contact),
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
    })
}

/// Creates a GPU buffer with the data for drawing the sky.
pub(crate) fn create_skybox_buffer(device: &Device, camera: &CameraData, visible: bool) -> Buffer {
    let uniform = SkyboxUniform::new(camera.view, camera.projection, camera.position, visible);
    device.make_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("Skybox Uniform Buffer"),
        contents: bytemuck::bytes_of(&uniform),
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
    })
}

/// Aggregated scene data extracted from ECS, ready for GPU upload.
///
/// This struct holds all the data needed to render a frame, collected from
/// the ECS world and ready to be converted to GPU buffers.
pub(crate) struct ExtractedSceneData {
    /// Camera matrices and position.
    pub camera: CameraData,
    /// All lights in the scene (packed into GPU-ready format).
    pub lighting: Lighting,
    /// Shadow mapping settings.
    pub lights: CollectedLights,
    /// All renderable entities with transforms and materials.
    pub entities: Vec<RenderableEntity>,
    /// The sky, if the scene describes one.
    pub skybox: Option<Skybox>,
    /// Fog settings. Fog is off if the scene has none.
    pub fog: FogSettings,
    /// How long reading the world took.
    pub read_time: std::time::Duration,
}

/// Extracts all scene data needed for rendering from the ECS world.
///
/// This is the main entry point for the extraction phase, collecting
/// camera, lights, and entities in a single pass.
pub(crate) fn extract_scene_data(world: &mut World, aspect: f32) -> ExtractedSceneData {
    let start = std::time::Instant::now();
    let camera = collect_camera_data(world, aspect);
    let lights = collect_lights(world);
    let lighting = build_lighting(&lights);
    let entities = collect_renderable_entities(world);
    let skybox = get_skybox(world);
    let fog = world
        .get_resource::<FogSettings>()
        .copied()
        .unwrap_or_default();

    ExtractedSceneData {
        camera,
        lighting,
        lights,
        entities,
        skybox,
        fog,
        read_time: start.elapsed(),
    }
}

#[cfg(test)]
mod light_direction_tests;
#[cfg(test)]
mod tests;
