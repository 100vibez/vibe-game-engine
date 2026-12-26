//! The indirect light when the colour or the glow of still surfaces changes: it passes from
//! the old light to the new one without a flash (REQ-RND-080, ADR-0140).
//!
//! Each run lets the probes rest, makes the change, and records the region of the criteria
//! in every frame until the probes rest again. The first frames after the change take the
//! time of a game's frame, so that the new scene of the rays arrives as it does in a game.

use std::time::{Duration, Instant};

use vibe_engine::core::Transform;
use vibe_engine::ecs::Entity;
use vibe_engine::math::Vec3;
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::{AmbientLight, IndirectLight, Material, Mesh, RenderConfig, SpotLight};
use vibe_engine::scene::{ComponentData, SceneBuilderExt, SceneDocument, SceneEdit, SceneSpawner};

use crate::common::*;

/// Frames after the change that are recorded at least.
const AT_LEAST: usize = 120;
/// Frames within which the probes rest, from the first frame or from a change. Each probe is
/// measured 100 times, 1024 probes a frame: the grid of the room and a volume around it have
/// 3179 + 2025 probes, 600 frames, and a change of the volumes during a passage begins them
/// all anew once more.
pub(crate) const REST_WITHIN: usize = 1500;
/// Frames after the change that take the time of a frame at 60 frames a second.
const PACED: usize = 150;
const FRAME_TIME: Duration = Duration::from_micros(16_667);
pub(crate) const GREY: Vec3 = Vec3::new(0.6, 0.6, 0.6);
pub(crate) const RED: Vec3 = Vec3::new(0.6, 0.25, 0.15);
/// The intensity of the glowing panel, as in REQ-RND-020, criterion 4.
const GLOW: f32 = 5.0;
/// Where the region of the criteria is seen: low on the back wall, which only bounced light
/// reaches.
const REGION: Vec3 = Vec3::new(1.2, 0.6, -3.0);
/// How far the region may rise above the larger of its values before and after.
pub(crate) const RISE: f32 = 0.03;
/// Part of the pixels that may differ by more than one step of 8 bits (criterion 4, and
/// REQ-RND-071, criterion 1).
pub(crate) const DIFFERENT: f32 = 0.005;
const CUBE_FIRST: Vec3 = Vec3::new(2.0, 0.4, -2.0);
const CUBE_LAST: Vec3 = Vec3::new(-2.0, 0.4, -2.0);

/// The closed room of REQ-RND-080, with the floor in `floor` and, if asked, the panel with
/// that glow.
pub(crate) fn room(floor: Vec3, panel: Option<f32>) -> TestScene {
    let mut scene = TestScene::new(Vec3::new(0.0, 1.6, 2.7), Vec3::new(0.0, 1.4, -3.0));
    scene.sun(sun_light().with_intensity(0.0));
    scene
        .doc
        .spawn("Floor")
        .position_vec(Vec3::new(0.0, -0.25, 0.0))
        .scale(7.0, 0.5, 7.0)
        .mesh_cube()
        .material(matte(floor.x, floor.y, floor.z))
        .build();
    for (place, size) in [
        (Vec3::new(0.0, 3.25, 0.0), Vec3::new(7.0, 0.5, 7.0)),
        (Vec3::new(-3.25, 1.5, 0.0), Vec3::new(0.5, 4.0, 7.0)),
        (Vec3::new(3.25, 1.5, 0.0), Vec3::new(0.5, 4.0, 7.0)),
        (Vec3::new(0.0, 1.5, -3.25), Vec3::new(7.0, 4.0, 0.5)),
        (Vec3::new(0.0, 1.5, 3.25), Vec3::new(7.0, 4.0, 0.5)),
    ] {
        scene.cube(place, size, matte(0.7, 0.7, 0.7));
    }
    if let Some(glow) = panel {
        scene
            .doc
            .spawn("Panel")
            .position_vec(Vec3::new(1.5, 0.01, -2.0))
            .scale(1.0, 0.02, 1.0)
            .mesh_cube()
            .material(glowing(Vec3::ONE, glow))
            .build();
    }
    let lamp = SpotLight::new(Vec3::NEG_Y, Vec3::ONE, 10.0, 0.6).with_intensity(40.0);
    scene
        .doc
        .spawn("Lamp")
        .position_vec(Vec3::new(0.0, 2.5, 0.0))
        .component("SpotLight", &lamp)
        .build();
    scene
}

