//! `Parent` and `Children` agree (REQ-CORE-004), and a walk of the hierarchy ends
//! (REQ-CORE-005).

use vibe_core::ecs::{Commands, Entity, HierarchyError, Res, World};
use vibe_core::{resource, App, Children, GlobalTransform, Parent, Transform};

fn children(world: &World, parent: Entity) -> Vec<Entity> {
    world
        .get::<Children>(parent)
        .map(|children| children.iter().copied().collect())
        .unwrap_or_default()
}

fn parent(world: &World, child: Entity) -> Option<Entity> {
    world.get::<Parent>(child).map(Parent::get)
}

#[test]
fn req_core_004_setting_a_parent_writes_both_sides() {
    let mut world = World::new();
    let old = world.spawn_empty();
    let new = world.spawn_empty();
    let child = world.spawn_empty();
    let other = world.spawn_empty();

    assert_eq!(world.set_parent(child, old), Ok(()));
    assert_eq!(world.set_parent(other, old), Ok(()));
    assert_eq!(parent(&world, child), Some(old));
    assert_eq!(children(&world, old), [child, other]);

    // To a new parent: in its list, and out of the old one.
    assert_eq!(world.set_parent(child, new), Ok(()));
    assert_eq!(parent(&world, child), Some(new));
    assert_eq!(children(&world, new), [child]);
    assert_eq!(children(&world, old), [other]);

    // The same parent again changes nothing.
    assert_eq!(world.set_parent(child, new), Ok(()));
    assert_eq!(children(&world, new), [child]);
}

#[test]
fn req_core_004_a_parent_that_is_put_as_a_component_writes_both_sides_too() {
    let mut world = World::new();
    let first = world.spawn_empty();
    let second = world.spawn_empty();

    // With the other components of a new entity.
    let child = world.spawn((Transform::default(), Parent(first)));
    assert_eq!(children(&world, first), [child]);

    // Later, in place of the one it had.
    world.insert(child, Parent(second));
    assert_eq!(children(&world, first), []);
    assert_eq!(children(&world, second), [child]);

    // Taken away as a component.
    world.remove::<Parent>(child);
    assert_eq!(children(&world, second), []);
}

#[test]
fn req_core_004_removing_the_parent_link_takes_the_child_out_of_the_list() {
    let mut world = World::new();
    let top = world.spawn_empty();
    let child = world.spawn(Parent(top));
    let stays = world.spawn(Parent(top));

    assert!(world.remove_parent(child));

    assert_eq!(parent(&world, child), None);
    assert_eq!(children(&world, top), [stays]);
    assert!(!world.remove_parent(child));
    assert!(world.contains(child));
}

#[test]
fn req_core_004_removing_an_entity_removes_what_is_under_it_and_leaves_no_dead_link() {
    let mut world = World::new();
    let top = world.spawn_empty();
    let middle = world.spawn(Parent(top));
    let leaf = world.spawn(Parent(middle));
    let other_leaf = world.spawn(Parent(middle));
    let beside = world.spawn(Parent(top));

    assert!(world.despawn(middle));

    for gone in [middle, leaf, other_leaf] {
        assert!(!world.contains(gone));
    }
    assert!(world.contains(top) && world.contains(beside));
    assert_eq!(children(&world, top), [beside]);

    // A leaf alone: out of the list of its parent.
    assert!(world.despawn(beside));
    assert_eq!(children(&world, top), []);
    assert!(!world.despawn(beside));
}

