//! REQ-RND-144, criteria 1 to 4: the bands of a ball.

use super::*;
use crate::common::{mirror, require_gpu};
use vibe_engine::renderer::{DirectionalLight, Surface};

const TWO_EDGES: [(f32, f32); 2] = [(0.0, 0.02), (0.5, 0.02)];

/// What share of a ball has one of the values of its bands: of the pixels outside the blends
/// of the two borders, and of all. And the place of the middle value between the other two.
fn flatness(eye: Vec3, config: &RenderConfig) -> Option<[f32; 3]> {
    let scene = ball_scene(eye, &TWO_EDGES);
    let light = light(&scene, config)?;
    let rays = Rays::of(&scene);
    let ball = cosines(&rays, Vec3::ZERO, towards_sun());
    let values = band_values(&light, &ball, &[0.0, 0.5]);
    // Flat pixels and all pixels: outside the blends, and of the whole ball.
    let mut counts = [[0.0_f32; 2]; 2];
    for &(pixel, cosine) in &ball {
        let margin = 0.01 + change(&rays, pixel, cosine, towards_sun());
        let outside = [0.0_f32, 0.5].iter().all(|at| (cosine - at).abs() > margin);
        let brightness = value(&light, pixel);
        let flat = values.iter().any(|value| close(brightness, *value));
        for count in counts.iter_mut().take(1 + usize::from(outside)) {
            count[0] += f32::from(u8::from(flat));
            count[1] += 1.0;
        }
    }
    let middle = (values[1] - values[0]) / (values[2] - values[0]);
    let [all, outside] = counts.map(|[flat, pixels]| flat / pixels);
    eprintln!("flat: {outside} outside the blends, {all} of the ball; middle at {middle}");
    Some([outside, all, middle])
}

/// Criterion 1: outside the blends of its two borders, nearly all of a ball has one of three
/// values, which stand as the levels. The rest is its outline, where the mirrored sky is
/// brighter as without a look.
#[test]
fn req_rnd_144_a_ball_shows_three_values_that_stand_as_the_levels() {
    let [share, _, middle] = require_gpu!(flatness(EYE, &RenderConfig::default()));
    assert!(share >= 0.97, "{share} of the ball has one of three values");
    assert!(
        (middle - 0.5).abs() <= 0.02,
        "the middle band stands at {middle}"
    );
}

/// The same when each surface is lit as it is drawn, which is the lowest level.
#[test]
fn req_rnd_144_the_bands_are_the_same_when_surfaces_are_lit_as_they_are_drawn() {
    let config = RenderConfig {
        surface: Surface::Forward,
        ..Default::default()
    };
    let [share, _, middle] = require_gpu!(flatness(EYE, &config));
    assert!(share >= 0.97, "{share} of the ball has one of three values");
    assert!(
        (middle - 0.5).abs() <= 0.02,
        "the middle band stands at {middle}"
    );
}

/// How much the cosine changes from a pixel of a ball to the pixels beside it.
fn change(rays: &Rays, (x, y): (u32, u32), cosine: f32, towards: Vec3) -> f32 {
    let beside = [(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)];
    let cosines = beside.map(|pixel| rays.normal(pixel, Vec3::ZERO).map(|n| n.dot(towards)));
    let changes = cosines.map(|other| other.map_or(0.0, |other| (other - cosine).abs()));
    changes.into_iter().fold(0.0, f32::max)
}

/// Criterion 2: the border of a band lies within one pixel of where the cosine has the value
/// `at`.
#[test]
fn req_rnd_144_the_border_of_a_band_lies_where_the_cosine_says() {
    let scene = ball_scene(EYE, &TWO_EDGES);
    let light = require_gpu!(light(&scene, &RenderConfig::default()));
    let rays = Rays::of(&scene);
    let ball = cosines(&rays, Vec3::ZERO, towards_sun());
    let values = band_values(&light, &ball, &[0.0, 0.5]);
    let mut wrong = 0;
    for &(pixel, cosine) in &ball {
        // Beyond half the blend and one pixel from a border, a pixel has the value of its band.
        let margin = 0.01 + change(&rays, pixel, cosine, towards_sun());
        let brightness = value(&light, pixel);
        let band = [0.0, 0.5].iter().filter(|at| cosine > **at).count();
        let clear = [0.0_f32, 0.5].iter().all(|at| (cosine - at).abs() > margin);
        // The outline of the ball has pixels of the background.
        if clear && brightness > 0.0 && nearest(&values, brightness) != band {
            wrong += 1;
        }
    }
    assert_eq!(
        wrong, 0,
        "pixels beyond one pixel from a border have another band"
    );
}

/// Criterion 3: with `soft` 0.2 the blend covers the cosine from `at` - 0.1 to `at` + 0.1.
#[test]
fn req_rnd_144_a_soft_edge_is_as_wide_as_set() {
    let scene = ball_scene(EYE, &[(0.0, 0.2)]);
    let light = require_gpu!(light(&scene, &RenderConfig::default()));
    let rays = Rays::of(&scene);
    let ball = cosines(&rays, Vec3::ZERO, towards_sun());
    let low = median(inside(&light, &rays, &ball, -1.0, -0.3));
    let high = median(inside(&light, &rays, &ball, 0.3, 1.0));
    for brightness in inside(&light, &rays, &ball, -1.0, -0.12) {
        assert!(
            close(brightness, low),
            "{brightness} below the blend, not {low}"
        );
    }
    for brightness in inside(&light, &rays, &ball, 0.12, 1.0) {
        assert!(
            close(brightness, high),
            "{brightness} above the blend, not {high}"
        );
    }
    for brightness in inside(&light, &rays, &ball, -0.08, 0.08) {
        let blended = brightness > 1.02 * low && brightness < 0.98 * high;
        assert!(
            blended,
            "{brightness} in the blend between {low} and {high}"
        );
    }
}