/// A renderer of the room with probes, without sky and ambient light. `None` without a GPU.
pub(crate) fn with_probes(scene: &TestScene) -> Option<HeadlessRenderer> {
    let mut config = RenderConfig::default();
    config.indirect_light = IndirectLight::Probes;
    config.debug.uniform_sky = Some(0.0);
    let mut renderer = scene.renderer(&config)?;
    renderer.world_mut().insert_resource(AmbientLight {
        color: Vec3::ZERO,
        intensity: 0.0,
    });
    Some(renderer)
}

/// A still cube of 0.8 m, matte grey.
pub(crate) fn cube(renderer: &mut HeadlessRenderer, place: Vec3) -> Entity {
    let transform = Transform {
        position: place,
        scale: Vec3::splat(0.8),
        ..Default::default()
    };
    let world = renderer.world_mut();
    world.spawn((transform, Mesh::cube(), matte(0.7, 0.7, 0.7)))
}

/// A change of the material of an entity of the scene as it was loaded, as the editor sends
/// it during Play.
pub(crate) fn edit(
    scene: &TestScene,
    renderer: &mut HeadlessRenderer,
    name: &str,
    material: &Material,
) {
    edit_from(&scene.doc, renderer, name, material);
}

/// A change of the material of an entity of `now`, the scene as the game has it, which
/// returns the scene after it. An edit that changes nothing fails: it would test nothing.
pub(crate) fn edit_from(
    now: &SceneDocument,
    renderer: &mut HeadlessRenderer,
    name: &str,
    material: &Material,
) -> SceneDocument {
    let mut after = now.clone();
    let entity = after.entities.iter_mut().find(|e| e.name == name);
    let entity = entity.expect("the scene has the entity");
    let data = ComponentData::from_value(material).expect("a material is data");
    entity.components.insert("Material".to_string(), data);
    let change = SceneEdit::between(now, &after);
    assert!(!change.is_empty(), "the edit of {name} changes it");
    let warnings = SceneSpawner::apply_edit(renderer.world_mut(), &change, None);
    assert!(warnings.is_empty(), "{warnings:?}");
    after
}

/// The mean linear luminance, before exposure, of the 9 × 9 pixels of the region.
pub(crate) fn region(scene: &TestScene, renderer: &mut HeadlessRenderer) -> f32 {
    let image = renderer.render_hdr(1).expect("a frame should render");
    let (width, height) = image.dimensions();
    let (x, y) = scene.pixel(REGION, width, height);
    let mut sum = 0.0;
    for py in y - 4..=y + 4 {
        for px in x - 4..=x + 4 {
            let p = image.get_pixel(px, py);
            sum += luma(Vec3::new(p[0], p[1], p[2]));
        }
    }
    sum / 81.0
}

/// Whether the probes rest after the frames so far.
pub(crate) fn rests(renderer: &HeadlessRenderer) -> bool {
    renderer.probes_rest().expect("the renderer has probes")
}

/// Renders frames until the probes rest, at most [`REST_WITHIN`].
pub(crate) fn settle(renderer: &mut HeadlessRenderer) {
    for _ in 0..REST_WITHIN {
        renderer.run(1).expect("a frame should render");
        if rests(renderer) {
            return;
        }
    }
    panic!("the probes rest within {REST_WITHIN} frames");
}

/// The region before a change, in every frame after it until the probes rest again, and at
/// rest; and the picture at rest.
pub(crate) struct Run {
    pub(crate) before: f32,
    pub(crate) frames: Vec<f32>,
    pub(crate) after: f32,
    pub(crate) picture: image::RgbaImage,
    /// Whether the probes rested after each frame.
    pub(crate) rested: Vec<bool>,
}

impl Run {
    /// How far the region rose above the larger of its values before and after, at most.
    pub(crate) fn rise(&self) -> f32 {
        let top = self.before.max(self.after);
        self.frames.iter().fold(f32::MIN, |high, v| high.max(*v)) / top - 1.0
    }

    /// The largest change of the region from one frame to the next among `frames`, as a
    /// part of its whole change.
    pub(crate) fn largest_step(&self, frames: std::ops::Range<usize>) -> f32 {
        let seen = &self.frames[frames];
        let step = seen.windows(2).map(|pair| (pair[1] - pair[0]).abs());
        step.fold(0.0, f32::max) / (self.after - self.before).abs()
    }

