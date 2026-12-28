//! REQ-RND-148: the highlight of a light with an edge.

use super::in_scenes::{pixel_of, with_shadows};
use super::*;
use crate::common::require_gpu;
use std::f32::consts::PI;
use vibe_engine::renderer::{AmbientLight, DirectionalLight, LookHighlight, Smoothing, Surface};

/// The strength of the sun of these tests.
const SUN: f32 = 3.0;
/// The highlight of the tests: it ends at half the peak, with a hard edge, on a surface of
/// any roughness.
const HARD: LookHighlight = LookHighlight {
    at: 0.5,
    soft: 0.02,
    level: 1.0,
    size: 1.0,
    stretch: 0.0,
    tint: Vec3::ONE,
    upto: 1.0,
};

/// A nearly black ball with this roughness under a sun from `towards`, with the look of the
/// tests and this highlight.
fn ball(towards: Vec3, roughness: f32, highlight: Option<LookHighlight>) -> TestScene {
    let mut scene = TestScene::new(EYE, Vec3::ZERO);
    let sun = DirectionalLight::new(-towards, Vec3::ONE).with_intensity(SUN);
    scene.sun(sun.with_shadows(true));
    let dark = Material {
        roughness,
        ..matte(0.02, 0.02, 0.02)
    };
    add_ball(&mut scene, Vec3::ZERO, banded(dark));
    let look = SurfaceLook {
        highlight,
        ..look(&[(0.0, 0.02)])
    };
    add_looks(&mut scene, vec![look]);
    scene
}

/// A renderer in which only the sun gives light.
fn sun_alone(scene: &TestScene, config: &RenderConfig) -> Option<HeadlessRenderer> {
    let mut config = config.clone();
    config.debug.uniform_sky = Some(0.0);
    let mut renderer = renderer(scene, &config)?;
    renderer.world_mut().insert_resource(AmbientLight {
        color: Vec3::ZERO,
        intensity: 0.0,
    });
    Some(renderer)
}

/// What the highlight adds to each pixel: the light with it less the light with a highlight
/// of no brightness.
fn added(scene: &TestScene, config: &RenderConfig) -> Option<Rgba32FImage> {
    let mut with = sun_alone(scene, config)?;
    let mut picture = with.render_hdr(2).expect("a frame should render");
    let mut looks = with.world_mut().query::<&mut SurfaceLooks>();
    for mut looks in looks.iter_mut(with.world_mut()) {
        for look in &mut looks.looks {
            look.highlight = look.highlight.map(|h| LookHighlight { level: 0.0, ..h });
        }
    }
    let without = with.render_hdr(2).expect("a frame should render");
    for (pixel, dark) in picture.pixels_mut().zip(without.pixels()) {
        for channel in 0..3 {
            pixel.0[channel] -= dark.0[channel];
        }
    }
    Some(picture)
}

/// A highlight in a picture: its brightness inside, its middle, and how wide and how high it
/// is through its middle, in pixels and parts of pixels.
struct Seen {
    inside: f32,
    middle: (f32, f32),
    wide: f32,
    high: f32,
}

fn seen(added: &Rgba32FImage) -> Seen {
    let pixels = || (0..SIZE.1).flat_map(|y| (0..SIZE.0).map(move |x| (x, y)));
    let most = pixels().map(|p| value(added, p)).fold(0.0, f32::max);
    assert!(most > 0.0, "the picture has no highlight");
    let bright = pixels()
        .map(|p| value(added, p))
        .filter(|v| *v > 0.5 * most);
    let inside = median(bright.collect());
    let share = |pixel| (value(added, pixel) / inside).clamp(0.0, 1.0);
    let mut sums = [0.0_f32; 3];
    for (x, y) in pixels() {
        // The matt light of the ball around the highlight is no part of it.
        let weight = Some(share((x, y)))
            .filter(|part| *part > 0.05)
            .unwrap_or(0.0);
        sums = [
            sums[0] + weight,
            sums[1] + weight * x as f32,
            sums[2] + weight * y as f32,
        ];
    }
    let middle = (sums[1] / sums[0], sums[2] / sums[0]);
    let (column, row) = (middle.0.round() as u32, middle.1.round() as u32);
    Seen {
        inside,
        middle,
        wide: (0..SIZE.0).map(|x| share((x, row))).sum(),
        high: (0..SIZE.1).map(|y| share((column, y))).sum(),
    }
}

