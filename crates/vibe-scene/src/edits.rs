//! Changes of the entities of a scene that a game plays, value by value (ADR-0115, ADR-0120).
//!
//! The editor compares the scene before and after each change, entity by entity by id, and
//! sends a [`SceneEdit`] to a game that plays the scene in its Viewport. The game puts exactly
//! the changed values on its entities with [`SceneSpawner::apply_edit`](crate::SceneSpawner):
//! every other value stays as the game has it, so that a body that physics moved keeps its
//! place when its colour changes.

mod apply;
mod between;
mod merge_patch;
mod settings;
mod structure;

use std::collections::BTreeMap;
use std::fmt;

use glam::{Quat, Vec3};
use serde::{Deserialize, Deserializer, Serialize};
use uuid::Uuid;

pub use merge_patch::{apply_merge_patch, merge_patch};
pub use settings::{
    read_edited_setting, scene_settings, SettingProblem, SettingWarning, SCENE_SETTINGS,
};

use crate::{EntityData, SpawnProblem};

/// The changes of the entities of one scene, made by one change in the editor: an undo step,
/// an undo or a redo, or one frame of a drag.
///
/// The game puts them on its world in the order of the fields: it removes the entities of
/// `removed`, adds those of `added`, and changes those of `changed`
/// ([`SceneSpawner::apply_edit`](crate::SceneSpawner::apply_edit)); then it puts the
/// `settings` of the scene into its resources. Written as JSON, as the editor's channel
/// carries it:
///
/// ```json
/// {"scene":"…","removed":["…"],"added":[{"id":"…","name":"Crate"}],"changed":[{"id":"…","position":[1.0,0.0,2.0]}],"settings":{"FogSettings":{"enabled":true,"density":0.05}}}
/// ```
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SceneEdit {
    /// The id of the scene document.
    pub scene: Uuid,
    /// The ids of the entities that the running game no longer has: deleted, disabled, or
    /// under an entity that is; an entity of an instance among them. The game removes each
    /// with every entity under it that is not an entity of a scene (REQ-SCENE-048).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub removed: Vec<Uuid>,
    /// The entities that the running game gets: new, enabled, or under an entity that is
    /// enabled; each with its parent, a parent before the entities under it. An instance
    /// comes with the entities that it puts in, by their derived ids
    /// ([`derived_id`](crate::derived_id)), and without the field `instance`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub added: Vec<EntityData>,
    /// The entities that changed, each with the parts that changed, in the order of the
    /// document.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub changed: Vec<EntityEdit>,
    /// The settings of the scene that changed ([`SCENE_SETTINGS`]), by name: each with its
    /// data after the change, whole, as the scene gives it ([`scene_settings`]); `null` when
    /// the scene no longer has the setting. A setting that did not change is not named.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub settings: BTreeMap<String, serde_json::Value>,
}

impl SceneEdit {
    /// Whether the edit changes nothing.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.removed.is_empty()
            && self.added.is_empty()
            && self.changed.is_empty()
            && self.settings.is_empty()
    }

    /// Whether the edit adds or removes entities.
    #[must_use]
    pub fn adds_or_removes(&self) -> bool {
        !self.removed.is_empty() || !self.added.is_empty()
    }
}

/// The parts of one entity that changed. A part that is `None`, or a component that
/// [`EntityEdit::set`] and [`EntityEdit::remove`] do not name, did not change.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct EntityEdit {
    /// The id of the entity in the scene; for an entity of an instance, its derived id
    /// ([`derived_id`](crate::derived_id)).
    pub id: Uuid,
    /// A new name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// A new parent: `Some(None)` puts the entity under no parent. Written as `null` then.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "present"
    )]
    pub parent: Option<Option<Uuid>>,
    /// New tags, all of them, in their order.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tags: Option<Vec<String>>,
    /// A new position, relative to the parent. The rotation and the scale stay.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<Vec3>,
    /// A new rotation, relative to the parent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rotation: Option<Quat>,
    /// A new scale, relative to the parent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scale: Option<Vec3>,
    /// The components that the entity got or whose fields changed, by name: for each, a JSON
    /// merge patch (RFC 7386) from its data before to its data after. A component that the
    /// entity did not have comes whole.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub set: BTreeMap<String, serde_json::Value>,
    /// The names of the components that the entity no longer has.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub remove: Vec<String>,
}

/// Reads a field that is there, also as `null`, as `Some`: so that `"parent": null` is a
/// change to no parent, and a field that is left out no change.
fn present<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    T::deserialize(deserializer).map(Some)
}

