//! The stamp of runtime scenes: what a program has to agree with to read them
//! (REQ-SCENE-029).
//!
//! The bytes of a component are written by position, without the names of the fields.
//! When a type gets a field, loses one or changes their order, old bytes are read as wrong
//! values without an error. So the build step writes down what the scenes were built with,
//! and a program checks that against its own types before it reads a scene.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::runtime::encoding;
use crate::{ComponentRegistry, RuntimeScene, SceneError, RUNTIME_SCENE_VERSION};

/// What a set of runtime scenes was built with.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SceneStamp {
    /// The version of the form of a runtime scene ([`RUNTIME_SCENE_VERSION`]).
    pub form_version: u32,
    /// The name of the encoding of the bytes.
    pub encoding: String,
    /// The version of the encoding.
    pub encoding_version: u32,
    /// The component types that the scenes use, in the order of their names. A type that
    /// the registry has and no scene uses is not here.
    pub types: Vec<TypeStamp>,
}

/// One component type in a [`SceneStamp`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TypeStamp {
    /// The registered name.
    pub name: String,
    /// The names of the fields of the type, in their order. `None` for a name whose type
    /// does not give them: a setting of the scene, a type that is registered with a
    /// function of its own, and a type that is not a struct with named fields.
    pub fields: Option<Vec<String>>,
}

fn refused(differs: String) -> SceneError {
    SceneError::Stamp(differs)
}

impl SceneStamp {
    /// The stamp of runtime scenes that were built with `registry`.
    #[must_use]
    pub fn of<'a>(
        registry: &ComponentRegistry,
        scenes: impl IntoIterator<Item = &'a RuntimeScene>,
    ) -> Self {
        let entities = scenes.into_iter().flat_map(|scene| &scene.entities);
        let names = entities.flat_map(|entity| entity.components.iter());
        let names: BTreeSet<&str> = names.map(|(name, _)| name.as_str()).collect();
        let unknown = |name: &str| TypeStamp {
            name: name.to_owned(),
            fields: None,
        };
        let types = names.into_iter().map(|name| {
            let known = registry.type_stamp(name);
            known.unwrap_or_else(|| unknown(name))
        });
        let (encoding, encoding_version) = encoding();
        Self {
            form_version: RUNTIME_SCENE_VERSION,
            encoding: encoding.to_owned(),
            encoding_version,
            types: types.collect(),
        }
    }

    /// Checks that a program with this registry reads the scenes that have the stamp: the
    /// program builds the same stamp for the types that the scenes use.
    ///
    /// # Errors
    ///
    /// [`SceneError::Stamp`] with the first thing that differs: the version of the form,
    /// the encoding, a type that the registry does not have, or a field of a type.
    pub fn check(&self, registry: &ComponentRegistry) -> Result<(), SceneError> {
        if self.form_version != RUNTIME_SCENE_VERSION {
            return Err(refused(format!(
                "the version of the runtime form is {} in the scenes and \
                 {RUNTIME_SCENE_VERSION} in this program",
                self.form_version
            )));
        }
        let (name, version) = encoding();
        if (self.encoding.as_str(), self.encoding_version) != (name, version) {
            return Err(refused(format!(
                "the encoding is '{}' {} in the scenes and '{name}' {version} in this program",
                self.encoding, self.encoding_version
            )));
        }
        for built in &self.types {
            let name = &built.name;
            let Some(now) = registry.type_stamp(name) else {
                return Err(refused(format!(
                    "the scenes use the component '{name}', and this program has no type of \
                     that name"
                )));
            };
            if let Some(differs) = first_difference(built.fields.as_deref(), now.fields.as_deref())
            {
                return Err(refused(format!("the component '{name}' {differs}")));
            }
        }
        Ok(())
    }

    /// Writes the stamp as JSON. The same stamp gives the same text.
    ///
    /// # Errors
    ///
    /// [`SceneError::Json`] when the stamp cannot be written.
    pub fn to_json(&self) -> Result<String, SceneError> {
        Ok(serde_json::to_string(self)?)
    }

    /// Reads a stamp from the text of [`Self::to_json`].
    ///
    /// # Errors
    ///
    /// [`SceneError::Stamp`] for a text that is not a stamp.
    pub fn from_json(text: &str) -> Result<Self, SceneError> {
        serde_json::from_str(text)
            .map_err(|error| refused(format!("the stamp is not read ({error})")))
    }
}

/// The first thing that differs between the fields of a type in the scenes and in the
/// program, as the rest of a sentence about the component.
fn first_difference(built: Option<&[String]>, now: Option<&[String]>) -> Option<String> {
    let (built, now) = match (built, now) {
        (None, None) => return None,
        (Some(_), None) => {
            return Some("has named fields in the scenes and none in this program".to_owned())
        }
        (None, Some(_)) => {
            return Some("has named fields in this program and none in the scenes".to_owned())
        }
        (Some(built), Some(now)) => (built, now),
    };
    let place =
        (0..built.len().max(now.len())).find(|place| built.get(*place) != now.get(*place))?;
    Some(match (built.get(place), now.get(place)) {
        (Some(built), Some(now)) => format!(
            "has '{built}' as field {} in the scenes and '{now}' in this program",
            place + 1
        ),
        (Some(built), None) => {
            format!("has the field '{built}' in the scenes and not in this program")
        }
        (None, now) => {
            let now = now.map_or("", String::as_str);
            format!("has the field '{now}' in this program and not in the scenes")
        }
    })
}
