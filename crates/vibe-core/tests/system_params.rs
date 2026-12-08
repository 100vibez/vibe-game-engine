//! Resources and events as system parameters of the engine (REQ-CORE-014).

use vibe_core::ecs::{
    EventReader, EventWriter, OptionalRes, OptionalResMut, Res, ResMut, SystemOrder,
};
use vibe_core::{event, resource, App};

struct Score(u32);
resource!(Score);

/// What the reading system saw in each frame: the value, whether it changed, whether it
/// was put.
#[derive(Default)]
struct Seen(Vec<(u32, bool, bool)>);
resource!(Seen);

#[derive(Default)]
struct Frames(u32);
resource!(Frames);

#[derive(Debug, Clone, Copy, PartialEq)]
struct Hit(u32);
event!(Hit);

struct NeverAdded;
event!(NeverAdded);

fn panic_text(work: impl FnOnce()) -> String {
    let panic = std::panic::catch_unwind(std::panic::AssertUnwindSafe(work))
        .expect_err("the work stops with a panic");
    panic
        .downcast_ref::<String>()
        .cloned()
        .or_else(|| panic.downcast_ref::<&str>().map(ToString::to_string))
        .expect("the panic has a text")
}

#[test]
fn req_core_014_res_reads_the_value_and_says_whether_it_changed_or_was_put() {
    fn add_in_the_third_frame(mut score: ResMut<Score>, mut frames: ResMut<Frames>) {
        frames.0 += 1;
        if frames.0 == 3 {
            score.0 += 5;
        }
    }
    fn read(score: Res<Score>, mut seen: ResMut<Seen>) {
        seen.0.push((score.0, score.is_changed(), score.is_added()));
    }
    let mut app = App::new();
    app.insert_resource(Score(1));
    app.insert_resource(Seen::default());
    app.insert_resource(Frames::default());
    app.add_system((add_in_the_third_frame, read).chain());

    for _ in 0..4 {
        app.update();
    }

    assert_eq!(
        app.world().resource::<Seen>().0,
        [
            // New for the system: put and changed.
            (1, true, true),
            // A system that took it to change, and did not change it, changed nothing.
            (1, false, false),
            (6, true, false),
            (6, false, false),
        ]
    );
}

#[test]
fn req_core_014_res_mut_can_do_what_res_can_and_change_the_value() {
    fn double(mut score: ResMut<Score>, mut seen: ResMut<Seen>) {
        seen.0.push((score.0, score.is_changed(), score.is_added()));
        if score.0 < 4 {
            score.0 *= 2;
        }
    }
    let mut app = App::new();
    app.insert_resource(Score(1));
    app.insert_resource(Seen::default());
    app.add_system(double);

    for _ in 0..4 {
        app.update();
    }

    assert_eq!(app.world().resource::<Score>().0, 4);
    assert_eq!(
        app.world().resource::<Seen>().0,
        [
            (1, true, true),
            // Its own change of the frame before is not a change for it.
            (2, false, false),
            (4, false, false),
            (4, false, false),
        ]
    );
}

#[test]
fn req_core_014_a_resource_that_may_be_missing_gives_nothing_when_it_is_missing() {
    fn read(score: OptionalRes<Score>, mut seen: ResMut<Seen>) {
        seen.0
            .push((score.get().map_or(0, |score| score.0), false, false));
    }
    fn add(mut score: OptionalResMut<Score>) {
        let before = score.get().map(|score| score.0);
        if let Some(score) = score.get_mut() {
            score.0 += 1;
        }
        assert_eq!(
            score.get().map(|score| score.0),
            before.map(|before| before + 1)
        );
    }
    let mut app = App::new();
    app.insert_resource(Seen::default());
    app.add_system((add, read).chain());

    app.update();
    app.insert_resource(Score(10));
    app.update();
    app.update();

    let values: Vec<u32> = app
        .world()
        .resource::<Seen>()
        .0
        .iter()
        .map(|seen| seen.0)
        .collect();
    assert_eq!(values, [0, 11, 12]);
}

