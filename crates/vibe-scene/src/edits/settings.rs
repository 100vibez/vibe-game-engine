//! The settings of a scene in an edit (ADR-0120, step 3): data of the whole scene that an
//! entity carries, such as the ambient light and the fog, which a running game keeps as
//! resources of its world and not as components.

use std::collections::BTreeMap;
use std::fmt;

use serde::de::DeserializeOwned;
use serde_json::Value;

use super::SceneEdit;
use crate::fields::unknown_fields;
use crate::SceneDocument;

/// The settings of a scene that the engine reads when it spawns a scene and puts into
/// resources of the world: the ambient light, the colour of the ground, the fog, the bloom,
/// the colour grading, the film grain, how evenly bounced light changes and what temporal
/// smoothing keeps. The built-in registry has
/// them as settings ([`ComponentRegistry::register_builtins`](crate::ComponentRegistry)).
pub const SCENE_SETTINGS: [&str; 8] = [
    "AmbientLight",
    "AmbientGround",
    "FogSettings",
    "SceneBloom",
    "SceneGrade",
    "SceneFilm",
    "SceneBouncedLight",
    "SceneSmoothing",
];

/// The settings of [`SCENE_SETTINGS`] that `scene` gives, by name: for each, the data of the
/// first entity that the spawner spawns of the scene (in the order of the document) that has
/// it, as the game reads it when it spawns the scene. The entities that instances put in are
/// not read: a game reads the settings of the scene's own entities.
#[must_use]
pub fn scene_settings(scene: &SceneDocument) -> BTreeMap<String, Value> {
    let spawned = scene.spawned_entities();
    let mut settings = BTreeMap::new();
    for name in SCENE_SETTINGS {
        let data = spawned
            .iter()
            .find_map(|entity| entity.components.get(name));
        if let Some(data) = data {
            settings.insert(name.to_owned(), data.as_json().clone());
        }
    }
    settings
}

impl SceneEdit {
    /// Takes the settings of [`SCENE_SETTINGS`] out of the changes of the entities, which are
    /// not components of the running game, and puts the settings of the scene that differ
    /// between `before` and `after` into [`SceneEdit::settings`], whole; `null` for a setting
    /// that `after` no longer has. An entity whose only change was a setting is left out.
    pub(super) fn take_settings(&mut self, before: &SceneDocument, after: &SceneDocument) {
        for change in &mut self.changed {
            change
                .set
                .retain(|name, _| !SCENE_SETTINGS.contains(&name.as_str()));
            change
                .remove
                .retain(|name| !SCENE_SETTINGS.contains(&name.as_str()));
        }
        self.changed.retain(|change| !change.is_empty());
        let old = scene_settings(before);
        let mut new = scene_settings(after);
        for name in SCENE_SETTINGS {
            let now = new.remove(name);
            if old.get(name) != now.as_ref() {
                self.settings
                    .insert(name.to_owned(), now.unwrap_or(Value::Null));
            }
        }
    }
}

/// Reads the data of the setting `name` of an edit as a `T`, with the rules by which a game
/// reads a setting when it spawns a scene ([`read_setting`](crate::read_setting)): a field
/// that the data leaves out takes its default only when `T` says so, and a field that `T`
/// does not have is a warning. `None`, with a warning, when `T` cannot read the data.
pub fn read_edited_setting<T: DeserializeOwned>(
    name: &str,
    data: &Value,
    warnings: &mut Vec<SettingWarning>,
) -> Option<T> {
    let warning = |problem| SettingWarning {
        setting: name.to_owned(),
        problem,
    };
    match serde_json::from_value::<T>(data.clone()) {
        Ok(setting) => {
            let fields = unknown_fields::<T>(data).into_iter();
            warnings.extend(fields.map(|field| warning(SettingProblem::UnknownField(field))));
            Some(setting)
        }
        Err(error) => {
            warnings.push(warning(SettingProblem::InvalidData(error.to_string())));
            None
        }
    }
}

/// A setting of an edit that the game could not put on its world. The other settings, and
/// the rest of the edit, are put on it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettingWarning {
    /// The name of the setting.
    pub setting: String,
    /// What could not be done.
    pub problem: SettingProblem,
}

/// Why a setting of an edit was not put on the world.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SettingProblem {
    /// The game does not know a setting of this name: the editor is of another version of
    /// the engine. The setting is left as it was.
    Unknown,
    /// The setting's type has no field of this name. The setting is read from its other
    /// fields.
    UnknownField(String),
    /// The setting's type cannot read the data. The setting is left as it was. The text says
    /// why.
    InvalidData(String),
}

impl fmt::Display for SettingWarning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = &self.setting;
        match &self.problem {
            SettingProblem::Unknown => write!(
                f,
                "the game has no setting of the scene {name}; its change is left out"
            ),
            SettingProblem::UnknownField(field) => write!(
                f,
                "the setting of the scene {name} has no field '{field}'; it is not read"
            ),
            SettingProblem::InvalidData(why) => write!(
                f,
                "the changed setting of the scene {name} cannot be read ({why}); it is left \
                 as it was"
            ),
        }
    }
}
