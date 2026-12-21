//! REQ-AUDIO-027: a splash uses the existing impact path, one voice per side.
mod impact_common;
use glam::Vec3;
use impact_common::*;
use std::time::Duration;
use vibe_engine::audio::{AudioGroup, AudioOutput, AudioSource, ImpactsByGame, ModeShape};
use vibe_engine::prelude::*;

#[test]
fn req_audio_027_water_sounds_once_per_hit() {
    for material in [None, Some(WOOD)] {
        let mut app = world();
        let water = floor(&mut app, Some(WATER));
        let box_entity = falling_box(&mut app, material, (0.4, 1.0), (0.0, 1.0));
        load(&mut app);
        run(&mut app, 120);
        let heard = hits(&app);
        assert_eq!(heard.len(), 1);
        let splash = voice_of(&heard[0], water).expect("water");
        assert_eq!(splash.sound.description.modes, ModeShape::Water);
        assert!((splash.sound.hit.size - 0.4).abs() < 1e-5);
        assert_eq!(
            voice_of(&heard[0], box_entity).is_some(),
            material.is_some()
        );
        assert_eq!(voices(&app), if material.is_some() { 2 } else { 1 });
        assert!(first_heard(&render(&mut app, 1.0)).is_some());
    }
    let mut app = world();
    floor(&mut app, Some(WATER));
    let entity = falling_box(&mut app, Some(WOOD), (0.4, 1.0), (0.0, 1.0));
    app.world_mut().insert(entity, ImpactsByGame);
    load(&mut app);
    run(&mut app, 120);
    assert!(hits(&app).is_empty());
}

fn setup(size: f32, limit: usize) -> (App, Entity, Entity) {
    let mut app = world_with(Duration::from_millis(1), limit, Vec3::ZERO);
    let pool = floor(&mut app, Some(WATER));
    without_gravity(&mut app);
    let box_entity = falling_box(&mut app, None, (size, 1.0), (0.0, 50.0));
    load(&mut app);
    (app, pool, box_entity)
}

#[test]
fn req_audio_027_static_pool_uses_the_striking_size() {
    for size in [0.05, 0.1, 0.4, 1.6, 3.0] {
        let (mut app, pool, object) = setup(size, 32);
        contact(&mut app, (pool, object), Vec3::X, 3.0);
        run(&mut app, 40);
        let heard = hits(&app);
        let splash = voice_of(&heard[0], pool).expect("water");
        let expected = size.clamp(0.1, 1.6);
        assert!((splash.sound.hit.size / expected - 1.0).abs() < 1e-5);
        let samples = splash.sound.description.render(splash.sound.hit, RATE);
        let peak = samples.iter().map(|s| s.abs()).fold(0.0, f32::max);
        assert!(splash.sound.strength <= peak && splash.sound.strength >= peak * 0.891);
    }
}

#[test]
fn req_audio_027_splashes_share_the_impact_limit() {
    for (apart, expected) in [(29, 1), (30, 2)] {
        let (mut app, pool, object) = setup(0.4, 32);
        contact(&mut app, (pool, object), -Vec3::X, 1.0);
        run(&mut app, apart);
        contact(&mut app, (pool, object), Vec3::X, 3.0);
        run(&mut app, 40);
        let heard = hits(&app);
        assert_eq!(heard.len(), expected);
        if expected == 1 {
            assert_eq!(heard[0].point, Vec3::X);
        }
        assert_eq!(voices(&app), expected);
    }
    let mut peaks = Vec::new();
    for x in [-1.0, -4.0] {
        let (mut app, pool, object) = setup(0.4, 32);
        contact(&mut app, (pool, object), Vec3::new(x, 0.0, 0.0), 3.0);
        run(&mut app, 40);
        let samples = render(&mut app, 1.0);
        assert!(peak(&samples, 0) > peak(&samples, 1));
        peaks.push(peak(&samples, 0));
    }
    assert!((peaks[1] / peaks[0] / 0.25 - 1.0).abs() < 0.01);
}

