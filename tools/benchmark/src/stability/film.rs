//! Draws the frames of a walk and compares each with the one before.

use image::RgbaImage;
use serde::Serialize;
use vibe_engine::core::Transform;
use vibe_engine::math::{Mat4, Quat, Vec3};
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::Camera;

use super::compare::{self, Frame};
use super::findings::{self, Flicker, Jump};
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
    let (place, camera) = camera_of(renderer)?;
    let waited = wait(renderer, walk, place)?;
    if walk.new_scene {
        renderer.hand_over_scene();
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
        jumps: findings::jumps(&changes, across),
        flicker: findings::flicker(&changes, across),
    })
}

fn view_from(position: Vec3, rotation: Quat) -> Mat4 {
    Mat4::from_rotation_translation(rotation, position).inverse()
}

/// The camera of the scene, and where it is.
fn camera_of(renderer: &mut HeadlessRenderer) -> Result<((Vec3, Quat), Camera), String> {
    let world = renderer.world_mut();
    let mut cameras = world.query::<(&Transform, &Camera)>();
    let (transform, camera) = cameras.iter(world).next().ok_or("no camera")?;
    Ok(((transform.position, transform.rotation), camera.clone()))
}

/// Draws the frames that do not count, and returns how many.
fn wait(renderer: &mut HeadlessRenderer, walk: &Walk, scene: (Vec3, Quat)) -> Result<u32, String> {
    let (start, rotation) = walk.camera(0, scene);
    renderer.move_camera(walk.set_from.unwrap_or(start), rotation);
    let mut waited = match walk.begin {
        Begin::First => return Ok(0),
        Begin::After(0) => return Ok(0),
        Begin::After(frames) => frames,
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
}
