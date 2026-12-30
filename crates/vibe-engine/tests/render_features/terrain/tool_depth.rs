//! The ground in the depth that tools read (REQ-RND-161, criterion 9; REQ-RND-037): it has
//! the ground, and not the ground under the paved part of a road.

use vibe_engine::math::Vec3;
use vibe_engine::renderer::RenderConfig;
use vibe_engine::scene::SceneBuilderExt;

use super::folder::Ground;
use super::{ground, level, scene, GREY_LINEAR};
use crate::common::{matte, require_gpu, TestScene, WIDTH};

/// The depth that tools read at places of the plane z = 64 m at the height of the ground,
/// by their x, after two frames of a scene.
fn depths(scene: &TestScene, name: &str, places: [f32; 5]) -> Option<[f32; 5]> {
    let mut renderer = scene.renderer(&RenderConfig::default())?;
    let shot = scene.shoot_with(&mut renderer, name, 2);
    let depth = renderer.depth().expect("the depth of the last picture");
    Some(places.map(|x| {
        let (column, row) = shot.pixel(Vec3::new(x, 5.0, 64.0));
        depth[(row * WIDTH + column) as usize]
    }))
}

// REQ-RND-161, criterion 9
#[test]
fn req_rnd_161_the_depth_that_tools_read_has_the_ground_but_not_on_a_road() {
    // A road of 6 m along z with its middle at x = 20 m, in level ground at 5 m.
    let with_road = Ground {
        road: Some((20.0, 3.0)),
        ..ground(level)
    };
    let folder = with_road.write("road-depth");
    let (eye, target) = (Vec3::new(20.0, 13.0, 58.0), Vec3::new(20.5, 5.0, 64.0));
    // Beside the road on both sides, 200 mm from where the ground ends (100 mm inside the
    // paved part), and on the road: 200 mm from there and in its middle.
    let places = [16.9, 23.1, 17.3, 22.7, 20.0];
    let on_terrain = scene(eye, target, &folder);
    // The same view of a plane at the height of the ground, and of nothing but the plane
    // far under it that every scene of these tests has.
    let mut on_plane = scene(eye, target, "no-such-folder");
    let grey = matte(GREY_LINEAR, GREY_LINEAR, GREY_LINEAR);
    let plane = on_plane.doc.spawn_plane().position(64.0, 5.0, 64.0);
    plane.scale(128.0, 1.0, 128.0).material(grey).build();
    let without = scene(eye, target, "no-such-folder");
    let terrain = require_gpu!(depths(&on_terrain, "terrain_road_depth", places));
    let plane = require_gpu!(depths(&on_plane, "terrain_road_depth_plane", places));
    let under = require_gpu!(depths(&without, "terrain_road_depth_none", places));
    let same = |one: f32, other: f32| (one - other).abs() < 1e-5;
    for (place, x) in places.into_iter().enumerate() {
        // The two depths that a place can have are apart, so the test tells them.
        assert!(
            (plane[place] - under[place]).abs() > 1e-3,
            "at x = {x} m a plane at the ground has {}, the plane under it {}",
            plane[place],
            under[place]
        );
        let (expected, what) = if place < 2 {
            (plane[place], "the ground")
        } else {
            (under[place], "no ground on the road")
        };
        assert!(
            same(terrain[place], expected),
            "at x = {x} m: {what}: the depth is {}, not {expected}",
            terrain[place]
        );
    }
}
