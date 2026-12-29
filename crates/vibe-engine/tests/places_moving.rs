//! A mesh at places of an entity that moves (REQ-RND-158): on the screen its places move as an
//! entity with the mesh does, and places that are others begin without motion.
//!
//! The scenes are drawn offscreen with meshes that are made here. Without a GPU adapter the
//! tests are skipped, unless `VIBE_REQUIRE_GPU` is set.

mod gpu_driver;

mod places_scene;

use image::RgbaImage;
use places_scene::{all, in_one_tile, model, scene, FINE, MODEL};
use vibe_engine::core::Transform;
use vibe_engine::ecs::Entity;
use vibe_engine::math::Vec3;
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::{Material, Mesh, Place, Places, RenderConfig, Smoothing};

/// The frames in which the thing goes to the side.
const FRAMES: u32 = 20;

/// Where the thing is in a frame: it crosses the picture 8 m before the camera.
fn at(frame: u32) -> Transform {
    Transform::from_position(Vec3::new(frame as f32 * 0.15 - 1.5, 0.0, -8.0))
}

/// The place of a mesh that stands where its entity is.
fn own_place() -> Places {
    in_one_tile(vec![Place::at(Vec3::ZERO)])
}

/// The picture of the last frame in which a thing goes to the side over a floor, smoothed
/// over time. `make` puts it into the scene and `step` moves it to a frame.
fn while_moving(
    make: impl Fn(&mut HeadlessRenderer) -> Entity,
    step: impl Fn(&mut HeadlessRenderer, Entity, u32) -> Entity,
) -> Option<RgbaImage> {
    let config = RenderConfig {
        smoothing: Smoothing::Temporal,
        ..all()
    };
    let mut renderer = scene(model(&[FINE], &[]), &config)?;
    let floor = Transform::from_position(Vec3::new(0.0, -1.2, -8.0));
    let floor = floor.with_scale(Vec3::new(30.0, 0.2, 30.0));
    let world = renderer.world_mut();
    world.spawn((floor, Mesh::cube(), Material::default()));
    let mut entity = make(&mut renderer);
    renderer.run(16).expect("frames");
    let mut last = None;
    for frame in 1..=FRAMES {
        entity = step(&mut renderer, entity, frame);
        last = Some(renderer.render(1).expect("a picture"));
    }
    last
}

fn moved(renderer: &mut HeadlessRenderer, entity: Entity, frame: u32) -> Entity {
    let world = renderer.world_mut();
    *world.get_mut::<Transform>(entity).expect("the thing") = at(frame);
    entity
}

/// How many pixels of two pictures are not alike.
fn unlike(a: &RgbaImage, b: &RgbaImage) -> usize {
    let pairs = a.pixels().zip(b.pixels());
    let unlike = pairs.filter(|(a, b)| (0..3).any(|i| a[i].abs_diff(b[i]) > 8));
    unlike.count()
}

// REQ-RND-158, criterion 5
#[test]
fn req_rnd_158_places_of_an_entity_that_moves_move_on_the_screen_as_an_entity_does() {
    let single = |renderer: &mut HeadlessRenderer| {
        let world = renderer.world_mut();
        world.spawn((at(0), Mesh::asset(MODEL)))
    };
    let Some(entity) = while_moving(single, moved) else {
        return;
    };
    let carrier = |renderer: &mut HeadlessRenderer| {
        let world = renderer.world_mut();
        world.spawn((at(0), Mesh::asset(MODEL), own_place()))
    };
    let places = while_moving(carrier, moved).expect("a GPU");
    assert_eq!(unlike(&places, &entity), 0);
}

// REQ-RND-158, criterion 5
#[test]
fn req_rnd_158_places_that_are_others_begin_without_motion() {
    // An entity that is another one in every frame has no place before.
    let single = |renderer: &mut HeadlessRenderer| {
        let world = renderer.world_mut();
        world.spawn((at(0), Mesh::asset(MODEL)))
    };
    let another = |renderer: &mut HeadlessRenderer, entity, frame| {
        let world = renderer.world_mut();
        world.despawn(entity);
        world.spawn((at(frame), Mesh::asset(MODEL)))
    };
    let Some(entity) = while_moving(single, another) else {
        return;
    };
    // The same entity with another list of places in every frame.
    let carrier = |renderer: &mut HeadlessRenderer| {
        let world = renderer.world_mut();
        world.spawn((at(0), Mesh::asset(MODEL), own_place()))
    };
    let other_places = |renderer: &mut HeadlessRenderer, entity, frame| {
        renderer.world_mut().insert(entity, own_place());
        moved(renderer, entity, frame)
    };
    let places = while_moving(carrier, other_places).expect("a GPU");
    assert_eq!(unlike(&places, &entity), 0);
    // The motion shows: a thing that keeps its place before leaves another picture.
    let kept = while_moving(single, moved).expect("a GPU");
    assert!(unlike(&kept, &entity) > 30, "the motion does not show");
}
