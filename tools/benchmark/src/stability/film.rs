//! Draws the frames of a walk and compares each with the one before.

use image::RgbaImage;
use serde::Serialize;
use vibe_engine::core::{Parent, Transform};
use vibe_engine::ecs::Entity;
use vibe_engine::math::{Mat4, Quat, Vec3};
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::Camera;

use super::compare::{self, Frame};
use super::findings::{self, Flicker, Jump, Plain};
use super::walks::{Begin, Walk};

/// Frames in which what remembers earlier frames settles, besides the probes.
const SETTLED: u32 = 120;
/// The probes of a scene rest after fewer frames than these.
const AT_MOST: u32 = 5_000;

/// What was found along a walk.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Found {
    /// Frames that were drawn before the first one that counts.
    pub waited: u32,
    pub plain: Plain,
    /// The largest first.
    pub jumps: Vec<Jump>,
    pub flicker: Flicker,
}

/// Walks through the scene of a renderer. `before` may change the world before a frame is
/// drawn, and `after` gets its picture.
pub fn film(
    renderer: &mut HeadlessRenderer,
    walk: &Walk,
    mut before: impl FnMut(usize, &mut HeadlessRenderer),
    mut after: impl FnMut(usize, &RgbaImage) -> Result<(), String>,
) -> Result<Found, String> {
    let (place, camera) = take_camera(renderer)?;
    let mut waited = wait(renderer, walk, place)?;
    if walk.new_scene {
        renderer.hand_over_scene();
        if walk.begin == Begin::Shown {
            waited += renderer.measure_light()?;
        }
    }
    let mut across = 0;
    let mut last: Option<Frame> = None;
    let mut changes = Vec::new();
    for i in 0..walk.frames {
        let (position, rotation) = walk.camera(i, place);
        renderer.move_camera(position, rotation);
        before(i, renderer);
        let picture = renderer.render(1)?;
        after(i, &picture)?;
        let (width, height) = (picture.width() as usize, picture.height() as usize);
        let projection = camera.projection_matrix(width as f32 / height as f32);
        let frame = Frame {
            width,
            height,
            pixels: picture.into_raw(),
            depth: renderer.depth()?,
            view_projection: projection * view_from(position, rotation),
        };
        across = compare::parts(width, height).0;
        changes.extend(last.map(|last| compare::changes(&last, &frame)));
        last = Some(frame);
    }
    Ok(Found {
        waited,
        plain: findings::plain(&changes, across),
        jumps: findings::jumps(&changes, across),
        flicker: findings::flicker(&changes, across),
    })
}

fn view_from(position: Vec3, rotation: Quat) -> Mat4 {
    Mat4::from_rotation_translation(rotation, position).inverse()
}

/// The camera that the scene is drawn from, and where it is in the world. A camera that
/// another entity carries is taken from it, so that it can be moved in the world.
fn take_camera(renderer: &mut HeadlessRenderer) -> Result<((Vec3, Quat), Camera), String> {
    let world = renderer.world_mut();
    let mut cameras = world.query::<(Entity, &Camera)>();
    let active: Vec<_> = cameras
        .iter(world)
        .filter(|(_, camera)| camera.is_active)
        .map(|(entity, camera)| (entity, camera.clone()))
        .collect();
    let [(entity, camera)] = active.as_slice() else {
        return Err(format!("{} active cameras instead of one", active.len()));
    };
    let mut place = Mat4::IDENTITY;
    let mut next = Some(*entity);
    while let Some(entity) = next {
        if let Some(own) = world.get::<Transform>(entity) {
            place = own.to_matrix() * place;
        }
        next = world.get::<Parent>(entity).map(|parent| parent.0);
    }
    world.remove::<Parent>(*entity);
    let (_, rotation, position) = place.to_scale_rotation_translation();
    Ok(((position, rotation), camera.clone()))
}

