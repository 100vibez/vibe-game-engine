//! A scene has the same settings whichever scene came before it (REQ-SCENE-025, criterion 8).
//!
//! The games are put together with `Game::into_app`, which opens no window, and run frame
//! by frame with `App::update`.

mod town_pack;

use std::fmt::Debug;

use serde_json::json;
use vibe_engine::ecs::{OptionalRes, ResMut, Resource, World};
use vibe_engine::prelude::*;
use vibe_engine::renderer::fog::FogSettings;
use vibe_engine::renderer::{SceneBloom, SceneFilm, SceneGrade};
use vibe_engine::scene::ComponentData;
use vibe_engine::{SceneRequest, SceneState, WorldLoadSettings, WorldRequest, WorldState};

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

/// A game that reads its scenes from a pack: a world with fog, the title and a scene
/// without a setting.
fn game_with_a_pack() -> App {
    let scenes = vec![(FOGGY, foggy()), (TITLE, title()), (PLAIN, plain())];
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
    let nothing = [(); 5].map(|()| "None".to_owned());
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
