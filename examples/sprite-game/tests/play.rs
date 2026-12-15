//! Plays the game without a window, with the files of the game and recorded keys. The tests
//! here: the character walks, the camera follows it, and the score counts the stars. The menus,
//! the sounds and the pictures of the menus are in the modules of `tests/play/`.

#[path = "play/common.rs"]
mod common;
#[path = "play/menu_pictures.rs"]
mod menu_pictures;
#[path = "play/menus.rs"]
mod menus;
#[path = "play/sounds.rs"]
mod sounds;

use sprite_game::hero::START;
use sprite_game::stars::Score;
use sprite_game::{field, game, ASSETS};
use vibe_engine::prelude::*;
use vibe_engine::render::ScreenSize;

use common::{camera, hero, hold, hold_in_frames_of, loaded, put_hero, stars_left, text};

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
    assert_eq!(start, START, "the scene puts the character at the start");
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
    let start = START;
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
