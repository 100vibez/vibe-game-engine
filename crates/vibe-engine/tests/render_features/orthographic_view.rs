//! An orthographic camera draws the same picture from any distance behind what it shows:
//! shadows, highlights, reflections and the fog of sprites included (REQ-RND-058).

use image::RgbaImage;
use vibe_engine::math::Vec3;
use vibe_engine::renderer::fog::{FogMode, FogSettings};
use vibe_engine::renderer::{
    Camera, DebugVisualization, Material, PictureRect, QualityTier, Reflections, RenderConfig,
    Sprite, SunShadows, Tonemapping,
};
use vibe_engine::scene::SceneBuilderExt;

use crate::common::*;

/// The height of the view, in metres.
const VIEW: f32 = 16.0;

/// An orthographic camera `height` metres high, `back` metres away from the origin along `along`.
fn seen_from(along: Vec3, back: f32, height: f32) -> TestScene {
    let eye = along.normalize() * back;
    let mut scene = TestScene {
        doc: vibe_engine::scene::SceneDocument::new("orthographic view"),
        eye,
        target: Vec3::ZERO,
    };
    let camera = Camera::orthographic(height, 0.1, back + 100.0);
    let place = scene.doc.spawn("Camera").position_vec(eye);
    place.looking_at(Vec3::ZERO).camera(camera).build();
    scene
}

/// From above, along a line 50 degrees below the horizontal.
fn slanted() -> Vec3 {
    let down = 50_f32.to_radians();
    Vec3::new(0.0, down.sin(), down.cos())
}

/// A floor, a pillar 6 m high, a glossy ball and the sun, seen from `back` metres away along a line 50
/// degrees below the horizontal, by an orthographic camera.
fn scene(back: f32) -> TestScene {
    let mut scene = seen_from(slanted(), back, VIEW);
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

/// A mirror floor with a glowing red cube at the side of the view, where the camera's position
/// is far off the line of the view of a camera near it, and a low glowing slab, lower than a
/// ray started 0.4 % of 200 m off the floor.
fn mirror_scene(back: f32) -> TestScene {
    let mut scene = seen_from(slanted(), back, VIEW);
    let floor = scene.doc.spawn_plane().scale(60.0, 1.0, 60.0);
    floor.material(mirror(Vec3::ONE)).build();
    let red = glowing(Vec3::new(1.0, 0.05, 0.05), 1.0);
    scene.cube(Vec3::new(9.0, 1.0, -2.0), Vec3::splat(2.0), red);
    let green = glowing(Vec3::new(0.05, 1.0, 0.05), 1.0);
    scene.cube(Vec3::new(-6.0, 0.2, -2.0), Vec3::new(3.0, 0.4, 1.0), green);
    scene
}

/// REQ-RND-058, criterion 6: the reflections on the screen of an orthographic camera 200 m back
/// are those of one 10 m back. Each ray leaves along the reverse of the view, and starts as far
/// from its surface at every distance.
#[test]
fn req_rnd_058_the_reflections_on_the_screen_do_not_depend_on_the_distance() {
    let config = RenderConfig {
        reflections: Reflections::ScreenSpace(QualityTier::Medium.ssr_settings()),
        ..Default::default()
    };
    let shoot = |back: f32, config: &RenderConfig, name: &str| {
        Some(mirror_scene(back).shoot(name, config, 1)?.image)
    };
    let near = require_gpu!(shoot(10.0, &config, "req_rnd_058_ssr_near"));
    let far = require_gpu!(shoot(200.0, &config, "req_rnd_058_ssr_far"));
    let plain = require_gpu!(shoot(
        200.0,
        &RenderConfig::default(),
        "req_rnd_058_ssr_off"
    ));
    let pixels = (WIDTH * HEIGHT) as usize;
    let differ = differing(&near, &far);
    assert!(
        differ * 200 <= pixels,
        "{differ} of {pixels} pixels differ by more than 2 of 255"
    );
    let mirrored = differing(&far, &plain);
    assert!(
        mirrored * 200 > pixels,
        "the reflection covers {mirrored} pixels"
    );
}

/// A white square of 2 m, on the plane Z = 0, with its middle at `x`.
fn square(scene: &mut TestScene, x: f32) {
    let sprite = Sprite {
        rect: Some(PictureRect::new(0, 0, 2, 2)),
        pixels_per_unit: 1.0,
        ..Default::default()
    };
    let place = scene.doc.spawn("Square").position(x, 0.0, 0.0);
    place.component("Sprite", &sprite).build();
}

/// REQ-RND-058, criterion 7: the fog of a sprite seen by an orthographic camera is measured from
/// the camera's plane, so two sprites at the same depth have the same fog, also at the side of the
/// view, where the camera's position is much further away.
#[test]
fn req_rnd_058_sprites_at_one_depth_have_the_same_fog() {
    let mut scene = seen_from(Vec3::Z, 3.0, VIEW);
    square(&mut scene, 0.0);
    square(&mut scene, 10.0);
    let fog = FogSettings {
        enabled: true,
        mode: FogMode::Linear,
        color: [1.0, 0.0, 0.0],
        start: 0.0,
        end: 6.0,
        height_falloff: 0.0,
        ..Default::default()
    };
    scene
        .doc
        .spawn("Fog")
        .component("FogSettings", &fog)
        .build();
    let config = RenderConfig {
        tonemapping: Tonemapping::None,
        ..Default::default()
    };
    let shot = require_gpu!(scene.shoot("req_rnd_058_sprite_fog", &config, 1));
    // A metre is this many pixels, and the middle of the picture is the origin.
    let metre = HEIGHT as f32 / VIEW;
    let at = |x: f32| shot.color_at((WIDTH as f32 / 2.0 + x * metre) as u32, HEIGHT / 2);
    let (middle, side) = (at(0.0), at(10.0));
    assert!(
        middle.y < 0.9 && middle.x > middle.y + 0.1,
        "the fog is missing: {middle}"
    );
    let difference = (middle - side).abs().max_element();
    assert!(
        difference <= 2.0 / 255.0,
        "the middle is {middle}, the side {side}"
    );
}

/// REQ-RND-007, criterion 5: the view of the cascades shows, at every pixel, the map of the sun
/// that the picture reads there, for an orthographic camera at any distance: red in the middle of
/// the view, where the cascades are centred, and others at the corners, 35 m away from it.
#[test]
fn req_rnd_007_the_view_of_the_cascades_follows_an_orthographic_camera() {
    let shoot = |back: f32| {
        let mut scene = seen_from(slanted(), back, 40.0);
        let floor = scene.doc.spawn_plane().scale(200.0, 1.0, 200.0);
        floor.material(matte(0.5, 0.5, 0.5)).build();
        scene.sun(sun_light().with_shadows(true));
        let mut config = RenderConfig::default();
        cast_shadows(&mut config);
        config.debug.mode = Some(DebugVisualization::ShadowCascades);
        scene.shoot(&format!("req_rnd_007_cascades_{back}"), &config, 1)
    };
    let near = require_gpu!(shoot(40.0));
    let far = require_gpu!(shoot(400.0));
    let pixels = (WIDTH * HEIGHT) as usize;
    let differ = differing(&near.image, &far.image);
    assert!(
        differ * 200 <= pixels,
        "{differ} of {pixels} pixels differ by more than 2 of 255"
    );
    let middle = far.color_at(WIDTH / 2, HEIGHT / 2);
    let red = |color: Vec3| color.x > color.y + 0.2 && color.x > color.z + 0.2;
    assert!(red(middle), "the middle is {middle}");
    let corner = far.color_at(5, 5);
    assert!(!red(corner), "the corner is {corner}");
}
