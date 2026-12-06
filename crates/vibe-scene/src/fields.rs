//! Finds the fields in the data of a component that the component type does not have.

use std::fmt;

use serde::de::{self, Deserialize, Deserializer, Visitor};
use uuid::Uuid;

/// Something in the data of a scene entity that the spawner could not use.
///
/// The entity is spawned with everything else it has.
#[derive(Clone, Debug, PartialEq, Eq)]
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
#[derive(Clone, Debug, PartialEq, Eq)]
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
fn field_names<T: for<'de> Deserialize<'de>>() -> Option<&'static [&'static str]> {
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
        assert_eq!(names, ["source"]);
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