    /// The part of its change that the region made in 30 frames.
    fn progress(&self) -> f32 {
        (self.frames[29] - self.before) / (self.after - self.before)
    }
}

/// Lets the probes rest, calls `change` in the frame of the change (frame 1) and `then` before
/// each frame after it, and records the region until the probes rest again.
pub(crate) fn record(
    scene: &TestScene,
    renderer: &mut HeadlessRenderer,
    change: impl FnOnce(&mut HeadlessRenderer),
    mut then: impl FnMut(usize, &mut HeadlessRenderer),
) -> Run {
    settle(renderer);
    let before = region(scene, renderer);
    assert!(rests(renderer), "the probes rest before the change");
    change(renderer);
    let start = Instant::now();
    let mut frames = Vec::new();
    let mut rested = Vec::new();
    while frames.len() < AT_LEAST || !rests(renderer) {
        assert!(
            frames.len() < REST_WITHIN,
            "the probes rest within {REST_WITHIN} frames"
        );
        then(frames.len() + 1, renderer);
        frames.push(region(scene, renderer));
        rested.push(rests(renderer));
        let due = start + FRAME_TIME * frames.len() as u32;
        if frames.len() <= PACED {
            std::thread::sleep(due.saturating_duration_since(Instant::now()));
        }
    }
    let after = region(scene, renderer);
    let picture = renderer.render(1).expect("a frame should render");
    Run {
        before,
        frames,
        after,
        picture,
        rested,
    }
}

/// A change of the floor's colour or of the panel's glow, shown at once as criterion 3 asks.
fn changed(scene: &TestScene, name: &'static str, to: Material) -> Option<Run> {
    let mut renderer = with_probes(scene)?;
    show_bounced_light_at_once(&mut renderer);
    let change = |renderer: &mut HeadlessRenderer| edit(scene, renderer, name, &to);
    Some(record(scene, &mut renderer, change, |_, _| {}))
}

/// Part of the pixels whose colour differs by more than one step.
pub(crate) fn differing(a: &image::RgbaImage, b: &image::RgbaImage) -> f32 {
    let pairs = a.pixels().zip(b.pixels());
    let steps = |(p, q): (&image::Rgba<u8>, &image::Rgba<u8>)| {
        (0..3).map(|c| p[c].abs_diff(q[c])).max().unwrap_or(0)
    };
    let count = pairs.filter(|pair| steps(*pair) > 1).count();
    count as f32 / (a.width() * a.height()) as f32
}

/// The picture once the probes rest.
fn at_rest(renderer: &mut HeadlessRenderer) -> image::RgbaImage {
    settle(renderer);
    renderer.render(1).expect("a frame should render")
}

/// The picture once the probes rest, of a scene that is as it is from the first frame.
fn fresh(scene: &TestScene, cube_at: Option<Vec3>) -> Option<image::RgbaImage> {
    let mut renderer = with_probes(scene)?;
    if let Some(place) = cube_at {
        cube(&mut renderer, place);
    }
    Some(at_rest(&mut renderer))
}

/// Criteria 1 to 3 for a run: no flash, a change large enough, and 40 % of it in 30 frames,
/// in its direction.
fn assert_passes(label: &str, run: &Run, brighter: bool) {
    let (rise, progress) = (run.rise(), run.progress());
    let size = (run.after - run.before).abs() / run.before;
    println!(
        "{label}: before {:.6} after {:.6} frames {} rise {:+.2} % progress at 30 frames {:.1} %",
        run.before,
        run.after,
        run.frames.len(),
        rise * 100.0,
        progress * 100.0
    );
    assert!(
        rise <= RISE,
        "{label}: the region rose {:.2} %",
        rise * 100.0
    );
    assert_eq!(
        run.after > run.before,
        brighter,
        "{label}: the direction of the change"
    );
    assert!(size >= 0.2, "{label}: the change is {:.1} %", size * 100.0);
    assert!(
        progress >= 0.4,
        "{label}: {:.1} % in 30 frames",
        progress * 100.0
    );
}

