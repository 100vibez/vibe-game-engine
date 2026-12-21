//! Play camera controls in the reserved strip.
use super::*;

#[test]
fn req_editor_295_game_owns_the_shortcut_and_a_disabled_button_cannot_switch() {
    let dir = TempDir::new().expect("dir");
    let mut h = harness(&dir, 1., 752.);
    h.set_size(vec2(1800., 950.));
    h.run();
    h.key_press_modifiers(Modifiers::SHIFT, Key::F2);
    h.run();
    wait_for_input(&h.state().session, "key: F2, pressed: true");
    let at = h.get_by_label("Game camera Shift+F2").rect().center();
    h.hover_at(at);
    h.run();
    for pressed in [true, false] {
        press_at(&mut h, at, pressed);
        h.run();
    }
    assert!(!h.state().session.game_has_input());
    for _ in 0..15 {
        h.state_mut().session.show_game_frame(|_, _| Ok(()));
        h.step();
        assert!(h.query_by_label_contains(BUTTON).is_some());
    }
    h.state_mut().session.stop();
}

#[test]
fn req_editor_295_narrow_strip_keeps_the_camera_name_and_shortcut_accessible() {
    let dir = TempDir::new().expect("dir");
    let mut h = harness(&dir, 1., 752.);
    handoff(&mut h);
    for width in [364., 180., 60.] {
        pane_width(&mut h, width);
        assert!(h.query_by_label_contains(BUTTON).is_some(), "{width}");
        assert!(h.query_by_label("Game camera Shift+F2").is_none());
    }
    h.key_press_modifiers(Modifiers::SHIFT, Key::F2);
    h.run();
    let start = std::time::Instant::now();
    while h
        .query_by_label_contains(&BUTTON.replace("Game camera", "Editor camera"))
        .is_none()
    {
        assert!(start.elapsed() < std::time::Duration::from_secs(5));
        h.state_mut().session.show_game_frame(|_, _| Ok(()));
        h.step();
    }
    h.state_mut().session.stop();
}
