//! REQ-PHYS-033 criteria 5 and 6. The deck first carries *after* landing.
use super::*;

fn flight(hz: usize, jumping: bool, input: Vec3, reverse: Option<usize>) -> usize {
    let mut rig = if jumping {
        let mut rig = ride(hz, 4.0, 0.0);
        rig.step(Vec3::X);
        jump(&mut rig.app, rig.rider);
        rig
    } else {
        let mut rig = spawn(hz, 4.0, 0.0, RigidBodyType::KinematicPositionBased);
        rig.app
            .world_mut()
            .get_mut::<Transform>(rig.rider)
            .expect("rider")
            .position
            .y += 3.0;
        steps(&mut rig.app, 1);
        rig
    };
    walk(&mut rig.app, rig.rider, input);
    for i in 0..2 * hz {
        let speed = if Some(i) == reverse {
            Vec3::NEG_X
        } else {
            Vec3::X
        };
        let moved = rig.step(speed);
        assert!(
            moved.with_y(0.0).distance(input * rig.dt) <= EPS,
            "{hz} Hz, step {i}, jump {jumping}, reversal {reverse:?}, {moved}"
        );
        if rig.state().grounded {
            assert!(i > hz / 3);
            on_deck(rig.state(), rig.deck, rig.at() - rig.deck_at());
            assert!(rig.step(speed).distance((speed + input) * rig.dt) <= EPS);
            return i;
        }
    }
    panic!("missed the deck")
}

#[test]
fn req_phys_033_landing_has_only_walk_even_at_reversal() {
    for hz in [60, 120] {
        for jumping in [false, true] {
            for walk in [Vec3::ZERO, Vec3::Z] {
                let step = flight(hz, jumping, walk, None);
                assert_eq!(flight(hz, jumping, walk, Some(step)), step);
            }
        }
    }
}

#[test]
fn req_phys_033_falling_into_a_deck_side_keeps_the_collision() {
    for hz in [60, 120] {
        let mut rig = spawn(hz, 1.0, -1.45, RigidBodyType::KinematicPositionBased);
        // The lower hemisphere is below the top. The deck is a wall here.
        rig.app
            .world_mut()
            .get_mut::<Transform>(rig.rider)
            .expect("rider")
            .position
            .y -= 0.6;
        steps(&mut rig.app, 1);
        walk(&mut rig.app, rig.rider, 4.0 * Vec3::X);
        let start = rig.at();
        for i in 0..hz / 3 {
            if i == hz / 10 {
                assert!(rig.at().x > start.x + 0.1);
                walk(&mut rig.app, rig.rider, Vec3::NEG_X);
            }
            rig.step(Vec3::Z);
            let relative = rig.at() - rig.deck_at();
            assert!(relative.x <= -1.0 - RADIUS, "{hz} Hz: {relative}");
            assert!(!rig.state().grounded);
        }
        assert!(rig.at().x < start.x);
        assert!(rig.at().y < start.y - 0.2);
    }
}
