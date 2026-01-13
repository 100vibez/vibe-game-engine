//! Scene data extraction for rendering.
//!
//! This module contains functions for extracting renderable data from the ECS world,
//! including entities, lights, and camera data.

use bevy_ecs::prelude::*;
use glam::{Mat4, Vec3, Vec4};
use vibe_renderer::{
    shadow::{calculate_light_view_proj, FrustumCorners, DEFAULT_SHADOW_MAP_SIZE},
    AmbientLight, Camera, DirectionalLight, DirectionalLightUniform, LightingUniform, Material,
    Mesh, MeshSource, PointLight, PointLightUniform, SpotLight, SpotLightUniform,
};

/// Data needed to render an entity.
#[derive(Clone)]
pub(crate) struct RenderableEntity {
    pub transform: vibe_core::Transform,
    pub material: Material,
    pub mesh_source: MeshSource,
}

/// Light data collected from the world.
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
        let mut query = world.query::<&DirectionalLight>();
        query.iter(world).cloned().collect()
    };

    // Collect point lights with their positions
    let point: Vec<_> = {
        let mut query = world.query::<(&vibe_core::Transform, &PointLight)>();
        query
            .iter(world)
            .map(|(t, light)| (t.position, light.clone()))
            .collect()
    };

    // Collect spot lights with their positions
    let spot: Vec<_> = {
        let mut query = world.query::<(&vibe_core::Transform, &SpotLight)>();
        query
            .iter(world)
            .map(|(t, light)| (t.position, light.clone()))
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

/// Creates a frustum approximation for shadow mapping based on shadow distance.
///
/// The shadow_distance parameter controls how far from the camera shadows extend.
/// A larger value covers more area but reduces shadow quality (less texels per unit).
///
/// # Arguments
///
/// * `shadow_distance` - Maximum distance from origin where shadows are rendered
pub(crate) fn create_shadow_frustum(shadow_distance: f32) -> FrustumCorners {
    // Create a bounding box centered at origin that covers the shadow distance
    // The box extends shadow_distance in each direction on X/Z
    // and from ground level up to a reasonable height
    let half_size = shadow_distance;
    let min_y = -shadow_distance * 0.1; // Small buffer below ground
    let max_y = shadow_distance * 0.5; // Height proportional to distance

    FrustumCorners {
        near: [
            Vec3::new(-half_size, min_y, -half_size), // bottom-left
            Vec3::new(half_size, min_y, -half_size),  // bottom-right
            Vec3::new(half_size, max_y, -half_size),  // top-right
            Vec3::new(-half_size, max_y, -half_size), // top-left
        ],
        far: [
            Vec3::new(-half_size, min_y, half_size), // bottom-left
            Vec3::new(half_size, min_y, half_size),  // bottom-right
            Vec3::new(half_size, max_y, half_size),  // top-right
            Vec3::new(-half_size, max_y, half_size), // top-left
        ],
    }
}

/// Calculates the shadow light view-projection matrix and settings.
///
/// Returns (light_view_proj, shadow_bias, shadow_resolution).
pub fn calculate_shadow_settings(lights: &CollectedLights) -> (Mat4, f32, u32) {
    if let Some(light) = find_shadow_casting_light(lights) {
        // Use the light's shadow settings
        let frustum = create_shadow_frustum(light.shadow_distance);
        let vp = calculate_light_view_proj(light, &frustum);
        (vp, light.shadow_bias, light.shadow_resolution)
    } else {
        (Mat4::IDENTITY, 0.002, DEFAULT_SHADOW_MAP_SIZE)
    }
}

/// Builds the lighting uniform from collected lights.
///
/// Uses vibe-renderer's `LightingUniform` type which is compatible with the
/// Render graph-based rendering pipeline.
pub(crate) fn build_lighting_uniform(lights: &CollectedLights) -> LightingUniform {
    let mut uniform = LightingUniform::new();

    // Set ambient light
    if let Some(ref ambient) = lights.ambient {
        uniform.set_ambient(ambient.color, ambient.intensity);
    } else {
        // Default ambient if none specified
        uniform.set_ambient(Vec3::new(0.1, 0.1, 0.1), 1.0);
    }

    // Add directional lights
    for light in &lights.directional {
        let light_uniform = DirectionalLightUniform::from_component(light);
        uniform.add_directional_light(light_uniform);
    }

    // Add point lights
    for (position, light) in &lights.point {
        let light_uniform = PointLightUniform::from_component(light, *position);
        uniform.add_point_light(light_uniform);
    }

    // Add spot lights
    for (position, light) in &lights.spot {
        let light_uniform = SpotLightUniform::from_component(light, *position);
        uniform.add_spot_light(light_uniform);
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
pub(crate) struct CameraData {
    pub view: Mat4,
    pub projection: Mat4,
    pub position: Vec3,
    pub near: f32,
    pub far: f32,
}

/// Collects camera data from the world.
///
/// The `aspect` ratio is passed explicitly to avoid coupling with render state.
/// If no camera is found, returns a default camera looking at the origin.
pub(crate) fn collect_camera_data(world: &mut World, aspect: f32) -> CameraData {
    let camera_data: Option<CameraData> = {
        let mut query = world.query::<(&vibe_core::Transform, &Camera)>();
        query.iter(world).next().map(|(transform, camera)| {
            // Look at origin from camera position
            // TODO: Add a 'target' field to Camera component for proper look-at support
            let view = Mat4::look_at_rh(transform.position, Vec3::ZERO, Vec3::Y);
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
            CameraData {
                view,
                projection,
                position: transform.position,
                near,
                far,
            }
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
pub(crate) fn collect_renderable_entities(world: &mut World) -> Vec<RenderableEntity> {
    let mut query = world.query::<(&vibe_core::Transform, &Mesh, &Material)>();
    let entities: Vec<_> = query
        .iter(world)
        .map(|(transform, mesh, material)| RenderableEntity {
            transform: *transform,
            material: material.clone(),
            mesh_source: mesh.source.clone(),
        })
        .collect();
    log::debug!("Render found {} renderable entities", entities.len());
    entities
}

/// Gets the skybox intensity if one exists in the scene.
pub(crate) fn get_skybox_intensity(world: &mut World) -> Option<f32> {
    use vibe_renderer::skybox::Skybox;
    let mut query = world.query::<&Skybox>();
    query.iter(world).next().map(|s| s.intensity)
}

// ============================================================================
// GPU Buffer Creation
// ============================================================================

use vibe_renderer::{
    contact_shadows::ContactShadowUniform, CameraUniformPbr, ModelUniformPbr, ShadowDataUniform,
    SkyboxUniform,
};
use wgpu::{util::DeviceExt, Buffer, Device};

/// Creates a GPU buffer containing the camera uniform data.
///
/// The buffer contains view, projection, view_proj matrices and camera position,
/// ready to be bound to the PBR shader's camera bind group.
pub(crate) fn create_camera_buffer(device: &Device, camera_data: &CameraData) -> Buffer {
    let uniform = CameraUniformPbr::from_matrices(
        camera_data.view,
        camera_data.projection,
        camera_data.position,
    );

    device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("Camera Uniform Buffer"),
        contents: bytemuck::bytes_of(&uniform),
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
    })
}

/// Creates a GPU buffer containing the lighting uniform data.
///
/// The buffer contains ambient light and arrays of all light types,
/// ready to be bound to the PBR shader's lighting bind group.
pub(crate) fn create_lighting_buffer(device: &Device, lighting: &LightingUniform) -> Buffer {
    device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("Lighting Uniform Buffer"),
        contents: bytemuck::bytes_of(lighting),
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
    })
}

/// Creates a GPU buffer containing shadow data uniform.
///
/// The buffer contains the light's view-projection matrix and shadow parameters,
/// ready to be bound to the PBR shader's shadow bind group.
pub(crate) fn create_shadow_buffer(
    device: &Device,
    lights: &CollectedLights,
    shadows_enabled: bool,
) -> Buffer {
    let (light_view_proj, shadow_bias, mut shadow_resolution) = calculate_shadow_settings(lights);

    if !shadows_enabled || find_shadow_casting_light(lights).is_none() {
        shadow_resolution = 0;
    }

    let uniform =
        ShadowDataUniform::from_components(light_view_proj, shadow_resolution, shadow_bias);

    device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("Shadow Data Uniform Buffer"),
        contents: bytemuck::bytes_of(&uniform),
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
    })
}

/// Creates a GPU buffer containing contact shadow parameters.
pub(crate) fn create_contact_shadow_buffer(
    device: &Device,
    settings: &vibe_renderer::settings::ShadowSettings,
) -> Buffer {
    let mut contact = ContactShadowUniform::from(&settings.contact_shadows);
    if !settings.enabled {
        contact.enabled = 0;
    }

    device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("Contact Shadow Uniform Buffer"),
        contents: bytemuck::bytes_of(&contact),
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
    })
}

