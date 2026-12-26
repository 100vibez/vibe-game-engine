//! Light that bounces changes evenly in the picture, whatever changes in the scene
//! (REQ-RND-105).

use image::RgbaImage;
use vibe_engine::math::{Quat, Vec3};
use vibe_engine::prelude::{Entity, Transform};
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::{
    AmbientLight, Camera, IndirectLight, LampShadows, Material, PointLight, ProbeVolume,
    RenderConfig, SceneBouncedLight,
};
use vibe_engine::scene::SceneBuilderExt;

use crate::common::*;

/// The most that a part of the picture may change from a frame to the next, of 255. Pictures hold
/// whole steps: a part that changes by 1.2 everywhere is found to change by 2, and one by more
/// than 2 by 3. The mean of a part is rounded, so 2 can come out as 2.000004.
pub(crate) const LARGEST_STEP: f32 = 2.001;
/// The side of a part, in pixels.
const PART: u32 = 24;
pub(crate) const POWER: f32 = 60.0;

/// A closed grey room in two halves with an opening between them. The camera sees the half
/// without the lamp, which only light that bounced reaches.
pub(crate) fn room(intensity: f32, bulb: bool) -> Option<HeadlessRenderer> {
    room_of(0.5, intensity, bulb)
}

/// The room, whose walls give back a part of the light.
pub(crate) fn room_of(albedo: f32, intensity: f32, bulb: bool) -> Option<HeadlessRenderer> {
    open(albedo, intensity, bulb, RenderConfig::default())
}

/// The grey room with other settings of the renderer.
pub(crate) fn room_with(config: RenderConfig, intensity: f32) -> Option<HeadlessRenderer> {
    open(0.5, intensity, false, config)
}

fn open(albedo: f32, intensity: f32, bulb: bool, config: RenderConfig) -> Option<HeadlessRenderer> {
    let mut scene = TestScene::new(Vec3::new(0.5, 2.6, 0.0), Vec3::new(2.6, 0.8, 2.2));
    let grey = Material {
        roughness: 1.0,
        ..matte(albedo, albedo, albedo)
    };
    for side in [Vec3::X, Vec3::Y, Vec3::Z] {
        for way in [-3.25, 3.25] {
            let size = Vec3::splat(7.0) - side * 6.5;
            scene.cube(Vec3::Y * 3.0 + side * way, size, grey.clone());
        }
    }
    let wall = Vec3::new(0.3, 6.0, 4.0);
    scene.cube(Vec3::new(0.0, 3.0, 1.0), wall, grey);
    // Seen by the camera of `looking_at_the_lamp` only.
    scene.cube(
        Vec3::new(-2.2, 0.5, 2.2),
        Vec3::splat(0.8),
        matte(0.05, 0.05, 0.05),
    );
    let light = PointLight::new(Vec3::ONE, 1000.0)
        .with_intensity(intensity)
        .with_shadows(true);
    let place = Vec3::new(-1.8, 2.4, 1.0);
    let lamp = scene.doc.spawn("Lamp").position_vec(place);
    let _ = lamp.component("PointLight", &light).build();
    if bulb {
        let radius = 0.1_f32;
        let glass = Material {
            emissive: Vec3::ONE,
            emissive_intensity: POWER / (std::f32::consts::PI * radius * radius),
            ..matte(0.0, 0.0, 0.0)
        };
        let ball = scene.doc.spawn_sphere().position_vec(place + Vec3::Y * 0.2);
        let _ = ball.uniform_scale(2.0 * radius).material(glass).build();
    }
    let mut config = RenderConfig {
        indirect_light: IndirectLight::Probes,
        lamp_shadows: LampShadows::SharedMaps { resolution: 1024 },
        ..config
    };
    config.debug.uniform_sky = Some(0.0);
    let mut renderer = scene.renderer(&config)?;
    renderer.world_mut().insert_resource(AmbientLight {
        color: Vec3::ZERO,
        intensity: 0.0,
    });
    Some(renderer)
}

