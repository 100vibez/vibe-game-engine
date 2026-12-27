//! The light in the air beside the outline of a door (REQ-RND-109, criterion 10).

use crate::common::*;
use crate::light_around_air::in_fog_under;
use crate::rest::settle;
use vibe_engine::math::{Quat, Vec3};
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::{LitAir, Skybox};
use vibe_engine::scene::SceneBuilderExt;

/// A column of the volume is 8 of these pixels wide.
const SIZE: (u32, u32) = (1280, 720);

/// A picture of a sky that is everywhere as bright.
fn even_sky() -> Skybox {
    let picture = image::Rgb32FImage::from_pixel(64, 32, image::Rgb([1.0; 3]));
    let path = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("sky_behind_a_door.hdr");
    picture.save(&path).expect("save the sky");
    // A brightness of 1.
    Skybox::from_picture(&*path.to_string_lossy()).with_illuminance(std::f32::consts::PI)
}

/// A dark room of 8 x 4 x 30 m with walls of 0.2 m and a door of 2 x 2.2 m in one end, 5 m
/// before the camera. Behind the door is open ground below an even sky.
fn room_with_a_door(eye: Vec3) -> TestScene {
    let mut scene = TestScene::new(eye, eye - Vec3::Z);
    scene.exposed(0.0);
    scene.sun(sun_light().with_intensity(0.0));
    let sky = even_sky();
    scene.doc.spawn("Sky").component("Skybox", &sky).build();
    for (place, size) in [
        // Not so wide that the probes need a grid that follows the camera.
        (Vec3::new(0.0, -0.9, 0.0), Vec3::new(40.0, 1.0, 40.0)),
        (Vec3::new(0.0, -0.1, 0.0), Vec3::new(8.4, 0.2, 30.4)),
        (Vec3::new(0.0, 4.1, 0.0), Vec3::new(8.4, 0.2, 30.4)),
        (Vec3::new(-4.1, 2.0, 0.0), Vec3::new(0.2, 4.0, 30.4)),
        (Vec3::new(4.1, 2.0, 0.0), Vec3::new(0.2, 4.0, 30.4)),
        (Vec3::new(0.0, 2.0, 15.1), Vec3::new(8.0, 4.0, 0.2)),
        (Vec3::new(-2.5, 2.0, -15.1), Vec3::new(3.0, 4.0, 0.2)),
        (Vec3::new(2.5, 2.0, -15.1), Vec3::new(3.0, 4.0, 0.2)),
        (Vec3::new(0.0, 3.1, -15.1), Vec3::new(2.0, 1.8, 0.2)),
    ] {
        scene.cube(place, size, matte(0.5, 0.5, 0.5));
    }
    scene
}

/// Rows of the picture through the open air behind the door, as a screen shows them that has
/// the fog there at middle grey, from 0 to 255.
fn rows_through_the_door(renderer: &mut HeadlessRenderer) -> Vec<Vec<f32>> {
    let light = renderer.render_hdr(1).expect("a frame should render");
    let far = light.get_pixel(SIZE.0 / 2, 300).0[0];
    assert!(far > 0.3, "the open fog behind the door is seen: {far}");
    let grey = 0.18 / far;
    let shown = |light: f32| 255.0 * (light * grey).max(0.0).powf(1.0 / 2.2);
    let row = |y: u32| -> Vec<f32> {
        (0..SIZE.0)
            .map(|x| shown(light.get_pixel(x, y).0[0]))
            .collect()
    };
    (300..=460).step_by(20).map(row).collect()
}

/// The largest change of a pixel that a step aside does not explain: a pixel counts only as far
/// as it leaves the range of itself and the two pixels on each side of it in the frame before.
fn change_beyond_a_step(before: &[f32], now: &[f32]) -> f32 {
    let beyond = |(x, light): (usize, &f32)| {
        let near = &before[x.saturating_sub(2)..(x + 3).min(before.len())];
        let low = near.iter().copied().fold(f32::MAX, f32::min);
        let bright = near.iter().copied().fold(f32::MIN, f32::max);
        (light - light.clamp(low, bright)).abs()
    };
    now.iter().enumerate().map(beyond).fold(0.0, f32::max)
}

/// The outline of the door goes over 1.25 pixels in a frame, and so over the border between two
/// columns of the volume every six or seven frames. The dark air of the room then came at once
/// into the bright air beside the outline.
#[test]
fn req_rnd_109_the_air_beside_a_door_does_not_step() {
    let eye = |step: u32| Vec3::new(0.01 * step as f32, 1.6, -10.0);
    let scene = room_with_a_door(eye(0));
    let mut renderer = require_gpu!(in_fog_under(None, &scene, (LitAir::Volume, 0.04), SIZE));
    settle(&mut renderer, SIZE);
    let mut before: Option<Vec<Vec<f32>>> = None;
    let mut change = 0.0_f32;
    for step in 0..20 {
        renderer.move_camera(eye(step), Quat::IDENTITY);
        let now = rows_through_the_door(&mut renderer);
        if let Some(before) = &before {
            let rows = before.iter().zip(&now);
            change = rows.fold(change, |most, (old, row)| {
                most.max(change_beyond_a_step(old, row))
            });
        }
        before = Some(now);
    }
    println!("beside the door: {change} of 255 in a frame");
    assert!(change < 2.0, "{change}");
}