/// Draws the frames that do not count, and returns how many.
fn wait(renderer: &mut HeadlessRenderer, walk: &Walk, scene: (Vec3, Quat)) -> Result<u32, String> {
    if walk.set_from.is_some() && matches!(walk.begin, Begin::First | Begin::After(0)) {
        return Err(format!(
            "{}: `set_from` needs frames before the walk",
            walk.name
        ));
    }
    let (start, rotation) = walk.camera(0, scene);
    renderer.move_camera(walk.set_from.unwrap_or(start), rotation);
    let mut waited = match walk.begin {
        Begin::First => return Ok(0),
        Begin::After(0) => return Ok(0),
        Begin::After(frames) => frames,
        Begin::Shown => return renderer.measure_light(),
        Begin::Rested => SETTLED,
    };
    renderer.run(waited)?;
    while walk.begin == Begin::Rested && renderer.probes_rest() == Some(false) {
        if waited >= AT_MOST {
            return Err(format!("the probes do not rest after {waited} frames"));
        }
        renderer.run(1)?;
        waited += 1;
    }
    Ok(waited)
}

#[cfg(test)]
mod tests {
    use vibe_engine::ecs::With;
    use vibe_engine::renderer::{PointLight, RenderConfig, Smoothing};

    use super::super::gpu_driver;
    use super::super::street::street;
    use super::*;

    const SIZE: (u32, u32) = (480, 270);

    fn renderer() -> Option<HeadlessRenderer> {
        let config = RenderConfig {
            smoothing: Smoothing::Temporal,
            ..Default::default()
        };
        gpu_driver::open(|| HeadlessRenderer::new(street(), config, SIZE.0, SIZE.1))
    }

    /// The street with the settings that its walks have, small.
    fn renderer_of_the_file() -> Option<HeadlessRenderer> {
        let settings = include_str!("../../stability/street-render.json");
        let settings = serde_json::from_str(settings).expect("render settings");
        let config = walk().choices(&settings).expect("choices").config();
        gpu_driver::open(|| HeadlessRenderer::new(street(), config, SIZE.0, SIZE.1))
    }

    /// Ten times as fast as a person: about ten pixels in a frame at the sides. A picture that
    /// is searched in the wrong place, by the field of view or by half a pixel, shows here.
    #[test]
    fn a_fast_walk_finds_the_places_of_the_frame_before() {
        let config = RenderConfig::default();
        let make = || HeadlessRenderer::new(street(), config, SIZE.0, SIZE.1);
        let Some(mut renderer) = gpu_driver::open(make) else {
            return;
        };
        let mut walk = walk();
        (walk.ahead, walk.turning) = (14.0, 60.0);
        let found = film(&mut renderer, &walk, |_, _| {}, |_, _| Ok(())).expect("a film");
        let plain = &found.plain;
        assert!(plain.least_compared.1 > 0.9, "{plain:?}");
        // 0.044 here. With a picture that is 5 % too wide it is 0.083, and with half a pixel
        // too low 0.46.
        assert!(found.flicker.parts < 0.06, "{:?}", found.flicker);
    }

    #[test]
    fn the_street_with_its_own_settings_gives_the_same_numbers_twice() {
        let mut found = Vec::new();
        for _ in 0..2 {
            let Some(mut renderer) = renderer_of_the_file() else {
                return;
            };
            let mut walk = walk();
            (walk.ahead, walk.begin) = (1.4, Begin::First);
            let one = film(&mut renderer, &walk, |_, _| {}, |_, _| Ok(()));
            found.push(one.expect("a film"));
        }
        assert_eq!(found[0], found[1]);
        assert!(
            found[0].plain.least_compared.1 > 0.9,
            "{:?}",
            found[0].plain
        );
        assert_eq!(found[0].waited, 0);
    }

    /// A game shows no picture before the light was measured, also after a change of scene.
    #[test]
    fn a_walk_can_begin_with_the_first_picture_that_a_game_shows() {
        let mut steps = Vec::new();
        for (begin, new_scene) in [
            (Begin::First, false),
            (Begin::Shown, false),
            (Begin::Shown, true),
        ] {
            let Some(mut renderer) = renderer_of_the_file() else {
                return;
            };
            let mut walk = walk();
            (walk.begin, walk.new_scene, walk.ahead, walk.turning) = (begin, new_scene, 0.0, 0.0);
            let found = film(&mut renderer, &walk, |_, _| {}, |_, _| Ok(())).expect("a film");
            assert_eq!(found.waited > 0, begin == Begin::Shown);
            steps.push(found.plain.largest_step_of_all.1.abs());
        }
        assert!(steps[0] > 2.0, "{steps:?}");
        assert!(steps[1] < 0.5 && steps[2] < 0.5, "{steps:?}");
    }

