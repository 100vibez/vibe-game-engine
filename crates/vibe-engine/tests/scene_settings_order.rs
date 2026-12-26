//! A scene has the same settings whichever scene came before it (REQ-SCENE-025, criterion 8).
//!
//! The games are put together with `Game::into_app`, which opens no window, and run frame
//! by frame with `App::update`.

mod town_pack;

use std::fmt::Debug;

use serde_json::json;
use vibe_engine::ecs::{Resource, World};
use vibe_engine::prelude::*;
use vibe_engine::renderer::fog::FogSettings;
use vibe_engine::renderer::{SceneBloom, SceneFilm, SceneGrade};
use vibe_engine::scene::ComponentData;
use vibe_engine::{SceneRequest, SceneState};

/// A scene whose entity carries settings, by name with their data.
fn scene(name: &str, settings: &[(&str, serde_json::Value)]) -> SceneDocument {
    let mut scene = SceneDocument::new(name);
    let id = scene.create_entity(name);
    let entity = scene.get_entity_mut(id).expect("the entity was made");
    for (setting, data) in settings {
        let data = ComponentData::from(data.clone());
        entity.components.insert((*setting).to_owned(), data);
    }
    scene
}

fn title() -> SceneDocument {
    let settings = [
        ("AmbientLight", json!({ "intensity": 0.7 })),
        ("FogSettings", json!({ "enabled": true, "density": 0.3 })),
        ("SceneBloom", json!({ "width": 9.0 })),
        ("SceneGrade", json!({ "temperature": 4000.0 })),
        ("SceneFilm", json!({ "vignette": 0.3 })),
    ];
    scene("Title", &settings)
}

/// A level with one of the settings of the title.
fn level() -> SceneDocument {
    scene("Level", &[("FogSettings", json!({ "density": 0.1 }))])
}

/// A scene without a setting.
fn plain() -> SceneDocument {
    scene("Plain", &[])
}

/// What the picture is made with.
fn settings(world: &World) -> [String; 5] {
    fn of<T: Resource + Debug>(world: &World) -> String {
        format!("{:?}", world.get_resource::<T>())
    }
    [
        of::<AmbientLight>(world),
        of::<FogSettings>(world),
        of::<SceneBloom>(world),
        of::<SceneGrade>(world),
        of::<SceneFilm>(world),
    ]
}

/// A game without settings of its own, or one that sets the ambient light and the fog.
fn game(sets_its_own: bool) -> App {
    let game = Game::new();
    if !sets_its_own {
        return game.into_app();
    }
    let ambient = AmbientLight {
        intensity: 0.05,
        ..AmbientLight::default()
    };
    let fog = FogSettings {
        density: 0.9,
        ..FogSettings::default()
    };
    game.resource(ambient).resource(fog).into_app()
}

/// How a game goes from one scene to the next.
type Next = fn(&mut App, Option<SceneRequest>, SceneDocument) -> SceneRequest;

fn wait_for(app: &mut App, request: SceneRequest) {
    for _ in 0..5000 {
        app.update();
        match app.world().resource::<Scenes>().state(request) {
            SceneState::Loaded(_) => return,
            SceneState::Failed(error) => panic!("{error}"),
            _ => std::thread::sleep(std::time::Duration::from_micros(200)),
        }
    }
    panic!("the scene was not loaded");
}

fn change(app: &mut App, _: Option<SceneRequest>, to: SceneDocument) -> SceneRequest {
    let mut scenes = app.world_mut().resource_mut::<Scenes>();
    scenes.change_to(SceneSource::Document(to))
}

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
fn after(next: Next, sets_its_own: bool, scenes: &[SceneDocument]) -> [String; 5] {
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

const FOGGY: &str = "worlds/foggy.vscene";
const TITLE: &str = "menus/title.vscene";
const PLAIN: &str = "menus/plain.vscene";

/// A game that reads its scenes from a pack: a world with fog, the title and a scene
/// without a setting.
fn game_with_a_pack() -> App {
    let fog = json!({ "density": 0.2 });
    let weather = town_pack::with(town_pack::point(1, "Weather", 0.0, 0.0), "FogSettings", fog);
    let ground = town_pack::point(2, "Stone", 1.0, 1.0);
    let foggy = town_pack::scene("Foggy", vec![weather, ground]);
    let scenes = vec![(FOGGY, foggy), (TITLE, title()), (PLAIN, plain())];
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
