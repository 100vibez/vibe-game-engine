//! The fly camera: keys move it, and the mouse turns it while a button is held.

use vibe_core::ecs::world_system;
use vibe_core::Plugin;
use vibe_core::Time;
use vibe_input::{KeyCode, Keyboard, Mouse, MouseButton};

use super::extraction::active_camera;
use crate::core::World;
use crate::math::{Quat, Vec3};

/// How far up or down the mouse turns the camera: 89 degrees from the horizon.
const PITCH_LIMIT: f32 = 89.0 * std::f32::consts::PI / 180.0;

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
    /// The camera turns with the mouse while this button is held.
    pub turn_button: MouseButton,
    /// Radians that the camera turns for each pixel that the cursor moves.
    pub turn_sensitivity: f32,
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
            turn_button: MouseButton::Right,
            turn_sensitivity: 0.003,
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

/// Plugin that adds a fly camera: W, A, S, D, Q and E move it, and the mouse turns it while
/// the right button is held. [`FlyCameraSettings`] changes the keys, the button and the speeds.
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
    let settings = world
        .get_resource::<FlyCameraSettings>()
        .cloned()
        .unwrap_or_default();
    let (right, down) = turn_of(world, &settings);
    let direction = direction_of(world, &settings);
    if (right, down) == (0.0, 0.0) && direction == Vec3::ZERO {
        return;
    }
    let distance = distance_of(world, &settings);

    // The camera that the frame is drawn from (REQ-RND-033).
    let Some(camera) = active_camera(world) else {
        return;
    };
    let Some(mut transform) = world.get_mut::<vibe_core::Transform>(camera) else {
        return;
    };
    // First the turn, so that the keys move along the new directions.
    if (right, down) != (0.0, 0.0) {
        transform.rotation = turned(transform.rotation, right, down);
    }
    let step = transform.rotation * Vec3::new(direction.x, 0.0, direction.z);
    transform.position += (step + Vec3::Y * direction.y) * distance;
}

/// How far the mouse turns the camera in this frame, to the right and down, in radians.
fn turn_of(world: &World, settings: &FlyCameraSettings) -> (f32, f32) {
    match world.get_resource::<Mouse>() {
        Some(mouse) if mouse.pressed(settings.turn_button) => {
            let (x, y) = mouse.delta();
            (x * settings.turn_sensitivity, y * settings.turn_sensitivity)
        }
        _ => (0.0, 0.0),
    }
}

/// Where the keys that are down move the camera: X and Z along its own axes, Y up in the
/// world.
fn direction_of(world: &World, settings: &FlyCameraSettings) -> Vec3 {
    let Some(keyboard) = world.get_resource::<Keyboard>() else {
        return Vec3::ZERO;
    };
    let axis = |plus: KeyCode, minus: KeyCode| {
        f32::from(i8::from(keyboard.pressed(plus)) - i8::from(keyboard.pressed(minus)))
    };
    Vec3::new(
        axis(settings.key_right, settings.key_left),
        axis(settings.key_up, settings.key_down),
        axis(settings.key_backward, settings.key_forward),
    )
}

/// How far the camera moves in this frame along each direction.
fn distance_of(world: &World, settings: &FlyCameraSettings) -> f32 {
    let delta_time = world
        .get_resource::<Time>()
        .map_or(0.016, |time| time.delta_secs());
    let fast = world
        .get_resource::<Keyboard>()
        .is_some_and(|keys| keys.pressed(KeyCode::ShiftLeft) || keys.pressed(KeyCode::ShiftRight));
    let boost = if fast { settings.boost_multiplier } else { 1.0 };
    settings.speed * boost * delta_time
}

