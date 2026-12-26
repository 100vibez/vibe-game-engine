//! A step of the physics does not depend on where the ECS keeps an entity (REQ-PHYS-035,
//! issue #1347).
//!
//! A component that says nothing to the physics, added to an entity, moves the entity to
//! another table of the ECS, and a query then gives the entities in another order.

mod character;
mod common;

use common::{app as new_app, steps};
use glam::{Quat, Vec3};
use vibe_core::ecs::{Entity, EventReader, ResMut};
use vibe_core::{component, resource, App, Phase, Transform};
use vibe_physics::prelude::*;

/// A component of a game, of which the physics knows nothing.
struct Mark;
component!(Mark);

/// The impacts that a system read, with the step in which each was sent.
#[derive(Default)]
struct Heard {
    step: u32,
    impacts: Vec<(u32, ContactImpact)>,
}
resource!(Heard);

fn hear(mut impacts: EventReader<ContactImpact>, mut heard: ResMut<Heard>) {
    heard.step += 1;
    let step = heard.step;
    heard
        .impacts
        .extend(impacts.read().map(|impact| (step, impact.clone())));
}

/// A box of `side` metres and 1 kg with its bottom `height` metres over the floor at `x`,
/// which asks for impacts.
fn falling_box(app: &mut App, side: f32, (x, height): (f32, f32)) -> Entity {
    let half = side / 2.0;
    let collider = Collider::cuboid(half, half, half)
        .with_density(1.0 / (side * side * side))
        .with_impact_events(0.5);
    let place = Transform::from_xyz(x, half + height, 0.0);
    app.world_mut()
        .spawn((place, RigidBodyType::Dynamic, collider))
}

/// Two boxes that fall flat on a floor, run for 2 s. Before the first step the entities get
/// a [`Mark`] in the order `marked`: 0 is the floor, 1 and 2 are the boxes. Returns the
/// impacts, and where the boxes are at the end.
fn landings(marked: &[usize]) -> (Vec<(u32, ContactImpact)>, Vec<(Vec3, Quat)>) {
    let mut app = new_app();
    app.insert_resource(Heard::default());
    app.add_system_in(Phase::Update, hear);
    let floor = app.world_mut().spawn((
        Transform::from_xyz(0.0, -0.5, 0.0),
        RigidBodyType::Static,
        Collider::cuboid(50.0, 0.5, 50.0),
    ));
    let first = falling_box(&mut app, 0.4, (0.0, 1.0));
    let second = falling_box(&mut app, 0.3, (1.0, 1.5));
    let entities = [floor, first, second];
    for &index in marked {
        app.world_mut().insert(entities[index], Mark);
    }
    steps(&mut app, 120);
    let places = [first, second].map(|entity| {
        let place = app.world().get::<Transform>(entity);
        let place = place.expect("the box has a transform");
        (place.position, place.rotation)
    });
    let impacts = app.world().resource::<Heard>().impacts.clone();
    (impacts, places.to_vec())
}

// REQ-PHYS-035, criterion 1
#[test]
fn req_phys_035_a_step_does_not_depend_on_where_the_ecs_keeps_an_entity() {
    let plain = landings(&[]);
    assert!(plain.0.len() >= 2, "both boxes land: {:?}", plain.0);
    for marked in [
        [0, 1, 2],
        [2, 1, 0],
        [1, 0, 2],
        [1, 2, 0],
        [2, 0, 1],
        [0, 2, 1],
    ] {
        assert_eq!(landings(&marked), plain, "marked in the order {marked:?}");
    }
    for marked in [&[0][..], &[1], &[2], &[0, 1], &[1, 2], &[2, 0]] {
        assert_eq!(landings(marked), plain, "only {marked:?} marked");
    }
}

/// What a game does to each box of a pile in one frame.
#[derive(Clone, Copy, Debug)]
enum Change {
    Velocity,
    Impulse,
    Force,
    Place,
    Gravity,
}