/// The sun from behind the camera, a little to the side, so that the highlight lies near the
/// middle of the ball and is seen from the front.
fn from_the_front() -> Vec3 {
    Vec3::new(0.1, 0.1, 1.0).normalize()
}

/// Criteria 1 and 6: inside its edge the highlight has one brightness, which is its level
/// and tint times what the sun gives a white matt surface that faces it. Every pixel that has
/// neither that brightness nor none is of its border, which is at most 2.5 pixels wide.
#[test]
fn req_rnd_148_the_highlight_has_one_brightness_and_a_thin_border() {
    let tint = Vec3::new(1.0, 0.5, 0.25);
    let highlight = LookHighlight {
        level: 2.0,
        tint,
        ..HARD
    };
    let scene = ball(from_the_front(), 0.6, Some(highlight));
    let added = require_gpu!(added(&scene, &RenderConfig::default()));
    let seen = seen(&added);
    let (column, row) = (seen.middle.0.round() as u32, seen.middle.1.round() as u32);

    let colour = added.get_pixel(column, row).0;
    for (channel, tint) in tint.to_array().into_iter().enumerate() {
        let said = 2.0 * tint * SUN / PI;
        let found = colour[channel];
        assert!(
            (found - said).abs() <= 0.02 * said,
            "{found} and not {said}"
        );
    }

    // The pixels of the border have neither value, as for the border of a band. Its length is
    // that of a circle as wide as the highlight.
    let pixels = || (0..SIZE.1).flat_map(|y| (0..SIZE.0).map(move |x| (x, y)));
    let part = |pixel| value(&added, pixel) / seen.inside;
    let border = pixels()
        .map(part)
        .filter(|part| *part > 0.02 && *part < 0.98);
    let radius = 0.25 * (seen.wide + seen.high);
    let width = border.count() as f32 / (2.0 * PI * radius);
    // Inside the border every pixel has the one brightness, outside it none has any.
    let (mut inside, mut flat, mut stray) = (0, 0, 0);
    for (x, y) in pixels() {
        let from_middle = (x as f32 - seen.middle.0).hypot(y as f32 - seen.middle.1);
        let part = part((x, y));
        if from_middle < radius - 2.5 {
            inside += 1;
            flat += usize::from((part - 1.0).abs() <= 0.02);
        }
        stray += usize::from(from_middle > radius + 2.5 && part > 0.02);
    }
    eprintln!("border {width} wide; {flat} of {inside} inside it flat; {stray} outside it lit");
    assert!(flat as f32 >= 0.97 * inside as f32 && stray == 0);
    assert!((1.0..=2.5).contains(&width), "the border is {width} wide");
}

/// Criterion 2: `size` 2 makes the highlight twice as wide, and a rougher material a wider
/// one.
#[test]
fn req_rnd_148_the_size_and_the_roughness_widen_the_highlight() {
    let wide = |roughness: f32, size: f32| {
        let highlight = LookHighlight { size, ..HARD };
        let scene = ball(from_the_front(), roughness, Some(highlight));
        Some(seen(&added(&scene, &RenderConfig::default())?).wide)
    };
    let one = require_gpu!(wide(0.3, 1.0));
    let two = wide(0.3, 2.0).expect("there is a GPU");
    let rough = wide(0.6, 1.0).expect("there is a GPU");
    eprintln!("{one} pixels wide, {two} at size 2, {rough} at roughness 0.6");
    assert!((two - 2.0 * one).abs() <= 1.0);
    assert!(rough > 2.0 * one);
}

