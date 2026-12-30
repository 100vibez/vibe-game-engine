use serde_json::{json, Value};
use vibe_scene::{ComponentData, SpawnProblem};

use super::*;
use crate::game::spawn_document_reporting;

/// A scene with one entity, "Environment", that carries `name` with `data`.
fn scene_with(name: &str, data: Value) -> SceneDocument {
    let mut scene = SceneDocument::new("Settings");
    let id = scene.create_entity("Environment");
    scene
        .get_entity_mut(id)
        .expect("the entity was created")
        .components
        .insert(name.to_string(), ComponentData::from(data));
    scene
}

/// Spawns `scene` into a new world and returns the world and the warnings.
fn spawn(scene: SceneDocument) -> (World, Vec<SpawnWarning>) {
    let (world, _, warnings) = spawn_with_handle(scene);
    (world, warnings)
}

fn spawn_with_handle(scene: SceneDocument) -> (World, SceneHandle, Vec<SpawnWarning>) {
    let mut world = World::new();
    let spawned = spawn_document_reporting(&mut world, scene);
    let (handle, warnings) = spawned.expect("the scene spawns");
    (world, handle, warnings)
}

#[test]
fn req_rnd_032_fog_with_two_fields_takes_the_default_of_the_others() {
    let (world, warnings) = spawn(scene_with(
        "FogSettings",
        json!({ "enabled": true, "density": 0.05 }),
    ));

    assert_eq!(warnings, []);
    let fog = world.get_resource::<FogSettings>().expect("fog");
    let default = FogSettings::default();
    assert!(fog.enabled);
    assert!((fog.density - 0.05).abs() < f32::EPSILON);
    assert_eq!(fog.mode, default.mode);
    assert_eq!(fog.color, default.color);
    assert_eq!(
        [fog.start, fog.end, fog.height_falloff, fog.base_height],
        [
            default.start,
            default.end,
            default.height_falloff,
            default.base_height
        ]
    );
}

// REQ-RND-168, criterion 1
#[test]
fn req_rnd_168_a_scene_states_the_colour_of_its_ground_and_the_first_counts() {
    let (world, warnings) = spawn(SceneDocument::new("Without"));
    assert_eq!(warnings, []);
    assert!(world.get_resource::<AmbientGround>().is_none());

    let mut scene = scene_with("AmbientGround", json!({ "color": [0.25, 0.2, 0.15] }));
    let id = scene.create_entity("Second");
    let second = scene.get_entity_mut(id).expect("the entity was created");
    let other = ComponentData::from(json!({ "color": [1.0, 1.0, 1.0] }));
    second.components.insert("AmbientGround".to_string(), other);
    // A scene file keeps it as it was written.
    let text = scene.to_json().expect("the scene is written");
    let read = SceneDocument::from_json(&text).expect("the scene reads back");
    assert_eq!(read.to_json().expect("it is written again"), text);
    assert!(text.contains("\"AmbientGround\""));

    let (world, warnings) = spawn(read);
    assert_eq!(warnings, []);
    let ground = world.get_resource::<AmbientGround>().expect("the ground");
    assert_eq!(ground.color, glam::Vec3::new(0.25, 0.2, 0.15));
}

#[test]
fn req_rnd_032_ambient_light_with_intensity_takes_the_default_color() {
    let (world, warnings) = spawn(scene_with("AmbientLight", json!({ "intensity": 0.5 })));

    assert_eq!(warnings, []);
    let ambient = world.get_resource::<AmbientLight>().expect("ambient light");
    assert!((ambient.intensity - 0.5).abs() < f32::EPSILON);
    assert_eq!(ambient.color, AmbientLight::default().color);
}

// REQ-RND-097, criterion 6
#[test]
fn req_rnd_097_bloom_with_a_strength_takes_the_default_width() {
    let (world, warnings) = spawn(scene_with("SceneBloom", json!({ "strength": 5.0 })));

    assert_eq!(warnings, []);
    let bloom = world.get_resource::<SceneBloom>().expect("bloom");
    assert_eq!((bloom.strength, bloom.width), (5.0, 4.5));
}

// REQ-RND-097, criterion 6
#[test]
fn req_rnd_097_an_edit_changes_and_removes_the_bloom_of_a_running_game() {
    let (mut world, spawn, _) = spawn_with_handle(scene_with("SceneBloom", json!({})));
    let edit = |data: Value| BTreeMap::from([("SceneBloom".to_owned(), data)]);

    let warnings = apply_edited_settings(&mut world, &edit(json!({ "width": 9.0 })), spawn);
    assert_eq!(warnings, []);
    let bloom = world.get_resource::<SceneBloom>().expect("bloom");
    assert_eq!((bloom.strength, bloom.width), (20.0, 9.0));

    apply_edited_settings(&mut world, &edit(Value::Null), spawn);
    assert!(world.get_resource::<SceneBloom>().is_none());
}