// REQ-RND-080, criteria 1, 3 and 4. The run from grey to red starts as the fresh start of the
// grey room that criterion 4 compares with, so its picture before the change is that one.
#[test]
fn req_rnd_080_a_change_of_the_colour_of_the_floor_passes_without_a_flash_to_a_fresh_start() {
    let red = room(RED, None);
    let to_grey = require_gpu!(changed(&red, "Floor", matte(GREY.x, GREY.y, GREY.z)));
    assert_passes("red to grey", &to_grey, true);

    let grey = room(GREY, None);
    let mut renderer = with_probes(&grey).expect("there is a GPU");
    let fresh = at_rest(&mut renderer);
    assert_ends_fresh("criterion 4", &to_grey, &fresh);

    let red = matte(RED.x, RED.y, RED.z);
    let change = |renderer: &mut HeadlessRenderer| edit(&grey, renderer, "Floor", &red);
    let to_red = record(&grey, &mut renderer, change, |_, _| {});
    assert_passes("grey to red", &to_red, false);
}

// REQ-RND-080, criteria 2 and 3
#[test]
fn req_rnd_080_a_change_of_the_glow_of_a_panel_passes_without_a_flash() {
    let off = room(GREY, Some(0.0));
    let run = require_gpu!(changed(&off, "Panel", glowing(Vec3::ONE, GLOW)));
    assert_passes("glow on", &run, true);
    let on = room(GREY, Some(GLOW));
    let run = changed(&on, "Panel", glowing(Vec3::ONE, 0.0)).expect("there is a GPU");
    assert_passes("glow off", &run, false);
}

/// The picture of a run at rest is that of a fresh start of its last scene.
fn assert_ends_fresh(label: &str, run: &Run, fresh: &image::RgbaImage) {
    let part = differing(&run.picture, fresh);
    println!("{label}: {:.3} % of the pixels differ", part * 100.0);
    assert!(
        part < DIFFERENT,
        "{label}: {:.3} % of the pixels differ",
        part * 100.0
    );
}

// REQ-RND-080, criterion 5, first and third run. Both end with the cube at the same place, so
// they are compared with one fresh start.
#[test]
fn req_rnd_080_a_cube_added_with_a_change_of_colour_ends_as_a_fresh_start() {
    let red = room(RED, None);
    let grey = matte(GREY.x, GREY.y, GREY.z);
    let mut renderer = require_gpu!(with_probes(&red));
    let change = |renderer: &mut HeadlessRenderer| {
        edit(&red, renderer, "Floor", &grey);
        cube(renderer, CUBE_FIRST);
    };
    let together = record(&red, &mut renderer, change, |_, _| {});
    let fresh = fresh(&room(GREY, None), Some(CUBE_FIRST)).expect("there is a GPU");
    assert_ends_fresh("added with the colour", &together, &fresh);

    let held = added_while_the_colour_is_held(&red, &grey);
    assert_ends_fresh("added while the colour was held", &held, &fresh);
}

// REQ-RND-080, criterion 5, second run
#[test]
fn req_rnd_080_a_cube_moved_with_a_change_of_colour_ends_as_a_fresh_start() {
    let red = room(RED, None);
    let grey = matte(GREY.x, GREY.y, GREY.z);
    let mut renderer = require_gpu!(with_probes(&red));
    let standing = cube(&mut renderer, CUBE_FIRST);
    let change = |renderer: &mut HeadlessRenderer| {
        edit(&red, renderer, "Floor", &grey);
        let world = renderer.world_mut();
        let mut place = world
            .get_mut::<Transform>(standing)
            .expect("the cube stands");
        place.position = CUBE_LAST;
    };
    let run = record(&red, &mut renderer, change, |_, _| {});
    let fresh = fresh(&room(GREY, None), Some(CUBE_LAST)).expect("there is a GPU");
    assert_ends_fresh("moved with the colour", &run, &fresh);
}

