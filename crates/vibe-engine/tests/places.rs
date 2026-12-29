//! A mesh that stands at many places, as a game draws it (REQ-RND-158).
//!
//! The scenes are drawn offscreen with meshes that are made here. Without a GPU adapter the
//! tests are skipped, unless `VIBE_REQUIRE_GPU` is set.

mod gpu_driver;

use image::RgbaImage;
use vibe_engine::assets::{
    AssetNames, Assets, MeshInModel, MeshPart, Model, ModelMaterial, ModelNode,
};
use vibe_engine::core::Transform;
use vibe_engine::ecs::Entity;
use vibe_engine::math::{Mat4, Quat, Vec3};
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::mesh::PrimitiveType;
use vibe_engine::renderer::work::FrameCounts;
use vibe_engine::renderer::{
    DirectionalLight, Mesh, MeshData, MeshLevelSettings, MeshLevels, Place, Places, PlacesDrawn,
    QualityTier, RenderConfig, SunShadows,
};
use vibe_engine::scene::{SceneBuilderExt, SceneDocument};

const SIZE: u32 = 128;
const MODEL: &str = "made/tuft.gltf";
/// The camera sees 60° from top to bottom, so a ball of 1 m has this size at 1 m.
const FOCAL: f32 = 1.732_050_8;
/// Each of the things is a ball of this radius.
const RADIUS: f32 = 0.3;
/// How finely the ball of each level of detail is divided.
const FINE: u32 = 16;
const COARSE: u32 = 8;

fn ball(subdivisions: u32) -> MeshData {
    MeshData::from_primitive(&PrimitiveType::Sphere { subdivisions })
}

fn triangles(subdivisions: u32) -> u64 {
    ball(subdivisions).indices.len() as u64 / 3
}

/// A ball of 1 m with a node for each level of detail, which change at `sizes`.
fn model(levels: &[u32], sizes: &[f32]) -> Model {
    let mut model = Model {
        level_sizes: sizes.to_vec(),
        ..Model::default()
    };
    for (number, subdivisions) in levels.iter().enumerate() {
        let data = ball(*subdivisions);
        let radius = Vec3::from(data.vertices[0].position).length();
        let positions = data.vertices.iter();
        let positions = positions.map(|v| (Vec3::from(v.position) / radius).to_array());
        model.meshes.push(MeshInModel {
            name: None,
            parts: vec![MeshPart {
                positions: positions.collect(),
                normals: None,
                uvs: None,
                second_uvs: None,
                indices: Some(data.indices.clone()),
                material_index: Some(0),
            }],
        });
        let name = (levels.len() > 1).then(|| format!("tuft_LOD{number}"));
        model.nodes.push(ModelNode {
            name,
            ..ModelNode::of_mesh(number, Mat4::IDENTITY.to_cols_array_2d())
        });
    }
    model.materials.push(ModelMaterial {
        base_color: [0.3, 0.6, 0.2, 1.0],
        ..Default::default()
    });
    model
}

/// `count` places in rows that fill a square of 2 m from the back, each turned differently. A
/// count that is a square fills it to the front. The square has a corner at the origin, so
/// that a large tile holds all of it.
fn square(count: u32) -> Vec<Place> {
    let side = f64::from(count).sqrt().ceil() as u32;
    let place = |i: u32| {
        let (x, z) = ((i % side) as f32, (i / side) as f32);
        let step = 2.0 / (side - 1) as f32;
        Place {
            position: Vec3::new(x * step, 0.0, z * step),
            rotation: Quat::from_rotation_y(i as f32 * 0.7),
            scale: RADIUS,
        }
    };
    (0..count).map(place).collect()
}

fn config(places: PlacesDrawn, levels: MeshLevels) -> RenderConfig {
    RenderConfig {
        places,
        mesh_levels: levels,
        sun_shadows: SunShadows::of(QualityTier::High),
        ..RenderConfig::default()
    }
}

fn all() -> RenderConfig {
    config(PlacesDrawn::default(), MeshLevels::Finest)
}

/// A camera at the origin that looks along -Z, a sun with shadows and the model, without
/// anything that is drawn.
fn scene(model: Model, config: &RenderConfig) -> Option<HeadlessRenderer> {
    let mut doc = SceneDocument::new("places");
    doc.spawn("Camera").camera_perspective(60.0).build();
    let down = Vec3::new(0.2, -1.0, 0.1).normalize();
    let sun = DirectionalLight::new(down, Vec3::ONE).with_shadows(true);
    doc.spawn("Sun").component("DirectionalLight", &sun).build();
    let mut renderer = gpu_driver::open(|| HeadlessRenderer::new(doc, config.clone(), SIZE, SIZE))?;
    let world = renderer.world_mut();
    let mut names = AssetNames::default();
    let id = names.handle::<Model>(MODEL).id();
    let mut models = Assets::<Model>::default();
    models.insert_with_id(id, model);
    world.insert_resource(names);
    world.insert_resource(models);
    Some(renderer)
}

