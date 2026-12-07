//! Tests of the startup schedule of `App` (REQ-CORE-003).

use vibe_core::ecs::*;
use vibe_core::App;

/// What ran, in the order in which it ran.
#[derive(Default)]
struct Log(Vec<&'static str>);
vibe_core::resource!(Log);

fn pre_startup(mut log: ResMut<Log>) {
    log.0.push("pre-startup");
}

fn startup(mut log: ResMut<Log>) {
    log.0.push("startup");
}

fn update(mut log: ResMut<Log>) {
    log.0.push("update");
}

fn log_of(app: &App) -> &[&'static str] {
    &app.world().get_resource::<Log>().expect("the log").0
}

#[test]
fn req_core_003_a_startup_system_runs_once_over_many_frames() {
    let mut app = App::new();
    app.insert_resource(Log::default());
    app.add_startup_system(startup);

    for _ in 0..5 {
        app.update();
    }

    assert_eq!(log_of(&app), ["startup"]);
}

#[test]
fn req_core_003_startup_systems_run_before_the_systems_of_the_first_frame() {
    let mut app = App::new();
    app.insert_resource(Log::default());
    // Added in the opposite order, to show that the order of the calls does not decide.
    app.add_system(update);
    app.add_startup_system(startup);
    app.add_pre_startup_system(pre_startup);

    app.update();
    app.update();

    assert_eq!(log_of(&app), ["pre-startup", "startup", "update", "update"]);
}

#[test]
fn req_core_003_what_a_startup_system_spawns_is_there_in_the_first_frame() {
    struct Player;
    vibe_core::component!(Player);

    #[derive(Default)]
    struct Found(Vec<usize>);
    vibe_core::resource!(Found);

    fn spawn_player(mut commands: Commands) {
        commands.spawn(Player);
    }

    fn count_players(players: Query<&Player>, mut found: ResMut<Found>) {
        found.0.push(players.iter().count());
    }

    let mut app = App::new();
    app.insert_resource(Found::default());
    app.add_startup_system(spawn_player);
    app.add_system(count_players);

    app.update();
    app.update();

    let found = app.world().get_resource::<Found>().expect("the record");
    assert_eq!(found.0, [1, 1]);
}

#[test]
fn req_core_003_a_startup_system_that_fails_is_not_run_again() {
    /// The result of the one attempt, and how many attempts were made.
    #[derive(Default)]
    struct Attempts {
        count: u32,
        failure: Option<&'static str>,
    }
    vibe_core::resource!(Attempts);

    fn failing(mut attempts: ResMut<Attempts>) {
        attempts.count += 1;
        attempts.failure = Some("the file is missing");
    }

    let mut app = App::new();
    app.insert_resource(Attempts::default());
    app.add_startup_system(failing);

    for _ in 0..3 {
        app.update();
    }

    let attempts = app.world().get_resource::<Attempts>().expect("the record");
    assert_eq!(attempts.count, 1);
    assert_eq!(attempts.failure, Some("the file is missing"));
}