#[test]
fn req_core_004_an_entity_under_itself_is_refused_with_an_error() {
    let mut world = World::new();
    let top = world.spawn_empty();
    let middle = world.spawn(Parent(top));
    let leaf = world.spawn(Parent(middle));
    let gone = world.spawn_empty();
    world.despawn(gone);

    assert_eq!(
        world.set_parent(top, top),
        Err(HierarchyError::OwnParent(top))
    );
    let cycle = HierarchyError::Cycle {
        child: top,
        parent: leaf,
    };
    assert_eq!(world.set_parent(top, leaf), Err(cycle));
    assert_eq!(
        world
            .set_parent(top, middle)
            .map_err(|error| error.to_string()),
        {
            Err(format!(
                "the entity {middle:?} is under {top:?} and cannot be its parent"
            ))
        }
    );
    assert_eq!(
        world.set_parent(leaf, gone),
        Err(HierarchyError::Missing(gone))
    );
    assert_eq!(
        world.set_parent(gone, top),
        Err(HierarchyError::Missing(gone))
    );

    // Nothing changed.
    assert_eq!(parent(&world, top), None);
    assert_eq!(parent(&world, leaf), Some(middle));
    assert_eq!(children(&world, top), [middle]);
    assert_eq!(children(&world, middle), [leaf]);
    assert_eq!(children(&world, leaf), []);
}

#[derive(Clone, Copy)]
struct Family {
    top: Entity,
    child: Entity,
}
resource!(Family);

#[test]
fn req_core_004_commands_set_and_remove_a_parent_and_remove_what_is_under_an_entity() {
    fn link(mut commands: Commands, family: Res<Family>) {
        commands.set_parent(family.child, family.top);
        // Refused, and written to the log.
        commands.set_parent(family.top, family.child);
    }
    fn unlink(mut commands: Commands, family: Res<Family>) {
        commands.remove_parent(family.child);
    }
    fn remove(mut commands: Commands, family: Res<Family>) {
        commands.despawn(family.top);
    }
    fn after_one_frame(system_app: impl FnOnce(&mut App, Family)) -> (App, Family) {
        let mut app = App::new();
        let family = Family {
            top: app.world_mut().spawn_empty(),
            child: app.world_mut().spawn_empty(),
        };
        app.insert_resource(family);
        system_app(&mut app, family);
        app.update();
        (app, family)
    }

    let (app, family) = after_one_frame(|app, _| {
        app.add_system(link);
    });
    assert_eq!(parent(app.world(), family.child), Some(family.top));
    assert_eq!(parent(app.world(), family.top), None);
    assert_eq!(children(app.world(), family.top), [family.child]);

    let mut app = app;
    app.add_system(unlink);
    app.update();
    // `link` runs again in the same frame; the two have no order. Either way the lists agree.
    let linked = parent(app.world(), family.child) == Some(family.top);
    assert_eq!(children(app.world(), family.top).len(), usize::from(linked));

    let (app, family) = after_one_frame(|app, family| {
        app.world_mut()
            .set_parent(family.child, family.top)
            .expect("the two exist");
        app.add_system(remove);
    });
    assert!(!app.world().contains(family.top));
    assert!(!app.world().contains(family.child));
}

#[test]
fn req_core_004_an_entity_that_a_system_makes_with_a_parent_is_in_the_list() {
    fn make(mut commands: Commands, family: Res<Family>) {
        let made = commands.spawn(Parent(family.top));
        commands.spawn(Parent(made));
    }
    let mut app = App::new();
    let top = app.world_mut().spawn_empty();
    app.insert_resource(Family { top, child: top });
    app.add_system(make);

    app.update();

    let made = children(app.world(), top);
    assert_eq!(made.len(), 1);
    assert_eq!(children(app.world(), made[0]).len(), 1);
}

#[test]
fn req_core_004_children_are_listed_in_the_order_in_which_they_got_the_parent() {
    let mut world = World::new();
    let top = world.spawn_empty();
    let elsewhere = world.spawn_empty();
    let made: Vec<Entity> = (0..12)
        .map(|index| {
            if index % 2 == 0 {
                return world.spawn(Parent(top));
            }
            let child = world.spawn_empty();
            world.set_parent(child, top).expect("the two exist");
            child
        })
        .collect();
    assert_eq!(children(&world, top), made);

    // Every way to leave, from the front, the middle and the end.
    world.despawn(made[0]);
    world.remove_parent(made[3]);
    world.set_parent(made[5], elsewhere).expect("the two exist");
    world.remove::<Parent>(made[11]);
    let stay = [1, 2, 4, 6, 7, 8, 9, 10].map(|index| made[index]);
    assert_eq!(children(&world, top), stay);

    // Most of them leave, and the rest keep their order.
    for index in [1, 4, 7, 8, 9] {
        world.despawn(made[index]);
    }
    assert_eq!(children(&world, top), [made[2], made[6], made[10]]);
    assert_eq!(world.get::<Children>(top).map(Children::len), Some(3));

    // One that comes back, and one that is new, are listed last.
    world.set_parent(made[5], top).expect("the two exist");
    let new = world.spawn(Parent(top));
    let listed = [made[2], made[6], made[10], made[5], new];
    assert_eq!(children(&world, top), listed);
}

