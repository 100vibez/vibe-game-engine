//! The settings of a scene: data of the whole scene that an entity carries, which become
//! resources of the world when the scene is spawned (REQ-RND-032).

mod held;

use std::collections::BTreeMap;

use serde::de::DeserializeOwned;
use serde_json::Value;
use vibe_core::ecs::{Resource, World};
use vibe_renderer::fog::FogSettings;
use vibe_renderer::{
    AmbientLight, SceneBloom, SceneBouncedLight, SceneFilm, SceneGrade, SceneSmoothing,
};
use vibe_scene::{
    read_edited_setting, read_setting, EntityData, EntityIdMap, RuntimeEntity, RuntimeScene,
    SceneDocument, SceneHandle, SettingProblem, SettingWarning, SpawnWarning, SCENE_SETTINGS,
};

pub(crate) use held::{note_leaving, settle, SettingsOf};

/// An entity of a scene that carries settings: of a text scene, or of a runtime scene.
trait WithSettings {
    /// The setting `name` of the entity, and a warning for what cannot be read of it.
    fn setting<T: DeserializeOwned>(
        &self,
        name: &str,
        warnings: &mut Vec<SpawnWarning>,
    ) -> Option<T>;
}

impl WithSettings for EntityData {
    fn setting<T: DeserializeOwned>(
        &self,
        name: &str,
        warnings: &mut Vec<SpawnWarning>,
    ) -> Option<T> {
        read_setting(self, name, warnings)
    }
}

impl WithSettings for RuntimeEntity {
    fn setting<T: DeserializeOwned>(
        &self,
        name: &str,
        warnings: &mut Vec<SpawnWarning>,
    ) -> Option<T> {
        self.read_setting(name, warnings)
    }
}

/// Reads the [`SCENE_SETTINGS`] from the spawned entities of `scene` and inserts each as a
/// resource of the world.
///
/// The first spawned entity whose setting reads gives the resource. The settings of every
/// spawned entity are read, so a problem with any of them is in the returned warnings. An
/// entity that is not spawned (REQ-SCENE-004) is not read.
///
/// `of` is the spawn of the scene, or the world that it is of. The caller calls [`settle`] when
/// all that it loads and removes is done: a setting of a scene that has left the world, and
/// that this one does not have, then goes back (REQ-SCENE-025).
pub(crate) fn insert_scene_settings(
    world: &mut World,
    scene: &SceneDocument,
    of: SettingsOf,
) -> Vec<SpawnWarning> {
    let is_spawned = |entity: &&EntityData| {
        let ids = world.get_resource::<EntityIdMap>();
        ids.is_some_and(|ids| ids.get_entity(entity.id).is_some())
    };
    let spawned: Vec<&EntityData> = scene.entities.iter().filter(is_spawned).collect();
    insert_settings(world, &spawned, of)
}

/// The names of the settings of a scene that become resources.
const SETTINGS: [&str; 7] = SCENE_SETTINGS;

/// The entities of a runtime scene that carry a setting of the scene, in their order:
/// a thread that reads a scene
/// and gives it on in pieces keeps these, for [`insert_settings_of`].
pub(crate) fn carriers_of_settings(scene: &RuntimeScene) -> Vec<RuntimeEntity> {
    let carries = |entity: &&RuntimeEntity| {
        let names = entity.components.iter().map(|(name, _)| name.as_str());
        entity.source_ids.is_empty() && names.into_iter().any(|name| SETTINGS.contains(&name))
    };
    scene.entities.iter().filter(carries).cloned().collect()
}

/// Inserts the settings that the entities of [`carriers_of_settings`] carry, with the
/// warnings of [`insert_scene_settings`]. `of` is what the entities are of.
pub(crate) fn insert_settings_of(
    world: &mut World,
    carriers: &[RuntimeEntity],
    of: SettingsOf,
) -> Vec<SpawnWarning> {
    let carriers: Vec<&RuntimeEntity> = carriers.iter().collect();
    insert_settings(world, &carriers, of)
}