/// Creates a GPU buffer containing the skybox uniform data.
///
/// The buffer contains inverse view-projection matrix, camera position, and
/// skybox parameters (intensity, use_texture flag).
pub(crate) fn create_skybox_buffer(
    device: &Device,
    camera_data: &CameraData,
    intensity: f32,
    use_texture: bool,
) -> Buffer {
    let mut uniform = SkyboxUniform::new();
    uniform.update(
        camera_data.view,
        camera_data.projection,
        camera_data.position,
        intensity,
        use_texture,
    );

    device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("Skybox Uniform Buffer"),
        contents: bytemuck::bytes_of(&uniform),
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
    })
}

/// Creates a GPU buffer containing entity instance data (transforms + materials).
///
/// Each entity's transform is converted to a ModelUniformPbr and packed into
/// a storage buffer for instanced rendering.
///
/// Returns the buffer and the number of entities.
pub(crate) fn create_entity_buffer(
    device: &Device,
    entities: &[RenderableEntity],
) -> (Buffer, usize) {
    let uniforms: Vec<ModelUniformPbr> = entities
        .iter()
        .map(|entity| {
            let model = entity.transform.to_matrix();
            let base_color = Vec4::new(
                entity.material.base_color.x,
                entity.material.base_color.y,
                entity.material.base_color.z,
                1.0,
            );

            ModelUniformPbr::from_components(
                model,
                base_color,
                entity.material.metallic,
                entity.material.roughness,
                entity.material.emissive,
                entity.material.emissive_intensity,
            )
        })
        .collect();

    // Create buffer even if empty (with minimum size for valid binding)
    let contents = if uniforms.is_empty() {
        bytemuck::bytes_of(&ModelUniformPbr::new()).to_vec()
    } else {
        bytemuck::cast_slice(&uniforms).to_vec()
    };

    let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("Entity Instance Buffer"),
        contents: &contents,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
    });

    (buffer, entities.len())
}

/// Aggregated scene data extracted from ECS, ready for GPU upload.
///
/// This struct holds all the data needed to render a frame, collected from
/// the ECS world and ready to be converted to GPU buffers.
pub(crate) struct ExtractedSceneData {
    /// Camera matrices and position.
    pub camera: CameraData,
    /// All lights in the scene (packed into GPU-ready format).
    pub lighting: LightingUniform,
    /// Shadow mapping settings.
    pub lights: CollectedLights,
    /// All renderable entities with transforms and materials.
    pub entities: Vec<RenderableEntity>,
    /// Skybox intensity if present.
    pub skybox_intensity: Option<f32>,
}

/// Extracts all scene data needed for rendering from the ECS world.
///
/// This is the main entry point for the extraction phase, collecting
/// camera, lights, and entities in a single pass.
pub(crate) fn extract_scene_data(world: &mut World, aspect: f32) -> ExtractedSceneData {
    let camera = collect_camera_data(world, aspect);
    let lights = collect_lights(world);
    let lighting = build_lighting_uniform(&lights);
    let entities = collect_renderable_entities(world);
    let skybox_intensity = get_skybox_intensity(world);

    ExtractedSceneData {
        camera,
        lighting,
        lights,
        entities,
        skybox_intensity,
    }
}