/// A pile of three boxes that came to rest. The game then changes each box, in the order
/// `order`, which is also the order in which the ECS keeps them afterwards. Returns the
/// impacts after the change and where the boxes are 2 s later.
fn pile(change: Change, order: [usize; 3]) -> (Vec<(u32, ContactImpact)>, Vec<(Vec3, Quat)>) {
    let mut app = new_app();
    app.insert_resource(Heard::default());
    app.add_system_in(Phase::Update, hear);
    app.world_mut().spawn((
        Transform::from_xyz(0.0, -0.5, 0.0),
        RigidBodyType::Static,
        Collider::cuboid(50.0, 0.5, 50.0),
    ));
    let boxes = [0.0, 0.4, 0.8].map(|height| falling_box(&mut app, 0.4, (0.0, height)));
    steps(&mut app, 240);
    app.world_mut().resource_mut::<Heard>().impacts.clear();
    for index in order {
        let (entity, part) = (boxes[index], index as f32 + 1.0);
        let push = Vec3::new(0.7 * part, 1.3, -0.4 * part);
        let world = app.world_mut();
        match change {
            Change::Velocity => world.insert(entity, Velocity::linear(push)),
            Change::Impulse => world.insert(
                entity,
                ExternalImpulse {
                    impulse: push,
                    torque_impulse: Vec3::ZERO,
                },
            ),
            Change::Force => world.insert(
                entity,
                ExternalForce {
                    force: push * 30.0,
                    torque: Vec3::ZERO,
                },
            ),
            Change::Gravity => world.insert(entity, (GravityScale(-0.5 * part), Mark)),
            Change::Place => {
                let mut place = world.get_mut::<Transform>(entity).expect("a transform");
                place.position += push * 0.05;
                world.insert(entity, Mark)
            }
        };
    }
    steps(&mut app, 120);
    let places = boxes.map(|entity| {
        let place = app.world().get::<Transform>(entity);
        let place = place.expect("the box has a transform");
        (place.position, place.rotation)
    });
    let impacts = app.world().resource::<Heard>().impacts.clone();
    (impacts, places.to_vec())
}

// REQ-PHYS-035, criterion 3
#[test]
fn req_phys_035_changes_by_the_game_do_not_depend_on_where_the_ecs_keeps_an_entity() {
    let changes = [
        Change::Velocity,
        Change::Impulse,
        Change::Force,
        Change::Place,
        Change::Gravity,
    ];
    let mut differ = Vec::new();
    for change in changes {
        let plain = pile(change, [0, 1, 2]);
        let top = plain.1[2].0;
        let moved = (top - Vec3::new(0.0, 1.0, 0.0)).length();
        assert!(moved > 0.01, "{change:?} moves the top box: {top}");
        for order in [[2, 1, 0], [1, 0, 2], [1, 2, 0], [2, 0, 1], [0, 2, 1]] {
            if pile(change, order) != plain {
                differ.push((change, order));
            }
        }
    }
    assert!(differ.is_empty(), "{differ:?}");
}

/// Three characters that walk into one box from three sides for 2 s. Before they walk they
/// get a [`Mark`] in the order `marked`. Returns where the box and the characters are.
fn pushers(marked: &[usize]) -> Vec<(Vec3, Quat)> {
    let mut app = new_app();
    character::floor(&mut app);
    let crate_ = app.world_mut().spawn((
        Transform::from_xyz(0.0, 0.5, 0.0),
        RigidBodyType::Dynamic,
        Collider::cuboid(0.5, 0.5, 0.5),
    ));
    let height = character::STANDING;
    let starts = [(-1.5, 0.1), (1.5, -0.2), (0.3, 1.5)];
    let characters = starts.map(|(x, z)| character::character(&mut app, Vec3::new(x, height, z)));
    steps(&mut app, 30);
    for &index in marked {
        app.world_mut().insert(characters[index], Mark);
    }
    for (character, (x, z)) in characters.into_iter().zip(starts) {
        character::walk(&mut app, character, Vec3::new(-x, 0.0, -z));
    }
    steps(&mut app, 120);
    let all = [crate_].into_iter().chain(characters);
    all.map(|entity| {
        let place = app.world().get::<Transform>(entity);
        let place = place.expect("a transform");
        (place.position, place.rotation)
    })
    .collect()
}

// REQ-PHYS-035, criterion 2
#[test]
fn req_phys_035_characters_do_not_depend_on_where_the_ecs_keeps_an_entity() {
    let plain = pushers(&[]);
    let moved = (plain[0].0 - Vec3::new(0.0, 0.5, 0.0)).length();
    assert!(moved > 0.05, "the box is pushed: {:?}", plain[0]);
    for marked in [
        [0, 1, 2],
        [2, 1, 0],
        [1, 0, 2],
        [1, 2, 0],
        [2, 0, 1],
        [0, 2, 1],
    ] {
        assert_eq!(pushers(&marked), plain, "marked in the order {marked:?}");
    }
}

/// How the game takes two bodies away in one frame.
#[derive(Clone, Copy, Debug)]
enum Gone {
    /// The entities are despawned.
    Despawned,
    /// The entities lose their body and their collider.
    Stripped,
}