fn insert_settings<E: WithSettings>(
    world: &mut World,
    spawned: &[&E],
    of: SettingsOf,
) -> Vec<SpawnWarning> {
    let mut warnings = Vec::new();
    if let Some(ambient) = first_setting::<AmbientLight, E>(spawned, SETTINGS[0], &mut warnings) {
        log::info!(
            "Inserting AmbientLight as resource: color={:?}, intensity={}",
            ambient.color,
            ambient.intensity
        );
        held::put(world, ambient, of);
    }
    if let Some(fog) = first_setting::<FogSettings, E>(spawned, SETTINGS[1], &mut warnings) {
        log::info!(
            "Inserting FogSettings as resource: enabled={}, mode={:?}, density={}",
            fog.enabled,
            fog.mode,
            fog.density
        );
        held::put(world, fog, of);
    }
    if let Some(bloom) = first_setting::<SceneBloom, E>(spawned, SETTINGS[2], &mut warnings) {
        log::info!("Inserting SceneBloom as resource: {bloom:?}");
        held::put(world, bloom, of);
    }
    if let Some(grade) = first_setting::<SceneGrade, E>(spawned, SETTINGS[3], &mut warnings) {
        log::info!("Inserting SceneGrade as resource: {grade:?}");
        held::put(world, grade, of);
    }
    if let Some(film) = first_setting::<SceneFilm, E>(spawned, SETTINGS[4], &mut warnings) {
        log::info!("Inserting SceneFilm as resource: {film:?}");
        held::put(world, film, of);
    }
    if let Some(light) = first_setting::<SceneBouncedLight, E>(spawned, SETTINGS[5], &mut warnings)
    {
        log::info!("Inserting SceneBouncedLight as resource: {light:?}");
        held::put(world, light, of);
    }
    if let Some(smoothing) = first_setting::<SceneSmoothing, E>(spawned, SETTINGS[6], &mut warnings)
    {
        log::info!("Inserting SceneSmoothing as resource: {smoothing:?}");
        held::put(world, smoothing, of);
    }
    held::note_load(world);
    warnings
}

/// Puts the settings of an edit of the scene into the resources of the world, as the
/// settings of a spawned scene are put there (ADR-0120, step 3): the data of each, read by
/// the rules of the spawn, becomes its resource; `null` takes it back, as for a scene without
/// the setting: that of another scene that stays, or what the program had set, is there again,
/// or nothing. `spawn` is the spawn of the scene. A setting that cannot be read, or that the engine does
/// not know, is a warning and leaves its resource as it was; the others are put.
pub(crate) fn apply_edited_settings(
    world: &mut World,
    settings: &BTreeMap<String, Value>,
    spawn: SceneHandle,
) -> Vec<SettingWarning> {
    let mut warnings = Vec::new();
    for (name, data) in settings {
        match name.as_str() {
            "AmbientLight" => put::<AmbientLight>(world, (name, data), spawn, &mut warnings),
            "FogSettings" => put::<FogSettings>(world, (name, data), spawn, &mut warnings),
            "SceneBloom" => put::<SceneBloom>(world, (name, data), spawn, &mut warnings),
            "SceneGrade" => put::<SceneGrade>(world, (name, data), spawn, &mut warnings),
            "SceneFilm" => put::<SceneFilm>(world, (name, data), spawn, &mut warnings),
            "SceneBouncedLight" => {
                put::<SceneBouncedLight>(world, (name, data), spawn, &mut warnings);
            }
            "SceneSmoothing" => put::<SceneSmoothing>(world, (name, data), spawn, &mut warnings),
            _ => warnings.push(SettingWarning {
                setting: name.clone(),
                problem: SettingProblem::Unknown,
            }),
        }
    }
    warnings
}

/// Puts the setting `name` with `data` into the world as the resource `T`, or takes it back
/// for `null`.
fn put<T: Resource + DeserializeOwned>(
    world: &mut World,
    (name, data): (&str, &Value),
    spawn: SceneHandle,
    warnings: &mut Vec<SettingWarning>,
) {
    if data.is_null() {
        held::take_back::<T>(world, SettingsOf::Scene(spawn));
    } else if let Some(setting) = read_edited_setting::<T>(name, data, warnings) {
        held::put(world, setting, SettingsOf::Scene(spawn));
    }
}

/// The setting `name` of the first of `entities` on which it reads. Every entity's setting
/// is read, and adds its warnings.
fn first_setting<T: DeserializeOwned, E: WithSettings>(
    entities: &[&E],
    name: &str,
    warnings: &mut Vec<SpawnWarning>,
) -> Option<T> {
    let mut first = None;
    for entity in entities {
        let setting = entity.setting::<T>(name, warnings);
        if first.is_none() {
            first = setting;
        }
    }
    first
}

#[cfg(test)]
mod tests {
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
}
