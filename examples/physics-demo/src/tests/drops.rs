//! Criteria 1 and 2: the start, the materials of the drops and their first hits.

use vibe_engine::physics::{Collider, PhysicsConfig, Velocity};
use vibe_engine::prelude::*;
use vibe_engine::ImpactHit;

use super::{between, keep_log, logged, silent, Demo, WoodFile, REMOVED, SECOND};
use crate::scene::{
    spawn_cube, spawn_sphere, Dropped, GRAVEL, IMPACT_THRESHOLD, LISTENER_AT, METAL, STONE,
    WALK_END, WOOD,
};

/// The dropped bodies.
fn dropped(demo: &mut Demo) -> Vec<Entity> {
    let world = demo.app.world_mut();
    let mut query = world.query_filtered::<Entity, With<Dropped>>();
    query.iter(world).collect()
}

/// The first hit released, and the frame it was released in.
fn first_hit(demo: &Demo) -> (usize, ImpactHit) {
    demo.heard()
        .hits
        .first()
        .cloned()
        .expect("a hit was released")
}

/// Runs until the first hit, at most four seconds.
fn until_first_hit(demo: &mut Demo) -> (usize, ImpactHit) {
    demo.run_until(4 * SECOND, |demo| !demo.heard().hits.is_empty());
    demo.run(SECOND / 4);
    first_hit(demo)
}

/// Checks a first hit: silence before it, the pair, the two surfaces, and sound from it.
fn check_first_hit(demo: &Demo, pair: (Entity, Entity), mut surfaces: [&str; 2]) {
    let (frame, hit) = first_hit(demo);
    assert!(
        silent(between(&demo.samples, 0, frame)),
        "silence before contact"
    );
    let (a, b) = pair;
    assert_eq!(hit.pair, (a.min(b), a.max(b)), "the pair of the first hit");
    let mut voices = demo.voices_of(&hit);
    voices.sort();
    surfaces.sort_unstable();
    assert_eq!(voices, surfaces, "both surfaces sound");
    let after = between(&demo.samples, frame, frame + SECOND / 4);
    assert!(!silent(after), "the hit is heard");
}

#[test]
fn req_audio_030_drops_start() {
    let mut demo = Demo::start(WoodFile::Shipped);
    let cubes = dropped(&mut demo);
    assert_eq!(cubes.len(), 5, "five cubes at the start");
    for cube in &cubes {
        assert_eq!(demo.surface_of(*cube).as_deref(), Some(WOOD));
        let collider = demo.app.world().get::<Collider>(*cube).expect("a collider");
        assert!(collider.impact_events, "a cube asks for impacts");
        assert!((collider.impact_threshold - IMPACT_THRESHOLD).abs() < f32::EPSILON);
    }
    let world = demo.app.world_mut();
    let mut ears = world.query_filtered::<&Transform, With<AudioListener>>();
    let ears: Vec<Vec3> = ears.iter(world).map(|place| place.position).collect();
    assert_eq!(
        ears,
        vec![LISTENER_AT],
        "one listener, where the scene puts it"
    );
    let mut weather = world.query::<(&RainSound, &WindSound)>();
    let (rain, wind) = weather.iter(world).next().expect("the weather");
    assert!(rain.drops_per_second == 0.0 && wind.speed == 0.0 && wind.gustiness == 0.0);
    let walker = demo.walker();
    let motion = demo
        .app
        .world()
        .get::<CharacterMotion>(walker)
        .expect("a motion");
    assert_eq!(motion.walk, Vec3::ZERO, "the character stands still");
    let heights: Vec<f32> = cubes.iter().map(|cube| height(&demo, *cube)).collect();
    let (_, hit) = until_first_hit(&mut demo);
    let ground = hit.voices.iter().map(|voice| voice.entity);
    let files: Vec<_> = ground.filter_map(|e| demo.surface_of(e)).collect();
    assert!(files.contains(&STONE.to_string()) && files.contains(&WOOD.to_string()));
    let fell = cubes
        .iter()
        .zip(heights)
        .all(|(cube, y)| height(&demo, *cube) < y);
    assert!(fell, "every cube of the start falls");
}

fn height(demo: &Demo, entity: Entity) -> f32 {
    demo.app
        .world()
        .get::<Transform>(entity)
        .expect("a place")
        .position
        .y
}

/// The platform: the static body with the stone surface.
fn platform(demo: &mut Demo) -> Entity {
    let world = demo.app.world_mut();
    let mut query = world.query::<(Entity, &Surface, &RigidBodyType)>();
    let mut stone = query
        .iter(world)
        .filter(|(_, surface, _)| surface.file == STONE);
    stone
        .next()
        .map(|(entity, _, _)| entity)
        .expect("the platform")
}

/// A fresh demo with the cubes of the start cleared, and one body dropped with `key`.
fn drop_one(key: KeyCode, surface: &str) {
    let mut demo = Demo::start(WoodFile::Shipped);
    demo.tap(KeyCode::R);
    demo.tap(key);
    let bodies = dropped(&mut demo);
    assert_eq!(bodies.len(), 1, "one body per press");
    assert_eq!(demo.surface_of(bodies[0]).as_deref(), Some(surface));
    until_first_hit(&mut demo);
    let platform = platform(&mut demo);
    check_first_hit(&demo, (bodies[0], platform), [surface, STONE]);
}

