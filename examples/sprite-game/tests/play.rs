//! Plays the game without a window, with the files of the game and recorded keys.

use std::time::Duration;

use sprite_game::hero::Hero;
use sprite_game::stars::{Score, Star};
use sprite_game::{field, game, ASSETS};
use vibe_engine::core::Clock;
use vibe_engine::prelude::*;
use vibe_engine::render::ScreenSize;

/// The game as it is after its files are loaded, with a window of 1280 by 720 pixels. Its
/// clock stands still until a recording plays.
fn loaded() -> App {
    let mut app = game()
        .resource(Clock::with_frames_of(Duration::ZERO))
        .resource(ScreenSize {
            width: 1280,
            height: 720,
        })
        .into_app();
    app.check_order(true);
    for _ in 0..5000 {
        app.update();
        if app.world().resource::<AssetQueue>().is_idle() {
            // The sheets are there, and this frame shows their first pictures.
            app.update();
            return app;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    panic!("the files of the game did not finish loading");
}

/// Holds keys down for this many frames of 1/60 s.
fn hold(app: &mut App, keys: &[&str], frames: u64) {
    hold_in_frames_of(app, 16_666_667, keys, frames);
}

/// Holds keys down for this many frames, each `nanos` long.
fn hold_in_frames_of(app: &mut App, nanos: u64, keys: &[&str], frames: u64) {
    let keys: Vec<String> = keys
        .iter()
        .map(|key| format!(r#"{{"key":{{"key":"{key}","pressed":true}}}}"#))
        .collect();
    let recording = format!(
        r#"{{"step_nanos": {nanos}, "frame_count": {frames},
            "frames": [{{"frame": 0, "input": [{}]}}]}}"#,
        keys.join(",")
    );
    let recording = InputRecording::from_json(&recording).expect("a recording");
    app.world_mut()
        .resource_mut::<InputPlayer>()
        .play(recording);
    while !app.world().resource::<InputPlayer>().has_ended() {
        app.update();
    }
}

/// The character: its place, its sprite and what it plays.
fn hero(app: &mut App) -> (Vec2, Sprite, SpriteAnimation) {
    let world = app.world_mut();
    let mut heroes = world.query_filtered::<(&Transform, &Sprite, &SpriteAnimation), With<Hero>>();
    let hero = heroes.iter(world).next();
    let (place, sprite, animation) = hero.expect("the scene has the character");
    (place.position.truncate(), sprite.clone(), animation.clone())
}

fn put_hero(app: &mut App, place: Vec2) {
    let world = app.world_mut();
    let mut heroes = world.query_filtered::<&mut Transform, With<Hero>>();
    for mut hero in heroes.iter_mut(world) {
        hero.position = place.extend(0.0);
    }
}

fn camera(app: &mut App) -> Vec2 {
    let world = app.world_mut();
    let mut cameras = world.query_filtered::<&Transform, With<Camera>>();
    let camera = cameras.iter(world).next();
    camera.expect("the scene has a camera").position.truncate()
}

fn stars_left(app: &mut App) -> usize {
    let world = app.world_mut();
    world
        .query_filtered::<Entity, With<Star>>()
        .iter(world)
        .count()
}

/// The text of the entity with this name, when it is shown.
fn text(app: &mut App, name: &str) -> Option<String> {
    let world = app.world_mut();
    let mut texts = world.query::<(&Name, &TextOnScreen)>();
    let found = texts.iter(world).find(|(of, _)| of.as_str() == name);
    let (_, text) = found.expect("the scene has the text");
    text.visible.then(|| text.text.clone())
}

/// The other tests of REQ-SCENE-015 do not know the components of this game.
#[test]
fn req_scene_015_the_scene_of_the_game_spawns_as_written() {
    let mut app = game().into_app();
    let registry = app.world_mut().remove_resource::<ComponentRegistry>();
    let registry = registry.expect("the game has the registry of its scene");
    let scene = SceneDocument::load(format!("{ASSETS}/meadow.vscene")).expect("the scene");

    let spawned = SceneSpawner::spawn_with(&mut World::new(), &scene, &registry);
    let (_, warnings) = spawned.expect("the scene spawns");
    assert_eq!(warnings, []);
}

#[test]
fn the_character_walks_to_a_star_and_the_score_rises() {
    let mut app = loaded();
    let all = field::stars().count();
    let (start, sprite, animation) = hero(&mut app);
    assert_eq!(sprite.picture.as_deref(), Some("sprites/hero.png"));
    assert_eq!(sprite.rect, Some(PictureRect::new(0, 0, 16, 24)));
    assert_eq!(animation.list, "stand_down");
    assert_eq!(text(&mut app, "Score"), Some(format!("Stars 0 / {all}")));

    // The nearest star is four squares to the left. The second frame of the list of walking
    // begins after 0.13 s.
    hold(&mut app, &["A"], 10);
    let (place, sprite, animation) = hero(&mut app);
    assert!((start.x - place.x - 0.75).abs() < 1e-3, "{start} {place}");
    assert_eq!(animation.list, "walk_side");
    assert_eq!(animation.frame(), Some(1));
    assert_eq!(sprite.rect, Some(PictureRect::new(0, 48, 16, 24)));
    assert!(sprite.mirror_x);
    assert_eq!(camera(&mut app), place);
    assert_eq!(stars_left(&mut app), all);

    hold(&mut app, &["A"], 50);
    assert_eq!(*app.world().resource::<Score>(), Score { taken: 1, all });
    assert_eq!(stars_left(&mut app), all - 1);
    assert_eq!(text(&mut app, "Score"), Some(format!("Stars 1 / {all}")));

    // Nothing is held, so the character stands, and still looks to the left.
    hold(&mut app, &[], 1);
    let (_, sprite, animation) = hero(&mut app);
    assert_eq!(animation.list, "stand_side");
    assert!(sprite.mirror_x);
    assert_eq!(app.unordered_systems(), []);
}

#[test]
fn the_way_depends_neither_on_the_keys_nor_on_the_rate_of_the_frames() {
    let start = Vec2::new(19.5, 11.0);
    // Half a second, at 60 frames in a second unless the test says another rate.
    let way_at = |rate: u64, keys: &[&str]| {
        let mut app = loaded();
        hold_in_frames_of(&mut app, 1_000_000_000 / rate, keys, rate / 2);
        hero(&mut app).0 - start
    };
    let way = |keys: &[&str]| way_at(60, keys);
    let straight = way(&["ArrowRight"]);
    assert!((straight - Vec2::new(2.25, 0.0)).length() < 1e-3);
    for rate in [20, 144] {
        let other = way_at(rate, &["ArrowRight"]);
        assert!((other - straight).length() < 1e-3, "{rate}: {other}");
    }
    // Not faster on a diagonal, and not with two keys for one direction.
    assert!((way(&["W", "D"]).length() - 2.25).abs() < 1e-3);
    assert!((way(&["D", "ArrowRight"]) - straight).length() < 1e-3);
}

#[test]
fn the_camera_stops_at_the_edges_and_the_character_before_them() {
    let mut app = loaded();
    put_hero(&mut app, Vec2::new(3.0, 2.0));
    hold(&mut app, &["A", "S"], 60);
    assert_eq!(hero(&mut app).0, Vec2::new(2.0, 0.75));
    // The view is 320 by 180 pixels of the pictures, 20 by 11.25 units.
    let corner = camera(&mut app) - Vec2::new(10.0, 5.625);
    assert!(corner.length() < 1e-3, "{corner}");
}

#[test]
fn the_view_is_the_same_in_every_window() {
    let mut app = loaded();
    for (width, height) in [(1000, 700), (333, 999), (2561, 1080), (200, 100)] {
        let world = app.world_mut();
        world.insert_resource(ScreenSize { width, height });
        put_hero(&mut app, Vec2::new(3.0, 2.0));
        hold(&mut app, &[], 2);
        // The camera stops where the view of 20 by 11.25 units meets the corner of the field.
        let corner = camera(&mut app) - Vec2::new(10.0, 5.625);
        assert!(corner.length() < 1e-3, "{width} x {height}: {corner}");
    }
}

#[test]
fn the_game_ends_with_the_last_star_and_starts_again() {
    let mut app = loaded();
    let all = field::stars().count();
    for star in field::stars() {
        assert_eq!(text(&mut app, "Message"), None);
        put_hero(&mut app, star);
        hold(&mut app, &[], 1);
    }
    assert!(app.world().resource::<Score>().is_complete());
    assert!(text(&mut app, "Message").is_some());

    // The sparks go when their list has ended.
    let before = app.world().entity_count();
    hold(&mut app, &[], 30);
    assert_eq!(app.world().entity_count(), before - all);

    put_hero(&mut app, Vec2::new(19.5, 11.0));
    hold(&mut app, &["Enter"], 2);
    assert_eq!(*app.world().resource::<Score>(), Score { taken: 0, all });
    assert_eq!(stars_left(&mut app), all);
    assert_eq!(text(&mut app, "Message"), None);
}
