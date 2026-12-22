//! Scene data extraction for rendering.
//!
//! This module contains functions for extracting renderable data from the ECS world,
//! including entities, lights, and camera data.

use std::collections::HashMap;
use std::sync::Arc;

use glam::camera::rh::proj::directx;
use glam::camera::rh::view::look_at_mat4;
use glam::{Mat4, Quat, Vec3};
use vibe_assets::{AssetId, AssetNames, AssetRoot};
use vibe_core::ecs::Tick;
use vibe_core::ecs::{Active, Component, DetectChanges, Entity, Mut, Ref, With, World};
use vibe_core::Transform;
use vibe_renderer::{
    fog::FogSettings, AmbientLight, Camera, DirectionalLight, DirectionalLightUniform, LampUniform,
    Lighting, Material, Mesh, MeshSource, PointLight, Skybox, SpotLight,
};

use super::asset_paths::{self, TextureIds};
use super::overlay::ExtractedOverlay;
use crate::asset_loading::Named;
use crate::open_worlds::SceneHandovers;

mod active_camera;
mod between_steps;
mod buffers;
mod parallax;
mod pixel_art;
mod reflection_probes;
mod sky;
mod sprites;
mod texts;
mod tiles;
mod unusable_view;
pub(crate) use active_camera::active_camera;
use between_steps::DrawnPlaces;
pub(crate) use buffers::{FrameBuffers, FrameData};
pub(crate) use parallax::Followed;
pub(crate) use pixel_art::{drawn_view, ArtGrid};
pub(crate) use sprites::{collect_sprites, ExtractedSprites, SpriteToDraw};
pub(crate) use texts::{
    collect_texts, collect_world_texts, ExtractedMenu, ExtractedText, ExtractedTexts,
    ExtractedWorldText, SceneText,
};
pub(crate) use tiles::{load_tile_assets, LayerToDraw};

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
    /// The handles of the textures that the material names.
    pub textures: TextureIds,
    pub mesh: Arc<MeshSource>,
    /// The handle of the model, if the mesh is one.
    pub model: Option<AssetId>,
}

/// Copies of the components of an entity, and when they were changed last.
struct ExtractedEntity {
    material: Option<(Tick, Arc<Material>, TextureIds)>,
    mesh: (Tick, Arc<MeshSource>, Option<AssetId>),
    /// Frame in which the entity was seen last.
    frame: u64,
}

/// What was read from the world in the frame before.
#[derive(Default)]
struct ExtractionCache {
    entities: HashMap<Entity, ExtractedEntity>,
    frame: u64,
    /// The assets that the copies name which were made in this frame.
    named: Vec<Named>,
}
vibe_core::resource!(ExtractionCache);

/// Returns an entity's world transform, as `propagate_transforms` computed it in this
/// frame, or between two steps if physics moves it. An entity without one is at the origin.
pub(crate) fn world_transform(world: &World, entity: Entity) -> Mat4 {
    between_steps::drawn_place(DrawnPlaces::of(world), world, entity)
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
    pub lamp_entities: Vec<(Entity, bool)>,
}

/// Moving a lamp between active and inactive tables can reorder the other rows.
/// Keep the packed records, cluster indices and shadow tie breaks in entity order.
/// The table filter excludes inactive lamps before any per-lamp work.
fn local_lamps<L: Component + Clone>(
    world: &mut World,
    orient: impl Fn(&World, Entity, &mut L),
) -> (Vec<(Vec3, L)>, Vec<Entity>) {
    let mut query = world.query_filtered::<(Entity, &L), (With<Transform>, Active)>();
    let mut active: Vec<_> = query.iter(world).collect();
    active.sort_unstable_by_key(|(entity, _)| *entity);
    active
        .into_iter()
        .map(|(entity, light)| {
            let position = world_transform(world, entity).w_axis.truncate();
            let mut light = light.clone();
            orient(world, entity, &mut light);
            ((position, light), entity)
        })
        .unzip()
}

