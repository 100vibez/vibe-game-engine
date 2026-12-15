//! The settings of a scene in an edit (REQ-SCENE-049).

use serde::Deserialize;
use serde_json::{json, Value};

use super::*;
use crate::{ComponentData, EntityData, SceneDocument, SceneError, SceneSources};

/// A scene whose "Environment" carries the ambient light and the fog, and a lamp.
fn lit() -> SceneDocument {
    let mut scene = SceneDocument::new("Lit");
    let environment = EntityData::new("Environment")
        .with_component(
            "AmbientLight",
            data(json!({ "color": [1.0, 1.0, 1.0], "intensity": 0.1 })),
        )
        .with_component(
            "FogSettings",
            data(json!({ "enabled": true, "density": 0.02 })),
        );
    let lamp = EntityData::new("Lamp").with_component("PointLight", data(json!({ "range": 4.0 })));
    scene.entities = vec![environment, lamp];
    scene
}

fn data(value: Value) -> ComponentData {
    ComponentData::from(value)
}

/// The scene with the setting `name` of its `index`th entity set to `value`.
fn with_setting(scene: &SceneDocument, index: usize, name: &str, value: Value) -> SceneDocument {
    let mut after = scene.clone();
    after.entities[index]
        .components
        .insert(name.to_owned(), data(value));
    after
}

#[test]
fn req_scene_049_a_changed_setting_comes_whole_and_not_as_a_change_of_its_entity() {
    let before = lit();
    let fog = json!({ "enabled": true, "density": 0.08 });
    let after = with_setting(&before, 0, "FogSettings", fog.clone());

    let edit = SceneEdit::between(&before, &after);

    assert_eq!(edit.changed, [], "the carrier has no other change");
    assert_eq!(edit.settings.len(), 1, "{edit:?}");
    assert_eq!(edit.settings["FogSettings"], fog, "whole, not a patch");
    assert!(!edit.is_empty());
}

#[test]
fn req_scene_049_a_carrier_that_changes_more_keeps_its_other_changes() {
    let before = lit();
    let mut after = with_setting(&before, 0, "AmbientLight", json!({ "intensity": 0.5 }));
    after.entities[0].name = "Weather".into();
    after.entities[0].components.remove("FogSettings");

    let edit = SceneEdit::between(&before, &after);

    assert_eq!(edit.changed.len(), 1);
    assert_eq!(edit.changed[0].name.as_deref(), Some("Weather"));
    assert!(edit.changed[0].set.is_empty() && edit.changed[0].remove.is_empty());
    assert_eq!(edit.settings["AmbientLight"], json!({ "intensity": 0.5 }));
    assert_eq!(
        edit.settings["FogSettings"],
        Value::Null,
        "the scene has no fog now"
    );
}

#[test]
fn req_scene_049_removing_or_disabling_the_carrier_removes_the_settings() {
    let before = lit();
    let mut deleted = before.clone();
    deleted.entities.remove(0);
    let mut disabled = before.clone();
    disabled.entities[0].enabled = false;

    for after in [&deleted, &disabled] {
        let edit = SceneEdit::between(&before, after);
        assert_eq!(edit.removed, [before.entities[0].id]);
        let nothing = BTreeMap::from([
            ("AmbientLight".to_owned(), Value::Null),
            ("FogSettings".to_owned(), Value::Null),
        ]);
        assert_eq!(edit.settings, nothing);
    }
    let again = SceneEdit::between(&disabled, &before);
    assert_eq!(
        again.settings,
        scene_settings(&before),
        "enabled, they are back"
    );
}

#[test]
fn req_scene_049_the_first_carrier_in_the_document_gives_the_setting() {
    let before = with_setting(&lit(), 1, "AmbientLight", json!({ "intensity": 9.0 }));
    assert_eq!(scene_settings(&before)["AmbientLight"]["intensity"], 0.1);

    let second = with_setting(&before, 1, "AmbientLight", json!({ "intensity": 7.0 }));
    assert!(SceneEdit::between(&before, &second).settings.is_empty());

    let mut first_gone = before.clone();
    first_gone.entities[0].components.remove("AmbientLight");
    let edit = SceneEdit::between(&before, &first_gone);
    assert_eq!(edit.settings["AmbientLight"], json!({ "intensity": 9.0 }));
}

#[test]
fn req_scene_049_a_setting_that_the_engine_does_not_read_stays_a_change_of_its_entity() {
    let before = lit();
    let after = with_setting(&before, 0, "Wind", json!({ "speed": 3.0 }));

    let edit = SceneEdit::between(&before, &after);

    assert!(edit.settings.is_empty());
    assert_eq!(edit.changed[0].set["Wind"], json!({ "speed": 3.0 }));
}

#[test]
fn req_scene_049_the_settings_of_an_instance_are_not_those_of_the_scene() {
    let sources = SceneSources::new(|path| match path {
        "Weather.vscene" => Ok(lit()),
        _ => Err(SceneError::Io(std::io::ErrorKind::NotFound.into())),
    });
    let before = SceneDocument::new("Yard");
    let mut after = before.clone();
    after
        .entities
        .push(EntityData::new("Weather").with_instance("Weather.vscene"));

    let edit = SceneEdit::between_with_instances(&before, &after, &sources).expect("put in");

    assert_eq!(edit.added.len(), 3, "the instance and its two entities");
    assert!(edit.settings.is_empty(), "{:?}", edit.settings);
}

#[test]
fn req_scene_049_the_settings_are_written_as_json_and_read_back() {
    let before = lit();
    let after = with_setting(&before, 0, "FogSettings", json!({ "density": 0.1 }));
    let edit = SceneEdit::between(&before, &after);

    let text = serde_json::to_string(&edit).expect("written");
    assert!(
        text.contains(r#""settings":{"FogSettings":{"density":0.1}}"#),
        "{text}"
    );
    let read: SceneEdit = serde_json::from_str(&text).expect("read");
    assert_eq!(read, edit);
    let without: SceneEdit =
        serde_json::from_str(r#"{"scene":"00000000-0000-0000-0000-000000000000"}"#)
            .expect("read without settings");
    assert!(without.settings.is_empty());
}

#[derive(Debug, Deserialize, PartialEq)]
#[serde(default)]
struct Fog {
    density: f32,
    enabled: bool,
}

impl Default for Fog {
    fn default() -> Self {
        Self {
            density: 0.01,
            enabled: false,
        }
    }
}

#[test]
fn req_scene_049_an_edited_setting_is_read_by_the_rules_of_the_spawn() {
    let mut warnings = Vec::new();
    let data = json!({ "density": 0.5, "thickness": 2 });
    let fog: Option<Fog> = read_edited_setting("FogSettings", &data, &mut warnings);
    assert_eq!(
        fog,
        Some(Fog {
            density: 0.5,
            enabled: false
        })
    );
    let unknown = SettingProblem::UnknownField("thickness".into());
    assert_eq!(warnings[0].problem, unknown);

    let fog: Option<Fog> =
        read_edited_setting("FogSettings", &json!({ "density": "thick" }), &mut warnings);
    assert_eq!(fog, None);
    assert!(matches!(
        warnings[1].problem,
        SettingProblem::InvalidData(_)
    ));
    assert!(
        warnings[1].to_string().contains("FogSettings"),
        "{}",
        warnings[1]
    );
}
