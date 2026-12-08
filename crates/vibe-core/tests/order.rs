//! The order of systems, stated with operations of the engine (REQ-CORE-015).

use vibe_core::ecs::{world_system, OrderedSystems, ResMut, SystemOrder, World};
use vibe_core::{resource, system_group, App, Phase};

#[derive(Default)]
struct Log(Vec<&'static str>);
resource!(Log);

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
struct Middle;
system_group!(Middle);

fn first(mut log: ResMut<Log>) {
    log.0.push("first");
}
fn second(mut log: ResMut<Log>) {
    log.0.push("second");
}
fn third(mut log: ResMut<Log>) {
    log.0.push("third");
}
fn of_world(world: &mut World) {
    world.resource_mut::<Log>().0.push("of world");
}

fn log_after(add: impl FnOnce(&mut App)) -> Vec<&'static str> {
    let mut app = App::new();
    app.insert_resource(Log::default());
    add(&mut app);
    app.update();
    app.world().resource::<Log>().0.clone()
}

#[test]
fn req_core_015_a_system_runs_before_or_after_another_system_function() {
    let after = log_after(|app| {
        app.add_system(first.after(second));
        app.add_system(second.after(third));
        app.add_system(third);
    });
    assert_eq!(after, ["third", "second", "first"]);

    let before = log_after(|app| {
        app.add_system(first);
        app.add_system(second.before(first));
        app.add_system(third.before(second));
    });
    assert_eq!(before, ["third", "second", "first"]);
}

#[test]
fn req_core_015_systems_written_together_run_one_after_the_other() {
    assert_eq!(
        log_after(|app| {
            app.add_system((third, first, second).chain());
        }),
        ["third", "first", "second"]
    );
    assert_eq!(
        log_after(|app| {
            app.add_system((second, third, first).chain());
        }),
        ["second", "third", "first"]
    );
}

#[test]
fn req_core_015_a_system_states_its_order_to_a_group() {
    let log = log_after(|app| {
        app.add_system(third.after(Middle));
        app.add_system(first.before(Middle));
        app.add_system(second.in_group(Middle));
    });
    assert_eq!(log, ["first", "second", "third"]);

    // Several systems go into a group together, and keep their own order.
    let log = log_after(|app| {
        app.add_system(first.after(Middle));
        app.add_system((third, second).chain().in_group(Middle));
    });
    assert_eq!(log, ["third", "second", "first"]);
}

#[test]
fn req_core_015_the_operations_give_a_type_of_the_engine_that_the_app_takes_everywhere() {
    let ordered: OrderedSystems = first.after(second);
    let grouped: OrderedSystems = ordered.in_group(Middle);
    let chained: OrderedSystems = (second, third).chain();

    let mut app = App::new();
    app.insert_resource(Log::default());
    app.add_system_in(Phase::Derive, grouped);
    app.add_system_in(Phase::Derive, chained.before(first));
    app.add_startup_system(third.after(second));
    app.add_startup_system(second);
    app.add_pre_startup_system((first, second).chain());
    app.update();

    assert_eq!(
        app.world().resource::<Log>().0,
        ["first", "second", "second", "third", "second", "third", "first"]
    );
}

#[test]
fn req_core_015_a_function_of_the_world_states_an_order_through_world_system() {
    let made: OrderedSystems = world_system(of_world);
    let log = log_after(|app| {
        app.add_system(first.after(Middle));
        app.add_system(made.in_group(Middle).after(second));
        app.add_system(second);
    });
    assert_eq!(log, ["second", "of world", "first"]);

    // Next to system functions, written together.
    let log = log_after(|app| {
        app.add_system((first, world_system(of_world), second).chain());
    });
    assert_eq!(log, ["first", "of world", "second"]);
}

#[test]
fn req_core_015_a_function_with_no_order_is_added_as_before() {
    let log = log_after(|app| {
        app.add_system(first);
        app.add_system(of_world);
    });

    assert_eq!(log.len(), 2);
    assert!(log.contains(&"first") && log.contains(&"of world"));
}