/// Collects the active lights, in the order that the renderer uses.
pub(crate) fn collect_lights(world: &mut World) -> CollectedLights {
    let ambient = world.get_resource::<AmbientLight>().cloned();
    let mut query = world.query_filtered::<(Entity, &DirectionalLight), Active>();
    let mut suns: Vec<_> = query.iter(world).collect();
    suns.sort_unstable_by_key(|(entity, _)| *entity);
    let directional = suns
        .into_iter()
        .map(|(entity, light)| {
            let mut light = light.clone();
            light.direction = world_rotation(world, entity) * light.direction;
            light
        })
        .collect();
    let (point, points) = local_lamps(world, |_, _, _: &mut PointLight| {});
    let (spot, spots) = local_lamps(world, |world, entity, light: &mut SpotLight| {
        light.direction = world_rotation(world, entity) * light.direction;
    });
    CollectedLights {
        ambient,
        directional,
        point,
        spot,
        lamp_entities: points
            .into_iter()
            .map(|entity| (entity, false))
            .chain(spots.into_iter().map(|entity| (entity, true)))
            .collect(),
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
        // A sun that gives a white surface facing it the luminance 1, which the picture
        // shows as it is without a `CameraExposure` (ADR-0040). The sky follows it.
        let default_light = DirectionalLightUniform::from_components(
            Vec3::new(-0.3, -1.0, -0.5).normalize(),
            Vec3::ONE,
            std::f32::consts::PI,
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
    /// The grid that sprites are drawn on, if the camera keeps pixel art sharp.
    pub art_grid: Option<ArtGrid>,
    /// The camera that a `Parallax` follows; `None` for one that a program gives, or none.
    pub followed: Option<Followed>,
}

/// Collects the data of the camera that the frame is drawn from (see [`active_camera`]).
///
/// The `size` of the picture is passed explicitly to avoid coupling with render state.
/// If no camera is active, returns a default camera looking at the origin.
pub(crate) fn collect_camera_data(world: &mut World, size: (u32, u32)) -> CameraData {
    let aspect = size.0 as f32 / size.1 as f32;
    let from_scene = active_camera(world).and_then(|entity| {
        pixel_art::warn_if_unusable(world, entity);
        let view = drawn_view(world, entity, size)?;
        let data = camera_data(world, view.place, &view.camera, aspect);
        Some(CameraData {
            art_grid: view.art_grid,
            followed: Some(Followed::new(&world_transform(world, entity))),
            ..data
        })
    });

    // Default camera if none in scene
    from_scene.unwrap_or_else(|| {
        let camera_pos = Vec3::new(0.0, 5.0, 10.0);
        let view = look_at_mat4(camera_pos, Vec3::ZERO, Vec3::Y);
        let near = 0.1;
        let far = 1000.0;
        let projection = directx::perspective(60.0_f32.to_radians(), aspect, near, far);
        CameraData {
            view,
            projection,
            position: camera_pos,
            near,
            far,
            art_grid: None,
            followed: None,
        }
    })
}

/// The data of a camera with its place in the world, for a picture with this aspect ratio.
/// The camera looks along its local -Z axis. Scale does not apply.
///
/// The world keeps whether the log has a warning about the height of the camera.
pub(crate) fn camera_data(
    world: &mut World,
    place: Mat4,
    camera: &Camera,
    aspect: f32,
) -> CameraData {
    unusable_view::warn_if_unusable(world, &camera.projection);
    lens_data(place, camera, aspect)
}

pub(super) fn lens_data(place: Mat4, camera: &Camera, aspect: f32) -> CameraData {
    let (_, rotation, position) = place.to_scale_rotation_translation();
    let (near, far) = camera.projection.planes();
    CameraData {
        view: Mat4::from_rotation_translation(rotation, position).inverse(),
        projection: camera.projection_matrix(aspect),
        position,
        near,
        far,
        art_grid: None,
        followed: None,
    }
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
    let mut named = std::mem::take(&mut cache.named);
    let entities = with_names(world, |world, names| {
        let mut assets = (&root, names, &mut named);
        let mut query =
            world.query_filtered::<(Entity, Ref<Mesh>, Option<Ref<Material>>), (With<Transform>, Active)>();
        let places = DrawnPlaces::of(world);
        let drawn = query.iter(world).filter(|(_, mesh, material)| {
            material.is_some() || matches!(mesh.source, MeshSource::Asset(_))
        });
        drawn
            .map(|(entity, mesh, material)| {
                let known = cache
                    .entities
                    .entry(entity)
                    .or_insert_with(|| ExtractedEntity {
                        material: None,
                        mesh: copy_of_mesh(&mesh, &mut assets),
                        frame: 0,
                    });
                known.frame = cache.frame;
                if known.mesh.0 != mesh.last_changed() {
                    known.mesh = copy_of_mesh(&mesh, &mut assets);
                }
                known.material = material.map(|material| {
                    copy_of_material(known.material.take(), &material, &mut assets)
                });
                let material = known.material.as_ref();
                RenderableEntity {
                    entity,
                    transform: between_steps::drawn_place(places, world, entity),
                    material: material.map(|(_, copy, _)| Arc::clone(copy)),
                    textures: material.map_or([None; 5], |(_, _, textures)| *textures),
                    mesh: Arc::clone(&known.mesh.1),
                    model: known.mesh.2,
                }
            })
            .collect()
    });
    let frame = cache.frame;
    cache.entities.retain(|_, known| known.frame == frame);
    // Changes from now on are newer than what was read. Systems do this on their own, and a
    // world without any would stand still.
    world.increment_change_tick();
    cache.named = named;
    world.insert_resource(cache);
    entities
}

/// The asset root and the table of names, which the copies of a component are made with, and
/// the list that takes the assets that the new copies name.
type Assets<'a> = (&'a AssetRoot, &'a mut AssetNames, &'a mut Vec<Named>);

/// Runs `read` with the table of asset names of the world. A world without one gets one.
fn with_names<T>(world: &mut World, read: impl FnOnce(&mut World, &mut AssetNames) -> T) -> T {
    if !world.contains_resource::<AssetNames>() {
        world.insert_resource(AssetNames::default());
    }
    world.resource_scope(|world, mut names: Mut<AssetNames>| read(world, &mut names))
}

/// A new copy of a mesh, with the handle of its model.
fn copy_of_mesh(
    mesh: &Ref<Mesh>,
    (root, names, named): &mut Assets<'_>,
) -> (Tick, Arc<MeshSource>, Option<AssetId>) {
    let model = asset_paths::model_id(names, &mesh.source);
    named.extend(model.map(Named::Model));
    let copy = Arc::new(asset_paths::mesh(root, &mesh.source));
    (mesh.last_changed(), copy, model)
}

/// The copy of a material from the frame before, or a new one if the component was changed.
fn copy_of_material(
    known: Option<(Tick, Arc<Material>, TextureIds)>,
    material: &Ref<Material>,
    (root, names, named): &mut Assets<'_>,
) -> (Tick, Arc<Material>, TextureIds) {
    let changed = material.last_changed();
    match known {
        Some(known) if known.0 == changed => known,
        _ => {
            let textures = asset_paths::texture_ids(names, material);
            named.extend(textures.into_iter().flatten().map(Named::Image));
            let copy = Arc::new(asset_paths::material(root, material));
            (changed, copy, textures)
        }
    }
}

/// Scene data extracted from the ECS world, ready for GPU upload.
pub(crate) struct ExtractedSceneData {
    /// An inspection view must not meter its picture into the player’s exposure.
    pub hold_exposure: bool,
    /// Camera matrices and position.
    pub camera: CameraData,
    /// All lights in the scene (packed into GPU-ready format).
    pub lighting: Lighting,
    /// Shadow mapping settings.
    pub lights: CollectedLights,
    /// The debug overlay, if it has lines.
    pub overlay: Option<ExtractedOverlay>,
    /// All renderable entities with transforms and materials.
    pub entities: Vec<RenderableEntity>,
    /// The sky, if the scene describes one.
    pub skybox: Option<Skybox>,
    /// The handle of the picture of the sky, if it has one.
    pub sky_picture: Option<AssetId>,
    /// The reflection probes, in their places.
    pub reflection_probes: Vec<vibe_renderer::ProbePlace>,
    /// The volumes of light probes, in their places.
    pub probe_volumes: Vec<vibe_renderer::VolumePlace>,
    /// The assets that the copies name which were made in this frame. A world without the
    /// systems of the assets loads them from this list.
    pub named: Vec<Named>,
    /// Fog settings. Fog is off if the scene has none.
    pub fog: FogSettings,
    /// The texts on the screen, from the back to the front.
    pub texts: ExtractedTexts,
    /// The texts in the world.
    pub world_texts: Vec<ExtractedWorldText>,
    /// The sprites.
    pub sprites: ExtractedSprites,
    /// How long reading the world took.
    pub read_time: std::time::Duration,
    /// The factor for all light of the scene, from the exposure of the active camera: the
    /// light is multiplied by it where it is made (ADR-0040).
    pub exposure: f32,
    /// How often one scene took the place of another in the world.
    pub handovers: u64,
}

/// Extracts the scene from the game world before applying the editor lens.
pub(crate) fn extract_scene_data(world: &mut World, size: (u32, u32)) -> ExtractedSceneData {
    between_steps::find_drawn_places(world);
    let camera = collect_camera_data(world, size);
    let mut scene = extract_from(world, camera);
    // Keep game-relative extraction, including grid placement and layer shifts.
    super::editor_lens::apply(world, size, &mut scene);
    scene
}

/// The same, seen from `camera`.
pub(crate) fn extract_from(world: &mut World, camera: CameraData) -> ExtractedSceneData {
    let start = std::time::Instant::now();
    let lights = collect_lights(world);
    let lighting = build_lighting(&lights);
    let entities = collect_renderable_entities(world);
    let (skybox, sky_picture) = sky::get_skybox(world).unzip();
    let mut named = match world.get_resource_mut::<ExtractionCache>() {
        Some(mut cache) => std::mem::take(&mut cache.named),
        None => Vec::new(),
    };
    named.extend(sky_picture.flatten().map(Named::Sky));
    let texts = collect_texts(world);
    let mut world_texts = collect_world_texts(world);
    pixel_art::place_texts(&camera, &mut world_texts);
    let fonts = world_texts.iter().filter_map(|text| text.text.font);
    named.extend(texts.fonts().chain(fonts).map(Named::Font));
    parallax::find_layer_shifts(world, &camera);
    let mut sprites = collect_sprites(world);
    named.extend(tiles::collect_tile_layers(world, &mut sprites));
    let pictures = sprites.pictures.iter();
    named.extend(pictures.map(|picture| Named::Image(picture.id)));
    let fog = world
        .get_resource::<FogSettings>()
        .copied()
        .unwrap_or_default();

    let exposure = active_camera::exposure_of_active_camera(world);

    ExtractedSceneData {
        hold_exposure: false,
        exposure,
        handovers: SceneHandovers::of(world),
        camera,
        lighting,
        lights,
        overlay: ExtractedOverlay::of(world),
        entities,
        skybox,
        sky_picture: sky_picture.flatten(),
        reflection_probes: reflection_probes::collect_reflection_probes(world),
        probe_volumes: reflection_probes::collect_probe_volumes(world),
        named,
        fog,
        texts,
        world_texts,
        sprites,
        read_time: start.elapsed(),
    }
}

#[cfg(test)]
mod light_direction_tests;
#[cfg(test)]
mod tests;
