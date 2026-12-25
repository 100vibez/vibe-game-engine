//! A step of the 2D physics does not depend on where the ECS keeps an entity: the same code
//! as in 3D, with 2D shapes (REQ-PHYS-035).

use glam::{Quat, Vec3};
use vibe_core::ecs::{Entity, EventReader, ResMut};
use vibe_core::{component, resource, App, Phase, Transform};

use super::{app, steps};
use crate::{Collider, ContactImpact, OneWay, RigidBodyType};

/// A component of a game, of which the physics knows nothing.
struct Mark;
component!(Mark);

#[derive(Default)]
struct Heard(Vec<ContactImpact>);
resource!(Heard);

fn hear(mut impacts: EventReader<ContactImpact>, mut heard: ResMut<Heard>) {
    heard.0.extend(impacts.read().cloned());
}

/// A box of `side` metres and 1 kg with its bottom `height` metres over the floor at `x`.
fn falling_box(app: &mut App, side: f32, (x, height): (f32, f32)) -> Entity {
    let half = side / 2.0;
    let collider = Collider::cuboid(half, half)
        .with_density(1.0 / (side * side))
        .with_impact_events(0.5);
    let place = Transform::from_xyz(x, half + height, 0.0);
    app.world_mut()
        .spawn((place, RigidBodyType::Dynamic, collider))
}

/// Three boxes that fall on a floor and on each other, run for 2 s. Before the first step
/// the entities get a [`Mark`] in the order `marked`: 0 is the floor. Returns the impacts,
/// and where the boxes are at the end.
fn landings(marked: &[usize]) -> (Vec<ContactImpact>, Vec<(Vec3, Quat)>) {
    let mut app = app();
    app.insert_resource(Heard::default());
    app.add_system_in(Phase::Update, hear);
    let floor = app.world_mut().spawn((
        Transform::from_xyz(0.0, -0.5, 0.0),
        RigidBodyType::Static,
        Collider::cuboid(50.0, 0.5),
    ));
    let first = falling_box(&mut app, 0.4, (0.0, 1.0));
    let second = falling_box(&mut app, 0.3, (0.25, 1.8));
    let third = falling_box(&mut app, 0.3, (-0.2, 2.6));
    let entities = [floor, first, second, third];
    for &index in marked {
        app.world_mut().insert(entities[index], Mark);
    }
    steps(&mut app, 120);
    let places = [first, second, third].map(|entity| {
        let place = app.world().get::<Transform>(entity);
        let place = place.expect("the box has a transform");
        (place.position, place.rotation)
    });
    let impacts = app.world().resource::<Heard>().0.clone();
    (impacts, places.to_vec())
}

// REQ-PHYS-035, criterion 1, in 2D
#[test]
fn req_phys_035_a_step_does_not_depend_on_where_the_ecs_keeps_an_entity_in_2d() {
    let plain = landings(&[]);
    assert!(plain.0.len() >= 3, "the boxes land: {:?}", plain.0);
    for marked in [
        &[0, 1, 2, 3][..],
        &[3, 2, 1, 0],
        &[2, 0, 3, 1],
        &[1],
        &[3, 1],
        &[0, 2],
    ] {
        assert_eq!(landings(marked), plain, "marked in the order {marked:?}");
    }
}

/// Three boxes fall onto two platforms that are solid from above only. Before the first step
/// the platforms get a [`Mark`] in the order `marked`. Returns the impacts, and where the
/// boxes are at the end.
fn on_platforms(marked: &[usize]) -> (Vec<ContactImpact>, Vec<(Vec3, Quat)>) {
    let mut app = app();
    app.insert_resource(Heard::default());
    app.add_system_in(Phase::Update, hear);
    let platforms = [(0.0, 1.0), (0.3, 2.2)].map(|(x, y)| {
        app.world_mut().spawn((
            Transform::from_xyz(x, y, 0.0),
            RigidBodyType::Static,
            Collider::cuboid(1.0, 0.05),
            OneWay::default(),
        ))
    });
    let boxes = [
        falling_box(&mut app, 0.4, (0.2, 2.6)),
        falling_box(&mut app, 0.3, (0.45, 3.3)),
        falling_box(&mut app, 0.3, (-0.6, 1.4)),
    ];
    for &index in marked {
        app.world_mut().insert(platforms[index], Mark);
    }
    steps(&mut app, 120);
    let places = boxes.map(|entity| {
        let place = app.world().get::<Transform>(entity);
        let place = place.expect("the box has a transform");
        (place.position, place.rotation)
    });
    let impacts = app.world().resource::<Heard>().0.clone();
    (impacts, places.to_vec())
}

// REQ-PHYS-035, criterion 1, for the colliders that are solid from one side
#[test]
fn req_phys_035_one_way_colliders_do_not_depend_on_where_the_ecs_keeps_an_entity() {
    let plain = on_platforms(&[]);
    assert!(plain.0.len() >= 3, "the boxes land: {:?}", plain.0);
    for marked in [&[0, 1][..], &[1, 0], &[0], &[1]] {
        assert_eq!(
            on_platforms(marked),
            plain,
            "marked in the order {marked:?}"
        );
    }
}
