//! What a view draws of a tile, without a GPU.

use super::*;
use crate::pipeline_config::QualityTier;

fn tile(places: u32, thinned: [f32; 2]) -> PlacedTile {
    PlacedTile {
        entity: vibe_core::ecs::World::new().spawn(()),
        bounds: Bounds::default(),
        places,
        content: 0,
        objects: 0..1,
        radius: 0.5,
        thinned,
        sizes: [].into(),
        count: 0,
    }
}

// REQ-RND-158, criterion 3
#[test]
fn req_rnd_158_fewer_places_are_drawn_from_near_to_far() {
    let tile = tile(64, [10.0, 30.0]);
    let all = PlacesDrawn::default();
    let drawn = |distance| tile.places_at(distance, all);
    assert_eq!(
        [0.0, 10.0, 15.0, 20.0, 29.9, 30.0, 500.0].map(drawn),
        [64, 64, 48, 32, 1, 0, 0]
    );
    // Without distances all of them are drawn everywhere.
    let always = self::tile(64, [f32::INFINITY; 2]);
    assert_eq!(always.places_at(1e9, all), 64);
}

// REQ-RND-158, criterion 6
#[test]
fn req_rnd_158_a_level_of_hardware_moves_the_distances() {
    let tile = tile(64, [10.0, 30.0]);
    let drawn = |tier, distance| tile.places_at(distance, PlacesDrawn::of(tier));
    assert_eq!(drawn(QualityTier::Low, 5.0), 64);
    assert_eq!(drawn(QualityTier::Low, 10.0), 32);
    assert_eq!(drawn(QualityTier::Low, 15.0), 0);
    assert_eq!(drawn(QualityTier::Ultra, 30.0), 32);
    assert_eq!(tile.places_at(1.0, PlacesDrawn::NONE), 0);
}

// REQ-RND-158, criterion 4
#[test]
fn req_rnd_158_the_size_of_one_is_that_of_its_ball_at_the_distance() {
    let tile = tile(4, [f32::INFINITY; 2]);
    // A ball of 1 m at 10 m, with a picture as high as it is far.
    assert_eq!(tile.size_at(10.0, 2.0), 0.1);
    assert_eq!(tile.size_at(0.0, 2.0), f32::INFINITY);
}

// REQ-RND-158, criterion 7
#[test]
fn req_rnd_158_a_map_of_the_sun_has_what_a_camera_in_its_middle_draws() {
    let tile = tile(64, [10.0, 30.0]);
    let all = PlacesDrawn::default();
    let on_map = |away: f32, texel, settings| {
        let viewer = Viewer::SunMap {
            middle: Vec3::X * away,
            reach: 100.0,
            texel,
        };
        tile.drawn_by(viewer, settings, None).places
    };
    assert_eq!(on_map(8.0, 0.01, all), 64);
    assert_eq!(on_map(20.0, 0.01, all), 32);
    assert_eq!(on_map(60.0, 0.01, all), 0);
    // A thing of 1 m is not on a map whose texels are larger, and a level of hardware
    // without shadows of places has none.
    assert_eq!(on_map(8.0, 1.5, all), 0);
    assert_eq!(on_map(8.0, 0.01, PlacesDrawn::of(QualityTier::Low)), 0);
}

// REQ-RND-158, criteria 4 and 7
#[test]
fn req_rnd_158_a_lamp_and_a_probe_choose_from_their_place() {
    let tile = PlacedTile {
        bounds: Bounds {
            half_size: Vec3::ONE,
            ..Bounds::default()
        },
        sizes: [0.5, 0.25].into(),
        count: 2,
        ..tile(64, [10.0, 30.0])
    };
    let from = |distance: f32| {
        let viewer = Viewer::Place {
            eye: Vec3::X * (1.0 + distance),
            focal: 1.0,
        };
        tile.drawn_by(viewer, PlacesDrawn::default(), Some(1.0))
    };
    let drawn = |level, places| Drawn {
        level: Some(level),
        places,
    };
    // The ball of 1 m is as large as 0.5 of the picture at 1 m, and 0.25 at 2 m.
    assert_eq!(from(0.5), drawn(0, 64));
    assert_eq!(from(1.5), drawn(1, 64));
    assert_eq!(from(20.0), drawn(2, 32));
}