#[test]
fn req_core_014_a_change_through_the_parameter_that_may_be_missing_counts_as_changed() {
    fn add_once(mut score: OptionalResMut<Score>, mut frames: ResMut<Frames>) {
        frames.0 += 1;
        if frames.0 == 2 {
            score.get_mut().expect("the score is there").0 += 1;
        }
    }
    fn read(score: Res<Score>, mut seen: ResMut<Seen>) {
        seen.0.push((score.0, score.is_changed(), score.is_added()));
    }
    let mut app = App::new();
    app.insert_resource(Score(1));
    app.insert_resource(Seen::default());
    app.insert_resource(Frames::default());
    app.add_system((add_once, read).chain());

    for _ in 0..3 {
        app.update();
    }

    assert_eq!(
        app.world().resource::<Seen>().0,
        [(1, true, true), (2, true, false), (2, false, false)]
    );
}

#[test]
fn req_core_014_a_system_with_a_missing_resource_stops_the_app_and_names_both() {
    fn read_the_score(score: Res<Score>) {
        let _ = score.0;
    }
    fn change_the_score(mut score: ResMut<Score>) {
        score.0 += 1;
    }

    let mut app = App::new();
    app.add_system(read_the_score);
    let text = panic_text(|| app.update());
    assert!(text.contains("read_the_score"), "{text}");
    assert!(text.contains("Score"), "{text}");

    let mut app = App::new();
    app.add_system(change_the_score);
    let text = panic_text(|| app.update());
    assert!(text.contains("change_the_score"), "{text}");
    assert!(text.contains("Score"), "{text}");
}

#[derive(Default)]
struct Heard(Vec<u32>, Vec<bool>);
resource!(Heard);

#[test]
fn req_core_014_a_reader_gets_each_event_once_in_the_order_it_was_sent() {
    fn send(mut hits: EventWriter<Hit>, mut frames: ResMut<Frames>) {
        frames.0 += 1;
        if frames.0 <= 2 {
            hits.send(Hit(frames.0 * 10 + 1));
            hits.send(Hit(frames.0 * 10 + 2));
            hits.send(Hit(frames.0 * 10 + 3));
        }
    }
    fn hear(mut hits: EventReader<Hit>, mut heard: ResMut<Heard>) {
        let empty = hits.is_empty();
        heard.1.push(empty);
        let before = heard.0.len();
        heard.0.extend(hits.read().map(|hit| hit.0));
        assert_eq!(empty, heard.0.len() == before);
        assert!(hits.is_empty());
    }
    let mut app = App::new();
    app.add_event::<Hit>();
    app.insert_resource(Frames::default());
    app.insert_resource(Heard::default());
    app.add_system((send, hear).chain());

    for _ in 0..4 {
        app.update();
    }

    let heard = app.world().resource::<Heard>();
    assert_eq!(heard.0, [11, 12, 13, 21, 22, 23]);
    assert_eq!(heard.1, [false, false, true, true]);
}

#[test]
fn req_core_014_code_that_holds_the_world_sends_an_event_and_counts_the_kept_ones() {
    fn hear(mut hits: EventReader<Hit>, mut heard: ResMut<Heard>) {
        heard.0.extend(hits.read().map(|hit| hit.0));
    }
    let mut app = App::new();
    app.add_event::<Hit>();
    app.insert_resource(Heard::default());
    app.add_system(hear);
    assert_eq!(app.world().event_count::<Hit>(), 0);

    app.world_mut().send_event(Hit(1));
    app.world_mut().send_event(Hit(2));
    assert_eq!(app.world().event_count::<Hit>(), 2);
    app.update();

    assert_eq!(app.world().resource::<Heard>().0, [1, 2]);
}

#[test]
fn req_core_014_the_world_does_not_send_an_event_of_a_type_that_was_not_added() {
    let mut app = App::new();
    assert_eq!(app.world().event_count::<NeverAdded>(), 0);

    let text = panic_text(|| app.world_mut().send_event(NeverAdded));

    assert!(text.contains("NeverAdded"), "{text}");
    assert!(text.contains("App::add_event"), "{text}");
}