#[test]
fn req_rnd_105_a_scene_says_how_evenly_bounced_light_changes() {
    let step = |world: &World| {
        let light = world.get_resource::<SceneBouncedLight>();
        light.map(|light| light.largest_step)
    };
    let (mut world, spawn, warnings) =
        spawn_with_handle(scene_with("SceneBouncedLight", json!({})));
    assert_eq!((step(&world), warnings), (Some(2.0), Vec::new()));
    let edit = |data: Value| BTreeMap::from([("SceneBouncedLight".to_owned(), data)]);
    apply_edited_settings(&mut world, &edit(json!({ "largest_step": 0.5 })), spawn);
    assert_eq!(step(&world), Some(0.5));
    apply_edited_settings(&mut world, &edit(Value::Null), spawn);
    assert_eq!(step(&world), None);
}

// REQ-RND-021, criterion 12
#[test]
fn req_rnd_021_an_edit_changes_and_removes_the_smoothing_of_a_running_game() {
    let keeps = |world: &World| {
        let smoothing = world.get_resource::<SceneSmoothing>();
        smoothing.map(|smoothing| smoothing.keep_thin_things)
    };
    let (mut world, spawn, warnings) = spawn_with_handle(scene_with("SceneSmoothing", json!({})));
    assert_eq!((keeps(&world), warnings), (Some(true), Vec::new()));
    let edit = |data: Value| BTreeMap::from([("SceneSmoothing".to_owned(), data)]);
    let off = edit(json!({ "keep_thin_things": false }));
    assert_eq!(apply_edited_settings(&mut world, &off, spawn), []);
    assert_eq!(keeps(&world), Some(false));
    apply_edited_settings(&mut world, &edit(Value::Null), spawn);
    assert_eq!(keeps(&world), None);
}

// REQ-RND-098, criterion 7
#[test]
fn req_rnd_098_an_edit_changes_and_removes_the_grading_of_a_running_game() {
    let grade = scene_with("SceneGrade", json!({ "contrast": 1.2 }));
    let (mut world, spawn, warnings) = spawn_with_handle(grade);
    assert_eq!(warnings, []);
    let grade = world.get_resource::<SceneGrade>().expect("grading");
    assert_eq!((grade.contrast, grade.temperature), (1.2, 6500.0));

    let edit = |data: Value| BTreeMap::from([("SceneGrade".to_owned(), data)]);
    let warnings =
        apply_edited_settings(&mut world, &edit(json!({ "temperature": 4000.0 })), spawn);
    assert_eq!(warnings, []);
    let grade = world.get_resource::<SceneGrade>().expect("grading");
    assert_eq!((grade.contrast, grade.temperature), (1.0, 4000.0));

    apply_edited_settings(&mut world, &edit(Value::Null), spawn);
    assert!(world.get_resource::<SceneGrade>().is_none());
}

// REQ-RND-119, criterion 4
#[test]
fn req_rnd_119_the_tone_curve_of_a_scene_is_read_and_follows_an_edit() {
    use vibe_renderer::SceneToneCurve;
    let grade = scene_with("SceneGrade", json!({ "tone_curve": "AgX" }));
    let (mut world, spawn, warnings) = spawn_with_handle(grade);
    assert_eq!(warnings, []);
    let curve = |world: &World| world.get_resource::<SceneGrade>().map(|g| g.tone_curve);
    assert_eq!(curve(&world), Some(SceneToneCurve::AgX));

    let edit = |data: Value| BTreeMap::from([("SceneGrade".to_owned(), data)]);
    let warnings = apply_edited_settings(&mut world, &edit(json!({ "contrast": 1.1 })), spawn);
    assert_eq!(warnings, []);
    assert_eq!(curve(&world), Some(SceneToneCurve::AsProject));
    let warnings = apply_edited_settings(&mut world, &edit(json!({ "tone_curve": "Soft" })), spawn);
    assert_ne!(warnings, [], "a curve that does not exist is reported");
}

// REQ-RND-101, criterion 8
#[test]
fn req_rnd_101_an_edit_changes_and_removes_the_grain_of_a_running_game() {
    let film = scene_with("SceneFilm", json!({ "grain": 0.2 }));
    let (mut world, spawn, warnings) = spawn_with_handle(film);
    assert_eq!(warnings, []);
    let film = *world.get_resource::<SceneFilm>().expect("the setting");
    assert_eq!(
        (film.grain, film.grain_size, film.vignette),
        (0.2, 1.0, 0.0)
    );

    let edit = |data: Value| BTreeMap::from([("SceneFilm".to_owned(), data)]);
    let warnings = apply_edited_settings(&mut world, &edit(json!({ "vignette": 0.3 })), spawn);
    assert_eq!(warnings, []);
    let film = *world.get_resource::<SceneFilm>().expect("the setting");
    assert_eq!((film.grain, film.vignette), (0.0, 0.3));

    apply_edited_settings(&mut world, &edit(Value::Null), spawn);
    assert!(world.get_resource::<SceneFilm>().is_none());
}

