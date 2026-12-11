//! The changes that an instance makes to the entities of its source (REQ-SCENE-020).

use std::collections::BTreeMap;

use glam::{Quat, Vec3};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

use crate::{ComponentData, Components, EntityData, SpawnProblem, SpawnWarning};

/// One change of an instance to one entity of its source.
///
/// A value that the change does not name follows the source. The parts are applied in the
/// order of the fields: name, transform and `enabled`, then `set`, `add` and `remove`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct OverrideData {
    /// The entity that is changed, by the ids on the way to it, each as written in its own
    /// file: for an entity of the source, its id alone; for an entity of an instance inside
    /// the source, the id of that inner instance and then the id of the entity.
    pub entity: Vec<Uuid>,

    /// A new name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,

    /// A new position. The rotation and the scale stay.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<Vec3>,

    /// A new rotation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rotation: Option<Quat>,

    /// A new scale.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scale: Option<Vec3>,

    /// Whether the entity is enabled.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enabled: Option<bool>,

    /// Fields of components that the entity has in the source, by component name. The
    /// fields that are named take these values, and the others keep those of the source.
    /// Data that is not a map, on either side, replaces the component whole.
    #[serde(default, skip_serializing_if = "Components::is_empty")]
    pub set: Components,

    /// Components that the entity gets, by name. One that the entity has is replaced.
    #[serde(default, skip_serializing_if = "Components::is_empty")]
    pub add: Components,

    /// Names of components that the entity has in the source and does not get.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub remove: Vec<String>,
}

impl OverrideData {
    /// A change of the entity with these ids on the way to it, that changes nothing yet.
    #[must_use]
    pub fn of(entity: &[Uuid]) -> Self {
        Self {
            entity: entity.to_vec(),
            ..Self::default()
        }
    }

    /// Applies the change to an entity of the source of the instance with this name. A
    /// component that is named and that the entity does not have adds one warning, with
    /// `id`: the id that the entity has when it is spawned.
    pub(crate) fn apply(
        &self,
        entity: &mut EntityData,
        (instance, id): (&str, Uuid),
        warnings: &mut Vec<SpawnWarning>,
    ) {
        if let Some(name) = &self.name {
            entity.name.clone_from(name);
        }
        let transform = &mut entity.transform;
        transform.position = self.position.unwrap_or(transform.position);
        transform.rotation = self.rotation.unwrap_or(transform.rotation);
        transform.scale = self.scale.unwrap_or(transform.scale);
        entity.enabled = self.enabled.unwrap_or(entity.enabled);

        let mut missing: Vec<&String> = Vec::new();
        for (name, fields) in &self.set {
            match entity.components.get_mut(name) {
                Some(data) => set_fields(data, fields),
                None => missing.push(name),
            }
        }
        let added = self
            .add
            .iter()
            .map(|(name, data)| (name.clone(), data.clone()));
        entity.components.extend(added);
        let not_there = |name: &&String| entity.components.remove(*name).is_none();
        missing.extend(self.remove.iter().filter(not_there));

        warnings.extend(missing.into_iter().map(|component| SpawnWarning {
            entity_id: id,
            entity: entity.name.clone(),
            component: component.clone(),
            problem: SpawnProblem::ChangeOfMissingComponent {
                instance: instance.to_owned(),
            },
        }));
    }
}

/// Sets the fields of `fields` in the data of a component, at the first level.
fn set_fields(data: &mut ComponentData, fields: &ComponentData) {
    match (&mut data.0, &fields.0) {
        (Value::Object(data), Value::Object(fields)) => {
            let fields: BTreeMap<&String, &Value> = fields.iter().collect();
            for (field, value) in fields {
                data.insert(field.clone(), value.clone());
            }
        }
        (data, fields) => *data = fields.clone(),
    }
}
