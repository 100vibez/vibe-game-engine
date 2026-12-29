//! Finds the fields in the data of a component that the component type does not have.

use std::fmt;

use serde::de::{self, Deserialize, DeserializeOwned, Deserializer, Visitor};
use serde_json::Value;
use uuid::Uuid;

use crate::parts::EntityParts;
use crate::EntityData;

/// Something in the data of a scene entity that the spawner could not use.
///
/// The entity is spawned with everything else it has.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SpawnWarning {
    /// The id of the entity.
    pub entity_id: Uuid,
    /// The name of the entity.
    pub entity: String,
    /// The name of the component, as in the scene.
    pub component: String,
    /// What is wrong with it.
    pub problem: SpawnProblem,
}

/// What the spawner found wrong with a component of a scene entity.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum SpawnProblem {
    /// The component type has no field of this name. The component is spawned from the
    /// fields it has. It usually is a typing error, or a name from an older shape of the
    /// format.
    UnknownField(String),
    /// No component type is registered under the name. The component is left out.
    UnknownComponent,
    /// The component type cannot read the data. The component is left out. The text says
    /// why.
    InvalidData(String),
    /// A change of an instance names an entity that the source does not have
    /// (REQ-SCENE-020). The change is not applied. The warning has the id and the name of
    /// the instance, and no component; this is the way to the entity, as the change names
    /// it from this instance on.
    ChangeOfMissingEntity(Vec<Uuid>),
    /// A change of an instance sets fields of a component, or removes a component, that the
    /// entity does not have in the source. That part of the change is not applied. The
    /// warning has the id and the name of the entity.
    ChangeOfMissingComponent {
        /// The name of the instance that makes the change.
        instance: String,
    },
}

impl fmt::Display for SpawnWarning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self {
            entity, component, ..
        } = self;
        match &self.problem {
            SpawnProblem::UnknownField(field) => write!(
                f,
                "entity '{entity}': the component {component} has no field '{field}'; it is \
                 not read"
            ),
            SpawnProblem::UnknownComponent => write!(
                f,
                "entity '{entity}': no component type is registered as {component}; it is \
                 left out"
            ),
            SpawnProblem::InvalidData(reason) => write!(
                f,
                "entity '{entity}': the data of the component {component} cannot be read \
                 ({reason}); it is left out"
            ),
            SpawnProblem::ChangeOfMissingEntity(way) => {
                let way: Vec<String> = way.iter().map(Uuid::to_string).collect();
                write!(
                    f,
                    "instance '{entity}': a change names the entity {}, which the source \
                     does not have; it is not applied",
                    way.join(" / ")
                )
            }
            SpawnProblem::ChangeOfMissingComponent { instance } => write!(
                f,
                "entity '{entity}' of the instance '{instance}': a change names the component \
                 {component}, which the source does not give it; it is not applied"
            ),
        }
    }
}

/// Reads the setting `name` of a scene entity as a `T`, with the rules by which the spawner
/// reads a component that it knows.
///
/// A setting is data of the whole scene that an entity carries, such as the ambient light;
/// the spawner leaves it out ([`crate::ComponentRegistry::register_setting`]) and the loader
/// of a game reads it with this function. `None` when the entity has no entry `name`, or
/// when `T` cannot read the data; the latter adds a [`SpawnProblem::InvalidData`] warning.
/// Each field of the data that `T` does not have adds a [`SpawnProblem::UnknownField`]
/// warning, and the setting is read from its other fields. A field that is left out takes
/// its default only when `T` says so, with `#[serde(default)]`.
pub fn read_setting<T: DeserializeOwned>(
    entity: &EntityData,
    name: &str,
    warnings: &mut Vec<SpawnWarning>,
) -> Option<T> {
    let data = entity.components.get(name)?.as_json();
    setting_of(entity, name, data, warnings)
}

/// Reads the data of the setting `name` of an entity as a `T`, by the rules of
/// [`read_setting`]. It is the one place that reads a setting, for a text scene and for a
/// runtime scene.
pub(crate) fn setting_of<T: DeserializeOwned>(
    entity: &impl EntityParts,
    name: &str,
    data: &Value,
    warnings: &mut Vec<SpawnWarning>,
) -> Option<T> {
    let warning = |problem| SpawnWarning {
        entity_id: entity.id(),
        entity: entity.name().to_owned(),
        component: name.to_string(),
        problem,
    };
    match serde_json::from_value::<T>(data.clone()) {
        Ok(setting) => {
            let fields = unknown_fields::<T>(data).into_iter();
            warnings.extend(fields.map(|field| warning(SpawnProblem::UnknownField(field))));
            Some(setting)
        }
        Err(error) => {
            warnings.push(warning(SpawnProblem::InvalidData(error.to_string())));
            None
        }
    }
}

/// The names in `data` that are not fields of `T`, in the order of the data.
///
/// Empty when `data` is not an object, or when `T` is not a struct with named fields.
pub(crate) fn unknown_fields<T: for<'de> Deserialize<'de>>(
    data: &serde_json::Value,
) -> Vec<String> {
    let (Some(given), Some(known)) = (data.as_object(), field_names::<T>()) else {
        return Vec::new();
    };
    given
        .keys()
        .filter(|name| !known.contains(&name.as_str()))
        .cloned()
        .collect()
}

/// The field names that `T` reads, when it is a struct with named fields.
///
/// A derived `Deserialize` passes them to `deserialize_struct`. [`FieldProbe`] takes them
/// from there and then stops, so no value of `T` is built.
pub(crate) fn field_names<T: for<'de> Deserialize<'de>>() -> Option<&'static [&'static str]> {
    let mut names = None;
    // The probe always answers with an error; the names are what it is asked for.
    let _stopped = T::deserialize(FieldProbe(&mut names));
    names
}

/// A deserializer that reads nothing and remembers the field names it is asked for.
struct FieldProbe<'a>(&'a mut Option<&'static [&'static str]>);

impl<'de> Deserializer<'de> for FieldProbe<'_> {
    type Error = de::value::Error;

    fn deserialize_any<V: Visitor<'de>>(self, _visitor: V) -> Result<V::Value, Self::Error> {
        Err(de::Error::custom("the probe reads no data"))
    }

    fn deserialize_struct<V: Visitor<'de>>(
        self,
        _name: &'static str,
        fields: &'static [&'static str],
        _visitor: V,
    ) -> Result<V::Value, Self::Error> {
        *self.0 = Some(fields);
        Err(de::Error::custom("the probe reads no data"))
    }

    serde::forward_to_deserialize_any! {
        bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string bytes byte_buf
        option unit unit_struct newtype_struct seq tuple tuple_struct map enum identifier
        ignored_any
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use vibe_renderer::{Material, Mesh, MeshSource};

    use super::*;

    #[test]
    fn req_scene_014_the_fields_of_a_struct_are_known() {
        let names = field_names::<Mesh>().expect("Mesh is a struct");
        assert_eq!(names, ["source", "shadow"]);
        assert!(field_names::<Material>()
            .expect("Material is a struct")
            .contains(&"base_color"));
    }

    #[test]
    fn req_scene_014_a_field_that_is_not_read_is_unknown() {
        let material = json!({ "base_color": [1, 0, 0, 1], "color": [1] });
        assert_eq!(unknown_fields::<Material>(&material), ["color"]);
    }

    #[test]
    fn req_scene_014_a_type_without_named_fields_is_not_checked() {
        assert_eq!(field_names::<MeshSource>(), None);
        let data = json!({ "Asset": "a.glb" });
        assert!(unknown_fields::<MeshSource>(&data).is_empty());
    }
}
