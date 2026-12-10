//! Simple WASD camera controls for demo usage.

use vibe_core::ecs::world_system;
use vibe_core::Plugin;
use vibe_core::Time;
use vibe_input::{KeyCode, Keyboard};

use super::extraction::active_camera;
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
        // In the phase `Update`, before world transforms are computed and the renderer
        // reads the camera.
        app.add_system(world_system(fly_camera_system));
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

    // The camera that the frame is drawn from (REQ-RND-033).
    let Some(camera) = active_camera(world) else {
        return;
    };
    let Some(mut transform) = world.get_mut::<vibe_core::Transform>(camera) else {
        return;
    };
    let forward = transform.rotation * Vec3::NEG_Z;
    let right = transform.rotation * Vec3::X;
    let up = Vec3::Y;

    let delta = (right * move_dir.x + up * move_dir.y + forward * -move_dir.z) * speed * delta_time;
    transform.position += delta;
}

#[cfg(test)]
mod tests {
    use super::*;
    use vibe_core::Transform;
    use vibe_renderer::Camera;

    fn camera(world: &mut World, is_active: bool) -> vibe_core::ecs::Entity {
        let camera = Camera {
            is_active,
            ..Default::default()
        };
        world.spawn((Transform::default(), camera))
    }

    fn position(world: &World, entity: vibe_core::ecs::Entity) -> Vec3 {
        world
            .get::<Transform>(entity)
            .expect("camera has a transform")
            .position
    }

    // REQ-RND-033, criterion 5
    #[test]
    fn req_rnd_033_the_fly_camera_moves_the_active_camera() {
        let mut world = World::new();
        let inactive = camera(&mut world, false);
        let active = camera(&mut world, true);
        let mut keyboard = Keyboard::new();
        keyboard.process_key_event(KeyCode::W, true);
        world.insert_resource(keyboard);

        fly_camera_system(&mut world);

        assert_eq!(position(&world, inactive), Vec3::ZERO);
        assert!(
            position(&world, active).z < 0.0,
            "the active camera did not move forward: {}",
            position(&world, active)
        );
    }
}
