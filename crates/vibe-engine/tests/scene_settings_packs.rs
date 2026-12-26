//! A scene has the same settings whichever scene came before it, in a game with a pack, with open
//! worlds and with scenes that are removed gradually (REQ-SCENE-025, criterion 8).

mod settings_scenes;
mod town_pack;

use serde_json::json;
use settings_scenes::{change, game, plain, settings, title, wait_for};
use vibe_engine::prelude::*;
use vibe_engine::{SceneRequest, SceneState, WorldLoadSettings, WorldRequest, WorldState};

const FOGGY: &str = "worlds/foggy.vscene";
const TITLE: &str = "menus/title.vscene";
const PLAIN: &str = "menus/plain.vscene";

/// A world with fog, whose two entities are always loaded.
fn foggy() -> SceneDocument {
    let fog = json!({ "density": 0.2 });
    let weather = town_pack::with(town_pack::point(1, "Weather", 0.0, 0.0), "FogSettings", fog);
    let stone = town_pack::point(2, "Stone", 1.0, 1.0);
    let ground = town_pack::with(stone, "AlwaysLoaded", json!({}));
    town_pack::scene("Foggy", vec![weather, ground])
}

/// The title with a second entity, so that a frame without time leaves one of the two.
fn title_of_two() -> SceneDocument {
    let mut scene = title();
    scene.create_entity("Logo");
    scene
}

/// A game that reads its scenes from a pack: a world with fog, the title and a scene
/// without a setting.
fn game_with_a_pack() -> App {
    let scenes = vec![(FOGGY, foggy()), (TITLE, title_of_two()), (PLAIN, plain())];
    let sources = town_pack::sources(scenes);
    let worlds = town_pack::worlds(&[FOGGY]);
    let pack = town_pack::Pack::build(&[TITLE, PLAIN], worlds, &sources);
    town_pack::game_with(&pack.expect("the pack is built"), town_pack::DISTANCES)
}

fn from_pack(app: &mut App, name: &str) -> SceneRequest {
    let mut scenes = app.world_mut().resource_mut::<Scenes>();
    let request = scenes.change_to(SceneSource::File(name.into()));
    wait_for(app, request);
    request
}

#[test]
fn req_scene_025_the_settings_of_an_open_world_stay_until_it_is_closed() {
    let mut app = game_with_a_pack();
    let nothing = settings(app.world());
    let title = from_pack(&mut app, TITLE);
    let of_title = settings(app.world());
    let world = town_pack::open(&mut app, FOGGY);
    town_pack::run(&mut app, &[world]);
    let of_world = settings(app.world());
    assert_ne!(of_world[1], of_title[1]);
    assert_eq!(of_world[2..], of_title[2..], "the title is still loaded");
    assert!(app.world().resource::<Scenes>().state(title).is_loaded());

    // The world is not a scene that a change removes, so its fog stays.
    from_pack(&mut app, PLAIN);
    let now = settings(app.world());
    assert_eq!(now[1], of_world[1]);
    assert_eq!((&now[0], &now[2..]), (&nothing[0], &nothing[2..]));

    app.world_mut().resource_mut::<Worlds>().close(world);
    for _ in 0..100 {
        app.update();
    }
    from_pack(&mut app, PLAIN);
    assert_eq!(settings(app.world()), nothing);
}

#[test]
fn req_scene_025_a_change_takes_back_the_settings_of_a_scene_that_is_being_removed() {
    let mut app = game_with_a_pack();
    let nothing = settings(app.world());
    let title = from_pack(&mut app, TITLE);
    assert_ne!(settings(app.world()), nothing);

    let mut scenes = app.world_mut().resource_mut::<Scenes>();
    assert!(scenes.remove_gradually(title));
    from_pack(&mut app, PLAIN);
    assert_eq!(settings(app.world()), nothing);
}

