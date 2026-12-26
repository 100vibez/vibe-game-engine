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
mod tests;
