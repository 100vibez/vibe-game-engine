//! Check every fixed step, including steps that share a frame.

use super::*;

struct Route {
    deck: Entity,
    rider: Entity,
    targets: Vec<Vec3>,
    poses: Vec<(Vec3, Vec3)>,
    dt: f32,
}
vibe_core::resource!(Route);

fn drive(route: Res<Route>, mut transforms: Query<&mut Transform>) {
    if let Some(target) = route.targets.get(route.poses.len()) {
        transforms.get_mut(route.deck).expect("deck").position = *target;
    }
}

fn observe(
    mut route: ResMut<Route>,
    world: Res<PhysicsWorld>,
    poses: Query<&Transform>,
    states: Query<&CharacterState>,
) {
    let Some(&target) = route.targets.get(route.poses.len()) else {
        return;
    };
    let position = |id| {
        let co = world.collider_handle(id).expect("collider");
        let body = world.body_handle(id).expect("body");
        let at = world.colliders()[co].position().translation;
        assert!(at.distance(world.bodies()[body].position().translation) <= EPS);
        assert!(at.distance(poses.get(id).expect("pose").position) <= EPS);
        at
    };
    let deck = position(route.deck);
    let rider = position(route.rider);
    let state = *states.get(route.rider).expect("state");
    let (last, old) = route
        .poses
        .last()
        .copied()
        .unwrap_or((ORIGIN, ORIGIN + HEIGHT * Vec3::Y));
    assert!(deck.distance(target) <= EPS);
    on_deck(state, route.deck, rider - deck);
    velocity(state, rider - old, route.dt);
    assert!(
        (rider - old).distance(deck - last) <= EPS,
        "{rider} {old} {deck} {last}"
    );
    assert!((rider - deck).with_y(0.0).length() <= 0.02);
    route.poses.push((deck, rider));
}

fn route(hz: usize, axis: Vec3, uneven: bool) -> Vec<(Vec3, Vec3)> {
    let Ride {
        mut app,
        deck,
        rider,
        dt,
    } = ride(hz, 1.0, 0.0);
    let mut targets = Vec::new();
    let mut at = 0.0_f32;
    for (count, speed) in [
        (hz, 0.0),
        (2 * hz, 1.0),
        (hz, 0.0),
        (2 * hz, -1.0),
        (hz, 0.0),
        (hz, 1.0),
        (hz, 0.0),
        (1, 0.5),
        (1, -1.0),
    ] {
        for _ in 0..count {
            at += speed * dt;
            targets.push(ORIGIN + axis * at);
        }
    }
    let count = targets.len();
    app.insert_resource(Route {
        deck,
        rider,
        targets,
        poses: Vec::new(),
        dt,
    });
    app.add_system_in(Phase::FixedStep, drive.before(PhysicsSystems::Dim3));
    app.add_system_in(Phase::FixedStep, observe.after(PhysicsSystems::Dim3));
    let fixed = app.world().resource::<FixedTime>().step();
    for frame in 0..(2 * count) {
        let duration = if uneven {
            Duration::from_millis([7, 31][frame % 2])
        } else {
            fixed
        };
        app.world_mut().resource_mut::<Clock>().set_frame(duration);
        app.update();
        let poses = &app.world().resource::<Route>().poses;
        if poses.len() == count {
            return poses.clone();
        }
    }
    panic!("route did not finish")
}

#[test]
fn req_phys_033_every_supported_step_is_independent_of_frame_spacing() {
    for hz in [60, 120] {
        for axis in AXES
            .into_iter()
            .chain([Vec3::new(1.0, 1.0, 0.0).normalize()])
        {
            let regular = route(hz, axis, false);
            let uneven = route(hz, axis, true);
            for ((p, c), (q, d)) in regular.into_iter().zip(uneven) {
                assert!(p.distance(q) <= 1e-6 && c.distance(d) <= 1e-6);
            }
        }
    }
}
