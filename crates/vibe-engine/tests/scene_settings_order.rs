//! A scene has the same settings whichever scene came before it (REQ-SCENE-025, criterion 8).
//!
//! The games are put together with `Game::into_app`, which opens no window, and run frame
//! by frame with `App::update`.

mod settings_scenes;

use serde_json::json;
use settings_scenes::{change, game, plain, scene, settings, title, wait_for};
use vibe_engine::ecs::{OptionalRes, ResMut};
use vibe_engine::prelude::*;
use vibe_engine::renderer::fog::FogSettings;
use vibe_engine::SceneRequest;

/// A level with one of the settings of the title.
fn level() -> SceneDocument {
    scene("Level", &[("FogSettings", json!({ "density": 0.1 }))])
}

/// How a game goes from one scene to the next.
type Next = fn(&mut App, Option<SceneRequest>, SceneDocument) -> SceneRequest;

fn change_in_background(app: &mut App, _: Option<SceneRequest>, to: SceneDocument) -> SceneRequest {
    let mut scenes = app.world_mut().resource_mut::<Scenes>();
    scenes.change_to_in_background(SceneSource::Document(to))
}

fn remove_and_load(app: &mut App, from: Option<SceneRequest>, to: SceneDocument) -> SceneRequest {
    let mut scenes = app.world_mut().resource_mut::<Scenes>();
    if let Some(from) = from {
        scenes.remove(from);
    }
    scenes.load(SceneSource::Document(to))
}

/// The settings of the last of the scenes, after the game went through all of them.
fn after(next: Next, sets_its_own: bool, scenes: &[SceneDocument]) -> [String; 6] {
    let mut app = game(sets_its_own);
    let mut before = None;
    for scene in scenes {
        let request = next(&mut app, before, scene.clone());
        wait_for(&mut app, request);
        before = Some(request);
    }
    settings(app.world())
}

/// Goes through each two of the scenes in both orders: the second has the settings that it
/// has alone.
fn each_two_in_both_orders(way: &str, next: Next, own: bool) {
    let scenes = [title(), level(), plain()];
    let alone = scenes.clone().map(|scene| after(next, own, &[scene]));
    assert_ne!(alone[0], alone[1]);
    let pairs = (0..3).flat_map(|first| (0..3).map(move |second| (first, second)));
    for (first, second) in pairs {
        let both = [scenes[first].clone(), scenes[second].clone()];
        let found = after(next, own, &both);
        assert_eq!(found, alone[second], "{way}, {first} then {second}, {own}");
    }
}

#[test]
fn req_scene_025_a_scene_has_the_same_settings_whichever_scene_came_before() {
    let ways: [(&str, Next); 3] = [
        ("change", change),
        ("change in the background", change_in_background),
        ("remove and load", remove_and_load),
    ];
    for (way, next) in ways {
        each_two_in_both_orders(way, next, false);
        each_two_in_both_orders(way, next, true);
    }
}

#[test]
fn req_scene_025_what_the_program_set_is_there_after_many_scenes() {
    let own = settings(game(true).world());
    let scenes = [title(), level(), title(), title(), plain()];
    assert_eq!(after(change, true, &scenes), own);
    assert_eq!(own[2], "None");
}

#[test]
fn req_scene_025_a_scene_that_is_added_leaves_the_settings_of_those_that_stay() {
    let mut app = game(true);
    let request = change(&mut app, None, title());
    wait_for(&mut app, request);
    let before = settings(app.world());

    let mut scenes = app.world_mut().resource_mut::<Scenes>();
    let added = scenes.load(SceneSource::Document(plain()));
    wait_for(&mut app, added);
    assert_eq!(settings(app.world()), before);

    // A setting that the added scene has takes the place of the one before.
    let mut scenes = app.world_mut().resource_mut::<Scenes>();
    let added = scenes.load(SceneSource::Document(level()));
    wait_for(&mut app, added);
    let now = settings(app.world());
    assert_ne!(now[1], before[1]);
    assert_eq!((&now[0], &now[2..]), (&before[0], &before[2..]));
}

#[test]
fn req_scene_025_the_program_sets_a_value_between_two_scenes_without_the_setting() {
    let mut app = game(false);
    let request = change(&mut app, None, plain());
    wait_for(&mut app, request);
    app.world_mut().insert_resource(FogSettings {
        density: 0.6,
        ..FogSettings::default()
    });
    let own = settings(app.world());

    for next in [plain(), title(), plain()] {
        let request = change(&mut app, None, next);
        wait_for(&mut app, request);
    }
    assert_eq!(settings(app.world()), own);
}

/// Loads a scene beside those that are there.
fn add(app: &mut App, scene: SceneDocument) -> SceneRequest {
    let mut scenes = app.world_mut().resource_mut::<Scenes>();
    let request = scenes.load(SceneSource::Document(scene));
    wait_for(app, request);
    request
}