#[test]
fn req_audio_027_a_splash_refused_by_default_priority_never_starts_late() {
    let files = Files::default();
    files.write(HUM, hum());
    let mut app = world_with_files(&files, Duration::from_millis(1), 1);
    let source = app.world_mut().spawn(
        AudioSource::new(HUM)
            .not_spatial()
            .looping()
            .in_group(AudioGroup::Effects)
            .with_priority(0),
    );
    let pool = floor(&mut app, Some(WATER));
    without_gravity(&mut app);
    let object = falling_box(&mut app, None, (0.4, 1.0), (0.0, 50.0));
    load(&mut app);
    contact(&mut app, (pool, object), Vec3::X, 3.0);
    run(&mut app, 40);
    assert_eq!(hits(&app).len(), 1);
    assert!(app.world().resource::<AudioOutput>().is_playing(source));
    assert_eq!(app.world().resource::<AudioOutput>().impacts().count(), 0);
    app.world_mut().despawn(source);
    app.update();
    render(&mut app, 1.0);
    app.update();
    assert_eq!(voices(&app), 0);
}

#[cfg(feature = "physics-2d")]
#[test]
fn req_audio_027_a_2d_ball_splashes() {
    use vibe_physics_2d::{Collider, RigidBodyType};
    let mut app = world();
    app.add_plugin(vibe_physics_2d::PhysicsPlugin);
    let pool = app.world_mut().spawn((
        Transform::from_xyz(0.0, -0.5, 0.0),
        RigidBodyType::Static,
        Collider::cuboid(20.0, 0.5),
        Surface::new(WATER),
    ));
    app.world_mut().spawn((
        Transform::from_xyz(0.0, 1.2, 0.0),
        RigidBodyType::Dynamic,
        Collider::circle(0.2)
            .with_density(1.0 / (std::f32::consts::PI * 0.04))
            .with_impact_events(0.5),
    ));
    load(&mut app);
    run(&mut app, 120);
    let heard = hits(&app);
    assert_eq!(heard.len(), 1);
    assert_eq!(heard[0].voices.len(), 1);
    let splash = voice_of(&heard[0], pool).expect("water");
    assert_eq!(splash.sound.description.modes, ModeShape::Water);
    assert!((splash.sound.hit.size - 0.4).abs() < 1e-5);
}

#[test]
fn req_audio_027_unloaded_water_misses_the_hit_and_a_sensor_is_silent() {
    use vibe_engine::physics::{Collider, RigidBodyType};
    let mut app = world();
    let pool = floor(&mut app, Some(MISSING));
    let box_entity = falling_box(&mut app, Some(WOOD), (0.4, 1.0), (0.0, 1.0));
    load(&mut app);
    run(&mut app, 120);
    let heard = hits(&app);
    assert_eq!(heard.len(), 1);
    assert!(voice_of(&heard[0], pool).is_none());
    assert!(voice_of(&heard[0], box_entity).is_some());
    let mut app = world();
    app.world_mut().spawn((
        Transform::from_xyz(0.0, -0.5, 0.0),
        RigidBodyType::Static,
        Collider::cuboid(50.0, 0.5, 50.0).sensor(),
        Surface::new(WATER),
    ));
    falling_box(&mut app, Some(WOOD), (0.4, 1.0), (0.0, 1.0));
    load(&mut app);
    run(&mut app, 120);
    assert!(hits(&app).is_empty());
}

#[test]
fn req_audio_027_moving_water_uses_its_own_collider_size() {
    let mut app = world_with(Duration::from_millis(1), 32, Vec3::ZERO);
    let ground = floor(&mut app, None);
    without_gravity(&mut app);
    let water = falling_box(&mut app, Some(WATER), (0.2, 1.0), (0.0, 10.0));
    load(&mut app);
    contact(&mut app, (ground, water), Vec3::X, 3.0);
    run(&mut app, 40);
    let heard = hits(&app);
    let splash = voice_of(&heard[0], water).expect("water");
    assert!((splash.sound.hit.size - 0.2).abs() < 1e-5);
}