/// Four boxes lie on a floor. The game marks them in the order `marked`, then takes the
/// first two away in the order `gone`, and makes two new boxes that land on each other.
/// The library gives a new body the number of the body that was removed last, so the order
/// of the removal decides the numbers of the new ones. Returns the impacts of the new boxes
/// and where they are 2 s later.
fn removed(
    marked: &[usize],
    gone: [usize; 2],
    how: Gone,
) -> (Vec<(u32, ContactImpact)>, Vec<(Vec3, Quat)>) {
    let mut app = new_app();
    app.insert_resource(Heard::default());
    app.add_system_in(Phase::Update, hear);
    app.world_mut().spawn((
        Transform::from_xyz(0.0, -0.5, 0.0),
        RigidBodyType::Static,
        Collider::cuboid(50.0, 0.5, 50.0),
    ));
    let old = [-3.0, 3.0, -6.0, 6.0].map(|x| falling_box(&mut app, 0.4, (x, 0.0)));
    steps(&mut app, 60);
    for &index in marked {
        app.world_mut().insert(old[index], Mark);
    }
    for index in gone {
        match how {
            Gone::Despawned => app.world_mut().despawn(old[index]),
            Gone::Stripped => app
                .world_mut()
                .remove::<(RigidBodyType, Collider)>(old[index]),
        };
    }
    steps(&mut app, 1);
    app.world_mut().resource_mut::<Heard>().impacts.clear();
    let new = [
        falling_box(&mut app, 0.4, (0.0, 1.0)),
        falling_box(&mut app, 0.3, (0.1, 1.8)),
    ];
    steps(&mut app, 120);
    let places = new.map(|entity| {
        let place = app.world().get::<Transform>(entity);
        let place = place.expect("the box has a transform");
        (place.position, place.rotation)
    });
    let impacts = app.world().resource::<Heard>().impacts.clone();
    (impacts, places.to_vec())
}

// REQ-PHYS-035, criterion 4
#[test]
fn req_phys_035_removals_do_not_depend_on_where_the_ecs_keeps_an_entity() {
    let mut differ = Vec::new();
    for how in [Gone::Despawned, Gone::Stripped] {
        let plain = removed(&[], [0, 1], how);
        assert!(plain.0.len() >= 2, "the new boxes land: {:?}", plain.0);
        for marked in [&[0][..], &[1], &[1, 0], &[0, 1], &[3, 1, 2, 0], &[2, 0]] {
            if removed(marked, [0, 1], how) != plain {
                differ.push((how, marked.to_vec(), [0, 1]));
            }
        }
        // The same two bodies, taken away in the other order. Only for bodies that are
        // stripped: despawned in another order, the new entities are other entities.
        if matches!(how, Gone::Stripped) && removed(&[], [1, 0], how) != plain {
            differ.push((how, Vec::new(), [1, 0]));
        }
    }
    assert!(differ.is_empty(), "{differ:?}");
}

/// Three boxes over a floor are turned off after two steps, and turned on again in the
/// order `on`. An entity that is turned on gets a new body. Returns the impacts and where
/// the boxes are 2 s later.
fn turned_on(on: [usize; 3]) -> (Vec<(u32, ContactImpact)>, Vec<(Vec3, Quat)>) {
    let mut app = new_app();
    app.insert_resource(Heard::default());
    app.add_system_in(Phase::Update, hear);
    app.world_mut().spawn((
        Transform::from_xyz(0.0, -0.5, 0.0),
        RigidBodyType::Static,
        Collider::cuboid(50.0, 0.5, 50.0),
    ));
    let boxes = [
        falling_box(&mut app, 0.4, (0.0, 1.0)),
        falling_box(&mut app, 0.3, (0.1, 1.8)),
        falling_box(&mut app, 0.3, (-0.15, 2.5)),
    ];
    steps(&mut app, 2);
    for entity in boxes {
        app.world_mut().set_active(entity, false);
    }
    steps(&mut app, 10);
    for index in on {
        app.world_mut().set_active(boxes[index], true);
    }
    steps(&mut app, 120);
    let places = boxes.map(|entity| {
        let place = app.world().get::<Transform>(entity);
        let place = place.expect("the box has a transform");
        (place.position, place.rotation)
    });
    let impacts = app.world().resource::<Heard>().impacts.clone();
    (impacts, places.to_vec())
}

// REQ-PHYS-035, criterion 4
#[test]
fn req_phys_035_entities_turned_on_in_another_order_give_the_same_run() {
    let plain = turned_on([0, 1, 2]);
    assert!(plain.0.len() >= 3, "the boxes land: {:?}", plain.0);
    for on in [[2, 1, 0], [1, 0, 2], [1, 2, 0], [2, 0, 1], [0, 2, 1]] {
        assert_eq!(turned_on(on), plain, "turned on in the order {on:?}");
    }
}