/// One entity with the model at these places, all of them in one tile.
fn place(renderer: &mut HeadlessRenderer, places: Places) -> Entity {
    let world = renderer.world_mut();
    world.spawn((Transform::default(), Mesh::asset(MODEL), places))
}

fn in_one_tile(places: Vec<Place>) -> Places {
    Places::in_tiles(places, 1000.0)
}

/// Puts the camera in front of [`square`], so that the box of its tile is `distance` metres
/// away.
fn look_from(renderer: &mut HeadlessRenderer, distance: f32) {
    let eye = Vec3::new(1.0, 0.0, 2.0 + RADIUS + distance);
    renderer.move_camera(eye, Quat::IDENTITY);
}

fn frame(renderer: &mut HeadlessRenderer) -> FrameCounts {
    renderer.run(1).expect("a frame");
    renderer.frame_counts()
}

fn picture(renderer: &mut HeadlessRenderer) -> RgbaImage {
    renderer.render(2).expect("a picture")
}

fn entities(renderer: &mut HeadlessRenderer) -> usize {
    renderer.world_mut().entity_count()
}

/// The largest difference of a channel between two pictures.
fn difference(a: &RgbaImage, b: &RgbaImage) -> u8 {
    let pairs = a.as_raw().iter().zip(b.as_raw());
    pairs.map(|(a, b)| a.abs_diff(*b)).max().unwrap_or(0)
}

// REQ-RND-158, criterion 1
#[test]
fn req_rnd_158_places_show_what_entities_at_the_same_places_show() {
    let spots = square(36);
    let Some(mut as_entities) = scene(model(&[FINE], &[]), &all()) else {
        return;
    };
    for spot in &spots {
        let at = Transform {
            position: spot.position,
            rotation: spot.rotation,
            scale: Vec3::splat(spot.scale),
        };
        as_entities.world_mut().spawn((at, Mesh::asset(MODEL)));
    }
    let Some(mut as_places) = scene(model(&[FINE], &[]), &all()) else {
        return;
    };
    place(&mut as_places, Places::new(spots));
    look_from(&mut as_entities, 3.0);
    look_from(&mut as_places, 3.0);
    // The same triangles for the camera and in each map of the sun.
    let (a, b) = (frame(&mut as_entities), frame(&mut as_places));
    assert_eq!(a.camera.triangles, 36 * triangles(FINE));
    assert_eq!(a.camera, b.camera);
    // A map has a tile whole or not at all, and single things one by one.
    for maps in [&a.sun_maps, &b.sun_maps] {
        assert!(maps.iter().any(|map| map.triangles > 0), "{maps:?}");
    }
    let (entities, places) = (picture(&mut as_entities), picture(&mut as_places));
    // Something is there, and it is the same.
    let lit = places.pixels().filter(|p| p[1] > 40).count();
    assert!(lit > 500, "{lit} pixels show the things");
    assert_eq!(difference(&entities, &places), 0);
}

// REQ-RND-158, criterion 2
#[test]
fn req_rnd_158_ten_times_the_places_are_as_many_draw_calls_and_entities() {
    let mut counts = Vec::new();
    for count in [40, 400] {
        let Some(mut renderer) = scene(model(&[FINE], &[]), &all()) else {
            return;
        };
        place(&mut renderer, in_one_tile(square(count)));
        look_from(&mut renderer, 3.0);
        let frame = frame(&mut renderer);
        counts.push((frame, entities(&mut renderer)));
    }
    let [(few, few_entities), (many, many_entities)] = [counts[0], counts[1]];
    assert_eq!(few.camera.draw_calls, 1);
    assert_eq!(many.camera.draw_calls, 1);
    assert_eq!(few.draw_calls, many.draw_calls);
    assert_eq!(few_entities, many_entities);
    assert_eq!(few.camera.triangles, 40 * triangles(FINE));
    assert_eq!(many.camera.triangles, 400 * triangles(FINE));
}

// REQ-RND-158, criterion 2
#[test]
fn req_rnd_158_tiles_of_one_mesh_are_one_draw_call() {
    let Some(mut renderer) = scene(model(&[FINE], &[]), &all()) else {
        return;
    };
    let places = Places::in_tiles(square(64), 0.5);
    assert!(places.tiles().len() >= 16, "{} tiles", places.tiles().len());
    place(&mut renderer, places);
    look_from(&mut renderer, 3.0);
    let camera = frame(&mut renderer).camera;
    assert_eq!(camera.draw_calls, 1);
    assert_eq!(camera.triangles, 64 * triangles(FINE));
}

