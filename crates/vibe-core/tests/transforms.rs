//! The world transform is computed in `Derive` (REQ-CORE-001), once and only for what
//! changed (REQ-CORE-016).

use glam::{Quat, Vec3};
use std::time::Duration;
use vibe_core::ecs::{Changed, Entity, Query, ResMut, With, World};
use vibe_core::{
    component, resource, App, Children, Clock, CorePlugin, GlobalTransform, Parent, Phase,
    Transform,
};

/// The entities whose `GlobalTransform` counted as changed, in the last frame.
#[derive(Default)]
struct Recomputed(Vec<Entity>);
resource!(Recomputed);

fn note_recomputed(
    changed: Query<Entity, Changed<GlobalTransform>>,
    mut recomputed: ResMut<Recomputed>,
) {
    recomputed.0 = changed.iter().collect();
    recomputed.0.sort();
}

fn app() -> App {
    let mut app = App::new();
    app.add_plugin(CorePlugin);
    app.insert_resource(Recomputed::default());
    app.add_system_in(Phase::Collect, note_recomputed);
    app
}

fn place(world: &World, entity: Entity) -> Vec3 {
    world
        .get::<GlobalTransform>(entity)
        .expect("the entity has a world transform")
        .position()
}

fn move_to(app: &mut App, entity: Entity, x: f32) {
    app.world_mut()
        .get_mut::<Transform>(entity)
        .expect("the entity has a transform")
        .position
        .x = x;
}

/// Runs a frame and gives the entities that were computed again in it, sorted.
fn frame(app: &mut App) -> Vec<Entity> {
    app.update();
    app.world().resource::<Recomputed>().0.clone()
}

fn sorted<const N: usize>(mut entities: [Entity; N]) -> [Entity; N] {
    entities.sort();
    entities
}

#[test]
fn req_core_016_a_chain_of_three_gets_its_world_transforms_without_adding_them() {
    let mut app = app();
    let world = app.world_mut();
    let top = Transform {
        position: Vec3::new(10.0, 0.0, 0.0),
        rotation: Quat::from_rotation_y(std::f32::consts::FRAC_PI_2),
        scale: Vec3::splat(2.0),
    };
    let middle = Transform::from_xyz(0.0, 1.0, -3.0);
    let bottom = Transform::from_xyz(1.0, 0.0, 0.0).with_scale(Vec3::splat(0.5));
    let first = world.spawn(top);
    let second = world.spawn((middle, Parent(first)));
    let third = world.spawn((bottom, Parent(second)));
    // It is there from the start, with no value yet.
    assert!(world.get::<GlobalTransform>(third).is_some());

    app.update();

    let matrix = |entity| {
        let global = app.world().get::<GlobalTransform>(entity);
        global.expect("it has one").matrix()
    };
    assert_eq!(matrix(first), top.to_matrix());
    assert_eq!(matrix(second), top.to_matrix() * middle.to_matrix());
    let expected = top.to_matrix() * middle.to_matrix() * bottom.to_matrix();
    assert_eq!(matrix(third), expected);
}

#[test]
fn req_core_016_a_transform_that_is_put_later_gets_a_world_transform_in_that_frame() {
    let mut app = app();
    let entity = app.world_mut().spawn_empty();
    app.update();
    assert!(app.world().get::<GlobalTransform>(entity).is_none());

    app.world_mut()
        .insert(entity, Transform::from_xyz(4.0, 0.0, 0.0));
    app.update();

    assert_eq!(place(app.world(), entity), Vec3::new(4.0, 0.0, 0.0));
}

#[test]
fn req_core_016_a_parent_without_a_transform_moves_nothing() {
    let mut app = app();
    let world = app.world_mut();
    let top = world.spawn(Transform::from_xyz(1.0, 0.0, 0.0));
    let group = world.spawn(Parent(top));
    let leaf = world.spawn((Transform::from_xyz(0.0, 2.0, 0.0), Parent(group)));

    app.update();
    assert!(app.world().get::<GlobalTransform>(group).is_none());
    assert_eq!(place(app.world(), leaf), Vec3::new(1.0, 2.0, 0.0));

    // What is above the entity without a transform still moves what is under it.
    move_to(&mut app, top, 5.0);
    assert_eq!(frame(&mut app), sorted([top, leaf]));
    assert_eq!(place(app.world(), leaf), Vec3::new(5.0, 2.0, 0.0));

    // A parent that loses its transform stops moving its children.
    app.world_mut().remove::<Transform>(top);
    app.update();
    assert_eq!(place(app.world(), leaf), Vec3::new(0.0, 2.0, 0.0));
}

#[test]
fn req_core_016_the_place_follows_parent_when_the_list_of_children_is_removed() {
    let mut app = app();
    let world = app.world_mut();
    let parent = world.spawn(Transform::from_xyz(1.0, 0.0, 0.0));
    let child = world.spawn((Transform::from_xyz(0.0, 1.0, 0.0), Parent(parent)));
    app.update();

    // The only way for code outside the engine to make a list that does not name a child.
    app.world_mut().remove::<Children>(parent);
    move_to(&mut app, parent, 7.0);
    app.update();

    assert_eq!(place(app.world(), child), Vec3::new(7.0, 1.0, 0.0));
    // The engine put the list back, so the two components agree again.
    let listed = app.world().get::<Children>(parent).expect("it is back");
    assert_eq!(listed.iter().copied().collect::<Vec<_>>(), [child]);
}

