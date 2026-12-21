//! REQ-DEMO-009. Read the actual fixed steps, even in frames with two of them.
use super::*;
use crate::common::tower;
use std::time::Duration;
use vibe_demo::{MovingPlatform, PlatformDeparted};
use vibe_engine::core::Clock;
use vibe_engine::ecs::EventReader;
use vibe_engine::physics::sync_velocities_from_rapier;

#[derive(Default)]
struct Trace(Vec<(Vec3, Vec<(Entity, Entity)>)>);
resource!(Trace);

fn observe(
    mut trace: ResMut<Trace>,
    deck: Query<&Transform, With<MovingPlatform>>,
    mut events: EventReader<PlatformDeparted>,
) {
    let pos = deck.iter().next().expect("deck").position;
    trace
        .0
        .push((pos, events.read().map(|e| (e.platform, e.stop)).collect()));
}

fn timeline(varied: bool) -> Vec<Vec3> {
    let mut scene = tower();
    for (name, x) in [("Board", 0.), ("Crown", 1.), ("Landing", 1.5), ("Lift", 0.)] {
        let entity = scene
            .entities
            .iter_mut()
            .find(|e| e.name == name)
            .expect("stop");
        entity.transform.position = Vec3::new(x, 6., 0.);
        if name == "Lift" {
            let m = &mut entity
                .components
                .get_mut("MovingPlatform")
                .expect("platform")
                .0;
            m["speed"] = 1.into();
            m["wait"] = 0.25.into();
        }
    }
    let mut run = Run::from_scene(scene);
    run.app.insert_resource(Trace::default());
    run.app
        .add_system_in(Phase::FixedStep, observe.after(sync_velocities_from_rapier));
    let mut frame = 0;
    while run.app.world().resource::<Trace>().0.len() < 480 {
        if varied {
            let dt = Duration::from_millis([7, 31, 17, 11][frame % 4]);
            run.app.world_mut().resource_mut::<Clock>().set_frame(dt);
        }
        run.frame(&[]);
        frame += 1;
        assert!(frame < 700);
    }
    let lift = run.entity("Lift");
    let stops = ["Board", "Crown", "Landing"].map(|name| run.entity(name));
    let trace = &run.app.world().resource::<Trace>().0;
    for (step, (at, events)) in trace.iter().take(480).enumerate() {
        check(step, *at, events, lift, stops);
    }
    trace.iter().take(480).map(|p| p.0).collect()
}

fn check(step: usize, at: Vec3, events: &[(Entity, Entity)], lift: Entity, stops: [Entity; 3]) {
    let t = step % 240;
    let (from, to, start, duration) = match t {
        0..75 => (0, 1, 0, 60),
        75..120 => (1, 2, 75, 30),
        120..165 => (2, 1, 120, 30),
        _ => (1, 0, 165, 60),
    };
    let elapsed = (t + 1).saturating_sub(start + 15);
    let x = [0., 1., 1.5];
    let expected = x[from] + (x[to] - x[from]) * elapsed as f32 / duration as f32;
    assert!(
        (at - Vec3::new(expected, 6., 0.)).length() < 0.001,
        "step {step}: {at:?} expected {expected}"
    );
    if elapsed == 1 {
        assert_eq!(events, &[(lift, stops[from])], "{step}");
    } else {
        assert!(events.is_empty(), "{step}");
    }
}

#[test]
fn req_demo_009_the_route_waits_and_departures_follow_fixed_steps() {
    for (a, b) in timeline(false).into_iter().zip(timeline(true)) {
        assert!(a.distance(b) <= 1e-6);
    }
}

fn ride(direction: Vec3, walking: bool) {
    let mut scene = tower();
    let start = Vec3::new(0., 8., 0.);
    for entity in &mut scene.entities {
        entity.transform.position = match entity.name.as_str() {
            "Board" | "Lift" => start,
            "Crown" => start + direction,
            "Landing" => start + 2. * direction,
            "Player" => start + Vec3::Y * (0.12 + STANDING),
            _ => continue,
        };
        if entity.name == "Lift" {
            entity.components.get_mut("MovingPlatform").expect("lift").0["wait"] = 1.into();
        }
    }
    let mut run = Run::from_scene(scene);
    // Queue walking on the final stationary step. The first movement is step 61.
    run.frames(59);
    let lift = run.entity("Lift");
    let player = run.entity("Player");
    let reports = if walking {
        vec![vibe_engine::core::WindowReport::Key {
            key: KeyCode::D,
            pressed: true,
        }]
    } else {
        Vec::new()
    };
    run.frame(&reports);
    let mut previous = run.position("Player") - run.position("Lift");
    for step in 1..=60 {
        let walk = run
            .app
            .world()
            .get::<CharacterMotion>(player)
            .expect("motion")
            .walk;
        run.frame(&[]);
        let deck = run.position("Lift");
        let relative = run.position("Player") - deck;
        assert!(deck.distance(start + direction * (step as f32 / 60.)) < 0.001);
        check_rider(&mut run, lift, previous, relative, walk, walking);
        if walking && !run.character().grounded {
            return;
        }
        previous = relative;
    }
    assert!(!walking, "must have left the deck");
}

fn check_rider(
    run: &mut Run,
    lift: Entity,
    previous: Vec3,
    relative: Vec3,
    walk: Vec3,
    walking: bool,
) {
    let horizontal = |v: Vec3| Vec3::new(v.x, 0., v.z);
    if walking {
        assert!(walk.x > 0.);
        let error = horizontal(relative - previous) - walk / 60.;
        assert!(error.length() <= 0.05 * walk.length() / 60., "{error:?}");
    } else {
        assert!(horizontal(relative).length() <= 0.02);
    }
    // The rounded foot follows the edge until the normal exceeds the
    // controller's 45-degree slope limit. Only the flat face has a flat gap.
    let rim = 1.5 + (0.3 + 0.02) * 45_f32.to_radians().sin();
    if relative.x <= rim {
        let state = run.character();
        assert!(state.grounded && state.ground == Some(lift), "{relative:?}");
    }
    if relative.x <= 1.5 {
        let gap = relative.y - 0.9 - 0.12;
        assert!((0.0..=0.05).contains(&gap), "{gap}");
    }
}

#[test]
fn req_demo_009_upwards_standing_and_walking() {
    ride(Vec3::Y, false);
    ride(Vec3::Y, true);
}

#[test]
fn req_demo_009_downwards_standing_and_walking() {
    ride(Vec3::NEG_Y, false);
    ride(Vec3::NEG_Y, true);
}

#[test]
fn req_demo_009_sideways_standing_and_walking() {
    ride(Vec3::Z, false);
    ride(Vec3::Z, true);
}
