//! REQ-AUDIO-014, criteria 1 to 6: things that collide are heard, each by its surface, once
//! per hit, from the point of the contact.

mod impact_common;

use std::time::Duration;

use glam::{Quat, Vec3};
use impact_common::*;
use vibe_engine::audio::{AudioSource, Hit, ImpactsByGame};
use vibe_engine::physics::{Collider, RigidBodyType};
use vibe_engine::prelude::*;

/// Criterion 1: a wood box on a stone floor is one hit with two voices, of the same speed and
/// point. Without a surface, or with one that is not loaded, a side is silent and the other
/// still sounds; a pair that does not ask is silent.
#[test]
fn req_audio_014_each_entity_with_a_surface_sounds() {
    let (app, stone, wood) = landing(1.0);
    let heard = hits(&app);
    assert_eq!(heard.len(), 1, "{heard:?}");
    let [first, second] = [voice_of(&heard[0], stone), voice_of(&heard[0], wood)];
    let (first, second) = (first.expect("the floor"), second.expect("the box"));
    assert_eq!(first.sound.hit.speed, second.sound.hit.speed);
    assert_eq!(first.sound.point, second.sound.point);

    // A box without a surface, one whose file is missing, one whose file is wrong, and one
    // with a surface that does not ask for the events of the physics.
    let mut app = world();
    let floor = floor(&mut app, Some(STONE));
    let bare = falling_box(&mut app, None, (0.4, 1.0), (-4.0, 1.0));
    let missing = falling_box(&mut app, Some(MISSING), (0.4, 1.0), (-2.0, 1.0));
    let wrong = falling_box(&mut app, Some(WRONG), (0.4, 1.0), (0.0, 1.0));
    let mut quiet = Collider::cuboid(0.2, 0.2, 0.2).with_density(15.625);
    quiet.impact_events = false;
    let place = Transform::from_xyz(2.0, 1.2, 0.0);
    let unasked = (place, RigidBodyType::Dynamic, quiet, Surface::new(WOOD));
    app.world_mut().spawn(unasked);
    load(&mut app);
    run(&mut app, 120);
    let heard = hits(&app);
    let pairs: Vec<(Entity, Entity)> = heard.iter().map(|hit| hit.pair).collect();
    let mut expected = [bare, missing, wrong].map(|other| (floor.min(other), floor.max(other)));
    expected.sort();
    assert_eq!(pairs, expected, "{heard:?}");
    for hit in &heard {
        let sides: Vec<Entity> = hit.voices.iter().map(|voice| voice.entity).collect();
        assert_eq!(sides, [floor], "the floor alone sounds");
        assert_eq!(hit.step - hit.first_step, 1, "not delayed");
    }
}

/// Criterion 1: a floor without a surface leaves the voice of the box.
#[test]
fn req_audio_014_an_entity_without_a_loaded_surface_is_silent() {
    let mut app = world();
    floor(&mut app, None);
    let wood = falling_box(&mut app, Some(WOOD), (0.4, 1.0), (0.0, 1.0));
    load(&mut app);
    run(&mut app, 120);
    let hits = hits(&app);
    assert_eq!(hits.len(), 1);
    let sides: Vec<Entity> = hits[0].voices.iter().map(|voice| voice.entity).collect();
    assert_eq!(sides, [wood]);
}

/// Criterion 2: a box that the game voices silences its pair on both sides; the same floor
/// sounds under a box without the mark.
#[test]
fn req_audio_014_a_pair_that_the_game_voices_is_silent_on_both_sides() {
    let mut app = world();
    let floor = floor(&mut app, Some(STONE));
    let recorded = falling_box(&mut app, Some(WOOD), (0.4, 1.0), (-2.0, 1.0));
    app.world_mut().insert(recorded, ImpactsByGame);
    let plain = falling_box(&mut app, None, (0.4, 1.0), (2.0, 2.0));
    load(&mut app);
    run(&mut app, 150);
    let hits = hits(&app);
    assert_eq!(hits.len(), 1, "{hits:?}");
    assert_eq!(hits[0].pair, (floor, plain));
    assert!(voice_of(&hits[0], floor).is_some());
}