#[test]
fn req_core_004_a_child_is_listed_once() {
    fn twice(mut commands: Commands, family: Res<Family>) {
        let child = commands.spawn(Parent(family.top));
        commands.insert(child, Parent(family.top));
        commands.set_parent(child, family.top);
        commands.spawn(Parent(family.top));
    }
    let mut world = World::new();
    let top = world.spawn_empty();
    let first = world.spawn(Parent(top));
    let second = world.spawn(Parent(top));
    let third = world.spawn(Parent(top));

    // The same parent again: the child is listed once, and last.
    world.set_parent(first, top).expect("the two exist");
    world.insert(second, Parent(top));
    assert_eq!(children(&world, top), [third, first, second]);

    // By commands, to a parent that has no list yet.
    let mut app = App::new();
    let top = app.world_mut().spawn_empty();
    app.insert_resource(Family { top, child: top });
    app.add_system(twice);
    app.update();
    let made = children(app.world(), top);
    assert_eq!(made.len(), 2);
    assert_ne!(made[0], made[1]);
    assert_eq!(app.world().get::<Children>(top).map(Children::len), Some(2));
}

/// An app with the transform system, and two entities that are each the parent of the
/// other, which only writing the component by hand can make.
fn app_with_a_cycle() -> (App, Entity, Entity) {
    let mut app = App::new();
    app.add_plugin(vibe_core::CorePlugin);
    let world = app.world_mut();
    let moved = Transform::from_xyz(1.0, 0.0, 0.0);
    let first = world.spawn((moved, GlobalTransform::default()));
    let second = world.spawn((moved, GlobalTransform::default(), Parent(first)));
    world.insert(first, Parent(second));
    (app, first, second)
}

#[test]
fn req_core_005_the_transform_system_ends_with_a_cycle_of_parents() {
    let (mut app, first, second) = app_with_a_cycle();
    let world = app.world_mut();
    assert_eq!(children(world, first), [second]);
    assert_eq!(children(world, second), [first]);
    // An entity beside the cycle, under one of its members and with a child of its own.
    let beside = world.spawn((Transform::default(), GlobalTransform::default()));
    let under = world.spawn((
        Transform::from_xyz(0.0, 2.0, 0.0),
        GlobalTransform::default(),
        Parent(beside),
    ));

    app.update();
    app.update();

    let place = app
        .world()
        .get::<GlobalTransform>(under)
        .expect("it has one");
    assert_eq!(place.position(), glam::Vec3::new(0.0, 2.0, 0.0));
}

#[test]
fn req_core_005_a_parent_that_does_not_exist_any_more_does_not_stop_the_walk() {
    let mut app = App::new();
    app.add_plugin(vibe_core::CorePlugin);
    let world = app.world_mut();
    let gone = world.spawn_empty();
    world.despawn(gone);
    let orphan = world.spawn((
        Transform::from_xyz(3.0, 0.0, 0.0),
        GlobalTransform::default(),
        Parent(gone),
    ));
    let root = world.spawn((
        Transform::from_xyz(0.0, 1.0, 0.0),
        GlobalTransform::default(),
    ));
    let child = world.spawn((
        Transform::default(),
        GlobalTransform::default(),
        Parent(root),
    ));

    app.update();

    assert!(app.world().get::<Children>(gone).is_none());
    assert_eq!(parent(app.world(), orphan), Some(gone));
    let place = app
        .world()
        .get::<GlobalTransform>(child)
        .expect("it has one");
    assert_eq!(place.position(), glam::Vec3::new(0.0, 1.0, 0.0));
}