    fn walk() -> Walk {
        let json = r#"{"name": "along", "frames": 24, "ahead": 0.7, "turning": 1.5,
            "begin": {"after": 40}}"#;
        serde_json::from_str(json).expect("a walk")
    }

    #[test]
    fn a_walk_without_a_jump_has_none_and_the_same_numbers_twice() {
        let mut found = Vec::new();
        for _ in 0..2 {
            let Some(mut renderer) = renderer() else {
                return;
            };
            let one = film(&mut renderer, &walk(), |_, _| {}, |_, _| Ok(()));
            found.push(one.expect("a film"));
        }
        assert_eq!(found[0], found[1]);
        assert_eq!(found[0].jumps, []);
        assert_eq!(found[0].waited, 40);
        assert!(found[0].flicker.pixels > 0.0, "{:?}", found[0].flicker);
    }

    #[test]
    fn a_lamp_that_is_lit_in_one_frame_is_found_in_its_frame_and_place() {
        let Some(mut renderer) = renderer() else {
            return;
        };
        let place = Vec3::new(1.5, 0.6, -1.0);
        let light = |frame, renderer: &mut HeadlessRenderer| {
            if frame == 11 {
                let lamp = PointLight::new(Vec3::ONE, 5.0).with_intensity(50.0);
                let _ = renderer
                    .world_mut()
                    .spawn((Transform::from_position(place), lamp));
            }
        };
        let mut pictures = 0;
        let count = |_, picture: &RgbaImage| {
            assert_eq!(picture.dimensions(), SIZE);
            pictures += 1;
            Ok(())
        };
        let found = film(&mut renderer, &walk(), light, count).expect("a film");
        assert_eq!(found.plain.largest_step.frame, 11);
        assert_eq!(found.plain.largest_step_of_all.0, 11);
        let first = found.jumps.first().expect("a jump");
        assert_eq!(first.frame, 11, "{first:?}");
        assert!(first.step > 5.0, "{first:?}");
        // The ground below the lamp is 13 degrees below the middle of the picture, and the lamp
        // 17 degrees to the right of it.
        let [left, top, right, bottom] = first.place;
        let (x, y) = (312, 191);
        assert!((left..right).contains(&x), "{first:?}");
        assert!((top..bottom).contains(&y), "{first:?}");
        assert_eq!(pictures, 24);
    }

    /// A camera that a player carries, after one that is off.
    #[test]
    fn the_active_camera_is_moved_in_the_world_though_it_has_a_parent() {
        let Some(mut renderer) = renderer() else {
            return;
        };
        let world = renderer.world_mut();
        let mut cameras = world.query_filtered::<Entity, With<Camera>>();
        let camera = cameras.iter(world).next().expect("a camera");
        let mut off = Camera::perspective(20.0, 1.0, 10.0);
        off.is_active = false;
        let _ = world.spawn((Transform::from_position(Vec3::Y * 50.0), off));
        let before = world.get::<Transform>(camera).expect("a place").position;
        let shift = Vec3::new(3.0, 1.0, 0.0);
        let player = world.spawn((Transform::from_position(shift),));
        world.insert(camera, Parent(player));
        let ((position, _), lens) = take_camera(&mut renderer).expect("a camera");
        assert_eq!(position, before + shift);
        assert!(lens.is_active);
        let world = renderer.world_mut();
        assert!(world.get::<Parent>(camera).is_none());
    }

    #[test]
    fn a_place_to_be_set_from_needs_frames_before_the_walk() {
        let Some(mut renderer) = renderer() else {
            return;
        };
        let mut walk = walk();
        walk.set_from = Some(Vec3::ZERO);
        walk.begin = Begin::First;
        assert!(film(&mut renderer, &walk, |_, _| {}, |_, _| Ok(())).is_err());
    }
}