/// Criterion 3: `stretch` 0.5 makes the highlight three times as wide as high.
#[test]
fn req_rnd_148_the_stretch_makes_the_highlight_wide() {
    let highlight = LookHighlight {
        stretch: 0.5,
        ..HARD
    };
    let towards = Vec3::Z;
    let scene = ball(towards, 0.6, Some(highlight));
    let seen = seen(&require_gpu!(added(&scene, &RenderConfig::default())));
    let ratio = seen.wide / seen.high;
    eprintln!("{} by {} pixels: {ratio}", seen.wide, seen.high);
    assert!((ratio - 3.0).abs() <= 0.3);
}

/// The pixel of the ball in which the sun from `towards` is mirrored to the camera.
fn mirrored(scene: &TestScene, towards: Vec3) -> (f32, f32) {
    let mut normal = (EYE.normalize() + towards).normalize();
    for _ in 0..8 {
        let viewer = (EYE - normal * RADIUS).normalize();
        normal = (viewer + towards).normalize();
    }
    // The place in parts of a pixel, from the pixels of two points beside it.
    let fine = 4096;
    let (x, y) = scene.pixel(normal * RADIUS, SIZE.0 * fine, SIZE.1 * fine);
    let part = |at: u32| (at as f32 + 0.5) / fine as f32 - 0.5;
    (part(x), part(y))
}

/// Criterion 4: while the sun turns, the highlight stays where the sun is mirrored.
#[test]
fn req_rnd_148_the_highlight_lies_where_the_sun_is_mirrored() {
    let start = Vec3::new(1.0, 0.3, 0.0).normalize();
    let scene = ball(start, 0.3, Some(HARD));
    let mut renderer = require_gpu!(sun_alone(&scene, &RenderConfig::default()));
    for step in 0..=18 {
        let angle = (5.0 * step as f32).to_radians();
        let towards = Vec3::new(angle.cos(), 0.3, angle.sin()).normalize();
        let mut suns = renderer.world_mut().query::<&mut DirectionalLight>();
        for mut sun in suns.iter_mut(renderer.world_mut()) {
            sun.direction = -towards;
        }
        let light = renderer.render_hdr(2).expect("a frame should render");
        let (found, said) = (seen(&light).middle, mirrored(&scene, towards));
        let off = (found.0 - said.0).hypot(found.1 - said.1);
        assert!(
            off <= 1.0,
            "at {} degrees {found:?} and not {said:?}",
            5 * step
        );
    }
}

/// Criterion 5: in a cast shadow there is no highlight.
#[test]
fn req_rnd_148_a_cast_shadow_has_no_highlight() {
    let towards = from_the_front();
    let open = ball(towards, 0.6, Some(HARD));
    let mut shadowed = ball(towards, 0.6, Some(HARD));
    let grey = matte(0.5, 0.5, 0.5);
    // Behind the camera, between the sun and the ball.
    shadowed.cube(towards * 8.0, Vec3::splat(2.0), grey);
    let mut config = with_shadows();
    config.debug.uniform_sky = Some(0.0);
    let lit = seen(&require_gpu!(added(&open, &config)));
    let dark = added(&shadowed, &config).expect("there is a GPU");
    let (column, row) = (lit.middle.0.round() as u32, lit.middle.1.round() as u32);
    let left = value(&dark, (column, row));
    eprintln!("{} in the sun, {left} in the shadow", lit.inside);
    assert!(lit.inside > 0.5 && left < 0.01 * lit.inside);
}