#[test]
fn req_rnd_032_unreadable_ambient_light_is_reported_and_not_inserted() {
    let scene = scene_with("AmbientLight", json!({ "intensity": "bright" }));
    let entity_id = scene.entities[0].id;

    let (world, warnings) = spawn(scene);

    assert!(world.get_resource::<AmbientLight>().is_none());
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    let warning = &warnings[0];
    assert_eq!(
        (warning.entity_id, warning.entity.as_str()),
        (entity_id, "Environment")
    );
    assert_eq!(warning.component, "AmbientLight");
    let SpawnProblem::InvalidData(reason) = &warning.problem else {
        panic!("not invalid data: {warning:?}");
    };
    assert!(reason.contains("bright"), "{reason}");
    let text = warning.to_string();
    assert!(text.contains("Environment") && text.contains("AmbientLight"));
}

#[test]
fn req_rnd_032_unknown_fog_field_is_reported_and_the_rest_is_read() {
    let scene = scene_with(
        "FogSettings",
        json!({ "enabled": true, "colour": [1.0, 0.0, 0.0] }),
    );
    let entity_id = scene.entities[0].id;

    let (world, warnings) = spawn(scene);

    let expected = SpawnWarning {
        entity_id,
        entity: "Environment".to_string(),
        component: "FogSettings".to_string(),
        problem: SpawnProblem::UnknownField("colour".to_string()),
    };
    assert_eq!(warnings, [expected]);
    let fog = world.get_resource::<FogSettings>().expect("fog");
    assert!(fog.enabled);
    assert_eq!(fog.color, FogSettings::default().color);
}

/// An edit that takes a setting out of the scene leaves what the scene shows when it is
/// loaded without it (REQ-SCENE-025, criterion 8).
#[test]
fn req_scene_025_an_edit_without_the_setting_gives_back_what_the_program_set() {
    let density = |world: &World| world.get_resource::<FogSettings>().map(|fog| fog.density);
    let mut world = World::new();
    world.insert_resource(FogSettings {
        density: 0.9,
        ..FogSettings::default()
    });
    let spawn = crate::game::spawn_document(&mut world, SceneDocument::new("Plain"));
    let spawn = spawn.expect("the scene spawns");
    let edit = |data: Value| BTreeMap::from([("FogSettings".to_owned(), data)]);

    apply_edited_settings(&mut world, &edit(json!({ "density": 0.2 })), spawn);
    assert_eq!(density(&world), Some(0.2));
    apply_edited_settings(&mut world, &edit(Value::Null), spawn);
    assert_eq!(density(&world), Some(0.9));
}

/// Every setting is put through `held`, whose list is what a change of scene takes back.
#[test]
fn req_scene_025_every_setting_of_a_scene_can_be_taken_back() {
    let mut scene = SceneDocument::new("All");
    let id = scene.create_entity("Environment");
    let entity = scene.get_entity_mut(id).expect("the entity was created");
    for name in SCENE_SETTINGS {
        let data = ComponentData::from(json!({}));
        entity.components.insert(name.to_owned(), data);
    }

    let (world, warnings) = spawn(scene);

    assert_eq!(warnings, []);
    assert_eq!(held::count(&world), SCENE_SETTINGS.len());
}

/// A setting that the edits do not know would change nothing in a running game (#1478).
#[test]
fn req_scene_025_an_edit_can_change_every_setting_of_a_scene() {
    let (mut world, spawn, _) = spawn_with_handle(SceneDocument::new("Empty"));
    let all = SCENE_SETTINGS.map(|name| (name.to_owned(), json!({})));

    let warnings = apply_edited_settings(&mut world, &BTreeMap::from(all), spawn);

    assert_eq!(warnings, []);
    assert_eq!(held::count(&world), SCENE_SETTINGS.len());
}

#[test]
fn req_rnd_032_known_readable_settings_give_no_warning() {
    let mut scene = scene_with(
        "AmbientLight",
        json!({ "color": [1, 1, 1], "intensity": 1 }),
    );
    scene.entities[0].components.insert(
        "FogSettings".to_string(),
        ComponentData::from_value(&FogSettings::default()).expect("fog is data"),
    );

    let (world, warnings) = spawn(scene);

    assert_eq!(warnings, []);
    assert!(world.get_resource::<AmbientLight>().is_some());
    assert!(world.get_resource::<FogSettings>().is_some());
}

#[test]
fn req_rnd_032_the_first_readable_setting_is_used_and_every_one_is_checked() {
    let mut scene = scene_with("AmbientLight", json!({ "intensity": "bright" }));
    let second = scene.create_entity("Second");
    let third = scene.create_entity("Third");
    for (id, data) in [
        (second, json!({ "intensity": 0.75 })),
        (third, json!({ "intensity": 0.25, "colour": [1, 0, 0] })),
    ] {
        scene
            .get_entity_mut(id)
            .expect("the entity was created")
            .components
            .insert("AmbientLight".to_string(), ComponentData::from(data));
    }

    let (world, warnings) = spawn(scene);

    let ambient = world.get_resource::<AmbientLight>().expect("ambient light");
    assert!((ambient.intensity - 0.75).abs() < f32::EPSILON);
    let entities: Vec<_> = warnings.iter().map(|w| w.entity.as_str()).collect();
    assert_eq!(entities, ["Environment", "Third"]);
}
