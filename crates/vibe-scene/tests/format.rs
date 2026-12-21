//! Tests of the scene file: its format version (REQ-SCENE-016) and its fixed order
//! (REQ-SCENE-017), and the camera without perspective in it (REQ-RND-039).

use serde_json::json;
use vibe_core::World;
use vibe_renderer::{Camera, Projection};
use vibe_scene::{
    ComponentData, EntityData, SceneBuilderExt, SceneDocument, SceneError, SceneSpawner,
    SCENE_FORMAT_VERSION,
};

fn scene_text(version: Option<&str>) -> String {
    let version = version.map_or(String::new(), |v| format!(r#""format_version": {v},"#));
    format!(
        r#"{{
            {version}
            "id": "00000000-0000-0000-0000-000000000001",
            "name": "Test",
            "entities": [
                {{ "id": "00000000-0000-0000-0000-000000000002", "name": "Player" }}
            ]
        }}"#
    )
}

/// The error text of a scene that is not read.
fn refusal(version: &str) -> String {
    let error = SceneDocument::from_json(&scene_text(Some(version)))
        .expect_err("the version is not supported");
    assert!(matches!(error, SceneError::Json(_)));
    error.to_string()
}

/// A scene with several entities, each with several components, tags and a parent.
fn busy_scene() -> SceneDocument {
    let mut scene = SceneDocument::new("Busy");
    scene
        .metadata
        .extend(["zone", "author", "mood", "build"].map(|key| (key.to_string(), json!(1))));
    let root = scene.spawn_cube().position(0.1, -2.5, 1e-7).build();
    for index in 0..8 {
        let id = scene.spawn_sphere().tag("enemy").tag("boss").build();
        let entity = scene.get_entity_mut(id).expect("the entity was built");
        entity.parent = Some(root);
        entity.transform.position.x = index as f32 / 3.0;
        for name in ["Zeta", "Alpha", "Health", "Mesh2", "Beta", "Omega"] {
            let data = json!({ "value": index, "ratio": 0.1, "names": { "b": 1, "a": 2 } });
            entity
                .components
                .insert(name.to_string(), ComponentData::from(data));
        }
    }
    scene
}

// --- REQ-SCENE-016 ---

