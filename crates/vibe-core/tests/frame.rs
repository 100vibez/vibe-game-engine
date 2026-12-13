//! The phases of a frame and the order between systems (REQ-CORE-010, REQ-CORE-011).

use vibe_core::ecs::{Commands, Entity, Query, ResMut, SystemOrder, World};
use vibe_core::{component, resource, system_group, App, Clock, FixedTime, Phase};

#[derive(Default)]
struct Log(Vec<&'static str>);
resource!(Log);

struct Marker;
component!(Marker);

#[derive(Default)]
struct Count(usize);
resource!(Count);

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
struct Movement;
system_group!(Movement);

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
struct NeverAdded;
system_group!(NeverAdded);

fn app() -> App {
    let mut app = App::new();
    app.insert_resource(Log::default());
    app.insert_resource(Count::default());
    app
}

fn log(app: &App) -> Vec<&'static str> {
    app.world().resource::<Log>().0.clone()
}

fn note(name: &'static str) -> impl FnMut(ResMut<Log>) {
    move |mut log: ResMut<Log>| log.0.push(name)
}

fn first(mut log: ResMut<Log>) {
    log.0.push("first");
}

fn second(mut log: ResMut<Log>) {
    log.0.push("second");
}

fn third(mut log: ResMut<Log>) {
    log.0.push("third");
}

fn never_added() {}

fn of_world(world: &mut World) {
    world.resource_mut::<Log>().0.push("of world");
}

#[test]
fn req_core_010_the_phases_run_in_their_order_whatever_the_order_of_adding() {
    let mut app = app();
    // Added from the last phase to the first.
    app.add_system_in(Phase::Draw, note("draw"));
    app.add_system_in(Phase::Collect, note("collect"));
    app.add_system_in(Phase::Derive, note("derive"));
    app.add_system(note("no phase named"));
    app.add_system_in(Phase::FixedStep, note("fixed step"));
    app.add_system_in(Phase::Input, note("input"));
    app.add_startup_system(note("startup"));
    app.add_pre_startup_system(note("before startup"));
    let step = app.world().resource::<FixedTime>().step();

    // A frame as long as one fixed step.
    app.world_mut().resource_mut::<Clock>().set_frame(step);
    app.update();

    let one_frame = [
        "input",
        "fixed step",
        "no phase named",
        "derive",
        "collect",
        "draw",
    ];
    assert_eq!(log(&app)[..2], ["before startup", "startup"]);
    assert_eq!(log(&app)[2..], one_frame);

    app.world_mut().resource_mut::<Clock>().set_frame(step);
    app.update();
    assert_eq!(log(&app)[8..], one_frame);
}

#[test]
fn req_core_010_a_system_with_no_phase_runs_in_update() {
    let mut app = app();
    app.add_system(first);
    app.add_system_in(Phase::Update, second);

    let systems = app.systems();

    let update = &systems[2];
    assert_eq!(update.0, Phase::Update);
    assert_eq!(update.1.len(), 2);
    // The only other systems are those of the engine that start a frame, and the one that
    // tells the window about its cursor (REQ-INPUT-011).
    assert_eq!(systems[0].1.len(), 4);
    assert_eq!(systems[4].1.len(), 1);
    assert!(systems[1..]
        .iter()
        .all(|(phase, names)| matches!(phase, Phase::Update | Phase::Collect) || names.is_empty()));
}

#[test]
fn req_core_010_what_commands_ask_for_is_in_the_world_before_the_next_phase() {
    fn spawn(mut commands: Commands) {
        commands.spawn(Marker);
    }
    fn count(markers: Query<Entity, vibe_core::ecs::With<Marker>>, mut count: ResMut<Count>) {
        count.0 = markers.iter().count();
    }
    let mut app = app();
    app.add_system_in(Phase::Derive, count);
    app.add_system_in(Phase::Update, spawn);

    app.update();

    assert_eq!(app.world().resource::<Count>().0, 1);
}

