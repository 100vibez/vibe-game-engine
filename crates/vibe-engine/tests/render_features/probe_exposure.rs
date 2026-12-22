//! The bounced light when the exposure of the camera changes: the probes keep it apart from
//! the exposure, so that what they measured before goes on being right (ADR-0140).

use vibe_engine::core::Transform;
use vibe_engine::ecs::{Entity, With};
use vibe_engine::math::Vec3;
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::{
    AmbientLight, Camera, CameraExposure, IndirectLight, Material, Mesh, RenderConfig, SpotLight,
};

use crate::common::*;
use crate::probe_material::{cube, record, region, room, settle, with_probes, Run, GREY};

/// The exposures of two levels of the demo, a room and a yard: 55.7 times apart.
const DARK: f32 = 7.2;
const SUNNY: f32 = 13.0;
/// The lamp of the room at exposure `DARK`, brighter by what that exposure takes away.
const EXPOSED: f32 = 170.0;
/// How far the bounced light may be from what it is at rest.
const FEW_PER_CENT: f32 = 0.03;

/// The room of REQ-RND-080, lit for a camera with an exposure.
fn exposed_room(ev100: f32) -> TestScene {
    let mut scene = room(GREY, None);
    let lamp = scene.doc.entities.iter_mut().find(|e| e.name == "Lamp");
    let lamp = lamp.expect("the room has its lamp");
    let light = SpotLight::new(Vec3::NEG_Y, Vec3::ONE, 10.0, 0.6).with_intensity(40.0 * EXPOSED);
    let data = vibe_engine::scene::ComponentData::from_value(&light).expect("a light is data");
    lamp.components.insert("SpotLight".to_string(), data);
    scene.exposed(ev100);
    scene
}

fn set_exposure(renderer: &mut HeadlessRenderer, ev100: f32) {
    let world = renderer.world_mut();
    let mut cameras = world.query_filtered::<&mut CameraExposure, With<Camera>>();
    for mut exposure in cameras.iter_mut(world) {
        exposure.ev100 = ev100;
    }
}

/// The room with the exposure `from`, at rest; then `to`, together with a new scene of the
/// rays: a cube outside of the room, which changes none of its light.
fn passage(from: f32, to: f32) -> Option<Run> {
    let scene = exposed_room(from);
    let mut renderer = with_probes(&scene)?;
    let change = |renderer: &mut HeadlessRenderer| {
        set_exposure(renderer, to);
        cube(renderer, Vec3::new(0.0, 6.0, 0.0));
    };
    Some(record(&scene, &mut renderer, change, |_, _| {}))
}

/// The bounced light in the first frame, and the farthest of all frames from it at rest, as
/// parts of its value at rest.
fn parts(run: &Run) -> (f32, f32) {
    let off = |v: &f32| (v / run.after - 1.0).abs();
    let farthest = run.frames.iter().map(off).fold(0.0, f32::max);
    (run.frames[0] / run.after, farthest)
}

// ADR-0140: the exposure changes together with the scene of the rays. In the first frame and
// while the picture passes from the older probes, the bounced light is as with the same change
// of the scene at one exposure.
#[test]
fn the_bounced_light_follows_the_exposure_at_once_while_it_passes_from_older_probes() {
    let (first_alone, alone) = parts(&require_gpu!(passage(SUNNY, SUNNY)));
    for (from, to) in [(DARK, SUNNY), (SUNNY, DARK)] {
        let (first, farthest) = parts(&passage(from, to).expect("there is a GPU"));
        println!("EV {from} to {to}: first {first}, at most {farthest} off");
        println!("the scene alone: first {first_alone}, at most {alone} off");
        assert!((first / first_alone - 1.0).abs() < FEW_PER_CENT);
        assert!(farthest < alone + FEW_PER_CENT);
    }
}