/// Criterion 3: the speed is the impulse through the masses that move: √(2 g h) + g dt for
/// a box of 1 kg and of 10 kg, and 4 m/s for two balls that meet at 2 m/s each.
#[test]
fn req_audio_014_the_speed_is_the_impulse_through_the_masses() {
    for mass in [1.0, 10.0] {
        let mut app = world();
        floor(&mut app, Some(STONE));
        falling_box(&mut app, Some(WOOD), (0.4, mass), (0.0, 2.0));
        load(&mut app);
        run(&mut app, 120);
        let dt = step_of(&app).as_secs_f32();
        let expected = (2.0 * GRAVITY * 2.0).sqrt() + GRAVITY * dt;
        let speed = hits(&app)[0].speed;
        assert!(
            (speed / expected - 1.0).abs() < 0.02,
            "{mass} kg: {speed} of {expected}"
        );
    }

    let mut app = world();
    without_gravity(&mut app);
    let ball = |x: f32, towards: f32| {
        let collider = Collider::sphere(0.25).with_impact_events(0.5);
        let density = 1.0 / (4.0 / 3.0 * std::f32::consts::PI * 0.25_f32.powi(3));
        let velocity = vibe_engine::physics::Velocity::new(Vec3::X * towards, Vec3::ZERO);
        let place = Transform::from_xyz(x, 2.0, 0.0);
        let body = (
            place,
            RigidBodyType::Dynamic,
            collider.with_density(density),
            velocity,
        );
        (body, Surface::new(WOOD))
    };
    app.world_mut().spawn(ball(-1.0, 2.0));
    app.world_mut().spawn(ball(1.0, -2.0));
    load(&mut app);
    run(&mut app, 60);
    let speed = hits(&app)[0].speed;
    assert!((speed / 4.0 - 1.0).abs() < 0.02, "{speed}");
}

/// Criterion 3: a contact whose speed is above the range of REQ-AUDIO-010 is kept to its top,
/// 15 m/s, in the hit, its event and its voices.
#[test]
fn req_audio_014_a_faster_hit_is_kept_to_the_range_of_the_surface() {
    let mut app = world_with(Duration::from_millis(10), 32, Vec3::ZERO);
    let (a, b) = two_boxes(&mut app);
    // 1 kg each: 20 N·s is a speed of 40 m/s.
    contact(&mut app, (a, b), Vec3::new(-1.0, 0.0, 0.0), 20.0);
    run(&mut app, 5);
    let hits = hits(&app);
    assert_eq!(hits[0].speed, Hit::FASTEST);
    assert!(hits[0]
        .voices
        .iter()
        .all(|voice| voice.sound.hit.speed == Hit::FASTEST));
}

/// Criterion 4: a body that moves sounds at the largest extent of its collider, with its
/// scale, kept to four times the reference size of its surface; a static floor sounds at the
/// reference size of its surface. That the larger of two boxes rings an octave lower is
/// REQ-AUDIO-010, criterion 6.
#[test]
fn req_audio_014_the_size_is_that_of_the_collider_and_a_floor_sounds_at_its_reference() {
    let mut app = world();
    let floor = floor(&mut app, Some(STONE));
    let small = falling_box(&mut app, Some(WOOD), (0.2, 1.0), (-3.0, 1.0));
    let large = falling_box(&mut app, Some(WOOD), (0.4, 1.0), (0.0, 1.0));
    let scaled = falling_box(&mut app, Some(WOOD), (0.4, 1.0), (3.0, 1.0));
    let place = Transform::from_xyz(3.0, 0.4 + 1.0, 0.0).with_scale(Vec3::splat(2.0));
    app.world_mut().insert(scaled, place);
    let ball = Collider::sphere(0.5)
        .with_density(1.0)
        .with_impact_events(0.5);
    let place = Transform::from_xyz(6.0, 1.5, 0.0);
    let ball = (place, RigidBodyType::Dynamic, ball, Surface::new(WOOD));
    let ball = app.world_mut().spawn(ball);
    let huge = falling_box(&mut app, Some(WOOD), (8.0, 1000.0), (-12.0, 1.0));
    load(&mut app);
    run(&mut app, 120);
    let hits = hits(&app);
    let size = |entity| {
        let hit = hits
            .iter()
            .find(|hit| voice_of(hit, entity).is_some())
            .expect("a hit");
        voice_of(hit, entity).expect("a voice").sound.hit.size
    };
    assert!((size(small) - 0.2).abs() < 1e-4 && (size(large) - 0.4).abs() < 1e-4);
    assert!((size(scaled) - 0.8).abs() < 1e-4, "{}", size(scaled));
    assert!((size(ball) - 1.0).abs() < 1e-4, "{}", size(ball));
    let reference = voice_of(&hits[0], floor).map(|_| wood_reference(&hits, huge));
    let reference = reference.expect("the floor sounds");
    assert!(
        (size(huge) - 4.0 * reference).abs() < 1e-4,
        "kept to four times the reference"
    );
    let floor_voice = voice_of(&hits[0], floor).expect("the floor");
    assert_eq!(
        floor_voice.sound.hit.size,
        floor_voice.sound.description.size
    );
}

/// The reference size of the surface of `entity`, from its voice in the hits.
fn wood_reference(hits: &[vibe_engine::ImpactHit], entity: Entity) -> f32 {
    let voice = hits.iter().find_map(|hit| voice_of(hit, entity));
    voice.expect("a voice").sound.description.size
}

