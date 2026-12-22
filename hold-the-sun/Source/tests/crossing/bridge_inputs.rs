use super::*;

fn carried() -> Walk {
    let mut w = Walk::new();
    approach(&mut w, &mut |_, _| {});
    // One forward step establishes the carried bearing without placing the bowl.
    w.aim(0.0, -0.35);
    hold(&mut w, KeyCode::S, 23);
    w.walk(0.0, 2.36);
    w.aim(0.0, -0.35);
    w
}

fn hold(w: &mut Walk, key: KeyCode, frames: u32) {
    w.key(key, true);
    w.wait(frames);
    w.key(key, false);
}

#[test]
fn the_carried_preview_cannot_bear_weight_but_closing_it_crosses_without_a_pedestal() {
    let mut w = carried();
    w.wait(45);
    assert!(!w.play().supports(Vec3::new(0.0, 0.0, -3.0)));
    w.press(KeyCode::F);
    assert!(
        w.play().supports(Vec3::new(0.0, 0.0, -6.05)),
        "light {:?}",
        w.play().light()
    );
    enter_bridge(&mut w);
    w.walk(-0.15, -6.8);
    assert_eq!(w.play().falls(), 0);
}

pub(super) fn short_open() -> Walk {
    let mut w = carried();
    hold(&mut w, KeyCode::X, 65);
    w.walk(0.0, 2.12);
    w.aim(0.0, -0.43);
    w
}

#[test]
fn a_short_held_path_stops_the_player_at_the_end_and_side() {
    let mut w = short_open();
    w.press(KeyCode::F);
    assert!(w.play().supports(Vec3::new(0.0, 0.0, -3.0)));
    assert!(!w.play().supports(Vec3::new(0.0, 0.0, -5.7)));
    enter_bridge(&mut w);
    w.aim(0.0, -0.35);
    hold(&mut w, KeyCode::W, 180);
    let at = w.feet();
    assert!(
        at.z < -3.2 && at.z > -5.7 && w.play().supports(at),
        "{at:?}"
    );
    hold(&mut w, KeyCode::D, 160);
    assert!(w.feet().x > at.x + 0.35 && w.play().supports(w.feet()));
    assert_eq!(w.play().falls(), 0);
}

#[test]
fn opening_the_carried_bowl_on_the_path_drops_and_recovers_within_a_second() {
    let mut w = carried();
    w.press(KeyCode::F);
    enter_bridge(&mut w);
    let at = w.feet();
    w.press(KeyCode::F);
    assert!(!w.play().supports(at));
    w.wait(55);
    assert_eq!(w.play().falls(), 1);
    assert!(w.feet().z > 0.0 && w.feet().y.abs() < 0.1);
    assert!(w.play().light().distance(Vec3::new(0.0, 1.5, 1.6)) < 0.001);
}

#[test]
fn the_two_hints_disappear_independently_on_first_use() {
    fn hint(w: &mut Walk) -> String {
        use vibe_engine::renderer::TextOnScreen;
        let world = w.app.world_mut();
        let text = world
            .query::<&TextOnScreen>()
            .iter(world)
            .next()
            .expect("control hints");
        if text.visible {
            text.text.clone()
        } else {
            String::new()
        }
    }
    let mut w = Walk::new();
    assert_eq!(hint(&mut w), "F  open / close     E  take / set down");
    w.press(KeyCode::E);
    assert_eq!(hint(&mut w), "F  open / close");
    w.press(KeyCode::F);
    assert_eq!(hint(&mut w), "");
    w.press(KeyCode::E);
    assert_eq!(hint(&mut w), "");
}
