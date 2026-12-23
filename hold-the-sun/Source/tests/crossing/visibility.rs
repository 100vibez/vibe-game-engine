//! Test the ray to the sun on every fixed tick of the recorded carry.
use super::{walkthrough, KeyCode, Walk};
use vibe_engine::prelude::{Name, Transform};

#[test]
fn the_open_lid_leaves_the_eye_to_sun_segment_clear_throughout_the_walk() {
    walkthrough(|w, name| match name {
        "02-waking-open" | "04-shadow-across" => w.check_lid = true,
        "placement-after" => w.check_lid = false,
        "08-overlook-open" => {
            w.wait(180);
            assert!(w.lid_samples > 400, "whole carried route");
        }
        _ => {}
    });
}

#[test]
fn the_open_sun_stays_visible_through_a_turn_and_both_transfer_arcs() {
    let mut w = Walk::new();
    w.press(KeyCode::F);
    w.wait(110);
    w.check_lid = true;
    w.press(KeyCode::E);
    w.wait(35);
    w.key(KeyCode::W, true);
    w.wait(14);
    w.aim(w.yaw + 0.52, w.pitch);
    w.wait(2);
    w.key(KeyCode::W, false);
    w.wait(8);
    w.press(KeyCode::E);
    w.wait(21);
    assert!(w.lid_samples >= 85);
}

pub(super) fn check(w: &mut Walk) {
    let world = w.app.world_mut();
    let mut poses = world.query::<(&Name, &Transform)>();
    let mut pose = |name| {
        *poses
            .iter(world)
            .find(|(n, _)| n.as_str() == name)
            .expect("scene pose")
            .1
    };
    let sun = pose("Living sun");
    // The closed cover and its opening phase intentionally uncover the growing emitter.
    if sun.scale.x < 0.047 {
        return;
    }
    let bowl = pose("Bowl").to_matrix();
    let lid = bowl * pose("Lid hinge").to_matrix();
    let eye = pose("Player view").position;
    let light = bowl.transform_point3(sun.position);
    let inverse = (lid * pose("Pierced lid stand-in").to_matrix()).inverse();
    let a = inverse.transform_point3(eye);
    let b = inverse.transform_point3(light);
    let ray = b - a;
    let t = (-a.dot(ray) / ray.length_squared()).clamp(0.0, 1.0);
    assert!(
        (a + ray * t).length_squared() > 0.25,
        "open lid covers the sun at sample {}: eye {eye:?}, lamp {light:?}",
        w.lid_samples
    );
    w.lid_samples += 1;
}

#[test]
fn the_player_lamp_keeps_its_scene_colour_through_opening_and_closing() {
    use super::PointLight;
    use vibe_engine::prelude::{Entity, Vec3};
    let mut walk = Walk::new();
    let world = walk.app.world_mut();
    let lamp = world
        .query::<(Entity, &Name)>()
        .iter(world)
        .find(|(_, n)| n.as_str() == "Sunlight")
        .expect("player lamp")
        .0;
    let light = world.get_mut::<PointLight>(lamp).expect("scene light");
    assert_eq!(light.color, Vec3::new(1.0, 0.62, 0.34));
    let custom = Vec3::new(0.25, 0.5, 0.75);
    world
        .get_mut::<PointLight>(lamp)
        .expect("scene light")
        .color = custom;
    for _ in 0..2 {
        walk.press(KeyCode::F);
        walk.wait(110);
        assert_eq!(
            walk.app
                .world()
                .get::<PointLight>(lamp)
                .expect("lamp")
                .color,
            custom
        );
    }
}
