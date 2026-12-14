//! A point of the world is found where the picture shows it (REQ-RND-042).

use image::RgbaImage;
use vibe_engine::advanced::math::camera::rh::view::look_at_mat4;
use vibe_engine::math::{Vec2, Vec3};
use vibe_engine::renderer::{Camera, CameraView, RenderConfig};
use vibe_engine::scene::{SceneBuilderExt, SceneDocument};

use crate::common::*;

const RED: Vec3 = Vec3::new(1.0, 0.0, 0.0);
const GREEN: Vec3 = Vec3::new(0.0, 1.0, 0.0);
/// Where the small spheres are: a red one near the camera and a green one far away.
const NEAR: Vec3 = Vec3::new(-1.5, 1.0, 2.0);
const FAR: Vec3 = Vec3::new(0.5, -0.5, -8.0);

/// The middle of what is red (channel 0) or green (channel 1).
fn middle(picture: &RgbaImage, channel: usize) -> Vec2 {
    let of_the_colour = picture.enumerate_pixels().filter(|(_, _, pixel)| {
        let other = pixel.0[1 - channel].max(pixel.0[2]);
        pixel.0[channel] > 100 && pixel.0[channel] / 2 > other
    });
    let (sum, count) = of_the_colour.fold((Vec2::ZERO, 0.0), |(sum, count), (x, y, _)| {
        (sum + Vec2::new(x as f32 + 0.5, y as f32 + 0.5), count + 1.0)
    });
    assert!(count > 10.0, "the sphere of channel {channel} is not drawn");
    sum / count
}

// REQ-RND-042, criterion 2
#[test]
fn req_rnd_042_a_point_of_the_world_is_where_the_picture_shows_it() {
    let (eye, target) = (Vec3::new(3.0, 4.0, 12.0), Vec3::new(0.5, 0.0, 0.0));
    let cameras = [
        ("deep", Camera::perspective(50.0, 1.0, 0.1, 100.0)),
        ("flat", Camera::orthographic(9.0, 0.1, 100.0)),
    ];
    for (name, camera) in cameras {
        let mut scene = TestScene {
            doc: SceneDocument::new("camera view"),
            eye,
            target,
        };
        let entity = scene.doc.spawn("Camera").position_vec(eye);
        entity.looking_at(target).camera(camera.clone()).build();
        scene.sphere(NEAR, 0.4, glowing(RED, 1.0));
        scene.sphere(FAR, 0.4, glowing(GREEN, 1.0));
        let mut renderer = require_gpu!(scene.renderer(&RenderConfig::default()));

        for (width, height) in [(640, 360), (300, 500)] {
            renderer.resize(width, height);
            let picture = format!("req_rnd_042_{name}_{width}x{height}");
            let shot = scene.shoot_with(&mut renderer, &picture, 1);
            let place = look_at_mat4(eye, target, Vec3::Y).inverse();
            let size = Vec2::new(width as f32, height as f32);
            let view = CameraView::new(&camera, place, size);
            for (channel, at) in [NEAR, FAR].into_iter().enumerate() {
                let (drawn, found) = (middle(&shot.image, channel), view.point_of(at));
                assert!(
                    found.is_some_and(|found| found.distance(drawn) < 1.5),
                    "{picture}: {at} is drawn at {drawn} and found at {found:?}"
                );
            }
        }
    }
}