// ADR-0140: a change of the exposure alone starts no passage. What the probes measured before
// is right at once as well. The probes then follow it as a change of the light, with the few
// per cent of noise of that.
#[test]
fn the_bounced_light_follows_a_change_of_the_exposure_alone_at_once() {
    let scene = exposed_room(DARK);
    let mut renderer = require_gpu!(with_probes(&scene));
    settle(&mut renderer);
    let before = region(&scene, &mut renderer);
    set_exposure(&mut renderer, SUNNY);
    let ratio = CameraExposure::new(SUNNY).exposure() / CameraExposure::new(DARK).exposure();
    let mut off = |_| (region(&scene, &mut renderer) / (before * ratio) - 1.0).abs();
    let seen: Vec<f32> = (0..60).map(&mut off).collect();
    let farthest = seen.iter().copied().fold(0.0, f32::max);
    println!(
        "the exposure alone: {} off in the first frame, at most {farthest}",
        seen[0]
    );
    assert!(seen[0] < FEW_PER_CENT, "{} off in the first frame", seen[0]);
    assert!(farthest < 2.0 * FEW_PER_CENT, "{farthest} off");
}

/// A renderer of the room under a bright sky, whose light does not get into it.
fn under_a_sky(scene: &TestScene) -> Option<HeadlessRenderer> {
    let mut config = RenderConfig::default();
    config.indirect_light = IndirectLight::Probes;
    config.debug.uniform_sky = Some(1.0);
    let mut renderer = scene.renderer(&config)?;
    renderer.world_mut().insert_resource(AmbientLight {
        color: Vec3::ZERO,
        intensity: 0.0,
    });
    Some(renderer)
}

fn dim_the_lamp(renderer: &mut HeadlessRenderer) {
    let world = renderer.world_mut();
    let mut lamps = world.query::<&mut SpotLight>();
    for mut lamp in lamps.iter_mut(world) {
        lamp.intensity *= 0.02;
    }
}

// ADR-0140: another scene takes the place of a bright one, a dark room in the same place. No
// frame shows the light of the scene before, or the sky that the room keeps out, and the light
// of the room is there soon.
#[test]
fn another_scene_shows_neither_the_light_of_the_scene_before_nor_the_sky() {
    let scene = room(GREY, None);
    let mut renderer = require_gpu!(under_a_sky(&scene));
    let change = |renderer: &mut HeadlessRenderer| {
        dim_the_lamp(renderer);
        cube(renderer, Vec3::new(2.0, 0.4, -2.0));
        renderer.hand_over_scene();
    };
    let run = record(&scene, &mut renderer, change, |_, _| {});
    let parts: Vec<f32> = run.frames.iter().map(|v| v / run.after).collect();
    let highest = parts.iter().copied().fold(0.0, f32::max);
    println!(
        "before {} times it, highest {highest}, {parts:.2?}",
        run.before / run.after
    );
    assert!(run.before > 20.0 * run.after, "the scene before is bright");
    assert!(highest < 1.1, "a frame shows {highest} times the light");
    // From here on the probes average, as after any beginning anew.
    let later = parts[29..].iter().copied().fold(f32::MAX, f32::min);
    assert!(later > 0.8, "{later} of the light after 30 frames");
}

/// Puts every surface `by` further along x as a new one in place of the old, as another scene
/// brings its own: a surface that moves is not in the scene of the rays for a while.
fn build_the_room_anew(renderer: &mut HeadlessRenderer, by: f32) {
    let world = renderer.world_mut();
    let mut surfaces = world.query::<(Entity, &Transform, &Mesh, &Material)>();
    let old: Vec<_> = surfaces
        .iter(world)
        .map(|(entity, place, mesh, material)| (entity, *place, mesh.clone(), material.clone()))
        .collect();
    for (entity, mut place, mesh, material) in old {
        world.despawn(entity);
        place.position.x += by;
        world.spawn((place, mesh, material));
    }
}

// ADR-0140: the scene before lay somewhere else, so that its probes and their grid do not
// reach the closed room that takes its place. The room does not show the sky, also in the
// frames before its own probes are there.
#[test]
fn another_scene_in_another_place_does_not_show_the_sky() {
    let scene = room(GREY, None);
    let mut renderer = require_gpu!(under_a_sky(&scene));
    build_the_room_anew(&mut renderer, 40.0);
    let change = |renderer: &mut HeadlessRenderer| {
        build_the_room_anew(renderer, -40.0);
        renderer.hand_over_scene();
    };
    let run = record(&scene, &mut renderer, change, |_, _| {});
    let parts: Vec<f32> = run.frames.iter().map(|v| v / run.after).collect();
    let highest = parts.iter().copied().fold(0.0, f32::max);
    println!("another place: highest {highest}, {:.2?}", &parts[..40]);
    assert!(highest < 1.1, "a frame shows {highest} times the light");
}