#[test]
fn req_core_010_the_app_lists_its_phases_and_the_systems_of_each_in_the_order_they_run() {
    let mut app = app();
    app.add_system_in(Phase::Derive, third.after(second));
    app.add_system_in(Phase::Derive, (first, second).chain());
    app.add_system_in(Phase::Draw, of_world);

    let systems = app.systems();

    let phases: Vec<Phase> = systems.iter().map(|(phase, _)| *phase).collect();
    assert_eq!(phases, Phase::ALL);
    let short = |names: &[String]| -> Vec<String> {
        names
            .iter()
            .map(|name| name.rsplit("::").next().unwrap_or(name).to_string())
            .collect()
    };
    assert_eq!(short(&systems[3].1), ["first", "second", "third"]);
    assert_eq!(short(&systems[5].1), ["of_world"]);
    let mut input = short(&systems[0].1);
    assert_eq!(input[..2], ["advance_time", "drop_read_events"]);
    // These two have no order between them.
    input[2..].sort();
    assert_eq!(input[2..], ["follow_window", "note_resize"]);
    assert_eq!(short(&systems[4].1), ["tell_window"]);

    // The list is the same after a frame has run.
    app.update();
    assert_eq!(app.systems(), systems);
    assert_eq!(log(&app), ["first", "second", "third", "of world"]);
}

#[test]
fn req_core_011_a_stated_order_holds_whatever_the_order_of_adding() {
    let mut app = app();
    app.add_system(third.after(second));
    app.add_system(second);
    app.add_system(first.before(second));

    app.update();
    app.update();

    assert_eq!(
        log(&app),
        ["first", "second", "third", "first", "second", "third"]
    );
}

#[test]
fn req_core_011_a_row_of_systems_runs_in_the_order_of_the_row() {
    let mut app = app();
    app.add_system((third, first, second).chain());

    app.update();

    assert_eq!(log(&app), ["third", "first", "second"]);
}

#[test]
fn req_core_011_a_system_states_an_order_to_a_group_without_naming_its_systems() {
    let mut app = app();
    app.add_system(third.after(Movement));
    app.add_system(first.before(Movement));
    app.add_system((note("walk"), note("fall")).in_group(Movement));

    app.update();

    let log = log(&app);
    assert_eq!(log.len(), 4);
    assert_eq!(log[0], "first");
    assert_eq!(log[3], "third");
}

#[test]
fn req_core_011_what_commands_ask_for_is_in_the_world_for_a_system_that_runs_after() {
    fn spawn(mut commands: Commands) {
        commands.spawn(Marker);
    }
    fn count(markers: Query<&Marker>, mut count: ResMut<Count>) {
        count.0 = markers.iter().count();
    }
    let mut app = app();
    app.add_system(count.after(spawn));
    app.add_system(spawn);

    app.update();

    assert_eq!(app.world().resource::<Count>().0, 1);
}

#[test]
#[should_panic(expected = "the phase Update cannot run: its systems cannot be put in order")]
fn req_core_011_orders_that_form_a_loop_are_an_error_at_the_first_update() {
    let mut app = app();
    app.add_system(first.after(second));
    app.add_system(second.after(first));

    app.update();
}

#[test]
fn req_core_011_the_error_of_a_loop_names_its_systems() {
    let mut app = app();
    app.add_system(first.after(second));
    app.add_system(second.after(first));

    let panic = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| app.update()))
        .expect_err("a loop of orders is an error");

    let message = panic.downcast_ref::<String>().expect("the error is a text");
    assert!(message.contains("first"), "{message}");
    assert!(message.contains("second"), "{message}");
}

#[test]
fn req_core_011_an_order_to_something_that_was_never_added_has_no_effect() {
    let mut app = app();
    app.add_system(first.after(never_added).before(NeverAdded));
    app.add_system(second.after(NeverAdded));

    app.update();

    let mut log = log(&app);
    log.sort_unstable();
    assert_eq!(log, ["first", "second"]);
}

#[test]
fn req_core_011_the_app_reports_systems_that_change_the_same_data_with_no_order() {
    let mut app = app();
    app.check_order(true);
    app.add_system(first);
    app.add_system(second);
    app.add_system_in(Phase::Derive, (first, second).chain());

    let unordered = app.unordered_systems();

    assert_eq!(unordered.len(), 1, "{unordered:?}");
    let (phase, pairs) = &unordered[0];
    assert_eq!(*phase, Phase::Update);
    assert!(
        pairs.contains("first") && pairs.contains("second"),
        "{pairs}"
    );
    assert!(pairs.contains("Log"), "{pairs}");

    // The systems still run, and the report stays.
    app.update();
    assert_eq!(log(&app).len(), 4);
    assert_eq!(app.unordered_systems().len(), 1);
}

#[test]
fn req_core_011_the_report_is_empty_when_the_order_is_stated_and_when_it_is_off() {
    let mut ordered = app();
    ordered.check_order(true);
    ordered.add_system(second.after(first));
    ordered.add_system(first);
    assert!(ordered.unordered_systems().is_empty());

    let mut off = app();
    off.add_system(first);
    off.add_system(second);
    assert!(off.unordered_systems().is_empty());
}
