//! Unit tests of `App`.

use super::*;
use crate::ecs::*;

#[test]
fn test_app_creation() {
    let app = App::new();
    assert!(app.world.contains_resource::<Time>());
}

#[test]
fn test_add_resource() {
    #[derive(PartialEq, Debug)]
    struct TestResource(i32);
    crate::resource!(TestResource);

    let mut app = App::new();
    app.insert_resource(TestResource(42));

    let resource = app.world.get_resource::<TestResource>();
    assert_eq!(resource, Some(&TestResource(42)));
}

#[test]
fn test_add_system() {
    #[derive(Default)]
    struct Counter(i32);
    crate::resource!(Counter);

    fn increment_system(mut counter: ResMut<Counter>) {
        counter.0 += 1;
    }

    let mut app = App::new();
    app.insert_resource(Counter::default());
    app.add_system(increment_system);

    app.update();
    let counter = app.world.get_resource::<Counter>().unwrap();
    assert_eq!(counter.0, 1);

    app.update();
    let counter = app.world.get_resource::<Counter>().unwrap();
    assert_eq!(counter.0, 2);
}

#[test]
fn test_plugin_system() {
    use crate::Plugin;

    #[derive(Default)]
    struct PluginResource(i32);
    crate::resource!(PluginResource);

    struct TestPlugin;

    impl Plugin for TestPlugin {
        fn build(&self, app: &mut App) {
            app.insert_resource(PluginResource(100));
        }
    }

    let mut app = App::new();
    app.add_plugin(TestPlugin);

    let resource = app.world.get_resource::<PluginResource>();
    assert_eq!(resource.map(|r| r.0), Some(100));
}

/// What the systems of the tests of REQ-CORE-024 saw.
#[derive(Default)]
struct Seen {
    /// The frames in which the system after the one that asks ran, and whether it saw the
    /// request.
    after: Vec<(u64, bool)>,
    /// The frames in which the system of the phase `Draw` ran.
    drawn: Vec<u64>,
}
crate::resource!(Seen);

/// Asks to end in the third frame.
fn end_in_frame_three(time: Res<Time>, mut end: ResMut<EndRequest>) {
    if time.frame_count() == 3 {
        end.ask();
    }
}

fn note_after(time: Res<Time>, end: Res<EndRequest>, mut seen: ResMut<Seen>) {
    seen.after.push((time.frame_count(), end.is_asked()));
}

fn note_drawn(time: Res<Time>, mut seen: ResMut<Seen>) {
    seen.drawn.push(time.frame_count());
}

/// An app whose system asks to end in frame 3, with systems that run after it.
fn ending_app() -> App {
    let mut app = App::new();
    app.insert_resource(Seen::default());
    app.add_system(note_after.after(end_in_frame_three))
        .add_system(end_in_frame_three)
        .add_system_in(Phase::Draw, note_drawn);
    app
}

#[test]
fn req_core_024_an_app_that_asks_to_end_in_frame_n_runs_n_frames_and_returns() {
    let mut app = ending_app();
    assert!(!app.end_asked(), "nothing asked before the first frame");
    app.run_without_window();
    assert!(app.end_asked());
    assert_eq!(app.world().resource::<Time>().frame_count(), 3);
}

#[test]
fn req_core_024_the_frame_that_asks_to_end_runs_to_its_end() {
    let mut app = ending_app();
    app.run_without_window();
    let seen = app.world().resource::<Seen>();
    let after = [(1, false), (2, false), (3, true)];
    assert_eq!(
        seen.after, after,
        "a system after the one that asks sees it"
    );
    assert_eq!(seen.drawn, [1, 2, 3], "the last frame is drawn");
}

#[test]
fn req_core_024_an_app_asks_nothing_by_itself() {
    let mut app = App::new();
    for _ in 0..3 {
        app.update();
    }
    assert!(!app.end_asked());
    assert_eq!(app.world().resource::<EndRequest>(), &EndRequest::default());
}