#[test]
fn req_core_016_only_what_changed_is_computed_again() {
    let mut app = app();
    let world = app.world_mut();
    let alone = world.spawn(Transform::default());
    let parent = world.spawn(Transform::default());
    let child = world.spawn((Transform::from_xyz(0.0, 1.0, 0.0), Parent(parent)));
    let grandchild = world.spawn((Transform::from_xyz(0.0, 0.0, 1.0), Parent(child)));
    let other = world.spawn(Transform::from_xyz(0.0, 0.0, 9.0));

    // All of them are new.
    let all = sorted([alone, parent, child, grandchild, other]);
    assert_eq!(frame(&mut app), all);
    // Nothing moved.
    assert_eq!(frame(&mut app), []);
    assert_eq!(frame(&mut app), []);

    // One entity moved.
    move_to(&mut app, alone, 3.0);
    assert_eq!(frame(&mut app), [alone]);
    assert_eq!(frame(&mut app), []);

    // A parent moved: what is under it moved in the world too.
    move_to(&mut app, parent, 2.0);
    assert_eq!(frame(&mut app), sorted([parent, child, grandchild]));
    assert_eq!(place(app.world(), grandchild), Vec3::new(2.0, 1.0, 1.0));

    // The middle of a chain moved: what is above it did not.
    move_to(&mut app, child, 1.0);
    assert_eq!(frame(&mut app), sorted([child, grandchild]));
    assert_eq!(place(app.world(), grandchild), Vec3::new(3.0, 1.0, 1.0));

    // The parent link changed.
    assert_eq!(app.world_mut().set_parent(child, other), Ok(()));
    assert_eq!(frame(&mut app), sorted([child, grandchild]));
    assert_eq!(place(app.world(), grandchild), Vec3::new(1.0, 1.0, 10.0));

    // The parent link was removed.
    assert!(app.world_mut().remove_parent(child));
    assert_eq!(frame(&mut app), sorted([child, grandchild]));
    assert_eq!(place(app.world(), grandchild), Vec3::new(1.0, 1.0, 1.0));
    assert_eq!(frame(&mut app), []);
}

#[test]
fn req_core_016_a_new_entity_under_a_parent_that_stands_still_is_computed() {
    let mut app = app();
    let parent = app.world_mut().spawn(Transform::from_xyz(1.0, 0.0, 0.0));
    app.update();

    let child = app
        .world_mut()
        .spawn((Transform::from_xyz(0.0, 1.0, 0.0), Parent(parent)));

    assert_eq!(frame(&mut app), [child]);
    assert_eq!(place(app.world(), child), Vec3::new(1.0, 1.0, 0.0));
}

struct Mover;
component!(Mover);

/// Where the system after `Derive` saw the mover, in the last frame.
#[derive(Default)]
struct Seen(Vec3);
resource!(Seen);

fn step_right(mut movers: Query<&mut Transform, With<Mover>>) {
    for mut transform in &mut movers {
        transform.position.x += 1.0;
    }
}

fn see(movers: Query<&GlobalTransform, With<Mover>>, mut seen: ResMut<Seen>) {
    if let Some(global) = movers.single() {
        seen.0 = global.position();
    }
}

fn seen_after_one_frame(moves_in: Phase) -> Vec3 {
    let mut app = App::new();
    app.add_plugin(CorePlugin);
    app.insert_resource(Seen::default());
    // Added before the system that moves, so the order does not come from the adding.
    app.add_system_in(Phase::Collect, see);
    app.add_system_in(moves_in, step_right);
    let parent = app.world_mut().spawn(Transform::from_xyz(0.0, 5.0, 0.0));
    app.world_mut()
        .spawn((Transform::default(), Mover, Parent(parent)));
    // A frame of three fixed steps.
    app.world_mut()
        .resource_mut::<Clock>()
        .set_frame(Duration::from_millis(50));
    app.update();
    app.world().resource::<Seen>().0
}

#[test]
fn req_core_001_a_move_in_update_is_in_the_world_transform_of_the_same_frame() {
    assert_eq!(
        seen_after_one_frame(Phase::Update),
        Vec3::new(1.0, 5.0, 0.0)
    );
}

#[test]
fn req_core_001_a_move_in_the_fixed_step_is_in_the_world_transform_before_the_picture() {
    let seen = seen_after_one_frame(Phase::FixedStep);
    assert_eq!(seen, Vec3::new(3.0, 5.0, 0.0));
}

#[test]
fn req_core_001_the_system_is_in_the_phase_derive() {
    let mut app = App::new();
    app.add_plugin(CorePlugin);
    let systems = app.systems();
    let derive = systems.iter().find(|(phase, _)| *phase == Phase::Derive);
    let names = &derive.expect("the phase is listed").1;
    assert!(
        names
            .iter()
            .any(|name| name.contains("propagate_transforms")),
        "{names:?}"
    );
}

#[test]
fn req_core_017_a_world_that_no_app_made_gives_the_global_transform_too() {
    let mut world = World::new();

    let entity = world.spawn(Transform::from_xyz(1.0, 2.0, 3.0));

    assert!(world.get::<GlobalTransform>(entity).is_some());
}
