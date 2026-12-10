//! The frame is drawn from an active camera (REQ-RND-033).

use crate::common::*;
use vibe_engine::core::Transform;
use vibe_engine::math::Vec3;
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::{Camera, RenderPipelineConfig};
use vibe_engine::scene::SceneBuilderExt;

const RED: Vec3 = Vec3::new(1.0, 0.0, 0.0);
const GREEN: Vec3 = Vec3::new(0.0, 1.0, 0.0);
const BLUE: Vec3 = Vec3::new(0.0, 0.0, 1.0);
/// Where the red sphere is; the green one is on the other side.
const LEFT: Vec3 = Vec3::new(-20.0, 0.0, 0.0);
const RIGHT: Vec3 = Vec3::new(20.0, 0.0, 0.0);

#[derive(Debug, PartialEq)]
enum Seen {
    Red,
    Green,
    Blue,
    Other,
}

fn seen(color: Vec3) -> Seen {
    let dominant = |a: f32, b: f32, c: f32| a > 0.4 && a > b * 2.0 && a > c * 2.0;
    if dominant(color.x, color.y, color.z) {
        Seen::Red
    } else if dominant(color.y, color.x, color.z) {
        Seen::Green
    } else if dominant(color.z, color.x, color.y) {
        Seen::Blue
    } else {
        Seen::Other
    }
}

/// A camera at `x` that looks at the sphere at `x`, or an entity at the same place
/// without a camera.
fn spawn_camera(scene: &mut TestScene, name: &str, target: Vec3, camera: Option<Camera>) {
    let builder = scene
        .doc
        .spawn(name)
        .position_vec(target + Vec3::new(0.0, 0.0, 8.0))
        .looking_at(target);
    let builder = match camera {
        Some(camera) => builder.component("Camera", &camera),
        None => builder,
    };
    builder.build();
}

fn camera(is_active: bool) -> Camera {
    Camera {
        is_active,
        ..Camera::perspective(60.0, 16.0 / 9.0, 0.1, 1000.0)
    }
}

/// A red sphere on the left, a green one on the right and a blue one at the origin,
/// where the renderer looks when no camera is active. `cameras` are spawned in order,
/// each with the place it looks at.
fn scene(cameras: &[(&str, Vec3, Option<Camera>)]) -> TestScene {
    // `TestScene::new` adds a camera; this test chooses its own.
    let mut scene = TestScene {
        doc: vibe_engine::scene::SceneDocument::new("active camera"),
        eye: Vec3::ZERO,
        target: Vec3::NEG_Z,
    };
    scene.sphere(LEFT, 2.0, glowing(RED, 1.0));
    scene.sphere(RIGHT, 2.0, glowing(GREEN, 1.0));
    scene.sphere(Vec3::ZERO, 2.0, glowing(BLUE, 1.0));
    for (name, target, camera) in cameras {
        spawn_camera(&mut scene, name, *target, camera.clone());
    }
    scene
}

fn centre(scene: &TestScene, renderer: &mut HeadlessRenderer, name: &str) -> Seen {
    let shot = scene.shoot_with(renderer, name, 1);
    seen(shot.color_at(WIDTH / 2, HEIGHT / 2))
}

/// Sets `is_active` of the camera that looks at `target`, and clears it of the others.
fn activate(renderer: &mut HeadlessRenderer, target: Vec3) {
    let world = renderer.world_mut();
    let mut cameras = world.query::<(&Transform, &mut Camera)>();
    for (transform, mut camera) in cameras.iter_mut(world) {
        camera.is_active = (transform.position.x - target.x).abs() < 0.1;
    }
}

// REQ-RND-033, criterion 1
#[test]
fn req_rnd_033_the_frame_is_drawn_from_the_active_camera_in_either_order() {
    let config = RenderPipelineConfig::default();
    let orders = [
        [
            ("Off", LEFT, Some(camera(false))),
            ("On", RIGHT, Some(camera(true))),
        ],
        [
            ("On", RIGHT, Some(camera(true))),
            ("Off", LEFT, Some(camera(false))),
        ],
    ];
    for (index, order) in orders.iter().enumerate() {
        let scene = scene(order);
        let mut renderer = require_gpu!(scene.renderer(&config));
        let name = format!("req_rnd_033_order_{index}");
        assert_eq!(centre(&scene, &mut renderer, &name), Seen::Green, "{name}");
    }
}

// REQ-RND-033, criterion 2
#[test]
fn req_rnd_033_switching_is_active_switches_the_camera() {
    let scene = scene(&[
        ("Left", LEFT, Some(camera(true))),
        ("Right", RIGHT, Some(camera(false))),
    ]);
    let mut renderer = require_gpu!(scene.renderer(&RenderPipelineConfig::default()));
    assert_eq!(centre(&scene, &mut renderer, "req_rnd_033_left"), Seen::Red);

    activate(&mut renderer, RIGHT);
    assert_eq!(
        centre(&scene, &mut renderer, "req_rnd_033_right"),
        Seen::Green
    );

    activate(&mut renderer, LEFT);
    assert_eq!(
        centre(&scene, &mut renderer, "req_rnd_033_left_again"),
        Seen::Red
    );
}

// REQ-RND-033, criterion 3
#[test]
fn req_rnd_033_no_active_camera_draws_as_no_camera() {
    let config = RenderPipelineConfig::default();
    let inactive = scene(&[
        ("Left", LEFT, Some(camera(false))),
        ("Right", RIGHT, Some(camera(false))),
    ]);
    let without = scene(&[("Left", LEFT, None), ("Right", RIGHT, None)]);

    let inactive_shot = require_gpu!(inactive.shoot("req_rnd_033_inactive", &config, 1));
    let without_shot = require_gpu!(without.shoot("req_rnd_033_no_camera", &config, 1));

    let centre = inactive_shot.color_at(WIDTH / 2, HEIGHT / 2);
    assert_eq!(seen(centre), Seen::Blue, "not the default view: {centre}");
    let difference = inactive_shot.difference(&without_shot);
    assert!(
        difference < 0.002,
        "the frames differ by {difference} per channel"
    );
}

// REQ-RND-033, criterion 4
#[test]
fn req_rnd_033_several_active_cameras_give_a_stable_frame() {
    let scene = scene(&[
        ("Left", LEFT, Some(camera(true))),
        ("Right", RIGHT, Some(camera(true))),
    ]);
    let mut renderer = require_gpu!(scene.renderer(&RenderPipelineConfig::default()));

    let first = centre(&scene, &mut renderer, "req_rnd_033_several");
    assert!(
        first == Seen::Red || first == Seen::Green,
        "drawn from neither camera: {first:?}"
    );
    for frame in 1..4 {
        let name = format!("req_rnd_033_several_{frame}");
        assert_eq!(centre(&scene, &mut renderer, &name), first, "{name}");
    }
}
