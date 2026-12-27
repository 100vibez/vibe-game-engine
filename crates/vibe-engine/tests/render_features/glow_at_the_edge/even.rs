//! Whether the glow of a lamp goes evenly where it is beside the picture, and where the small
//! picture takes it over.

use super::through::{square, with_sprite};
use super::*;
use vibe_engine::core::Transform;

// REQ-RND-106, criterion 9: a lamp never glows more than without a border while the small picture
// takes it over. It glows more and more towards the edge without one too, as it is seen wider there.
#[test]
fn req_rnd_106_a_lamp_does_not_count_twice_while_it_is_handed_over() {
    let mut worse = Vec::new();
    for (lines, size) in [(540, 3.0), (540, 12.0), (1080, 3.0), (1080, 12.0)] {
        for step in [0.5, 4.0] {
            let way = Way {
                lines,
                size,
                step,
                up: false,
                ..WAY
            };
            // From before the hand-over to where the lamp still is whole in the picture.
            let first = -(lines as f32 * 0.03 + size + 8.0);
            let count = ((-size - first) / step) as i32;
            let places: Vec<f32> = (0..=count).map(|i| first + i as f32 * step).collect();
            let light = |edge: f32| {
                let bloom = BloomSettings {
                    edge,
                    ..only_glow()
                };
                Some(glow(way, &mut way.renderer(bloom)?, &places))
            };
            let (with, without) = (require_gpu!(light(6.0)), require_gpu!(light(0.0)));
            let parts = with
                .iter()
                .zip(&without)
                .map(|(with, without)| with / without);
            let most = parts.fold(0.0, f32::max);
            println!("{lines} lines, {size} pixels, {step} in a frame: {most:.3} of its glow");
            if most > 1.01 {
                worse.push((lines, size, step, most));
            }
        }
    }
    assert!(worse.is_empty(), "counts twice: {worse:?}");
}

// REQ-RND-106, criterion 10: a slow lamp beside the picture has no stairs. Its glow falls by 1.5 %
// in each of these frames by its way alone.
#[test]
fn req_rnd_106_a_slow_lamp_does_not_waver_beside_the_picture() {
    let mut worse = Vec::new();
    for size in [2.0, 3.0, 6.0, 12.0, 16.0] {
        let way = Way {
            size,
            step: 0.1,
            ..WAY
        };
        let mut views = require_gpu!(way.renderer(only_glow()));
        let mut steps = [-60.0, 12.0].into_iter().map(|from| {
            let places: Vec<f32> = (0..=40).map(|i| from + i as f32 * way.step).collect();
            largest_step(&glow(way, &mut views, &places))
        });
        let (inside, beside) = (steps.next(), steps.next());
        let (inside, beside) = (inside.expect("two"), beside.expect("two"));
        println!("{size} pixels: {beside:.4} of the glow at once, in the picture {inside:.4}");
        if beside > 0.025 {
            worse.push((size, beside));
        }
    }
    assert!(worse.is_empty(), "at once: {worse:?}");
}

/// Puts what is as far away as the lamp `up` metres above the middle.
fn lift(views: &mut [HeadlessRenderer], up: f32) {
    for view in views {
        let mut all = view.world_mut().query::<&mut Transform>();
        let all = all.iter_mut(view.world_mut());
        for mut place in all.filter(|place| place.position.z < -0.5 * DISTANCE) {
            place.position.y = up;
        }
    }
}

// REQ-RND-106, criterion 10: the light over time goes with what glows. A lamp that moves by many
// pixels in a frame keeps its glow, whatever it is.
#[test]
fn req_rnd_106_a_fast_lamp_beside_the_picture_keeps_its_glow() {
    let pixel = DISTANCE / WAY.focal();
    let mut pane = glowing(Vec3::ONE, LIGHT);
    pane.base_color.w = 0.9;
    let ball = |lamp: Material| WAY.scene(lamp);
    let sprite = with_sprite(&square(WAY.size, LIGHT, 1.0));
    for (what, scene) in [
        ("a solid ball", ball(glowing(Vec3::ONE, LIGHT))),
        ("a ball that is seen through", ball(pane)),
        ("a sprite", sprite),
    ] {
        let mut views = require_gpu!(WAY.renderer_of(&scene, only_glow()));
        turn(&mut views, WAY.turned(12.0));
        for view in &mut views {
            view.run(40).expect("frames should render");
        }
        let still = sum(&mut views);
        // Along the edge, six pixels in each frame.
        let light = (-20..=20).map(|frame| {
            lift(&mut views, frame as f32 * 6.0 * pixel);
            sum(&mut views)
        });
        let light: Vec<f32> = light.collect();
        // It begins with a leap, so not the first frames.
        let least = light[8..].iter().copied().fold(f32::MAX, f32::min) / still;
        println!("{what}: at least {least:.3} of its glow");
        assert!(least > 0.9, "{what}: {least} of its glow");
    }
}
