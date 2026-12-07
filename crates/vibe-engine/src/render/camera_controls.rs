//! Simple WASD camera controls for demo usage.

use vibe_core::ecs::{world_system, IntoSystemConfigs};
use vibe_core::Plugin;
use vibe_core::Time;
use vibe_input::{KeyCode, Keyboard};
use vibe_renderer::Camera;

use crate::core::World;
use crate::math::Vec3;

/// Configuration for the fly camera controls.
#[derive(Debug, Clone)]
pub struct FlyCameraSettings {
    pub speed: f32,
    pub boost_multiplier: f32,
    pub key_forward: KeyCode,
    pub key_backward: KeyCode,
    pub key_left: KeyCode,
    pub key_right: KeyCode,
    pub key_up: KeyCode,
    pub key_down: KeyCode,
}
vibe_core::resource!(FlyCameraSettings);

impl Default for FlyCameraSettings {
    fn default() -> Self {
        Self {
            speed: 3.0,
            boost_multiplier: 3.0,
            key_forward: KeyCode::W,
            key_backward: KeyCode::S,
            key_left: KeyCode::A,
            key_right: KeyCode::D,
            key_up: KeyCode::E,
            key_down: KeyCode::Q,
        }
    }
}

impl FlyCameraSettings {
    /// Create settings using arrow keys instead of WASD.
    #[must_use]
    pub fn with_arrow_keys() -> Self {
        Self {
            key_forward: KeyCode::ArrowUp,
            key_backward: KeyCode::ArrowDown,
            key_left: KeyCode::ArrowLeft,
            key_right: KeyCode::ArrowRight,
            ..Default::default()
        }
    }
}

/// Plugin that adds a basic WASD fly camera controller.
pub struct FlyCameraPlugin;

impl Plugin for FlyCameraPlugin {
    fn build(&self, app: &mut vibe_core::App) {
        if !app.world().contains_resource::<FlyCameraSettings>() {
            app.insert_resource(FlyCameraSettings::default());
        }
        // The camera is moved before the renderer reads it.
        app.add_system(
            world_system(fly_camera_system).before(vibe_renderer::systems::camera_update_system),
        );
    }

    fn name(&self) -> &'static str {
        "FlyCameraPlugin"
    }
}

fn fly_camera_system(world: &mut World) {
    let Some(keyboard) = world.get_resource::<Keyboard>() else {
        return;
    };
    let delta_time = world
        .get_resource::<Time>()
        .map(|time| time.delta_secs())
        .unwrap_or(0.016);
    let settings = world
        .get_resource::<FlyCameraSettings>()
        .cloned()
        .unwrap_or_default();

    let mut move_dir = Vec3::ZERO;
    if keyboard.pressed(settings.key_forward) {
        move_dir.z -= 1.0;
    }
    if keyboard.pressed(settings.key_backward) {
        move_dir.z += 1.0;
    }
    if keyboard.pressed(settings.key_left) {
        move_dir.x -= 1.0;
    }
    if keyboard.pressed(settings.key_right) {
        move_dir.x += 1.0;
    }
    if keyboard.pressed(settings.key_down) {
        move_dir.y -= 1.0;
    }
    if keyboard.pressed(settings.key_up) {
        move_dir.y += 1.0;
    }

    if move_dir == Vec3::ZERO {
        return;
    }

    let speed_boost = keyboard.pressed(KeyCode::ShiftLeft) || keyboard.pressed(KeyCode::ShiftRight);
    let speed = if speed_boost {
        settings.speed * settings.boost_multiplier
    } else {
        settings.speed
    };

    let mut query = world.query::<(&mut vibe_core::Transform, &Camera)>();
    if let Some((mut transform, _camera)) = query.iter_mut(world).next() {
        let forward = transform.rotation * Vec3::NEG_Z;
        let right = transform.rotation * Vec3::X;
        let up = Vec3::Y;

        let delta =
            (right * move_dir.x + up * move_dir.y + forward * -move_dir.z) * speed * delta_time;
        transform.position += delta;
    }
}
