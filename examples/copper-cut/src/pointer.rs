//! The pointer of the desktop: hidden while the car is driven, and given back with Escape.

use vibe_engine::core::CursorGrab;
use vibe_engine::ecs::{Res, ResMut};
use vibe_engine::input::Gamepads;
use vibe_engine::prelude::*;

use crate::flow::{Flow, Stage};
use crate::gamepad::Asked;

/// The keys with which somebody drives on: they take the pointer out of the picture again
/// after it was given back.
const DRIVES: [KeyCode; 9] = [
    KeyCode::Enter,
    KeyCode::W,
    KeyCode::A,
    KeyCode::S,
    KeyCode::D,
    KeyCode::ArrowUp,
    KeyCode::ArrowLeft,
    KeyCode::ArrowDown,
    KeyCode::ArrowRight,
];

/// Lets Escape give the pointer back, and hides it from the first key of the drive on.
pub fn set_up(app: &mut App) {
    app.world_mut()
        .resource_mut::<CursorGrab>()
        .set_release_key(Some(KeyCode::Escape));
    app.add_system(hide);
}

/// Hides the pointer when somebody drives or clicks into the picture, not at the title.
fn hide(
    flow: Res<Flow>,
    (keyboard, pads): (Res<Keyboard>, Res<Gamepads>),
    mouse: Res<Mouse>,
    mut grab: ResMut<CursorGrab>,
) {
    let by_key = DRIVES.iter().any(|key| keyboard.just_pressed(*key));
    let drives = by_key || Asked::of(&pads).drives();
    let clicks = mouse.just_pressed(MouseButton::Left) || mouse.just_pressed(MouseButton::Right);
    let is_driven = flow.stage != Stage::Title && !flow.is_paused;
    if is_driven && !grab.is_grabbed() && (drives || clicks) {
        grab.grab();
    }
}

/// How far the mouse moved in this frame, to the right and down. A hidden pointer is held in
/// its place, and only the device says how far it was moved.
#[must_use]
pub fn moved(mouse: &Mouse, grab: &CursorGrab) -> (f32, f32) {
    if grab.is_grabbed() {
        mouse.raw_delta()
    } else {
        mouse.delta()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One frame in which a key goes down, at a stage.
    fn frame(app: &mut App, stage: Stage, key: Option<KeyCode>) -> bool {
        app.world_mut().resource_mut::<Flow>().stage = stage;
        let mut keyboard = Keyboard::new();
        if let Some(key) = key {
            keyboard.process_key_event(key, true);
        }
        app.insert_resource(keyboard);
        app.insert_resource(Gamepads::default());
        app.update();
        app.world().resource::<CursorGrab>().is_grabbed()
    }

    #[test]
    fn the_pointer_is_hidden_from_the_drive_on_and_comes_back_when_it_is_freed() {
        let mut app = App::new();
        app.insert_resource(Flow::default());
        app.insert_resource(Mouse::new());
        set_up(&mut app);
        assert!(!frame(&mut app, Stage::Title, Some(KeyCode::W)));
        assert!(!frame(&mut app, Stage::Driving, None));
        assert!(frame(&mut app, Stage::Driving, Some(KeyCode::W)));
        assert!(frame(&mut app, Stage::Finished, None));
        let grab = app.world().resource::<CursorGrab>();
        assert_eq!(grab.release_key(), Some(KeyCode::Escape));
        // Freed, it stays free until somebody drives on.
        app.world_mut().resource_mut::<CursorGrab>().release();
        assert!(!frame(&mut app, Stage::Driving, None));
        assert!(frame(&mut app, Stage::Driving, Some(KeyCode::ArrowUp)));
    }

    #[test]
    fn a_hidden_pointer_is_followed_by_what_the_device_says() {
        let mut mouse = Mouse::new();
        mouse.process_motion(10.0, 10.0);
        mouse.process_motion(13.0, 14.0);
        mouse.process_raw_motion(7.0, 9.0);
        let mut grab = CursorGrab::default();
        assert_eq!(moved(&mouse, &grab), (3.0, 4.0));
        assert!(grab.grab());
        assert_eq!(moved(&mouse, &grab), (7.0, 9.0));
    }
}