#[test]
fn req_scene_016_a_new_scene_has_the_current_version_and_writes_it_first() {
    let scene = SceneDocument::new("Test");
    assert_eq!(scene.format_version, SCENE_FORMAT_VERSION);

    let text = scene.to_json().expect("the scene is written");

    let first_line = text.lines().nth(1).expect("a second line");
    assert_eq!(
        first_line.trim(),
        format!(r#""format_version": {SCENE_FORMAT_VERSION},"#)
    );
    let compact = scene.to_json_compact().expect("the scene is written");
    assert!(compact.starts_with(&format!(r#"{{"format_version":{SCENE_FORMAT_VERSION},"#)));
}

#[test]
fn req_scene_016_a_scene_with_a_given_id_has_the_current_version() {
    let scene = SceneDocument::with_id(uuid::Uuid::nil(), "Test");
    assert_eq!(scene.format_version, SCENE_FORMAT_VERSION);
    assert_eq!(
        SceneDocument::default().format_version,
        SCENE_FORMAT_VERSION
    );
}

#[test]
fn req_scene_016_old_and_versionless_files_are_refused() {
    let missing = SceneDocument::from_json(&scene_text(None)).expect_err("missing version");
    assert!(missing.to_string().contains("format_version"));
    assert!(missing
        .to_string()
        .contains(&format!("requires format version {SCENE_FORMAT_VERSION}")));
    let direct =
        serde_json::from_str::<SceneDocument>(&scene_text(None)).expect_err("missing version");
    assert!(direct
        .to_string()
        .contains(&format!("requires format version {SCENE_FORMAT_VERSION}")));
    for version in [1, 2] {
        let text = refusal(&version.to_string());
        assert!(text.contains(&format!("format version {version}")));
        assert!(text.contains(&format!("reads format version {SCENE_FORMAT_VERSION}")));
    }
}

#[test]
fn req_scene_016_a_file_of_the_current_version_is_read() {
    let version = SCENE_FORMAT_VERSION.to_string();

    let scene = SceneDocument::from_json(&scene_text(Some(&version))).expect("the scene is read");

    assert_eq!(scene.format_version, SCENE_FORMAT_VERSION);
}

#[test]
fn req_scene_016_a_newer_version_is_refused_with_both_versions_in_the_error() {
    let newer = SCENE_FORMAT_VERSION + 1;

    let text = refusal(&newer.to_string());

    assert!(text.contains(&format!("format version {newer}")), "{text}");
    assert!(
        text.contains(&format!("reads format version {SCENE_FORMAT_VERSION}")),
        "{text}"
    );
}

#[test]
fn req_scene_016_version_0_and_values_that_are_not_a_version_are_refused() {
    assert!(refusal("0").contains("format version 0"));
    for not_a_version in ["-1", "1.5", r#""1""#, "null", "4294967296"] {
        refusal(not_a_version);
    }
}

#[test]
#[cfg_attr(miri, ignore = "writes and reads a file, which Miri does not allow")]
fn req_scene_016_a_newer_file_is_refused_when_loaded_from_disk() {
    let path = std::env::temp_dir().join(format!("vibe-{}-newer.vscene", std::process::id()));
    std::fs::write(&path, scene_text(Some("99"))).expect("the file is written");

    let result = SceneDocument::load(&path);

    std::fs::remove_file(&path).expect("the file is removed");
    let error = result.expect_err("the version is newer");
    assert!(error.to_string().contains("format version 99"));
}

#[test]
fn req_scene_016_the_plain_deserializer_refuses_a_newer_file_too() {
    let result = serde_json::from_str::<SceneDocument>(&scene_text(Some("99")));

    assert!(result.is_err());
}

// --- REQ-SCENE-017 ---

#[test]
fn req_scene_017_a_scene_that_is_read_and_written_again_has_the_same_bytes() {
    let first = busy_scene().to_json().expect("the scene is written");

    let mut text = first.clone();
    for _ in 0..5 {
        let scene = SceneDocument::from_json(&text).expect("the scene is read");
        text = scene.to_json().expect("the scene is written");
        assert_eq!(text, first);
    }
}

#[test]
fn req_scene_017_the_compact_form_is_stable_too() {
    let first = busy_scene()
        .to_json_compact()
        .expect("the scene is written");

    let scene = SceneDocument::from_json(&first).expect("the scene is read");

    assert_eq!(
        scene.to_json_compact().expect("the scene is written"),
        first
    );
}

/// Whether the quoted names appear in `text` in the order given.
fn in_order(text: &str, names: &[&str]) -> bool {
    let position = |name: &&str| text.find(&format!("\"{name}\"")).expect(name);
    names
        .windows(2)
        .all(|pair| position(&pair[0]) < position(&pair[1]))
}

#[test]
fn req_scene_017_components_and_metadata_are_written_sorted_by_name() {
    let scene = busy_scene();

    let entity = serde_json::to_string_pretty(&scene.entities[1]).expect("the entity is written");
    let components = [
        "Alpha", "Beta", "Health", "Material", "Mesh", "Mesh2", "Omega", "Zeta",
    ];
    assert_eq!(scene.entities[1].components.len(), components.len());
    assert!(in_order(&entity, &components), "{entity}");

    let text = scene.to_json().expect("the scene is written");
    let metadata = &text[text.find("\"metadata\"").expect("metadata")..];
    assert!(
        in_order(metadata, &["author", "build", "mood", "zone"]),
        "{metadata}"
    );
}

#[test]
fn req_scene_017_the_order_of_insertion_does_not_change_the_file() {
    let names = ["Zeta", "Alpha", "Health", "Beta"];
    let build = |order: &[&str]| {
        let mut entity = EntityData::with_id(uuid::Uuid::nil(), "Thing");
        for name in order {
            entity
                .components
                .insert((*name).to_string(), ComponentData::from(json!({ "v": 1 })));
        }
        let mut scene = SceneDocument::with_id(uuid::Uuid::nil(), "Test");
        scene.add_entity(entity);
        scene.to_json().expect("the scene is written")
    };
    let mut reversed = names;
    reversed.reverse();

    assert_eq!(build(&names), build(&reversed));
}

#[test]
fn req_scene_017_entities_and_tags_keep_the_order_of_the_scene() {
    let scene = busy_scene();
    let text = scene.to_json().expect("the scene is written");

    let again = SceneDocument::from_json(&text).expect("the scene is read");

    let ids = |scene: &SceneDocument| scene.entities.iter().map(|e| e.id).collect::<Vec<_>>();
    assert_eq!(ids(&again), ids(&scene));
    assert_eq!(again.entities[1].tags, ["enemy", "boss"]);
}

#[test]
fn req_scene_017_numbers_keep_their_bits() {
    let mut scene = SceneDocument::new("Numbers");
    let values = [
        0.1_f32,
        1.0 / 3.0,
        1e-7,
        16_777_217.0,
        -0.0,
        f32::MIN_POSITIVE,
        f32::MAX,
    ];
    for value in values {
        let id = scene.create_entity("Point");
        scene
            .get_entity_mut(id)
            .expect("created")
            .transform
            .position
            .x = value;
    }

    let text = scene.to_json().expect("the scene is written");
    let again = SceneDocument::from_json(&text).expect("the scene is read");

    for (entity, value) in again.entities.iter().zip(values) {
        assert_eq!(entity.transform.position.x.to_bits(), value.to_bits());
    }
}

// --- REQ-RND-039 ---

/// Reads a scene with a camera of this projection as a game does. Returns the projection of
/// the camera, if it is in the world, and the warnings.
fn projection_in_the_world(projection: &str) -> (Option<Projection>, Vec<String>) {
    let text = format!(
        r#"{{
            "format_version": 3,
            "id": "00000000-0000-0000-0000-000000000001",
            "name": "Test",
            "entities": [{{
                "id": "00000000-0000-0000-0000-000000000002",
                "name": "Eye",
                "components": {{ "Camera": {{ "projection": {projection} }} }}
            }}]
        }}"#
    );
    let scene = SceneDocument::from_json(&text).expect("the scene is read");
    let mut world = World::new();
    let (_, warnings) = SceneSpawner::spawn_reporting(&mut world, &scene).expect("it spawns");
    let camera = world
        .query::<&Camera>()
        .iter(&world)
        .next()
        .map(|c| c.projection);
    let warnings = warnings.iter().map(ToString::to_string).collect();
    (camera, warnings)
}

/// Criterion 5.
#[test]
fn req_rnd_039_an_orthographic_camera_of_a_scene_file_has_a_height() {
    let projection = r#"{ "Orthographic": { "height": 12.5, "near": 0.5, "far": 80.0 } }"#;
    let (camera, warnings) = projection_in_the_world(projection);
    assert!(warnings.is_empty(), "{warnings:?}");
    let Some(Projection::Orthographic { height, near, far }) = camera else {
        panic!("{camera:?}");
    };
    assert_eq!((height, near, far), (12.5, 0.5, 80.0));

    let mut built = SceneDocument::new("Built");
    built.spawn("Eye").camera_orthographic(12.5).build();
    let data = built.entities[0].components["Camera"].as_json();
    let expected = json!({ "height": 12.5, "near": 0.1_f32, "far": 1000.0 });
    assert_eq!(data["projection"]["Orthographic"], expected);
}

/// Criterion 5: the four borders that a file had before are not read as something else.
#[test]
fn req_rnd_039_an_orthographic_camera_without_a_height_is_left_out_with_a_warning() {
    let borders = r#"{ "Orthographic": {
        "left": -10.0, "right": 10.0, "bottom": -10.0, "top": 10.0, "near": 0.1, "far": 100.0
    } }"#;
    let (camera, warnings) = projection_in_the_world(borders);
    assert!(camera.is_none(), "{camera:?}");
    let [warning] = &warnings[..] else {
        panic!("{warnings:?}");
    };
    for part in ["Eye", "Camera", "height"] {
        assert!(warning.contains(part), "{warning}");
    }
}