/// Turns a camera to the right about the world's up axis, and down about its own right axis.
///
/// Turning up and down stops at [`PITCH_LIMIT`]. A camera that already looks further up or
/// down stays there until it is turned back, so its first movement is as small as any other.
fn turned(rotation: Quat, right: f32, down: f32) -> Quat {
    let (forward, up) = (rotation * Vec3::NEG_Z, rotation * Vec3::Y);
    let pitch = forward.y.atan2(up.y);
    let limit = pitch.abs().max(PITCH_LIMIT);
    let change = (pitch - down).clamp(-limit, limit) - pitch;
    let turned = Quat::from_rotation_y(-right) * rotation * Quat::from_rotation_x(change);
    turned.normalize()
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

    /// A world with one camera that has this rotation.
    fn world_with(rotation: Quat) -> (World, vibe_core::ecs::Entity) {
        let mut world = World::new();
        let entity = camera(&mut world, true);
        world
            .get_mut::<Transform>(entity)
            .expect("camera has a transform")
            .rotation = rotation;
        world.insert_resource(Keyboard::new());
        let mut mouse = Mouse::new();
        mouse.process_motion(0.0, 0.0);
        world.insert_resource(mouse);
        world.insert_resource(FlyCameraSettings::default());
        (world, entity)
    }

    /// Runs a frame in which the cursor moves by this many pixels.
    fn drag(world: &mut World, x: f32, y: f32) {
        {
            let mut mouse = world.get_resource_mut::<Mouse>().expect("there is a mouse");
            let (from_x, from_y) = mouse.position();
            mouse.clear_frame_state();
            mouse.process_motion(from_x + x, from_y + y);
        }
        fly_camera_system(world);
    }

    fn hold(world: &mut World, button: MouseButton) {
        world
            .get_resource_mut::<Mouse>()
            .expect("there is a mouse")
            .process_button(button, true);
    }

    fn rotation(world: &World, entity: vibe_core::ecs::Entity) -> Quat {
        world
            .get::<Transform>(entity)
            .expect("camera has a transform")
            .rotation
    }

    fn forward(world: &World, entity: vibe_core::ecs::Entity) -> Vec3 {
        rotation(world, entity) * Vec3::NEG_Z
    }

    #[test]
    fn req_input_007_1_the_mouse_turns_the_camera_right_and_left() {
        // A camera that looks down turns about the axis of the world, not about its own.
        let start = Quat::from_rotation_x(-0.5);
        let (mut world, camera) = world_with(start);
        hold(&mut world, MouseButton::Right);

        drag(&mut world, 100.0, 0.0);
        let right = Quat::from_rotation_y(-0.3) * start;
        assert!(forward(&world, camera).x > 0.0, "it looks to the right");
        assert!(rotation(&world, camera).angle_between(right) < 1e-3);

        drag(&mut world, -200.0, 0.0);
        let left = Quat::from_rotation_y(0.3) * start;
        assert!(forward(&world, camera).x < 0.0, "it looks to the left");
        assert!(rotation(&world, camera).angle_between(left) < 1e-3);
    }

    #[test]
    fn req_input_007_2_the_mouse_turns_the_camera_up_and_down() {
        let (mut world, camera) = world_with(Quat::IDENTITY);
        hold(&mut world, MouseButton::Right);

        // The Y of the cursor grows downwards.
        drag(&mut world, 0.0, -100.0);
        assert!((forward(&world, camera).y - 0.3_f32.sin()).abs() < 1e-4);
        drag(&mut world, 0.0, 200.0);
        assert!((forward(&world, camera).y + 0.3_f32.sin()).abs() < 1e-4);
    }

    #[test]
    fn req_input_007_3_the_angle_follows_the_sensitivity_and_not_the_time() {
        let angle = |sensitivity: f32, seconds: f32| {
            let (mut world, camera) = world_with(Quat::IDENTITY);
            world.insert_resource(FlyCameraSettings {
                turn_sensitivity: sensitivity,
                ..Default::default()
            });
            let mut time = Time::new();
            time.update(std::time::Duration::from_secs_f32(seconds));
            world.insert_resource(time);
            hold(&mut world, MouseButton::Right);
            drag(&mut world, 50.0, 0.0);
            rotation(&world, camera).angle_between(Quat::IDENTITY)
        };
        assert!((angle(0.01, 0.016) - 0.5).abs() < 1e-3);
        assert!((angle(0.02, 0.016) - 1.0).abs() < 1e-3);
        assert!((angle(0.01, 0.1) - angle(0.01, 0.001)).abs() < 1e-6);
    }

    #[test]
    fn req_input_007_4_the_camera_stays_level_and_below_the_limit() {
        let (mut world, camera) = world_with(Quat::IDENTITY);
        hold(&mut world, MouseButton::Right);
        let limit = PITCH_LIMIT.sin() + 1e-5;

        for step in 0..10_000_u16 {
            let step = f32::from(step);
            drag(
                &mut world,
                90.0 * (step * 0.7).sin(),
                400.0 * (step * 0.13).cos(),
            );
            let right = rotation(&world, camera) * Vec3::X;
            let up = rotation(&world, camera) * Vec3::Y;
            assert!(right.y.abs() < 1e-3, "step {step}: right is {right}");
            assert!(up.y > 0.0, "step {step}: the camera is upside down");
            assert!(forward(&world, camera).y.abs() <= limit, "step {step}");
        }

        // It reaches the limit, and comes back from it at once.
        drag(&mut world, 0.0, -100_000.0);
        let highest = forward(&world, camera).y;
        assert!((highest - PITCH_LIMIT.sin()).abs() < 1e-5, "{highest}");
        drag(&mut world, 0.0, 10.0);
        assert!(forward(&world, camera).y < highest);
    }

    #[test]
    fn req_input_007_5_without_the_button_the_camera_does_not_turn() {
        let (mut world, camera) = world_with(Quat::from_rotation_y(0.4));
        drag(&mut world, 100.0, 50.0);
        hold(&mut world, MouseButton::Left);
        drag(&mut world, 100.0, 50.0);
        assert_eq!(rotation(&world, camera), Quat::from_rotation_y(0.4));
    }

    #[test]
    fn req_input_007_6_the_forward_key_follows_the_turn_of_the_same_frame() {
        let (mut world, camera) = world_with(Quat::IDENTITY);
        hold(&mut world, MouseButton::Right);
        world
            .get_resource_mut::<Keyboard>()
            .expect("there is a keyboard")
            .process_key_event(KeyCode::W, true);

        drag(&mut world, 200.0, 100.0);

        let moved = position(&world, camera).normalize();
        assert!(moved.x > 0.1 && moved.y < -0.1, "{moved}");
        assert!((moved - forward(&world, camera)).length() < 1e-4);
    }

    #[test]
    fn req_input_007_7_the_settings_have_the_button_and_keep_the_keys() {
        use KeyCode::{A, D, E, Q, S, W};
        let settings = FlyCameraSettings::default();
        assert_eq!(settings.turn_button, MouseButton::Right);
        assert!(settings.turn_sensitivity > 0.0);
        assert_eq!((settings.speed, settings.boost_multiplier), (3.0, 3.0));
        let keys = [
            (settings.key_forward, W, Vec3::NEG_Z),
            (settings.key_backward, S, Vec3::Z),
            (settings.key_left, A, Vec3::NEG_X),
            (settings.key_right, D, Vec3::X),
            (settings.key_up, E, Vec3::Y),
            (settings.key_down, Q, Vec3::NEG_Y),
        ];
        for (key, expected, direction) in keys {
            assert_eq!(key, expected);
            let (mut world, camera) = world_with(Quat::IDENTITY);
            let mut keyboard = Keyboard::new();
            keyboard.process_key_event(key, true);
            world.insert_resource(keyboard);
            fly_camera_system(&mut world);
            let moved = position(&world, camera).normalize();
            assert!((moved - direction).length() < 1e-5, "{key:?}: {moved}");
        }

        let (mut world, camera) = world_with(Quat::IDENTITY);
        world.insert_resource(FlyCameraSettings {
            turn_button: MouseButton::Middle,
            ..Default::default()
        });
        hold(&mut world, MouseButton::Middle);
        drag(&mut world, 100.0, 0.0);
        assert!(forward(&world, camera).x > 0.0);
    }

    #[test]
    fn req_input_007_8_no_camera_jumps_when_the_button_goes_down() {
        use std::f32::consts::{FRAC_PI_2, PI};
        let rotations = [
            Quat::from_rotation_y(2.5) * Quat::from_rotation_x(-1.2),
            Quat::from_rotation_z(0.5),
            Quat::from_rotation_x(-FRAC_PI_2),
            Quat::from_rotation_x(FRAC_PI_2),
            Quat::from_rotation_z(PI),
            Quat::from_rotation_y(1.0) * Quat::from_rotation_z(2.0) * Quat::from_rotation_x(0.8),
        ];
        for start in rotations {
            let (mut world, camera) = world_with(start);
            drag(&mut world, 300.0, 200.0);
            hold(&mut world, MouseButton::Right);
            drag(&mut world, 0.0, 0.0);
            assert_eq!(rotation(&world, camera), start);

            // The first pixel turns it by the angle of a pixel, and by no more.
            for (x, y) in [(1.0, 0.0), (0.0, 1.0), (0.0, -2.0)] {
                let before = rotation(&world, camera);
                drag(&mut world, x, y);
                let angle = rotation(&world, camera).angle_between(before);
                assert!(angle < 0.0075, "{start}: jumped by {angle} at ({x}, {y})");
            }
        }
    }
}