/// A gradual removal takes as many frames as the clock gives it. The settings do not wait.
#[test]
fn req_scene_025_a_load_takes_back_the_settings_of_a_scene_that_is_being_removed() {
    let mut app = game_with_a_pack();
    let nothing = settings(app.world());
    let title = from_pack(&mut app, TITLE);
    let mut loading = app.world_mut().resource_mut::<WorldLoadSettings>();
    loading.budget = std::time::Duration::ZERO;

    let mut scenes = app.world_mut().resource_mut::<Scenes>();
    assert!(scenes.remove_gradually(title));
    let next = scenes.load(SceneSource::Document(plain()));
    app.update();

    let state = |scene| app.world().resource::<Scenes>().state(scene);
    assert!(state(next).is_loaded());
    let removal = state(title);
    assert!(matches!(removal, SceneState::Removing(_)), "{removal:?}");
    assert_eq!(settings(app.world()), nothing, "in the frame of the load");
}

#[test]
fn req_scene_025_a_gradual_removal_alone_leaves_the_settings_until_the_next_load() {
    let mut app = game_with_a_pack();
    let nothing = settings(app.world());
    let title = from_pack(&mut app, TITLE);
    let of_title = settings(app.world());
    let mut scenes = app.world_mut().resource_mut::<Scenes>();
    assert!(scenes.remove_gradually(title));
    for _ in 0..5 {
        app.update();
        assert_eq!(settings(app.world()), of_title);
    }
    from_pack(&mut app, PLAIN);
    assert_eq!(settings(app.world()), nothing);
}

#[test]
fn req_scene_025_an_open_world_gets_its_setting_back_when_a_scene_with_it_goes() {
    let mut app = game_with_a_pack();
    let world = town_pack::open(&mut app, FOGGY);
    town_pack::run(&mut app, &[world]);
    let of_world = settings(app.world());

    from_pack(&mut app, TITLE);
    assert_ne!(settings(app.world())[1], of_world[1], "the title came last");
    from_pack(&mut app, PLAIN);
    assert_eq!(settings(app.world()), of_world);
}

/// Leaves an open world for a scene without a setting, in one frame.
fn leave_for_a_plain_scene(app: &mut App, world: WorldRequest) {
    let nothing = [(); 6].map(|()| "None".to_owned());
    assert_ne!(settings(app.world()), nothing);
    app.world_mut().resource_mut::<Worlds>().close(world);
    let request = change(app, None, plain());
    wait_for(app, request);
    assert_eq!(settings(app.world()), nothing);
}

#[test]
fn req_scene_025_a_scene_that_stays_gets_its_setting_back_when_a_world_is_closed() {
    let mut app = game_with_a_pack();
    from_pack(&mut app, TITLE);
    let of_title = settings(app.world());
    let world = town_pack::open(&mut app, FOGGY);
    town_pack::run(&mut app, &[world]);
    assert_ne!(settings(app.world()), of_title);

    // With no time for it, a frame removes one unit of the world and leaves the other.
    let mut loading = app.world_mut().resource_mut::<WorldLoadSettings>();
    loading.budget = std::time::Duration::ZERO;
    app.world_mut().resource_mut::<Worlds>().close(world);
    app.update();
    let state = app.world().resource::<Worlds>().state(world);
    assert!(matches!(state, WorldState::Closing), "{state:?}");
    assert_eq!(
        settings(app.world()),
        of_title,
        "in the frame of the closing"
    );
}

#[test]
fn req_scene_025_a_world_that_is_closed_with_a_change_leaves_no_setting() {
    let mut app = game_with_a_pack();
    let world = town_pack::open(&mut app, FOGGY);
    town_pack::run(&mut app, &[world]);
    leave_for_a_plain_scene(&mut app, world);
}

#[test]
fn req_scene_025_a_world_from_text_that_is_closed_with_a_change_leaves_no_setting() {
    let file = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("foggy_1421.vscene");
    foggy().save(&file).expect("the world is written");
    let mut app = game(false);
    let world = app.world_mut().resource_mut::<Worlds>().open(&file);
    app.update();
    let state = app.world().resource::<Worlds>().state(world);
    assert!(matches!(state, WorldState::Open(_)), "{state:?}");

    // It keeps its setting through a change, as a world of a pack does.
    let of_world = settings(app.world());
    let request = change(&mut app, None, plain());
    wait_for(&mut app, request);
    assert_eq!(settings(app.world()), of_world);
    leave_for_a_plain_scene(&mut app, world);
}