pub(crate) fn set_lamp(renderer: &mut HeadlessRenderer, intensity: f32) {
    let world = renderer.world_mut();
    let mut lamps = world.query::<(Entity, &mut PointLight)>();
    for (_, mut lamp) in lamps.iter_mut(world) {
        lamp.intensity = intensity;
    }
}

/// Turns the camera to the half with the lamp, whose walls are far brighter than white.
fn looking_at_the_lamp(renderer: &mut HeadlessRenderer) {
    let world = renderer.world_mut();
    let mut cameras = world.query::<(&mut Transform, &Camera)>();
    for (mut transform, _) in cameras.iter_mut(world) {
        let eye = Vec3::new(-0.6, 2.8, -2.4);
        let away = eye - Vec3::new(-2.4, 1.2, 1.6);
        *transform = Transform::from_position(eye);
        transform.rotation = Quat::from_rotation_y(away.x.atan2(away.z))
            * Quat::from_rotation_x(-away.y.atan2(away.x.hypot(away.z)));
    }
}

/// The mean of each part of a picture, from 0 to 255.
pub(crate) fn parts(image: &RgbaImage) -> Vec<f32> {
    let (across, down) = (image.width() / PART, image.height() / PART);
    let mut parts = vec![0.0; (across * down) as usize];
    for (x, y, pixel) in image.enumerate_pixels() {
        if x < across * PART && y < down * PART {
            let sum: f32 = pixel.0[..3].iter().map(|value| f32::from(*value)).sum();
            parts[(y / PART * across + x / PART) as usize] += sum / 3.0;
        }
    }
    let pixels = (PART * PART) as f32;
    parts.iter().map(|sum| sum / pixels).collect()
}

/// The largest step of a part over `frames` frames, the frame of it, and the last picture.
pub(crate) fn watch(
    renderer: &mut HeadlessRenderer,
    before: Vec<f32>,
    frames: u32,
) -> (f32, u32, Vec<f32>) {
    let (mut largest, mut at, mut last) = (0.0, 0, before);
    for frame in 0..frames {
        let now = parts(&renderer.render(1).expect("a frame should render"));
        for (a, b) in last.iter().zip(&now) {
            if (a - b).abs() > largest {
                (largest, at) = ((a - b).abs(), frame);
            }
        }
        last = now;
    }
    (largest, at, last)
}

pub(crate) fn mean(parts: &[f32]) -> f32 {
    parts.iter().sum::<f32>() / parts.len() as f32
}

pub(crate) fn settled(renderer: &mut HeadlessRenderer) -> Vec<f32> {
    renderer.measure_light().expect("the light is measured");
    parts(&renderer.render(400).expect("frames should render"))
}

/// Switches the lamp of `room` off and on, and returns the means before, between and after.
pub(crate) fn switched(mut renderer: HeadlessRenderer) -> [f32; 3] {
    switched_to(&mut renderer, POWER)
}

/// The same with a lamp of another power.
pub(crate) fn switched_to(renderer: &mut HeadlessRenderer, power: f32) -> [f32; 3] {
    let on = settled(renderer);
    set_lamp(renderer, 0.0);
    let (off_step, off_at, off) = watch(renderer, on.clone(), 300);
    set_lamp(renderer, power);
    let (on_step, on_at, again) = watch(renderer, off.clone(), 300);
    let means = [&on, &off, &again].map(|parts| mean(parts));
    println!("off {off_step} in {off_at}, on {on_step} in {on_at}, means {means:?}");
    assert!(
        off_step <= LARGEST_STEP,
        "off: {off_step} in frame {off_at}"
    );
    assert!(on_step <= LARGEST_STEP, "on: {on_step} in frame {on_at}");
    means
}

#[test]
fn req_rnd_105_a_lamp_that_is_switched_changes_the_bounced_light_evenly() {
    let means = switched(require_gpu!(room(POWER, false)));
    assert!(means[1] < 1.0 && means[0] > 50.0, "{means:?}");
}