/// Criterion 5: a hit is heard from its point: louder on the side of it, a quarter as loud at
/// 4 m as at 1 m, and not at all beyond 500 m.
#[test]
fn req_audio_014_a_hit_is_heard_from_its_point() {
    let mut levels = Vec::new();
    for x in [-1.0, -4.0, -600.0] {
        let mut app = world_with(Duration::from_millis(1), 32, Vec3::ZERO);
        let (a, b) = two_boxes(&mut app);
        contact(&mut app, (a, b), Vec3::new(x, 0.0, 0.0), 1.0);
        run(&mut app, 40);
        let frames = render(&mut app, 0.2);
        levels.push((peak(&frames, 0), peak(&frames, 1), voices(&app)));
    }
    let (near, far, beyond) = (levels[0], levels[1], levels[2]);
    assert!(far.0 > far.1, "the left is louder: {far:?}");
    let ratio = far.0 / near.0;
    assert!((ratio / 0.25 - 1.0).abs() < 0.01, "{ratio}");
    assert_eq!(beyond, (0.0, 0.0, 0), "no voice starts beyond 500 m");
}

/// Criterion 6: at steps of 1 ms, contacts of a pair 29 ms apart are one hit, also when the
/// pair comes the other way round, and 30 ms apart two; the louder contact wins.
#[test]
fn req_audio_014_contacts_of_a_pair_within_30_ms_are_one_hit() {
    for (apart, expected) in [(29, 1), (30, 2)] {
        let mut app = world_with(Duration::from_millis(1), 32, Vec3::ZERO);
        let (a, b) = two_boxes(&mut app);
        contact(&mut app, (a, b), Vec3::new(-1.0, 0.0, 0.0), 1.0);
        run(&mut app, apart);
        contact(&mut app, (b, a), Vec3::new(1.0, 0.0, 0.0), 2.0);
        run(&mut app, 40);
        let hits = hits(&app);
        assert_eq!(hits.len(), expected, "{apart} ms");
        if expected == 1 {
            assert_eq!(
                (hits[0].contacts, hits[0].point.x),
                (2, 1.0),
                "the louder wins"
            );
            assert_eq!(hits[0].pair, (a.min(b), a.max(b)));
        }
    }
}

/// Criterion 6: a hit starts in the frame that runs the last step of its window: one step
/// after its first contact at 1/60 s, three at 1/120 s. Its first sample is mixed with the
/// first sample of a source that a system starts in that frame.
#[test]
fn req_audio_014_a_hit_starts_when_its_window_closes() {
    for (rate, later) in [(60.0, 1_u64), (120.0, 3)] {
        let files = Files::default();
        let step = Duration::from_secs_f64(1.0 / rate);
        let mut app = world_with_files(&files, step, 32);
        files.write(HUM, hum());
        let source = AudioSource::new(HUM).not_spatial().without_autoplay();
        let source = app.world_mut().spawn(source);
        let (a, b) = two_boxes(&mut app);
        contact(&mut app, (a, b), Vec3::new(-1.0, 0.0, 0.0), 1.0);
        run(&mut app, u32::try_from(later).expect("a few steps"));
        assert!(hits(&app).is_empty(), "held to the end of the window");
        assert_eq!(voices(&app), 0);
        let world = app.world_mut();
        world
            .get_mut::<AudioSource>(source)
            .expect("a source")
            .play();
        run(&mut app, 1);
        let hits = hits(&app);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].step - hits[0].first_step, later);
        assert_eq!(voices(&app), 3, "the source and both voices of the hit");
        // The source is in both channels alike; the hit, on the left, alone makes them differ.
        let frames = render(&mut app, 0.01);
        assert!(frames[0][0] > 0.1, "the source from the first sample");
        let apart: Vec<[f32; 2]> = frames.iter().map(|[l, r]| [l - r, 0.0]).collect();
        assert!(
            first_heard(&apart).is_some_and(|at| at < 4),
            "{:?}",
            first_heard(&apart)
        );
    }
}

/// Criterion 6: a box that lands on an edge and then falls flat, as in REQ-PHYS-032,
/// criterion 4, gives two hits.
#[test]
fn req_audio_014_a_box_on_its_edge_and_then_flat_is_two_hits() {
    let mut app = world();
    floor(&mut app, Some(STONE));
    let tipped = falling_box(&mut app, Some(WOOD), (1.0, 1.0), (0.0, 0.5));
    let place = Transform::from_xyz(0.0, 1.5, 0.0).with_rotation(Quat::from_rotation_z(0.4));
    app.world_mut().insert(tipped, place);
    load(&mut app);
    run(&mut app, 300);
    let hits = hits(&app);
    assert_eq!(hits.len(), 2, "{hits:?}");
    assert!(hits[1].first_step - hits[0].first_step >= 2);
}
