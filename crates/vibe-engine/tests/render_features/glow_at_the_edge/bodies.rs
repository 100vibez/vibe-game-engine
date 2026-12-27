//! Small bodies that glow just beside the picture, one behind the other.
//!
//! Each is drawn wider there than it is, so none can hide another where it is drawn (ADR-0187).

use super::*;
use image::RgbaImage;
use vibe_engine::core::Transform;

/// How far the body in front is before the lamp, in metres.
const BEFORE: f32 = 0.3;

/// A lamp of 3 pixels.
const FAR: Way = Way { size: 3.0, ..WAY };

// REQ-RND-106, criterion 4: a body of 6 pixels hides a lamp of 3, however much light it has.
#[test]
fn req_rnd_106_a_small_body_that_glows_hides_a_small_lamp() {
    let front = Vec3::NEG_Z * (DISTANCE - BEFORE);
    for own in [0.01, 0.5, 2.0, 20.0] {
        let both = |lamp| {
            let ball = |scene: &mut TestScene| {
                scene.sphere(front, 0.25, glowing(Vec3::ONE, own));
            };
            FAR.in_each_frame().just_outside(ball, lamp)
        };
        let all = require_gpu!(both(glowing(Vec3::ONE, LIGHT)));
        let without = both(matte(0.0, 0.0, 0.0)).expect("a GPU");
        let through = all - without;
        println!("behind a body of {own} times white: {through:.4} of the lamp");
        assert!(
            through.abs() < 0.01,
            "{own}: {through} of the lamp comes through"
        );
    }
}

/// The mean of each part of 24 by 24 pixels.
fn parts(picture: &RgbaImage) -> Vec<f32> {
    let (across, down) = (picture.width() / 24, picture.height() / 24);
    let mean = |part: u32| {
        let corner = (part % across * 24, part / across * 24);
        let pixels = (0..576).map(|i| picture.get_pixel(corner.0 + i % 24, corner.1 + i / 24));
        pixels.map(|pixel| f32::from(pixel.0[1])).sum::<f32>() / 576.0
    };
    (0..across * down).map(mean).collect()
}

/// The largest change of a part of the picture from one frame to the next, in steps of 255, while a
/// body before the lamp shrinks by 1 % a frame, from 13 pixels to 10. At 12 it begins to be drawn
/// wider than it is. All of it is outside the picture. The body is a ball, or a bar that is `long`
/// pixels long and gets only thinner. It is slanted, as an upright edge uncovers the lamp in stairs
/// at any width (ADR-0187, "Limits").
fn largest_step_behind_a_shrinking_body(
    way: Way,
    own: f32,
    long: Option<f32>,
    lamp: Material,
) -> Option<f32> {
    let pixel = (DISTANCE - BEFORE) / way.focal();
    let size = |frame: i32| {
        let wide = Vec3::splat(13.0 * pixel * 0.99f32.powi(frame));
        long.map_or(wide, |long| wide.with_y(long * pixel))
    };
    let mut scene = way.scene(lamp);
    let front = Vec3::NEG_Z * (DISTANCE - BEFORE);
    let slant = if long.is_some() { 0.5 } else { 0.0 };
    let own = glowing(Vec3::ONE, own);
    match long {
        Some(_) => scene.cube(front, size(0), own),
        None => scene.sphere(front, size(0).x, own),
    };
    let mut config = RenderConfig::default();
    config.debug.uniform_sky = Some(0.0);
    config.bloom = Bloom::Glow(BloomSettings::default());
    config.smoothing = Smoothing::Temporal;
    let mut view = gpu_driver::open(|| {
        HeadlessRenderer::new(scene.doc.clone(), config.clone(), way.width(), way.lines)
    })?;
    view.move_camera(Vec3::ZERO, way.turned(20.0));
    let shape = |view: &mut HeadlessRenderer, size: Vec3| {
        let mut all = view.world_mut().query::<&mut Transform>();
        for mut place in all.iter_mut(view.world_mut()) {
            if place.position == front {
                place.scale = size;
                place.rotation = Quat::from_rotation_z(slant);
            }
        }
    };
    // Slanted from the start, as the light over time would keep the turn for some frames.
    shape(&mut view, size(0));
    view.run(40).expect("frames should render");
    let pictures = (0..26).map(size).map(|size| {
        shape(&mut view, size);
        parts(&view.render(1).expect("a frame should render"))
    });
    let pictures: Vec<Vec<f32>> = pictures.collect();
    let steps = pictures.windows(2).flat_map(|pair| {
        let parts = pair[0].iter().zip(&pair[1]);
        parts.map(|(before, after)| (after - before).abs())
    });
    Some(steps.fold(0.0, f32::max))
}

