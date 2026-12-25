use super::*;
use vibe_core::ecs::World;

const FRAME: f32 = 1.0 / 60.0;

fn entities() -> [Entity; 4] {
    let mut world = World::new();
    [(); 4].map(|()| world.spawn(()))
}

fn lens(camera: Entity, on: Option<Entity>, distance: Option<f32>) -> ExtractedLens {
    ExtractedLens {
        camera,
        settings: LensSettings {
            focus_distance: 5.0,
            aperture: 2.8,
            largest_blur: LensSettings::LARGEST_BLUR,
        },
        on,
        distance,
        pull_seconds: 0.3,
    }
}

fn step(focus: &mut FocusPull, lens: ExtractedLens) -> f32 {
    let settings = focus.follow(Some(&lens), FRAME).expect("a lens");
    settings.focus_distance
}

fn near(a: f32, b: f32) -> bool {
    (a / b - 1.0).abs() < 1e-3
}

// REQ-RND-099, criterion 6
#[test]
fn req_rnd_099_the_focus_follows_a_thing_that_moves_without_delay() {
    let [camera, thing, ..] = entities();
    let mut focus = FocusPull::default();
    for distance in [2.0, 2.5, 7.0, 1.0] {
        let found = step(&mut focus, lens(camera, Some(thing), Some(distance)));
        assert!(near(found, distance), "{found} for {distance}");
    }
}

// REQ-RND-099, criterion 6
#[test]
fn req_rnd_099_a_pull_takes_the_time_that_is_set_and_never_turns_back() {
    let [camera, first, second, _] = entities();
    let mut focus = FocusPull::default();
    step(&mut focus, lens(camera, Some(first), Some(1.0)));
    let mut last = 1.0;
    // 0.3 seconds are 18 frames.
    for frame in 1..=18 {
        let found = step(&mut focus, lens(camera, Some(second), Some(10.0)));
        assert!(found > last, "frame {frame}: {found} after {last}");
        assert_eq!(near(found, 10.0), frame == 18, "frame {frame}: {found}");
        last = found;
    }
    let at_once = ExtractedLens {
        pull_seconds: 0.0,
        ..lens(camera, Some(first), Some(1.0))
    };
    assert!(near(step(&mut focus, at_once), 1.0));
}

// REQ-RND-099, criterion 6
#[test]
fn req_rnd_099_the_focus_holds_when_its_thing_is_gone() {
    let [camera, thing, ..] = entities();
    let mut focus = FocusPull::default();
    step(&mut focus, lens(camera, Some(thing), Some(3.0)));
    for _ in 0..60 {
        let found = step(&mut focus, lens(camera, Some(thing), None));
        assert!(near(found, 3.0), "{found}");
    }
    // It comes back elsewhere: the focus goes there in its time.
    let found = step(&mut focus, lens(camera, Some(thing), Some(9.0)));
    assert!(found < 3.5, "{found}");
    // A thing that was never there leaves the number.
    let mut focus = FocusPull::default();
    assert!(near(step(&mut focus, lens(camera, Some(thing), None)), 5.0));
}

// REQ-RND-099, criterion 6
#[test]
fn req_rnd_099_a_new_number_and_another_camera_count_at_once() {
    let [camera, other, thing, _] = entities();
    let mut focus = FocusPull::default();
    step(&mut focus, lens(camera, None, None));
    let mut nearer = lens(camera, None, None);
    nearer.settings.focus_distance = 1.5;
    assert!(near(step(&mut focus, nearer), 1.5));
    let cut = lens(other, Some(thing), Some(40.0));
    assert!(near(step(&mut focus, cut), 40.0));
}

// REQ-RND-099, criterion 8
#[test]
fn req_rnd_099_a_pull_with_numbers_that_are_none_ends_at_its_thing() {
    let [camera, first, second, _] = entities();
    for pull_seconds in [f32::NAN, -1.0] {
        let mut focus = FocusPull::default();
        step(&mut focus, lens(camera, Some(first), Some(1.0)));
        let pull = ExtractedLens {
            pull_seconds,
            ..lens(camera, Some(second), Some(10.0))
        };
        assert!(near(step(&mut focus, pull), 10.0));
    }
}
