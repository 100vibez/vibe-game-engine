//! Shows the living sun in the bowl, from the game's one curve.
use vibe_engine::{prelude::*, renderer::CameraExposure};

use crate::{
    bowl::Sun,
    living_sun::{LivingSun, SunLook},
};

/// Luminance of the open sun in the picture, in cd/m².
const SUN_LUMINANCE: f32 = 2_500.0;
/// The same for its glow and its tongues, which local exposure would flatten if they were as strong.
const SUN_GLOW: f32 = 120.0;

/// Sets the ball in the scene and the look of the drawn sun. `centre` is its middle in the world
/// and `lift` its height in the bowl.
pub(super) fn draw(
    world: &mut World,
    ball: Entity,
    optics: &Sun,
    (centre, lift): (Vec3, f32),
    time: f32,
) {
    let mut sun = world.get_mut::<Transform>(ball).expect("sun");
    sun.position.y = lift;
    // A dim ball just inside the drawn sun gives it its place in the depth of the picture.
    sun.scale = Vec3::splat(optics.diameter * 0.97);
    world
        .get_mut::<Material>(ball)
        .expect("solar emission")
        .emissive_intensity = 0.02 * SUN_GLOW * optics.brightness;
    let ev100 = active_exposure(world);
    let look = SunLook::of(optics, centre, [SUN_LUMINANCE, SUN_GLOW], ev100, time);
    world.resource::<LivingSun>().set(look);
}

/// The EV100 of the camera that shows the picture.
fn active_exposure(world: &mut World) -> f32 {
    world
        .query::<(&Camera, &CameraExposure)>()
        .iter(world)
        .find(|(camera, _)| camera.is_active)
        .map_or(0.0, |(_, exposure)| exposure.ev100)
}