/// Criterion 10: a surface as rough as `upto` has no highlight, and one well below it has
/// all of it.
#[test]
fn req_rnd_148_a_rough_surface_has_no_highlight() {
    let most = |roughness: f32| {
        let highlight = LookHighlight { upto: 0.6, ..HARD };
        let scene = ball(from_the_front(), roughness, Some(highlight));
        let added = added(&scene, &RenderConfig::default())?;
        Some(added.pixels().map(|pixel| pixel.0[0]).fold(0.0, f32::max))
    };
    let smooth = require_gpu!(most(0.4));
    let rough = most(0.6).expect("there is a GPU");
    let matt = most(0.9).expect("there is a GPU");
    eprintln!("{smooth} at roughness 0.4, {rough} at 0.6, {matt} at 0.9");
    assert!((smooth - SUN / PI).abs() <= 0.02 * SUN / PI);
    assert!(rough == 0.0 && matt == 0.0);
}

/// Criterion 6 on the lowest level: the same highlight when surfaces are lit as they are
/// drawn.
#[test]
fn req_rnd_148_the_highlight_is_the_same_when_surfaces_are_lit_as_they_are_drawn() {
    let scene = ball(from_the_front(), 0.6, Some(HARD));
    let forward = RenderConfig {
        surface: Surface::Forward,
        ..Default::default()
    };
    let deferred = seen(&require_gpu!(added(&scene, &RenderConfig::default())));
    let drawn = seen(&added(&scene, &forward).expect("there is a GPU"));
    eprintln!(
        "{} and {}, {} and {} pixels wide",
        deferred.inside, drawn.inside, deferred.wide, drawn.wide
    );
    assert!(close(drawn.inside, deferred.inside));
    assert!((drawn.wide - deferred.wide).abs() <= 1.0);
}

/// Criterion 7: at rest and smoothed over time, no pixel of the highlight changes.
#[test]
fn req_rnd_148_the_highlight_is_at_rest_when_smoothed_over_time() {
    let scene = ball(from_the_front(), 0.3, Some(HARD));
    let config = RenderConfig {
        smoothing: Smoothing::Temporal,
        ..Default::default()
    };
    let mut renderer = require_gpu!(renderer(&scene, &config));
    let first = renderer.render(100).expect("a frame should render");
    let rays = Rays::of(&scene);
    let mut ball = cosines(&rays, Vec3::ZERO, from_the_front());
    ball.retain(|(pixel, _)| rays.facing(*pixel, Vec3::ZERO) > 0.3);
    let mut largest = 0;
    for _ in 0..20 {
        let next = renderer.render(1).expect("a frame should render");
        for ((x, y), _) in &ball {
            let (a, b) = (first.get_pixel(*x, *y).0, next.get_pixel(*x, *y).0);
            largest = largest.max((0..3).map(|c| a[c].abs_diff(b[c])).max().unwrap_or(0));
        }
    }
    eprintln!("the largest change is {largest} of 255");
    assert!(largest <= 1, "a pixel changed by {largest} of 255");
}

/// Criterion 8: a look without a highlight leaves the highlight of the material, and one
/// with it takes that away: a rough surface has no faint highlight in its dark band.
#[test]
fn req_rnd_148_the_edge_takes_the_place_of_the_highlight_of_the_material() {
    let towards = Vec3::new(1.0, 0.3, 0.2).normalize();
    let peak = |highlight: Option<LookHighlight>| {
        let scene = ball(towards, 0.6, highlight);
        let light = sun_alone(&scene, &RenderConfig::default())?.render_hdr(2);
        let light = light.expect("a frame should render");
        let place = pixel_of(&scene, (EYE.normalize() + towards).normalize() * RADIUS);
        Some(value(&light, place))
    };
    let material = require_gpu!(peak(None));
    let none = peak(Some(LookHighlight { level: 0.0, ..HARD })).expect("there is a GPU");
    eprintln!("{material} with the highlight of the material, {none} with an edge of level 0");
    // What is left is the matt light of the nearly black ball.
    let matt = 0.02 * SUN / PI;
    assert!(material > 5.0 * matt && none <= matt);
}