/// The brightness of the pixels of a ball whose cosine is between two values, away from its
/// outline.
fn inside(
    light: &Rgba32FImage,
    rays: &Rays,
    ball: &[((u32, u32), f32)],
    low: f32,
    high: f32,
) -> Vec<f32> {
    let chosen = ball.iter().filter(|(pixel, cosine)| {
        *cosine > low && *cosine < high && rays.facing(*pixel, Vec3::ZERO) > 0.3
    });
    chosen.map(|(pixel, _)| value(light, *pixel)).collect()
}

/// Criterion 3: with `soft` 0 the border is one to two pixels wide.
#[test]
fn req_rnd_144_a_hard_edge_is_one_to_two_pixels_wide() {
    let scene = ball_scene(EYE, &[(0.0, 0.0)]);
    let light = require_gpu!(light(&scene, &RenderConfig::default()));
    let rays = Rays::of(&scene);
    let ball = cosines(&rays, Vec3::ZERO, towards_sun());
    let low = median(inside(&light, &rays, &ball, -1.0, -0.3));
    let high = median(inside(&light, &rays, &ball, 0.3, 1.0));
    // The pixels that the border runs through, and those that have neither value.
    let (mut length, mut blended) = (0, 0);
    for &(pixel, cosine) in &ball {
        let step = change(&rays, pixel, cosine, towards_sun());
        if cosine.abs() < 0.15 && rays.facing(pixel, Vec3::ZERO) > 0.3 {
            let brightness = value(&light, pixel);
            blended += usize::from(brightness > 1.02 * low && brightness < 0.98 * high);
            length += usize::from(cosine.abs() <= 0.5 * step);
        }
    }
    let width = blended as f32 / length as f32;
    eprintln!("width {width}: {blended} pixels along {length}");
    assert!(
        (1.0..=2.0).contains(&width),
        "the border is {width} pixels wide"
    );
}

/// Turns the sun of a renderer.
fn turn_sun(renderer: &mut HeadlessRenderer, towards: Vec3) {
    let world = renderer.world_mut();
    let mut suns = world.query::<&mut DirectionalLight>();
    for mut sun in suns.iter_mut(world) {
        sun.direction = -towards;
    }
}

/// Criterion 4: while the sun turns by 90 degrees, every band is as large as the cosine says,
/// so none flickers or is lost.
#[test]
fn req_rnd_144_every_band_stays_while_the_sun_turns() {
    let scene = ball_scene(EYE, &TWO_EDGES);
    let mut renderer = require_gpu!(renderer(&scene, &RenderConfig::default()));
    let rays = Rays::of(&scene);
    let mut values = Vec::new();
    for step in 0..=18 {
        let angle = (5.0 * step as f32).to_radians();
        let towards = Vec3::new(angle.cos(), 0.3, angle.sin()).normalize();
        turn_sun(&mut renderer, towards);
        let light = renderer.render_hdr(2).expect("a frame should render");
        let ball = cosines(&rays, Vec3::ZERO, towards);
        if values.is_empty() {
            values = band_values(&light, &ball, &[0.0, 0.5]);
        }
        let mut counts = [[0.0_f32; 3]; 2];
        for &(pixel, cosine) in &ball {
            counts[0][[0.0, 0.5].iter().filter(|at| cosine > **at).count()] += 1.0;
            counts[1][nearest(&values, value(&light, pixel))] += 1.0;
        }
        for band in 0..3 {
            let said = counts[0][band] / ball.len() as f32;
            let seen = counts[1][band] / ball.len() as f32;
            assert!(
                (said - seen).abs() <= 0.01 && (said < 0.03 || seen >= 0.03),
                "at {} degrees band {band} holds {seen} of the ball and not {said}",
                5 * step
            );
        }
    }
}

/// Criterion 4: a metal keeps its highlight.
#[test]
fn req_rnd_144_a_metal_ball_keeps_its_highlight() {
    let metal = Material {
        roughness: 0.3,
        ..mirror(Vec3::new(1.0, 0.8, 0.3))
    };
    let mut plain = TestScene::new(EYE, Vec3::ZERO);
    plain.sun(sun_light());
    add_ball(&mut plain, Vec3::ZERO, metal.clone());
    let mut with_look = TestScene::new(EYE, Vec3::ZERO);
    with_look.sun(sun_light());
    add_ball(&mut with_look, Vec3::ZERO, banded(metal));
    add_looks(&mut with_look, vec![look(&TWO_EDGES)]);

    let without = require_gpu!(light(&plain, &RenderConfig::default()));
    let with = light(&with_look, &RenderConfig::default()).expect("there is a GPU");
    let ball = cosines(&Rays::of(&plain), Vec3::ZERO, towards_sun());
    let peak = |light: &Rgba32FImage| {
        let values = ball.iter().map(|(pixel, _)| value(light, *pixel));
        values.fold(0.0, f32::max)
    };
    let (before, after) = (peak(&without), peak(&with));
    eprintln!("highlight {before} without the look, {after} with it");
    assert!((after - before).abs() <= 0.01 * before);
}
