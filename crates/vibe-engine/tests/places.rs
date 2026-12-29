//! A mesh that stands at many places, as a game draws it (REQ-RND-158).
//!
//! The scenes are drawn offscreen with meshes that are made here. Without a GPU adapter the
//! tests are skipped, unless `VIBE_REQUIRE_GPU` is set.

mod gpu_driver;

mod places_scene;

use places_scene::{
    all, config, difference, entities, frame, in_one_tile, look_from, model, picture, place, scene,
    square, triangles, COARSE, FINE, FOCAL, MODEL, RADIUS,
};
use vibe_engine::core::Transform;
use vibe_engine::math::Vec3;
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::{
    Camera, Material, Mesh, MeshLevelSettings, MeshLevels, Places, PlacesDrawn, QualityTier,
};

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

// REQ-RND-158, criterion 4
#[test]
fn req_rnd_158_a_tile_keeps_its_level_when_the_table_is_made_again() {
    let levels = MeshLevels::BySize(MeshLevelSettings {
        nearer: 1.0,
        change_seconds: 0.0,
    });
    let config = config(PlacesDrawn::default(), levels);
    let Some(mut renderer) = scene(model(&[FINE, COARSE], &[0.5]), &config) else {
        return;
    };
    place(&mut renderer, in_one_tile(square(16)));
    let drawn = |renderer: &mut HeadlessRenderer, size: f32| {
        look_from(renderer, RADIUS * FOCAL / size);
        frame(renderer).camera.triangles / 16
    };
    assert_eq!(drawn(&mut renderer, 0.45), triangles(COARSE));
    // Something else comes, behind the camera: the table of objects is made again.
    let behind = Transform::from_position(Vec3::Z * 500.0);
    let world = renderer.world_mut();
    world.spawn((behind, Mesh::cube(), Material::default()));
    // The finer level still comes back above 15 % more, and not before.
    assert_eq!(drawn(&mut renderer, 0.55), triangles(COARSE));
    assert_eq!(drawn(&mut renderer, 0.6), triangles(FINE));
}

// REQ-RND-158, criterion 3
#[test]
fn req_rnd_158_a_view_without_perspective_draws_every_place_that_there_is() {
    let Some(mut renderer) = scene(model(&[FINE], &[]), &all()) else {
        return;
    };
    place(&mut renderer, in_one_tile(square(64)).thinned(10.0, 30.0));
    let world = renderer.world_mut();
    let mut cameras = world.query::<&mut Camera>();
    for mut camera in cameras.iter_mut(world) {
        *camera = Camera::orthographic(8.0, 0.1, 500.0);
    }
    // Far beyond where a view with perspective draws the last of them: nothing is smaller
    // there on a picture without perspective.
    look_from(&mut renderer, 100.0);
    assert_eq!(frame(&mut renderer).camera.triangles, 64 * triangles(FINE));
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
