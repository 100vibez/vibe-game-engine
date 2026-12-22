//! The bounced light when the exposure of the camera changes: the probes keep it apart from
//! the exposure, so that what they measured before goes on being right (ADR-0140).

use vibe_engine::ecs::With;
use vibe_engine::math::Vec3;
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::{Camera, CameraExposure};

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
    let light = vibe_engine::renderer::SpotLight::new(Vec3::NEG_Y, Vec3::ONE, 10.0, 0.6)
        .with_intensity(40.0 * EXPOSED);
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
