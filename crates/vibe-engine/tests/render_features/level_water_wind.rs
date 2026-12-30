//! The ripples that a wind makes on level water (REQ-RND-164).

use std::time::Duration;

use crate::common::*;
use vibe_engine::core::{FixedTime, Transform, WorldClock};
use vibe_engine::math::{Quat, Vec3};
use vibe_engine::prelude::{Mesh, World};
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::{
    DirectionalLight, LevelWater, Material, RenderConfig, SunShadows, WaterDepth, WaterReflection,
    WaterWaves, WaterWind,
};
use vibe_engine::scene::SceneBuilderExt;

const WIND: WaterWind = WaterWind {
    speed: 3.,
    toward: [1., 0.4],
    gusts: 0.,
    open_water: 100.,
};

/// The eye of a driver at the bank.
const EYE: Vec3 = Vec3::new(-20., 1.2, 1.);

/// A pond of 110 × 75 m, with nothing on its bank.
fn pond(wind: Option<WaterWind>, depth: Option<WaterDepth>) -> TestScene {
    let mut scene = TestScene::new(EYE, EYE + Vec3::new(0., -0.05, -1.));
    let sheet = scene.doc.spawn_plane().scale(110., 1., 75.);
    let sheet = sheet.position(0., 0., -40.).material(Material {
        roughness: 0.13,
        ..matte(0.034, 0.049, 0.041)
    });
    let mut sheet = sheet.component("LevelWater", &LevelWater::default());
    if let Some(wind) = wind {
        sheet = sheet.component("WaterWind", &wind);
    }
    if let Some(depth) = depth {
        sheet = sheet.component("WaterDepth", &depth);
    }
    sheet.build();
    scene
}

fn at_time(renderer: &mut HeadlessRenderer, now: Duration) {
    let world = renderer.world_mut();
    let mut clock = WorldClock::default();
    clock.set(now);
    clock.pause();
    world.insert_resource(clock);
    world.insert_resource(FixedTime::default());
}

// Criterion 6
#[test]
fn req_rnd_164_the_ripples_of_a_wind_are_at_the_time_of_the_world() {
    let mut scene = pond(Some(WIND), None);
    scene.sky();
    let mut renderer = require_gpu!(scene.renderer(&RenderConfig::default()));
    let mut at = |seconds: f32, frames| {
        at_time(&mut renderer, Duration::from_secs_f32(seconds));
        renderer.render(frames).expect("a picture")
    };
    let stopped = at(8., 3);
    assert!(stopped == at(8., 5), "they moved while the clock stood");
    assert!(stopped != at(8.1, 1), "they stood while the clock went");
    assert!(stopped == at(8., 1), "the same time gave other water");
}

// Criterion 1: nothing of a wind stays when it goes.
#[test]
fn req_rnd_164_water_without_a_wind_is_as_it_was() {
    let mut scene = TestScene::new(Vec3::new(0., 2., 4.), Vec3::ZERO);
    scene.sky();
    scene.sun(sun_light());
    let mut renderer = require_gpu!(scene.renderer(&RenderConfig::default()));
    let place = Transform::from_scale(Vec3::new(20., 1., 20.));
    let water = LevelWater { ripples: 1. };
    let entity = (renderer.world_mut()).spawn((place, Mesh::plane(), matte(0.1, 0.2, 0.3), water));
    let mut picture = |change: &dyn Fn(&mut World)| {
        change(renderer.world_mut());
        renderer.render_hdr(4).expect("a picture").into_raw()
    };
    let before = picture(&|_| ());
    let with = picture(&|world| assert!(world.insert(entity, (WIND,))));
    let after = picture(&|world| assert!(world.remove::<(WaterWind,)>(entity)));
    // Not `assert_eq!`, which would print every value.
    assert!(before != with, "the wind changes nothing");
    assert!(before == after, "something of the wind stayed");
}

/// The pond with a low sun over its far bank, drawn at 960 × 540.
fn path_of_the_sun(waves: WaterWaves, mirror: WaterReflection) -> Option<HeadlessRenderer> {
    let mut scene = pond(Some(WIND), None);
    scene.sky();
    let sun = DirectionalLight::new(Vec3::new(-0.1, -0.22, 1.).normalize(), Vec3::ONE);
    // So dim that no pixel of its path is white, where nothing could flicker.
    scene.sun(sun.with_intensity(0.4));
    let mut renderer = scene.renderer(&RenderConfig {
        water_waves: waves,
        water_reflection: mirror,
        sun_shadows: SunShadows::None,
        ..RenderConfig::default()
    })?;
    renderer.resize(960, 540);
    renderer.run(8).expect("frames");
    Some(renderer)
}

/// How much that path flickers in a drive past at 20 m/s, 12 to 50 m away: the mean of
/// |a - 2b + c| over each three frames, in levels of 255.
fn flicker(waves: WaterWaves, mirror: WaterReflection) -> Option<f32> {
    let mut renderer = path_of_the_sun(waves, mirror)?;
    let frames: Vec<_> = (0_u8..16)
        .map(|frame| {
            let seconds = f32::from(frame) / 60.;
            at_time(&mut renderer, Duration::from_secs_f32(8. + seconds));
            let eye = EYE + Vec3::X * 20. * seconds;
            renderer.move_camera(eye, Quat::from_rotation_x(-0.05));
            renderer.render(1).expect("a picture")
        })
        .collect();
    let light = |frame: usize, x, y| {
        let [r, g, b, _] = frames[frame].get_pixel(x, y).0.map(f32::from);
        (r + g + b) / 3.
    };
    let places = (258..290).flat_map(|y| (330..700).map(move |x| (x, y)));
    let jumps = places.flat_map(|(x, y)| (1..frames.len() - 1).map(move |f| (f, x, y)));
    let jumps: Vec<f32> = jumps
        .map(|(f, x, y)| (light(f - 1, x, y) - 2. * light(f, x, y) + light(f + 1, x, y)).abs())
        .collect();
    Some(jumps.iter().sum::<f32>() / jumps.len() as f32)
}

