//! Input that something takes for the rest of a frame, such as a menu that is shown
//! (REQ-UI-004).

use vibe_input::{KeyCode, Keyboard, Mouse, MouseButton};

#[test]
fn req_ui_004_a_taken_key_reads_as_up_until_the_next_frame() {
    let mut keyboard = Keyboard::new();
    keyboard.process_key_event(KeyCode::Enter, true);
    keyboard.process_key_event(KeyCode::W, true);

    keyboard.take(KeyCode::Enter);

    assert!(keyboard.is_taken(KeyCode::Enter));
    assert!(!keyboard.pressed(KeyCode::Enter) && !keyboard.just_pressed(KeyCode::Enter));
    assert!(
        keyboard.just_pressed(KeyCode::W),
        "another key is not taken"
    );

    keyboard.clear_just_states();
    assert!(!keyboard.is_taken(KeyCode::Enter));
    assert!(keyboard.pressed(KeyCode::Enter), "it is still down");

    keyboard.take_all();
    assert!(!keyboard.pressed(KeyCode::W) && !keyboard.pressed(KeyCode::Enter));
    keyboard.process_key_event(KeyCode::W, false);
    assert!(!keyboard.just_released(KeyCode::W));
    keyboard.clear_just_states();
    assert!(!keyboard.pressed(KeyCode::W) && keyboard.pressed(KeyCode::Enter));
}

#[test]
fn req_ui_004_a_taken_mouse_reads_as_still_until_the_next_frame() {
    let mut mouse = Mouse::new();
    mouse.process_motion(10.0, 10.0);
    mouse.process_motion(14.0, 13.0);
    mouse.process_raw_motion(2.0, 1.0);
    mouse.process_scroll(0.0, 1.0);
    mouse.process_button(MouseButton::Left, true);
    mouse.process_button(MouseButton::Right, true);

    mouse.take(MouseButton::Left);
    assert!(!mouse.just_pressed(MouseButton::Left) && !mouse.pressed(MouseButton::Left));
    assert!(mouse.just_pressed(MouseButton::Right));
    assert_eq!(mouse.delta(), (4.0, 3.0), "one button takes no motion");

    mouse.take_all();
    assert!(!mouse.pressed(MouseButton::Right));
    assert_eq!(mouse.delta(), (0.0, 0.0));
    assert_eq!(mouse.raw_delta(), (0.0, 0.0));
    assert_eq!(mouse.scroll(), (0.0, 0.0));
    assert_eq!(
        mouse.position(),
        (14.0, 13.0),
        "the cursor stays where it is"
    );

    mouse.clear_frame_state();
    assert!(!mouse.is_taken(MouseButton::Left));
    assert!(mouse.pressed(MouseButton::Left) && mouse.pressed(MouseButton::Right));
}
