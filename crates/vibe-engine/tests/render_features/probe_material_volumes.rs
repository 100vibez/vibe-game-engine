//! The passage from older probes when the volumes of probes change with it (ADR-0140): the
//! buffers of the probes grow in the frame that starts it or while it runs, or a volume is
//! taken away while it runs. The copy is read throughout, and the picture once the probes
//! rest is that of a fresh start of the last scene.

use vibe_engine::core::Transform;
use vibe_engine::ecs::Entity;
use vibe_engine::math::Vec3;
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::ProbeVolume;

use crate::common::*;
use crate::probe_material::*;

/// Frames from the growth of the buffers in which the copy has to be read: had it been lost,
/// the region would jump by most of its change in one frame, since early in the passage the
/// picture still comes mostly from the copy.
const AROUND: usize = 12;
/// The largest part of the whole change that the region may make from one frame to the next
/// there. By its weight, a passage moves at most 0.6 / 29 of the change a frame.
const STEP: f32 = 0.5;

/// A volume that covers the inside of the room: 2025 probes.
fn volume(renderer: &mut HeadlessRenderer) -> Entity {
    let place = Transform::from_position(Vec3::new(0.0, 1.5, 0.0));
    let around = ProbeVolume::new(6.0, 3.0, 6.0).with_spacing(0.5);
    renderer.world_mut().spawn((place, around))
}

/// The picture once the probes rest, of the grey room that had a volume for `frames` frames
/// from the first, and then had it taken away; with the volume always if `frames` is `None`.
fn fresh_with_volume(frames: Option<u32>) -> image::RgbaImage {
    let mut renderer = with_probes(&room(GREY, None)).expect("there is a GPU");
    let around = volume(&mut renderer);
    if let Some(frames) = frames {
        renderer.run(frames).expect("frames should render");
        assert!(renderer.world_mut().despawn(around));
    }
    settle(&mut renderer);
    renderer.render(1).expect("a frame should render")
}

/// The run ends as a fresh start of its last scene, and the copy was read while the volumes
/// changed in frame `changed`: no flash, and no jump.
fn assert_passes(label: &str, run: &Run, fresh: &image::RgbaImage, changed: usize) {
    let part = differing(&run.picture, fresh);
    let step = run.largest_step(changed.saturating_sub(2)..changed + AROUND);
    let rise = run.rise();
    println!(
        "{label}: {} frames, rise {:+.2} %, largest step {:.1} % of the change from frame \
         {changed}, {:.3} % of the pixels differ from a fresh start",
        run.frames.len(),
        rise * 100.0,
        step * 100.0,
        part * 100.0
    );
    let finite = run.frames.iter().all(|v| v.is_finite());
    assert!(finite, "{label}: {:?}", run.frames);
    assert!(
        rise <= RISE,
        "{label}: the region rose {:.2} %",
        rise * 100.0
    );
    assert!(step < STEP, "{label}: a step of {:.1} %", step * 100.0);
    assert!(part <= DIFFERENT, "{label}: {:.3} % differ", part * 100.0);
}

/// A run of a change of colour, with a first volume in frame `grown`, which makes the buffers
/// of the probes grow. Frame 1 is that of the change, which starts the passage.
fn grown_in(grown: usize) -> Option<Run> {
    let red = room(RED, None);
    let grey = matte(GREY.x, GREY.y, GREY.z);
    let mut renderer = with_probes(&red)?;
    let change = |renderer: &mut HeadlessRenderer| {
        edit(&red, renderer, "Floor", &grey);
        if grown == 1 {
            volume(renderer);
        }
    };
    let then = |frame: usize, renderer: &mut HeadlessRenderer| {
        if frame == grown && grown > 1 {
            volume(renderer);
        }
    };
    Some(record(&red, &mut renderer, change, then))
}

// The first volume makes the buffers grow. In the frame where the change of colour starts the
// passage, the copy is taken from the buffers that were replaced; in frame 10 of the passage,
// the copy is moved into the new buffers. Both runs end as the same scene, so they are
// compared with one fresh start.
#[test]
fn the_buffers_grow_in_the_frame_that_starts_the_passage_and_during_it() {
    let with_the_colour = require_gpu!(grown_in(1));
    let fresh = fresh_with_volume(None);
    assert_passes("grown with the colour", &with_the_colour, &fresh, 1);
    let during = grown_in(10).expect("there is a GPU");
    assert_passes("grown during the passage", &during, &fresh, 10);
}

// A volume taken away in frame 10 of the passage: the copy keeps its volumes, the probes
// being measured have none, and surfaces go on reading volumes.
#[test]
fn a_volume_taken_away_during_the_passage() {
    let red = room(RED, None);
    let grey = matte(GREY.x, GREY.y, GREY.z);
    let mut renderer = require_gpu!(with_probes(&red));
    let around = volume(&mut renderer);
    let change = |renderer: &mut HeadlessRenderer| edit(&red, renderer, "Floor", &grey);
    let then = |frame: usize, renderer: &mut HeadlessRenderer| {
        if frame == 10 {
            assert!(renderer.world_mut().despawn(around));
        }
    };
    let run = record(&red, &mut renderer, change, then);
    let fresh = fresh_with_volume(Some(10));
    assert_passes("volume taken away", &run, &fresh, 10);
}