// The ball gives its light to the probes while the lamp is off (REQ-RND-102).
#[test]
fn req_rnd_105_a_lamp_with_a_glowing_body_is_switched_evenly() {
    let means = switched(require_gpu!(room(POWER, true)));
    assert!((means[0] - means[2]).abs() < 2.0, "{means:?}");
}

// Issue #1330: a sign that blinks must not build the scene of the rays again each time, nor make
// the probes begin anew.
#[test]
fn req_rnd_102_a_lamp_with_a_body_that_blinks_is_a_change_of_the_light_alone() {
    let mut renderer = require_gpu!(room(POWER, true));
    let mut last = settled(&mut renderer);
    let mut largest = 0.0_f32;
    for blink in 0..8 {
        set_lamp(&mut renderer, if blink % 2 == 0 { 0.0 } else { POWER });
        for _ in 0..15 {
            let (step, _, now) = watch(&mut renderer, last, 1);
            (largest, last) = (largest.max(step), now);
            let rounds = renderer.probe_rounds();
            assert!(rounds.is_some_and(|rounds| rounds > 0), "{blink}: anew");
        }
    }
    println!("blinks: largest step {largest}");
    assert!(largest <= LARGEST_STEP, "{largest}");
}

// Light far above white falls for long before the picture shows it. The dark box shows it at
// once, so it may not fall to white in one step either.
#[test]
fn req_rnd_105_a_wall_brighter_than_white_goes_dark_soon_and_evenly() {
    let mut renderer = require_gpu!(room(POWER, false));
    looking_at_the_lamp(&mut renderer);
    settled(&mut renderer);
    set_lamp(&mut renderer, 0.0);
    // The light that falls straight from the lamp goes at once.
    let mut last = parts(&renderer.render(1).expect("a frame should render"));
    let brightest = last.iter().copied().fold(0.0, f32::max);
    let (mut largest, mut dark_after) = (0.0_f32, None);
    for frame in 1..=900 {
        let (step, _, now) = watch(&mut renderer, last, 1);
        largest = largest.max(step);
        if dark_after.is_none() && now.iter().all(|part| *part < 1.0) {
            dark_after = Some(frame);
        }
        last = now;
    }
    println!("bright wall: {brightest}, dark after {dark_after:?} frames, step {largest}");
    assert!(brightest > 200.0, "{brightest}");
    assert!(largest <= LARGEST_STEP, "{largest}");
    let limit = 300;
    assert!(
        dark_after.is_some_and(|frames| frames <= limit),
        "{dark_after:?}"
    );
}

#[test]
fn req_rnd_105_light_that_changes_evenly_arrives_where_it_would_at_once() {
    let mut dark = require_gpu!(room(0.0, false));
    settled(&mut dark);
    set_lamp(&mut dark, POWER);
    let mut means = Vec::new();
    for _ in 0..8 {
        let image = dark.render(100).expect("frames should render");
        means.push((mean(&parts(&image)), dark.probes_rest()));
    }
    drop(dark);
    let mut lit = room(POWER, false).expect("there is a GPU");
    show_bounced_light_at_once(&mut lit);
    let expected = mean(&settled(&mut lit));
    println!("{means:?}, at once {expected}");
    let arrived = means.last().expect("pictures").0;
    assert!(
        (arrived - expected).abs() < 0.01 * expected,
        "{arrived}, not {expected}"
    );
}

#[test]
fn req_rnd_105_a_scene_can_ask_for_light_that_changes_at_once() {
    let mut renderer = require_gpu!(room(POWER, false));
    let settings = SceneBouncedLight {
        largest_step: 0.0,
        ..Default::default()
    };
    renderer.world_mut().insert_resource(settings);
    let on = settled(&mut renderer);
    set_lamp(&mut renderer, 0.0);
    let (step, _, _) = watch(&mut renderer, on, 10);
    assert!(step > 3.0 * LARGEST_STEP, "{step}");
}

