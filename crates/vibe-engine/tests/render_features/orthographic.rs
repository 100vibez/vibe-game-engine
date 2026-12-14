//! The view of an orthographic camera has a height, and its width follows the picture
//! (REQ-RND-039).

use image::RgbaImage;
use vibe_engine::math::Vec3;
use vibe_engine::renderer::{Camera, Projection, RenderConfig};
use vibe_engine::scene::{SceneBuilderExt, SceneDocument};

use crate::common::*;

const RED: Vec3 = Vec3::new(1.0, 0.0, 0.0);
const GREEN: Vec3 = Vec3::new(0.0, 1.0, 0.0);
/// Pictures that are wide, tall, square, and much wider than a window is.
const SHAPES: [(u32, u32); 4] = [(480, 270), (200, 400), (300, 300), (800, 200)];

/// A red cube with sides of 2 in the middle and a small green one at x = 3, seen from the
/// front by an orthographic camera whose view is `height` world units high.
fn scene(height: f32) -> TestScene {
    let eye = Vec3::new(0.0, 0.0, 10.0);
    let mut scene = TestScene {
        doc: SceneDocument::new("orthographic"),
        eye,
        target: Vec3::ZERO,
    };
    let camera = scene.doc.spawn("Camera").position_vec(eye);
    camera.camera_orthographic(height).build();
    scene.cube(Vec3::ZERO, Vec3::splat(2.0), glowing(RED, 1.0));
    let side = Vec3::new(3.0, 0.0, 0.0);
    scene.cube(side, Vec3::splat(0.5), glowing(GREEN, 1.0));
    scene
}

/// The width and the height in pixels of what is red (channel 0) or green (channel 1).
fn extent(picture: &RgbaImage, channel: usize) -> (u32, u32) {
    let of_the_colour = picture.enumerate_pixels().filter(|(_, _, pixel)| {
        let other = pixel.0[1 - channel].max(pixel.0[2]);
        pixel.0[channel] > 100 && pixel.0[channel] / 2 > other
    });
    let places: Vec<(u32, u32)> = of_the_colour.map(|(x, y, _)| (x, y)).collect();
    let span = |of: fn(&(u32, u32)) -> u32| {
        let (low, high) = (places.iter().map(of).min(), places.iter().map(of).max());
        high.zip(low).map_or(0, |(high, low)| high - low + 1)
    };
    (span(|place| place.0), span(|place| place.1))
}

// REQ-RND-039, criteria 1 to 3
#[test]
fn req_rnd_039_a_square_object_is_square_in_pictures_of_every_shape() {
    let scene = scene(4.0);
    let mut renderer = require_gpu!(scene.renderer(&RenderConfig::default()));
    for (width, height) in SHAPES {
        renderer.resize(width, height);
        let name = format!("req_rnd_039_{width}x{height}");
        let picture = scene.shoot_with(&mut renderer, &name, 1).image;
        assert_eq!(picture.dimensions(), (width, height));

        // The view is 4 units high, so the cube is half as high as the picture.
        let (wide, high) = extent(&picture, 0);
        let expected = height / 2;
        assert!(high.abs_diff(expected) <= 1, "{name}: {high} pixels high");
        assert!(wide.abs_diff(expected) <= 1, "{name}: {wide} pixels wide");

        // The green cube begins at 2.75, which only a picture wider than that shows.
        let shown = extent(&picture, 1).0 > 0;
        let half_width = 2.0 * width as f32 / height as f32;
        assert_eq!(shown, half_width > 2.75, "{name}");
    }
}

// REQ-RND-039, criterion 4
#[test]
fn req_rnd_039_a_height_that_cannot_be_used_gives_the_picture_of_the_fallback() {
    let expected = scene(Projection::FALLBACK_HEIGHT);
    let mut renderer = require_gpu!(expected.renderer(&RenderConfig::default()));
    let expected = expected.shoot_with(&mut renderer, "req_rnd_039_fallback", 1);
    assert!(extent(&expected.image, 0).1 > 0, "the cube is not drawn");

    for (index, height) in [0.0, -4.0, f32::NAN, f32::INFINITY].into_iter().enumerate() {
        // A game sets such a height while it runs; a scene file has no text for two of them.
        let world = renderer.world_mut();
        let mut cameras = world.query::<&mut Camera>();
        for mut camera in cameras.iter_mut(world) {
            *camera = Camera::orthographic(height, 0.1, 1000.0);
        }
        let name = format!("req_rnd_039_unusable_{index}");
        let shot = scene(4.0).shoot_with(&mut renderer, &name, 1);
        // Not `assert_eq`, which would print every byte of the pictures.
        assert!(shot.image == expected.image, "a height of {height}");
    }
}