/// Removes a scene, and runs a frame.
fn remove(app: &mut App, scene: SceneRequest) {
    app.world_mut().resource_mut::<Scenes>().remove(scene);
    app.update();
}

#[test]
fn req_scene_025_a_scene_that_stays_gets_its_setting_back_when_another_goes() {
    let mut app = game(true);
    let request = change(&mut app, None, title());
    wait_for(&mut app, request);
    let of_title = settings(app.world());

    let overlay = add(&mut app, level());
    assert_ne!(settings(app.world()), of_title);
    remove(&mut app, overlay);
    assert_eq!(settings(app.world()), of_title, "with the removal");
    add(&mut app, plain());
    assert_eq!(settings(app.world()), of_title, "after the next load");

    // The one below goes: the one above keeps its value, and then nobody has one.
    let overlay = add(&mut app, level());
    let of_overlay = settings(app.world());
    remove(&mut app, request);
    assert_eq!(settings(app.world())[1], of_overlay[1]);
    remove(&mut app, overlay);
    add(&mut app, plain());
    assert_eq!(settings(app.world()), settings(game(true).world()));
}

// So that no default is seen between a removal and a load in separate frames.
#[test]
fn req_scene_025_a_setting_that_no_other_scene_has_stays_until_the_next_load() {
    let mut app = game(true);
    let request = change(&mut app, None, title());
    wait_for(&mut app, request);
    let of_title = settings(app.world());

    remove(&mut app, request);
    for _ in 0..5 {
        app.update();
        assert_eq!(settings(app.world()), of_title);
    }
    add(&mut app, plain());
    assert_eq!(settings(app.world()), settings(game(true).world()));
}

#[test]
fn req_scene_025_what_a_game_writes_over_the_setting_of_a_scene_goes_with_the_scene() {
    let mut app = game(true);
    let own = settings(app.world());
    let request = change(&mut app, None, title());
    wait_for(&mut app, request);
    app.world_mut().resource_mut::<FogSettings>().density = 0.77;
    let request = change(&mut app, None, plain());
    wait_for(&mut app, request);
    assert_eq!(settings(app.world()), own);
}

#[test]
fn req_scene_025_a_change_that_fails_leaves_the_settings() {
    let mut app = game(true);
    let request = change(&mut app, None, title());
    wait_for(&mut app, request);
    let of_title = settings(app.world());

    let mut scenes = app.world_mut().resource_mut::<Scenes>();
    let missing = scenes.change_to(SceneSource::File("no/such/scene.vscene".into()));
    app.update();
    assert!(app.world().resource::<Scenes>().state(missing).is_failed());
    assert_eq!(settings(app.world()), of_title);
}

/// The fog that each frame is drawn with, without repetitions. `None` is no resource.
#[derive(Default)]
struct Drawn(Vec<Option<f32>>);
vibe_engine::resource!(Drawn);

/// Reads the fog as the renderer does: after the systems of the game, before the drawing.
fn note_fog(fog: OptionalRes<FogSettings>, mut drawn: ResMut<Drawn>) {
    let density = fog.get().map(|fog| fog.density);
    if drawn.0.last() != Some(&density) {
        drawn.0.push(density);
    }
}

/// Forgets what was drawn until now, runs `run` and gives the fogs that were drawn in it.
fn drawn_in(app: &mut App, run: impl FnOnce(&mut App)) -> Vec<Option<f32>> {
    app.insert_resource(Drawn::default());
    run(app);
    app.world().resource::<Drawn>().0.clone()
}

#[test]
fn req_scene_025_no_frame_is_drawn_with_another_value_than_those_of_the_scenes() {
    for own in [false, true] {
        for next in [change as Next, change_in_background, remove_and_load] {
            let mut app = game(own);
            app.insert_resource(Drawn::default());
            app.add_system_in(Phase::Collect, note_fog);
            let first = change(&mut app, None, title());
            wait_for(&mut app, first);

            let drawn = drawn_in(&mut app, |app| {
                app.update();
                let second = next(app, Some(first), level());
                wait_for(app, second);
                let third = next(app, Some(second), title());
                wait_for(app, third);
            });
            assert_eq!(drawn, [Some(0.3), Some(0.1), Some(0.3)], "{own}");
        }
    }
}

#[test]
fn req_scene_025_the_frame_of_a_removal_is_drawn_with_the_scene_that_stays() {
    let mut app = game(true);
    app.insert_resource(Drawn::default());
    app.add_system_in(Phase::Collect, note_fog);
    let first = change(&mut app, None, title());
    wait_for(&mut app, first);
    let overlay = add(&mut app, level());

    let drawn = drawn_in(&mut app, |app| remove(app, overlay));
    assert_eq!(drawn, [Some(0.3)], "the one frame of the removal");
    // Nobody else has it: the value stays until the frame of the next load.
    let drawn = drawn_in(&mut app, |app| {
        remove(app, first);
        app.update();
        add(app, plain());
    });
    assert_eq!(drawn, [Some(0.3), Some(0.9)]);
}