// REQ-RND-158, criterion 3
#[test]
fn req_rnd_158_a_tile_far_away_draws_fewer_of_its_places() {
    let Some(mut renderer) = scene(model(&[FINE], &[]), &all()) else {
        return;
    };
    place(&mut renderer, in_one_tile(square(64)).thinned(10.0, 30.0));
    let mut drawn = |distance: f32| {
        look_from(&mut renderer, distance);
        frame(&mut renderer).camera.triangles / triangles(FINE)
    };
    // Between 10 m and 30 m the part falls evenly, and a part of a place is a place.
    assert_eq!([5.0, 10.0, 21.0, 26.0].map(&mut drawn), [64, 64, 29, 13]);
    assert_eq!(drawn(31.0), 0);
    assert_eq!(drawn(5.0), 64);
}

// REQ-RND-158, criterion 6
#[test]
fn req_rnd_158_a_lower_level_of_hardware_has_fewer_places_nearer_and_no_shadows() {
    let drawn = |tier: QualityTier, distance: f32| {
        let config = config(PlacesDrawn::of(tier), MeshLevels::Finest);
        let mut renderer = scene(model(&[FINE], &[]), &config)?;
        place(&mut renderer, in_one_tile(square(64)).thinned(10.0, 30.0));
        look_from(&mut renderer, distance);
        let frame = frame(&mut renderer);
        let in_maps: u64 = frame.sun_maps.iter().map(|map| map.triangles).sum();
        Some((frame.camera.triangles / triangles(FINE), in_maps > 0))
    };
    let Some(low) = drawn(QualityTier::Low, 4.0) else {
        return;
    };
    // A quarter of them, and the distances are half as long.
    assert_eq!(low, (16, false));
    assert_eq!(drawn(QualityTier::Low, 9.0), Some((10, false)));
    assert_eq!(drawn(QualityTier::Low, 16.0), Some((0, false)));
    assert_eq!(drawn(QualityTier::Medium, 4.0), Some((40, true)));
    assert_eq!(drawn(QualityTier::High, 4.0), Some((64, true)));
    assert_eq!(drawn(QualityTier::Ultra, 33.0), Some((26, true)));
}

// REQ-RND-158, criterion 4
#[test]
fn req_rnd_158_a_tile_has_the_level_of_detail_of_its_nearest_place() {
    let levels = MeshLevels::BySize(MeshLevelSettings {
        nearer: 1.0,
        change_seconds: 0.0,
    });
    let config = config(PlacesDrawn::default(), levels);
    let Some(mut renderer) = scene(model(&[FINE, COARSE], &[0.5]), &config) else {
        return;
    };
    place(&mut renderer, in_one_tile(square(16)));
    // One of them is as large as `size` of the picture where the tile is nearest.
    let mut drawn = |size: f32| {
        look_from(&mut renderer, RADIUS * FOCAL / size);
        let camera = frame(&mut renderer).camera;
        (camera.draw_calls, camera.triangles / 16)
    };
    assert_eq!(drawn(0.6), (1, triangles(FINE)));
    assert_eq!(drawn(0.45), (1, triangles(COARSE)));
    // The finer level comes back above 15 % more, and not before.
    assert_eq!(drawn(0.55), (1, triangles(COARSE)));
    assert_eq!(drawn(0.6), (1, triangles(FINE)));
}

// REQ-RND-158, criterion 5
#[test]
fn req_rnd_158_the_places_move_with_their_entity() {
    let Some(mut renderer) = scene(model(&[FINE], &[]), &all()) else {
        return;
    };
    let entity = place(&mut renderer, in_one_tile(square(16)));
    look_from(&mut renderer, 3.0);
    assert_eq!(frame(&mut renderer).camera.triangles, 16 * triangles(FINE));
    let world = renderer.world_mut();
    let mut transform = world.get_mut::<Transform>(entity).expect("it has a place");
    transform.position = Vec3::Z * 50.0;
    assert_eq!(frame(&mut renderer).camera.triangles, 0);
    look_from(&mut renderer, 60.0);
    assert_eq!(frame(&mut renderer).camera.triangles, 16 * triangles(FINE));
    renderer.world_mut().despawn(entity);
    let gone = frame(&mut renderer);
    assert_eq!(gone.camera.draw_calls, 0);
    assert!(
        gone.sun_maps.iter().all(|map| map.triangles == 0),
        "{gone:?}"
    );
}