// REQ-RND-106, criteria 1 and 4: what hides a lamp may get smaller, and nothing comes in at once.
#[test]
fn req_rnd_106_a_body_that_gets_small_goes_on_hiding_a_lamp() {
    let mut jumps = Vec::new();
    for (lines, size) in [(540, 3.0), (540, 6.0), (1080, 3.0), (1080, 6.0)] {
        for own in [0.5, 2.0, 5.0] {
            let way = Way {
                lines,
                size,
                ..ACROSS
            };
            let behind = |lamp| largest_step_behind_a_shrinking_body(way, own, None, lamp);
            let step = require_gpu!(behind(glowing(Vec3::ONE, LIGHT)));
            println!("{lines} lines, a lamp of {size} pixels behind {own}: {step:.2} of 255");
            if step > 2.0 {
                jumps.push((lines, size, own, step));
            }
        }
    }
    assert!(jumps.is_empty(), "at once: {jumps:?}");
}

// REQ-RND-106, criteria 1 and 4: the same before a lamp of 24 pixels, which is not drawn wider.
#[test]
fn req_rnd_106_a_body_that_gets_small_goes_on_hiding_a_large_lamp() {
    let mut jumps = Vec::new();
    for lines in [540, 1080] {
        for (name, long) in [("a ball", None), ("a bar", Some(60.0))] {
            let size = 24.0;
            let way = Way {
                lines,
                size,
                ..ACROSS
            };
            let behind = |lamp| largest_step_behind_a_shrinking_body(way, 0.5, long, lamp);
            let step = require_gpu!(behind(glowing(Vec3::ONE, LIGHT)));
            println!("{lines} lines, a lamp of {size} pixels behind {name}: {step:.2} of 255");
            if step > 2.0 {
                jumps.push((lines, name, step));
            }
        }
    }
    assert!(jumps.is_empty(), "at once: {jumps:?}");
}

/// The glow of a lamp `away` times as far as the others, alone or with `other`: a small dark body a
/// little nearer and 4 pixels beside it, which is near enough that the lamp asks whether it is
/// hidden, and does not hide it.
fn glow_with(way: Way, away: f32, other: bool) -> Option<f32> {
    let mut scene = TestScene::new(Vec3::ZERO, Vec3::NEG_Z);
    scene.sun(DirectionalLight::new(Vec3::NEG_Y, Vec3::ONE).with_intensity(0.0));
    let pixel = DISTANCE * away / way.focal();
    let place = Vec3::NEG_Z * DISTANCE * away;
    let light = (LIGHT * 9.0 / (way.size * way.size)).min(2000.0);
    scene.sphere(place, way.size * pixel, glowing(Vec3::ONE, light));
    if other {
        let nearer = Vec3::new(0.0, way.size / 2.0 + 5.5, way.size + 5.0) * pixel;
        scene.sphere(place + nearer, 3.0 * pixel, glowing(Vec3::ONE, 0.01));
    }
    let mut view = way.renderer_of(&scene, only_glow())?;
    Some(glow(way, &mut view, &[WAY.size])[0])
}

// REQ-RND-106, criterion 4: a lamp does not hide itself, at any size and distance.
#[test]
fn req_rnd_106_a_small_lamp_does_not_hide_itself() {
    let mut lost = Vec::new();
    for (size, away) in [0.3, 0.6, 1.0, 1.5, 2.0, 3.0, 5.0, 8.0, 11.5]
        .into_iter()
        .flat_map(|size| [(size, 1.0), (size, 5.0)])
    {
        let way = Way { size, ..WAY }.in_each_frame();
        let alone = require_gpu!(glow_with(way, away, false));
        let part = glow_with(way, away, true).expect("a GPU") / alone;
        println!("{size} pixels, {away} times as far: {part:.4} of {alone:.0}");
        if (part - 1.0).abs() > 0.005 {
            lost.push((away, size, part));
        }
    }
    assert!(lost.is_empty(), "not the whole glow: {lost:?}");
}
