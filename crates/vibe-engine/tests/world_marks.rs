//! Entities of a world that are always loaded for what they are (REQ-SCENE-035): a game
//! opens a world with a sun, a marked entity and a setting far from its load point.
//!
//! The valley has a rock near the origin and a mill 200 units away on x. Its sun, its
//! music and the entity with its light are beside the mill.

mod town_pack;

use serde_json::json;
use town_pack::{
    block, cell, game_with, id, load_point, loaded, move_to, named, names, open, point, run, scene,
    sources, with, worlds, Pack, DISTANCES,
};
use vibe_engine::core::App;
use vibe_engine::prelude::*;
use vibe_engine::scene::{AlwaysLoaded, Cell, EntityData, WhyAlwaysLoaded};

const VALLEY: &str = "worlds/valley.vscene";

/// The entities of the valley that are always loaded, sorted.
const ALWAYS: [&str; 6] = ["Bell", "Light", "Music", "Speaker", "Sun", "Village"];

fn marked(entity: EntityData) -> EntityData {
    with(entity, "AlwaysLoaded", json!({}))
}

fn pack() -> Pack {
    let light = json!({ "color": [1.0, 1.0, 1.0], "intensity": 0.25 });
    let entities = vec![
        block(1, "Rock", 5.0, 5.0, [2.0, 2.0, 2.0]),
        block(2, "Mill", 205.0, 5.0, [2.0, 2.0, 2.0]),
        with(point(3, "Sun", 206.0, 6.0), "DirectionalLight", json!({})),
        marked(point(4, "Music", 207.0, 7.0)),
        point(5, "Speaker", 1.0, 0.0).with_parent(id(4)),
        with(point(6, "Light", 208.0, 8.0), "AmbientLight", light),
        point(7, "Village", 200.0, 0.0),
        marked(point(8, "Bell", 1.0, 1.0)).with_parent(id(7)),
        point(9, "Well", 2.0, 2.0).with_parent(id(7)),
    ];
    let from = sources(vec![(VALLEY, scene("Valley", entities))]);
    Pack::build(&[], worlds(&[VALLEY]), &from).expect("the pack is built")
}

fn game(pack: &Pack) -> (App, WorldRequest) {
    let mut app = game_with(pack, DISTANCES);
    let valley = open(&mut app, VALLEY);
    run(&mut app, &[valley]);
    (app, valley)
}

/// The names of the always loaded entities and of more, sorted.
fn with_always(more: &[&str]) -> Vec<String> {
    let all = ALWAYS.iter().chain(more);
    let mut names: Vec<String> = all.map(|name| (*name).to_owned()).collect();
    names.sort();
    names
}

/// Criteria 1, 4, 5, 6 and 8, in a pack: the report of the build has each entity that is
/// always loaded with its reason, and the cells of the header have the others.
#[test]
fn req_scene_035_the_report_of_the_pack_has_the_always_loaded_entities() {
    let pack = pack();
    let world = &pack.report.worlds[0];

    let always: Vec<(&str, WhyAlwaysLoaded)> = world
        .parts
        .always_loaded
        .iter()
        .map(|it| (it.name.as_str(), it.why))
        .collect();
    assert_eq!(
        always,
        [
            ("Sun", WhyAlwaysLoaded::ReachesEverywhere),
            ("Music", WhyAlwaysLoaded::Marked),
            ("Speaker", WhyAlwaysLoaded::UnderAlwaysLoaded),
            ("Light", WhyAlwaysLoaded::HasSetting),
            ("Village", WhyAlwaysLoaded::OverAlwaysLoaded),
            ("Bell", WhyAlwaysLoaded::Marked),
        ]
    );
    let cells: Vec<(Cell, u32)> = world
        .header
        .cells
        .iter()
        .map(|of| (of.cell, of.entities))
        .collect();
    // The rock, and the mill with the well of the village.
    assert_eq!(cells, [(cell(0, 0, 0), 1), (cell(0, 20, 0), 2)]);
    assert_eq!(world.warnings, []);
}

/// Criteria 1, 4, 5 and 6, in a game: with no load point, and with a load point 200
/// units away, the sun, the marked entities and the entity over a marked one are in the
/// running world, and the light of the scene is the one that the world gives.
#[test]
fn req_scene_035_a_game_has_the_always_loaded_entities_wherever_it_is() {
    let (mut app, valley) = game(&pack());

    assert_eq!(names(&mut app), with_always(&[]));
    let light = app.world().get_resource::<AmbientLight>();
    assert_eq!(light.map(|light| light.intensity), Some(0.25));
    let sun = named(&mut app, "Sun");
    assert!(app.world().get::<DirectionalLight>(sun).is_some());
    let bell = named(&mut app, "Bell");
    assert_eq!(
        app.world().get::<AlwaysLoaded>(bell),
        Some(&AlwaysLoaded {})
    );

    let point = load_point(&mut app, 5.0, 5.0);
    run(&mut app, &[valley]);
    assert_eq!(loaded(&app, valley), [cell(0, 0, 0)]);
    assert_eq!(names(&mut app), with_always(&["Rock"]));

    move_to(&mut app, point, 205.0, 5.0);
    run(&mut app, &[valley]);
    assert_eq!(loaded(&app, valley), [cell(0, 20, 0)]);
    assert_eq!(names(&mut app), with_always(&["Mill", "Well"]));
    assert_eq!(named(&mut app, "Sun"), sun);
    assert_eq!(named(&mut app, "Bell"), bell);
}

/// Criterion 3, in a pack: a mark under a mark stops the build, and the error names
/// both entities.
#[test]
fn req_scene_035_a_mark_under_a_mark_stops_the_build_of_the_pack() {
    let entities = vec![
        marked(point(1, "Music", 5.0, 5.0)),
        marked(point(2, "Speaker", 1.0, 0.0)).with_parent(id(1)),
    ];
    let from = sources(vec![(VALLEY, scene("Valley", entities))]);

    let built = Pack::build(&[], worlds(&[VALLEY]), &from);

    let error = built.err().expect("the pack is not built").to_string();
    assert!(
        error.contains("'Speaker'") && error.contains("'Music'"),
        "{error}"
    );
}