// Without a wait the first light comes at once. A probe that comes into use after it, as one that
// had to leave a wall, starts from the light that is shown around it. Where no other probe sees a
// place, that is not the light that the place had: some parts still change at once then, in the
// first quarter of a second. Without the start there are more than 170.
#[test]
fn req_rnd_105_a_probe_that_comes_into_use_starts_from_the_light_around_it() {
    let mut renderer = require_gpu!(room(POWER, false));
    let mut last = parts(&renderer.render(8).expect("frames should render"));
    let mut at_once = Vec::new();
    for _ in 0..40 {
        let now = parts(&renderer.render(1).expect("a frame should render"));
        let steps = last.iter().zip(&now).map(|(a, b)| (a - b).abs());
        at_once.push(steps.filter(|step| *step > LARGEST_STEP).count());
        last = now;
    }
    assert!(at_once.iter().sum::<usize>() < 60, "{at_once:?}");
    assert_eq!(at_once[12..].iter().sum::<usize>(), 0, "{at_once:?}");
}

// Issue #1322. In a room with white walls the light bounces many times, and probes that go by what
// the others knew before give it back to each other for good.
#[test]
fn req_rnd_105_a_white_room_goes_dark_when_its_lamp_goes_off() {
    let mut renderer = require_gpu!(room_of(0.8, 0.2 * POWER, false));
    let lit = mean(&settled(&mut renderer));
    set_lamp(&mut renderer, 0.0);
    let brightest = [120, 120, 120, 400].map(|frames| {
        let image = renderer.render(frames).expect("frames should render");
        parts(&image).into_iter().fold(0.0, f32::max)
    });
    println!("white room: lit {lit}, then the brightest part {brightest:?}");
    assert!(
        lit > 100.0 && brightest[2] <= 1.0,
        "{lit}, then {brightest:?}"
    );
}

// The volume needs larger buffers, and its probes know nothing yet.
#[test]
fn req_rnd_105_a_volume_that_comes_while_the_light_changes_makes_no_step() {
    let mut renderer = require_gpu!(room(POWER, false));
    let on = settled(&mut renderer);
    set_lamp(&mut renderer, 0.0);
    let (before, _, last) = watch(&mut renderer, on, 20);
    let around = ProbeVolume::new(6.0, 5.0, 6.0).with_spacing(0.5);
    let place = Transform::from_position(Vec3::Y * 3.0);
    renderer.world_mut().spawn((place, around));
    let (step, at, last) = watch(&mut renderer, last, 400);
    println!("volume: {before} before it, then {step} in {at}");
    assert!(
        before <= LARGEST_STEP && step <= LARGEST_STEP,
        "{before}, {step} in {at}"
    );
    assert!(mean(&last) < 2.0, "{}", mean(&last));
}

// REQ-RND-102: the ball belongs to no lamp, also while one is carried past it.
#[test]
fn req_rnd_102_a_lamp_that_is_carried_past_a_glowing_ball_does_not_take_its_light() {
    let mut renderer = require_gpu!(room(0.1, true));
    let carry = |renderer: &mut HeadlessRenderer, along: f32| {
        let world = renderer.world_mut();
        let mut lamps = world.query::<(&mut Transform, &PointLight)>();
        for (mut transform, _) in lamps.iter_mut(world) {
            transform.position = Vec3::new(-1.8, 2.45, 1.0 + along);
        }
    };
    carry(&mut renderer, -1.5);
    let before = settled(&mut renderer);
    let mut last = before.clone();
    let mut largest = 0.0_f32;
    for frame in 0..=120 {
        // It rests at the ball for a second.
        let along = if frame < 60 { frame as f32 / 40.0 } else { 1.5 };
        carry(&mut renderer, along - 1.5);
        let (step, _, now) = watch(&mut renderer, last, 1);
        largest = largest.max(step);
        last = now;
    }
    let (before, after) = (mean(&before), mean(&last));
    println!("carried: {before}, then {after}, largest step {largest}");
    assert!(before > 50.0 && (after - before).abs() < 2.0);
    assert!(largest <= LARGEST_STEP, "{largest}");
}