/// Criterion 5, third run: the cube is added while the scene of the change of colour is held
/// back, so that the two overlap.
fn added_while_the_colour_is_held(red: &TestScene, grey: &Material) -> Run {
    let mut renderer = with_probes(red).expect("there is a GPU");
    let mut held = Vec::new();
    let change = |renderer: &mut HeadlessRenderer| {
        renderer.hold_probe_scenes(true);
        edit(red, renderer, "Floor", grey);
    };
    // The cube comes in frame 2, while the scene of the change is held back; it is let in
    // after frame 20.
    let then = |frame: usize, renderer: &mut HeadlessRenderer| match frame {
        2 => {
            cube(renderer, CUBE_FIRST);
        }
        21 => renderer.hold_probe_scenes(false),
        3..=20 => held.push(rests(renderer)),
        _ => {}
    };
    let run = record(red, &mut renderer, change, then);
    // Held back, no scene arrives: the region stays as it was, and the probes do not rest.
    let still = run.frames[..20]
        .iter()
        .all(|v| (v / run.before - 1.0).abs() < 1e-3);
    println!("held: region still {still}, rest while held {held:?}");
    assert!(
        still && held.iter().all(|rest| !rest),
        "the hold kept the scene back"
    );
    run
}

/// Whether the probes rest after each of the next 30 frames.
fn resting(renderer: &mut HeadlessRenderer) -> Vec<bool> {
    let frame = |_| {
        renderer.run(1).expect("a frame should render");
        rests(renderer)
    };
    (0..30).map(frame).collect()
}

// REQ-RND-080, criterion 6. One run: before each later change the floor gets its first
// material back, so that each changes one value. The control, which ends the rest, is last.
#[test]
fn req_rnd_080_roughness_and_metalness_leave_the_probes_at_rest() {
    let grey = room(GREY, None);
    let first = matte(GREY.x, GREY.y, GREY.z);
    let (mut rough, mut metal) = (first.clone(), first.clone());
    rough.roughness = 0.2;
    metal.metallic = 1.0;
    let changes = [
        ("roughness", rough),
        ("metalness", metal),
        ("colour, the control", matte(RED.x, RED.y, RED.z)),
    ];
    let mut renderer = require_gpu!(with_probes(&grey));
    settle(&mut renderer);
    let mut now = grey.doc.clone();
    for (index, (label, material)) in changes.iter().enumerate() {
        if index > 0 {
            now = edit_from(&now, &mut renderer, "Floor", &first);
            let back = resting(&mut renderer);
            assert!(back.iter().all(|rest| *rest), "before {label}: {back:?}");
        }
        now = edit_from(&now, &mut renderer, "Floor", material);
        let resting = resting(&mut renderer);
        let all = resting.iter().all(|rest| *rest);
        println!("{label}: at rest in every frame after it: {all}");
        assert_eq!(all, !label.starts_with("colour"), "{label}: {resting:?}");
    }
}

// ADR-0140: changes in every frame, for longer than a passage, then none. Once the probes
// rest, the picture is that of a fresh start of the last scene.
#[test]
fn after_changes_in_every_frame_the_picture_is_that_of_a_fresh_start() {
    let red = room(RED, None);
    let grey = matte(GREY.x, GREY.y, GREY.z);
    let other = matte(RED.x, RED.y, RED.z);
    let mut renderer = require_gpu!(with_probes(&red));
    // Each edit is made from the scene as the game has it, so each changes the floor: grey in
    // the odd frames, red in the even ones, and grey in the last.
    let mut now = red.doc.clone();
    let then = |frame: usize, renderer: &mut HeadlessRenderer| {
        if frame <= CHANGES {
            let to = if frame.is_multiple_of(2) {
                &other
            } else {
                &grey
            };
            now = edit_from(&now, renderer, "Floor", to);
        }
    };
    let run = record(&red, &mut renderer, |_| {}, then);
    let fresh = fresh(&room(GREY, None), None).expect("there is a GPU");
    let resting = run.rested[..CHANGES].iter().filter(|rest| **rest).count();
    println!(
        "changes in every frame: rest after {} frames, at rest in {resting} of the {CHANGES} \
         frames of the changes",
        run.frames.len()
    );
    // Guards that the changes reached the probes: they never rested while the changes went
    // on, and the last one made every probe measure anew.
    assert_eq!(resting, 0, "the probes rested while the floor changed");
    let lower = CHANGES + MEASURED;
    assert!(run.frames.len() >= lower, "rest before frame {lower}");
    assert_ends_fresh("changes in every frame", &run, &fresh);
}

/// Frames with a change of the floor in the test of changes in every frame, from the first;
/// an odd number, so that the last makes it grey.
const CHANGES: usize = 131;
/// Frames in which each of the 3179 probes of the room is measured 100 times, 1024 a frame.
const MEASURED: usize = 400;