#[test]
fn req_audio_030_drops_cube_on_stone() {
    drop_one(KeyCode::Space, WOOD);
}

#[test]
fn req_audio_030_drops_sphere_on_stone() {
    drop_one(KeyCode::S, METAL);
}

/// A fresh demo without gravity or the cubes of the start, in which a cube and a sphere fly at
/// each other over the platform.
fn mid_air(impacts: bool) -> (Demo, Entity, Entity) {
    let mut demo = Demo::start(WoodFile::Shipped);
    demo.tap(KeyCode::R);
    let world = demo.app.world_mut();
    world.resource_mut::<PhysicsConfig>().gravity = Vec3::ZERO;
    let cube = spawn_cube(world, Vec3::new(-2.0, 5.0, 0.0), 0.5, "Cube".into());
    let sphere = spawn_sphere(world, Vec3::new(2.0, 5.0, 0.0), 0.5, "Sphere".into());
    for (body, speed) in [(cube, 4.0), (sphere, -4.0)] {
        world.get_mut::<Velocity>(body).expect("a velocity").linear = Vec3::X * speed;
        world
            .get_mut::<Collider>(body)
            .expect("a collider")
            .impact_events = impacts;
    }
    (demo, cube, sphere)
}

#[test]
fn req_audio_030_drops_cube_and_sphere_in_mid_air() {
    let (mut demo, cube, sphere) = mid_air(true);
    until_first_hit(&mut demo);
    check_first_hit(&demo, (cube, sphere), [WOOD, METAL]);
}

#[test]
fn req_audio_030_drops_silent_without_impact_requests() {
    let (mut demo, _, _) = mid_air(false);
    demo.run(2 * SECOND);
    assert!(demo.heard().hits.is_empty(), "no hit without a request");
    assert!(silent(&demo.samples), "no sound without a request");
}

/// Walks from the gravel end to the wood end.
fn walk_right(demo: &mut Demo) {
    demo.key(KeyCode::ArrowRight, true);
    let walker = demo.walker();
    demo.run_until(10 * SECOND, |demo| {
        let place = demo.app.world().get::<Transform>(walker).expect("a place");
        place.position.x >= WALK_END - 0.05
    });
    demo.key(KeyCode::ArrowRight, false);
    demo.run(SECOND);
}

/// The cubes land and the character walks onto wood while the wood file is not there.
fn without_wood(demo: &mut Demo) {
    demo.run(3 * SECOND);
    demo.tap(KeyCode::Space);
    assert_eq!(dropped(demo).len(), 6, "an extra cube drops");
    demo.run(3 * SECOND);
    let hits = demo.heard().hits.len();
    assert!(hits > 0, "the cubes hit the platform");
    walk_right(demo);
    let end = demo.frames();
    assert!(demo.sounded(STONE, 0, end), "stone sounds");
    assert!(demo.sounded(GRAVEL, 0, end), "gravel sounds");
    assert!(!demo.sounded(WOOD, 0, end), "wood is silent");
    let path = demo.path();
    let on_wood = demo.heard().steps.iter().filter(|s| s.2 == Some(path.wood));
    assert!(on_wood.count() >= 4, "the stride advances on wood");
}

#[test]
fn req_audio_030_drops_wood_held_back() {
    let mut demo = Demo::start(WoodFile::HeldBack);
    without_wood(&mut demo);
    demo.release_wood();
    let loaded = demo.frames();
    demo.run(SECOND);
    let hits = demo.heard().hits.len();
    let steps = demo.heard().steps.len();
    assert!(
        !demo.sounded(WOOD, loaded, demo.frames()),
        "nothing is replayed"
    );
    demo.tap(KeyCode::Space);
    demo.run_until(4 * SECOND, |demo| demo.heard().hits.len() > hits);
    demo.run(SECOND / 4);
    assert!(
        demo.sounded(WOOD, loaded, demo.frames()),
        "a new hit sounds wood"
    );
    let walked = demo.frames();
    demo.key(KeyCode::ArrowLeft, true);
    demo.run_until(2 * SECOND, |demo| demo.heard().steps.len() > steps);
    demo.run(SECOND / 4);
    assert!(
        demo.sounded(WOOD, walked, demo.frames()),
        "a new step sounds wood"
    );
}

#[test]
fn req_audio_030_drops_wood_missing() {
    keep_log();
    let mut demo = Demo::start(WoodFile::Missing);
    without_wood(&mut demo);
    let named = |line: &String| line.contains(WOOD) && line.contains(REMOVED);
    assert!(
        logged().iter().any(named),
        "the missing file is logged by name"
    );
}

#[test]
fn req_audio_030_drops_wood_malformed() {
    keep_log();
    let mut demo = Demo::start(WoodFile::Malformed);
    without_wood(&mut demo);
    let named = |line: &String| line.contains(WOOD) && !line.contains(REMOVED);
    assert!(
        logged().iter().any(named),
        "the malformed file is logged by name"
    );
}