// Criterion 5
#[test]
fn req_rnd_164_the_sun_on_far_water_does_not_flicker_in_a_drive_past() {
    for waves in [WaterWaves::Four, WaterWaves::Twelve, WaterWaves::Sixteen] {
        for mirror in [WaterReflection::SkyAndProbes, WaterReflection::MirroredView] {
            let flicker = require_gpu!(flicker(waves, mirror));
            println!("{waves:?}, {mirror:?}: {flicker:.2} of 255 from frame to frame");
            assert!(flicker < 5., "{waves:?}, {mirror:?}: {flicker} of 255");
        }
    }
}

/// How many times brighter that path is than the water beside it, 30 m away. The sun stands at
/// 12 degrees and the eye looks down by 2, so still water shows it much nearer.
fn light_of_the_path(waves: WaterWaves, mirror: WaterReflection) -> Option<f32> {
    let mut renderer = path_of_the_sun(waves, mirror)?;
    let picture = renderer.render_hdr(1).expect("a picture");
    let light = |x: u32| {
        (264..270)
            .map(|y| picture.get_pixel(x, y).0[1])
            .sum::<f32>()
    };
    let path = (0..picture.width()).map(light).fold(0., f32::max);
    Some(path / light(300))
}

// Criterion 3: what a pixel cannot show makes the water rough, with any number of waves.
#[test]
fn req_rnd_164_far_water_shows_the_sun_with_four_waves_as_with_sixteen() {
    for mirror in [WaterReflection::SkyAndProbes, WaterReflection::MirroredView] {
        let few = require_gpu!(light_of_the_path(WaterWaves::Four, mirror));
        let many = light_of_the_path(WaterWaves::Sixteen, mirror).expect("same GPU");
        println!("{mirror:?}: {few:.2} times brighter with 4 waves, {many:.2} with 16");
        assert!((few / many - 1.).abs() < 0.1, "{few} and {many}");
        assert!(many > 80., "{many}: the path is that of still water");
    }
}

/// How uneven the near water is from pixel to pixel, with a map that says it is so far from the bank, from 0 to 1.
fn unevenness(away: f32) -> Option<f32> {
    let picture =
        image::RgbaImage::from_pixel(2, 2, image::Rgba([255, (away * 255.) as u8, 0, 255]));
    let name = format!("water_wind_{away}.png");
    let file = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    picture.save(&file).expect("a picture");
    let depth = WaterDepth {
        deepest: 5.,
        map: Some(file.to_string_lossy().into_owned()),
        corner: [-0.5; 2],
        ..WaterDepth::default()
    };
    let mut scene = pond(Some(WIND), Some(depth));
    scene.sky();
    let mut renderer = scene.renderer(&RenderConfig::default())?;
    let picture = renderer.render_hdr(8).expect("a picture");
    let row: Vec<f32> = (0..picture.width())
        .map(|x| picture.get_pixel(x, picture.height() * 13 / 20).0[2])
        .collect();
    let mean = row.iter().sum::<f32>() / row.len() as f32;
    let bends = row
        .windows(3)
        .map(|v| (v[0] - 2. * v[1] + v[2]).abs() / mean);
    Some(bends.sum::<f32>() / row.len() as f32)
}

// Criterion 7
#[test]
fn req_rnd_164_the_water_is_calmer_near_its_bank() {
    let open = require_gpu!(unevenness(1.));
    let bank = unevenness(0.).expect("same GPU");
    println!("unevenness {open:.4} on open water, {bank:.4} at the bank");
    assert!(open > 0.008, "{open}: open water has ripples");
    assert!(
        bank < 0.5 * open,
        "{bank} at the bank, {open} on open water"
    );
}

/// The draws of a frame with a small pond far off and a block beside it.
fn draws_beside_a_far_pond(wind: Option<WaterWind>) -> Option<u64> {
    let mut scene = TestScene::new(Vec3::new(0., 3., 10.), Vec3::new(0., 1., -20.));
    let sheet = scene.doc.spawn_plane().scale(8., 1., 8.);
    let sheet = sheet.position(0., 0., -30.).material(Material {
        roughness: 0.1,
        ..matte(0., 0., 0.)
    });
    let sheet = sheet.component("LevelWater", &LevelWater::default());
    match wind {
        Some(wind) => sheet.component("WaterWind", &wind),
        None => sheet,
    }
    .build();
    scene.cube(Vec3::new(12., 1., -38.), Vec3::ONE, matte(0.8, 0.5, 0.5));
    let mut renderer = scene.renderer(&RenderConfig::default())?;
    renderer.run(2).expect("frames");
    Some(renderer.frame_counts().draw_calls)
}

// Criterion 8: a steep ripple shows what stands beside the pond, so its mirror has it.
#[test]
fn req_rnd_164_the_mirror_of_a_strong_wind_has_what_stands_beside_the_pond() {
    let without = require_gpu!(draws_beside_a_far_pond(None));
    let strong = WaterWind { speed: 12., ..WIND };
    let with = draws_beside_a_far_pond(Some(strong)).expect("same GPU");
    assert_eq!(with, without + 1, "the block is drawn into the mirror");
}
