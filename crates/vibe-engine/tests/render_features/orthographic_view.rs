//! An orthographic camera draws the same picture from any distance behind what it shows:
//! shadows and highlights included (REQ-RND-058).

use image::RgbaImage;
use vibe_engine::math::Vec3;
use vibe_engine::renderer::{Camera, Material, RenderConfig, SunShadows};
use vibe_engine::scene::SceneBuilderExt;

use crate::common::*;

/// The height of the view, in metres.
const VIEW: f32 = 16.0;

/// A floor, a pillar 6 m high, a glossy ball and the sun, seen from `back` metres away along a line 50
/// degrees below the horizontal, by an orthographic camera.
fn scene(back: f32) -> TestScene {
    let down = 50_f32.to_radians();
    let eye = Vec3::new(0.0, down.sin(), down.cos()) * back;
    let mut scene = TestScene {
        doc: vibe_engine::scene::SceneDocument::new("orthographic view"),
        eye,
        target: Vec3::ZERO,
    };
    let camera = Camera::orthographic(VIEW, 0.1, back + 100.0);
    let place = scene.doc.spawn("Camera").position_vec(eye);
    place.looking_at(Vec3::ZERO).camera(camera).build();
    let floor = scene.doc.spawn_plane().scale(60.0, 1.0, 60.0);
    floor.material(matte(0.5, 0.5, 0.5)).build();
    scene.cube(
        Vec3::new(-2.0, 3.0, -1.0),
        Vec3::new(2.0, 6.0, 2.0),
        matte(0.7, 0.6, 0.5),
    );
    let shiny = Material {
        roughness: 0.15,
        ..matte(0.2, 0.3, 0.6)
    };
    scene.sphere(Vec3::new(2.5, 1.0, 1.0), 2.0, shiny);
    scene.sun(sun_light().with_shadows(true));
    scene
}

/// The picture of `scene` with the shadows of the sun, or without.
fn picture(scene: &TestScene, name: &str, shadows: bool) -> Option<RgbaImage> {
    let mut config = RenderConfig::default();
    if shadows {
        cast_shadows(&mut config);
    } else {
        config.sun_shadows = SunShadows::None;
    }
    Some(scene.shoot(name, &config, 2)?.image)
}

/// The pixels of two pictures that differ by more than 2 of 255 in a channel.
fn differing(a: &RgbaImage, b: &RgbaImage) -> usize {
    let far =
        |(p, q): (&image::Rgba<u8>, &image::Rgba<u8>)| (0..3).any(|c| p.0[c].abs_diff(q.0[c]) > 2);
    a.pixels().zip(b.pixels()).filter(|pair| far(*pair)).count()
}

/// REQ-RND-058, criteria 1 to 3: the picture of an orthographic camera 200 m back is that of
/// one 10 m back: with the shadows of the sun, which the camera 200 m back would otherwise
/// leave out, since it stands further away than they reach, and with the highlight of the ball
/// where a viewer along the view sees it.
#[test]
fn req_rnd_058_an_orthographic_camera_far_back_draws_the_picture_of_one_near() {
    let near = require_gpu!(picture(&scene(10.0), "req_rnd_058_near", true));
    let far = require_gpu!(picture(&scene(200.0), "req_rnd_058_far", true));
    let unshadowed = require_gpu!(picture(&scene(200.0), "req_rnd_058_unshadowed", false));
    let pixels = (WIDTH * HEIGHT) as usize;
    let differ = differing(&near, &far);
    assert!(
        differ * 200 <= pixels,
        "{differ} of {pixels} pixels differ by more than 2 of 255"
    );
    let shadow = differing(&far, &unshadowed);
    assert!(shadow * 100 > pixels, "the shadows cover {shadow} pixels");
}
