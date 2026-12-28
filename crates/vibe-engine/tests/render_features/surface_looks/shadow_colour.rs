//! REQ-RND-147: a colour for shadows.

use super::in_scenes::{pixel_of, pole_scene, with_shadows};
use super::*;
use crate::common::require_gpu;
use vibe_engine::renderer::{AmbientLight, PointLight, Surface};

const CAST: Vec3 = Vec3::new(0.6, 0.7, 1.2);
const SHADE: Vec3 = Vec3::new(0.5, 0.8, 1.3);
const IN_SHADOW: Vec3 = Vec3::new(-0.5, 0.0, -0.3);

/// The look of the tests with colours for its shadows.
fn tinted(shade: Vec3, cast: Vec3) -> SurfaceLook {
    SurfaceLook {
        shade,
        cast,
        ..look(&[(0.0, 0.02)])
    }
}

fn colour(light: &Rgba32FImage, (x, y): (u32, u32)) -> Vec3 {
    let p = light.get_pixel(x, y).0;
    Vec3::new(p[0], p[1], p[2])
}

/// The ground round the pole without and with the colour of cast shadows.
fn pole_pictures(config: &RenderConfig) -> Option<(TestScene, Rgba32FImage, Rgba32FImage)> {
    let scene = pole_scene(Some(tinted(Vec3::ONE, CAST)));
    let white = light(&pole_scene(Some(tinted(Vec3::ONE, Vec3::ONE))), config)?;
    let with = light(&scene, config)?;
    Some((scene, white, with))
}

/// Criteria 1 and 4: a cast shadow has its light times the colour, and the colour ends where
/// the shadow ends.
fn the_colour_fills_the_shadow_and_no_more(config: &RenderConfig) {
    let (scene, white, with) = require_gpu!(pole_pictures(config));
    let place = pixel_of(&scene, IN_SHADOW);
    let (before, after) = (colour(&white, place), colour(&with, place));
    let ratio = after / before;
    eprintln!("in the shadow {before} becomes {after}");
    assert!((ratio - CAST).abs().max_element() <= 0.02 * CAST.max_element());

    let sunlit = value(&white, pixel_of(&scene, IN_SHADOW - Vec3::X * 0.5));
    let shadow = value(&white, place);
    let pixels = (0..SIZE.1).flat_map(|y| (0..SIZE.0).map(move |x| (x, y)));
    for pixel in pixels {
        let (a, b) = (colour(&white, pixel), colour(&with, pixel));
        let changed = (a - b).abs().max_element() > sunlit / 255.0;
        let brightness = value(&white, pixel);
        // The pole has no look, and the ground in the sun keeps its light.
        assert!(
            !changed || brightness < 0.99 * sunlit,
            "{a} became {b} in the sun"
        );
        assert!(
            changed || brightness > 1.01 * shadow,
            "{a} in the shadow kept its colour"
        );
    }
}

#[test]
fn req_rnd_147_a_cast_shadow_takes_its_colour_and_ends_where_the_shadow_ends() {
    the_colour_fills_the_shadow_and_no_more(&with_shadows());
}

/// Criterion 6: the same on the lowest level, where each surface is lit as it is drawn and
/// the shadow holds the base colour times the ambient colour times the colour of the shadow.
#[test]
fn req_rnd_147_the_colour_is_the_same_when_surfaces_are_lit_as_they_are_drawn() {
    let config = RenderConfig {
        surface: Surface::Forward,
        ..with_shadows()
    };
    the_colour_fills_the_shadow_and_no_more(&config);
}

/// Criterion 2: the side of a ball turned away from the sun takes `shade`, also where it lies
/// in a cast shadow, which the ball casts on itself.
#[test]
fn req_rnd_147_the_side_turned_away_takes_its_own_colour() {
    let scene_with = |shade, cast| {
        let mut scene = TestScene::new(EYE, Vec3::ZERO);
        scene.sun(sun_light().with_shadows(true));
        add_ball(&mut scene, Vec3::ZERO, banded(matte(0.5, 0.5, 0.5)));
        add_looks(&mut scene, vec![tinted(shade, cast)]);
        scene
    };
    let scene = scene_with(SHADE, CAST);
    let white = require_gpu!(light(&scene_with(Vec3::ONE, Vec3::ONE), &with_shadows()));
    let with = light(&scene, &with_shadows()).expect("there is a GPU");
    let rays = Rays::of(&scene);
    let mut ball = cosines(&rays, Vec3::ZERO, towards_sun());
    ball.retain(|(pixel, _)| rays.facing(*pixel, Vec3::ZERO) > 0.3);
    let lit = value(&white, pixel_of(&scene, towards_sun() * RADIUS));
    for &(pixel, cosine) in &ball {
        let (a, b) = (colour(&white, pixel), colour(&with, pixel));
        if cosine < -0.1 {
            let wrong = (b / a - SHADE).abs().max_element();
            assert!(
                wrong <= 0.02 * SHADE.max_element(),
                "{a} became {b} on the dark side"
            );
        }
        if cosine > 0.3 {
            assert!(
                (a - b).abs().max_element() <= lit / 255.0,
                "{a} became {b} in the sun"
            );
        }
    }
}

/// A banded ball on banded ground at night: a lamp of this strength, and no other light.
fn night(lamp: f32, shade: Vec3, cast: Vec3) -> Option<Rgba32FImage> {
    let mut scene = TestScene::new(Vec3::new(0.0, 1.5, 3.5), Vec3::new(0.0, 0.5, 0.0));
    let grey = banded(matte(0.6, 0.6, 0.6));
    let plane = scene.doc.spawn_plane().scale(60.0, 1.0, 60.0);
    plane.material(grey.clone()).build();
    add_ball(&mut scene, Vec3::new(0.0, 0.5, 0.0), grey);
    let light = PointLight::new(Vec3::ONE, 12.0).with_intensity(lamp);
    let entity = scene.doc.spawn("Lamp").position(1.0, 3.0, 1.5);
    entity.component("PointLight", &light).build();
    add_looks(&mut scene, vec![tinted(shade, cast)]);
    let mut config = RenderConfig::default();
    config.debug.uniform_sky = Some(0.0);
    let mut renderer = renderer(&scene, &config)?;
    let no_light = AmbientLight::new(Vec3::ONE, 0.0);
    renderer.world_mut().insert_resource(no_light);
    Some(renderer.render_hdr(2).expect("a frame should render"))
}

fn mean(light: &Rgba32FImage) -> f32 {
    let sum: f32 = light.pixels().map(|p| p.0[0] + p.0[1] + p.0[2]).sum();
    sum / (3.0 * light.width() as f32 * light.height() as f32)
}

/// Criterion 3: the colours add no light. Without sun and without ambient light a scene is
/// as bright with them as without, and black when its lamp gives no light.
#[test]
fn req_rnd_147_the_colours_add_no_light() {
    let before = mean(&require_gpu!(night(20.0, Vec3::ONE, Vec3::ONE)));
    let after = mean(&night(20.0, SHADE, CAST).expect("there is a GPU"));
    eprintln!("mean {before} without the colours, {after} with them");
    let largest = SHADE.max_element().max(CAST.max_element());
    assert!(before > 0.0 && after <= before * largest);

    let dark = night(0.0, SHADE, CAST).expect("there is a GPU");
    assert_eq!(mean(&dark), 0.0, "an unlit scene is black");
}
