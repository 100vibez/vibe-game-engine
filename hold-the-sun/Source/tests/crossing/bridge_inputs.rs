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
    // Pass beside the seat to shorten the deeper round post's footprint.
    w.walk(-0.53, 2.55);
    w.walk(-0.53, 1.76);
    w.aim(0.0, -0.43);
    w
}

#[test]
fn a_short_held_path_stops_the_player_at_the_end_and_side() {
    let mut w = short_open();
    w.press(KeyCode::F);
    assert!(w.play().supports(Vec3::new(0.0, 0.0, -3.0)));
    assert!(!w.play().supports(Vec3::new(0.0, 0.0, -5.7)));
    w.walk(-0.53, 2.55);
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
fn opening_retains_the_occupied_piece_until_stepping_off_even_after_reclosing() {
    let mut w = carried();
    w.press(KeyCode::F);
    enter_bridge(&mut w);
    let at = w.feet();
    w.press(KeyCode::F);
    w.wait(60);
    assert!(w.play().supports(at));
    assert!(!w.play().supports(at + Vec3::NEG_Z * 0.65));
    assert_eq!(w.play().falls(), 0);
    w.press(KeyCode::F);
    assert!(w.play().supports(at));
    assert!(!w.play().supports(at + Vec3::NEG_Z * 0.65));
    hold(&mut w, KeyCode::W, 42);
    w.wait(45);
    assert_eq!(w.play().falls(), 1);
    assert!(w.feet().z > 0.0 && w.feet().y.abs() < 0.1);
    assert!(w.play().light().distance(Vec3::new(0.0, 1.5, 1.6)) < 0.001);
}

#[test]
fn the_clasp_then_the_grip_offer_one_glyph_within_reach() {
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
    assert_eq!(hint(&mut w), "F");
    w.press(KeyCode::F);
    assert_eq!(hint(&mut w), "E");
    let facing = w.yaw;
    w.look(facing + std::f32::consts::PI);
    assert_eq!(hint(&mut w), "");
    w.look(facing);
    assert_eq!(hint(&mut w), "E");
    w.press(KeyCode::E);
    assert_eq!(hint(&mut w), "");
}

#[test]
fn hints_scale_with_picture_height_and_display_density() {
    use vibe_engine::render::{DisplayScale, ScreenSize};
    use vibe_engine::renderer::TextOnScreen;
    let mut w = Walk::new();
    for (height, scale) in [(720, 1.0), (1440, 1.0), (1440, 2.0)] {
        w.app.insert_resource(ScreenSize {
            width: height * 16 / 9,
            height,
        });
        w.app.insert_resource(DisplayScale(scale));
        w.wait(1);
        let world = w.app.world_mut();
        let size = world
            .query::<&TextOnScreen>()
            .iter(world)
            .next()
            .expect("hints")
            .look
            .size;
        assert!((size * scale - 0.022 * height as f32).abs() < 0.001);
    }
}

#[test]
fn the_lamp_excludes_the_bowl_until_its_lid_is_nearly_seated_in_either_direction() {
    let mut w = Walk::new();
    for _ in 0..2 {
        w.press(KeyCode::F);
        for _ in 0..20 {
            let world = w.app.world_mut();
            let mut entities = world.query::<(Entity, &Name, &Transform)>();
            let hinge = entities
                .iter(world)
                .find(|(_, n, _)| n.as_str() == "Lid hinge")
                .expect("hinge")
                .2;
            let travel = hinge.rotation.angle_between(Quat::IDENTITY) / 110_f32.to_radians();
            for (root, _, _) in entities.iter(world).filter(|(_, n, _)| {
                matches!(n.as_str(), "Bowl" | "Chasm pedestal" | "Waking pedestal")
            }) {
                assert_eq!(
                    world.get::<ExcludeFromLampShadow>(root).is_some(),
                    travel > 0.125
                );
            }
            w.wait(1);
        }
    }
}

#[test]
fn the_open_bowl_left_on_the_pedestal_cannot_wake_the_machine() {
    let mut w = Walk::new();
    approach(&mut w, &mut |_, _| {});
    w.press(KeyCode::E);
    w.wait(45);
    enter_bridge(&mut w);
    w.walk(-0.15, -6.8);
    w.walk(0.5, -9.4);
    w.walk(7.0, -9.4);
    w.wait(210);
    assert!(!w.play().revealed());
    assert_eq!(w.play().overlook_pulse(), None);
}

#[test]
fn the_water_and_carried_bowl_keep_their_permanent_lamp_exclusions() {
    fn excluded(world: &World, mut entity: Entity, lamp: Entity) -> bool {
        loop {
            let mark = world.get::<ExcludeFromLampShadow>(entity);
            if mark
                .and_then(|m| m.lamp)
                .is_some_and(|r| r.entity() == lamp)
            {
                return true;
            }
            let Some(parent) = world.get::<vibe_engine::core::Parent>(entity) else {
                return false;
            };
            entity = parent.0;
        }
    }

    let mut walk = Walk::new();
    for open in [false, true, false] {
        walk.wait(120);
        let world = walk.app.world_mut();
        let names: std::collections::HashMap<_, _> = world
            .query::<(Entity, &Name)>()
            .iter(world)
            .map(|(e, n)| (n.as_str().to_owned(), e))
            .collect();
        let water = names["Still water"];
        let great = names["Great bowl glow"];
        let own = names["Sunlight"];
        assert!(excluded(world, water, own) && excluded(world, water, great));
        for part in ["Bowl", "Lid hinge", "Living sun"] {
            assert!(excluded(world, names[part], great));
            assert_eq!(excluded(world, names[part], own), open);
        }
        assert!(!excluded(world, names["Marked bronze post"], great));
        walk.press(KeyCode::F);
    }
}