impl EntityEdit {
    /// An edit of the entity `id` that changes nothing yet.
    #[must_use]
    pub fn new(id: Uuid) -> Self {
        Self {
            id,
            ..Self::default()
        }
    }

    /// Whether the edit changes nothing.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.name.is_none()
            && self.parent.is_none()
            && self.tags.is_none()
            && !self.moves()
            && self.set.is_empty()
            && self.remove.is_empty()
    }

    /// Whether the edit changes the position, the rotation or the scale.
    #[must_use]
    pub fn moves(&self) -> bool {
        self.position.is_some() || self.rotation.is_some() || self.scale.is_some()
    }

    /// Whether the edit changes the position, the rotation or the scale, and nothing else.
    #[must_use]
    pub fn moves_only(&self) -> bool {
        self.moves()
            && Self {
                position: None,
                rotation: None,
                scale: None,
                ..self.clone()
            }
            .is_empty()
    }
}

/// Something of an edit that the game could not put on its world. The rest of the edit is
/// put on it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditWarning {
    /// The id of the entity that the edit changes.
    pub entity: Uuid,
    /// What could not be done.
    pub problem: EditProblem,
}

/// Why a part of an edit was not put on the world.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditProblem {
    /// No entity of the world has the id: the game removed it, or never spawned it. The edit
    /// of the entity is left out.
    NotInWorld,
    /// The new parent is not an entity of the world, or cannot be the parent (it is under
    /// the entity). The entity keeps its parent. The text says why.
    Parent(String),
    /// A component of the edit could not be set or removed.
    Component {
        /// The name of the component.
        name: String,
        /// What went wrong, as the spawner says it.
        problem: SpawnProblem,
    },
    /// The name is a setting of the scene, not a component, that the edit names as a
    /// component of an entity: a setting that the engine does not read
    /// ([`SCENE_SETTINGS`]), such as one that a game registered, whose change reaches the
    /// game at the next Play. The settings that the engine reads travel in
    /// [`SceneEdit::settings`].
    Setting(String),
    /// The component type was registered with a spawner of its own, so its data cannot be
    /// read back from the world, merged with the change, or removed by name.
    NotWritable(String),
    /// An added entity has an id that an entity of the world has: it is not added again.
    InWorld,
    /// The parent of an added entity is not in the world, nor added with it: the entity is
    /// not added, nor any entity under it.
    ParentNotInWorld(Uuid),
    /// The spawn of the scene of the edit is not in the world (the game removed the scene):
    /// the entity is not added.
    SceneNotInWorld,
}

impl fmt::Display for EditWarning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let entity = self.entity;
        match &self.problem {
            EditProblem::NotInWorld => write!(
                f,
                "the entity {entity} is not in the running game (the game removed it, or did \
                 not spawn it); its change is left out"
            ),
            EditProblem::Parent(why) => {
                write!(f, "entity {entity}: the parent is not changed: {why}")
            }
            EditProblem::Component { name, problem } => component_problem(f, entity, name, problem),
            EditProblem::Setting(name) => write!(
                f,
                "entity {entity}: {name} is a setting of the scene; a change of it reaches the \
                 game at the next Play"
            ),
            EditProblem::NotWritable(name) => write!(
                f,
                "entity {entity}: the component {name} has a spawner of its own and cannot be \
                 changed in the running game; it is left as it was"
            ),
            EditProblem::InWorld => write!(
                f,
                "the entity {entity} is in the running game already; it is not added again"
            ),
            EditProblem::ParentNotInWorld(parent) => write!(
                f,
                "the entity {entity} is not added: its parent {parent} is not in the running \
                 game"
            ),
            EditProblem::SceneNotInWorld => write!(
                f,
                "the entity {entity} is not added: the scene of Play is not in the running \
                 game (the game removed it)"
            ),
        }
    }
}

/// Writes the warning of a component of an edit that could not be set.
fn component_problem(
    f: &mut fmt::Formatter<'_>,
    entity: Uuid,
    name: &str,
    problem: &SpawnProblem,
) -> fmt::Result {
    match problem {
        SpawnProblem::UnknownComponent => write!(
            f,
            "entity {entity}: the game has no component type {name}; its change is left out"
        ),
        SpawnProblem::UnknownField(field) => write!(
            f,
            "entity {entity}: the component {name} has no field '{field}'; it is not read"
        ),
        SpawnProblem::InvalidData(why) => write!(
            f,
            "entity {entity}: the changed data of {name} cannot be read ({why}); the \
             component is left as it was"
        ),
        other => write!(f, "entity {entity}: {name}: {other:?}"),
    }
}

#[cfg(test)]
mod settings_tests;
#[cfg(test)]
mod structure_tests;
#[cfg(test)]
mod tests;
