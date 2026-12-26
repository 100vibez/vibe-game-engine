//! What the editor knows about the component types of a game: their names, the data of a
//! new component, and the kinds of the fields that the data does not show (ADR-0028).
//!
//! A game describes its types in its [`ComponentRegistry`](crate::ComponentRegistry) and
//! writes them into the folder of its project, as [`COMPONENT_TYPES_FILE`]. The editor reads
//! that file; it does not run or load the code of the game.

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The name of the file, in the folder of a project, that describes the component types of
/// the game of the project.
pub const COMPONENT_TYPES_FILE: &str = "Components.vtypes";

/// The version of [`ComponentTypes`] that this crate writes, and the only one it reads.
pub const COMPONENT_TYPES_VERSION: u32 = 1;

/// The component types that a game describes, as it writes them for the editor.
///
/// The types are sorted by name, so that the same types give the same file.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ComponentTypes {
    /// The version of the file, [`COMPONENT_TYPES_VERSION`].
    pub version: u32,
    /// The types, by name.
    pub components: Vec<ComponentType>,
}

impl Default for ComponentTypes {
    fn default() -> Self {
        Self::new([])
    }
}

/// Why a file of component types cannot be read or written.
#[derive(Debug, thiserror::Error)]
pub enum ComponentTypesError {
    /// The file cannot be read or written.
    #[error("{0}")]
    Io(#[from] std::io::Error),
    /// The text is not a description of component types.
    #[error("{0}")]
    Text(#[from] serde_json::Error),
    /// The file has another version than [`COMPONENT_TYPES_VERSION`].
    #[error("the file has version {0}, and only version {COMPONENT_TYPES_VERSION} is read")]
    Version(u32),
}

impl ComponentTypes {
    /// The types given, sorted by name. Of two types with one name, the last is kept.
    #[must_use]
    pub fn new(components: impl IntoIterator<Item = ComponentType>) -> Self {
        let by_name: BTreeMap<String, ComponentType> = components
            .into_iter()
            .map(|component| (component.name.clone(), component))
            .collect();
        Self {
            version: COMPONENT_TYPES_VERSION,
            components: by_name.into_values().collect(),
        }
    }

    /// The type named `name`.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&ComponentType> {
        self.components
            .iter()
            .find(|component| component.name == name)
    }

    /// These types, and those of `other` whose names these do not have.
    #[must_use]
    pub fn and_missing_from(self, other: &Self) -> Self {
        let missing = other
            .components
            .iter()
            .filter(|component| self.get(&component.name).is_none())
            .cloned()
            .collect::<Vec<_>>();
        Self::new(missing.into_iter().chain(self.components))
    }

    /// The text of the file: JSON with indentation, ending with a new line.
    #[must_use]
    pub fn to_text(&self) -> String {
        let text = serde_json::to_string_pretty(self).unwrap_or_default();
        format!("{text}\n")
    }

    /// Reads the text of a file.
    ///
    /// # Errors
    ///
    /// When the text is not a description of component types, or has another version.
    pub fn from_text(text: &str) -> Result<Self, ComponentTypesError> {
        let read: Self = serde_json::from_str(text)?;
        if read.version != COMPONENT_TYPES_VERSION {
            return Err(ComponentTypesError::Version(read.version));
        }
        Ok(Self::new(read.components))
    }

    /// Reads the file at `path`.
    ///
    /// # Errors
    ///
    /// When the file cannot be read, or [`Self::from_text`] fails.
    pub fn read(path: &Path) -> Result<Self, ComponentTypesError> {
        Self::from_text(&std::fs::read_to_string(path)?)
    }

    /// Writes the file at `path`, and the folders above it that are missing.
    ///
    /// # Errors
    ///
    /// When the file cannot be written.
    pub fn write(&self, path: &Path) -> Result<(), ComponentTypesError> {
        if let Some(folder) = path
            .parent()
            .filter(|folder| !folder.as_os_str().is_empty())
        {
            std::fs::create_dir_all(folder)?;
        }
        std::fs::write(path, self.to_text())?;
        Ok(())
    }
}

/// One component type: its name, the data of a new component, and the kinds of its fields.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ComponentType {
    /// The name of the component in a scene.
    pub name: String,
    /// The data of a new component, which a game reads without a problem.
    pub default: Value,
    /// The kinds of the fields that the editor cannot tell from their values, by their path:
    /// the name of a field, or the names of the fields from the outside in, joined by `.`,
    /// such as `look.color`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub fields: BTreeMap<String, FieldKind>,
    /// The units of the fields that have one, by their path, as the editor shows them next to
    /// the field: `lux` for the illuminance of a sun.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub units: BTreeMap<String, String>,
    /// How the editor shows an entity whose kind comes from this component: an icon and a
    /// colour, by name (ADR-0094). Without one, the editor shows its default kind of a game.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kind: Option<ComponentKind>,
}

/// The kind of the entities that have a component of a game, as the editor shows it: on the
/// entity's row in the Hierarchy and on its marker in the viewport (ADR-0094).
///
/// Both are names, so that the file stays readable and the editor keeps its colours readable:
/// a name that the editor does not know gives its default.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ComponentKind {
    /// The official name of an icon of the editor's icon font, such as `door-open` or `coin`.
    pub icon: String,
    /// The name of a colour of a kind of the editor, such as `gameplay`, `light` or `sky`.
    pub color: String,
}

impl ComponentType {
    /// A type whose new component has the data `default`.
    #[must_use]
    pub fn new(name: impl Into<String>, default: Value) -> Self {
        Self {
            name: name.into(),
            default,
            fields: BTreeMap::new(),
            units: BTreeMap::new(),
            kind: None,
        }
    }

    /// A type whose new component is `T::default()`, as a scene stores it.
    #[must_use]
    pub fn of<T: Default + Serialize>(name: impl Into<String>) -> Self {
        Self::new(name, serde_json::to_value(T::default()).unwrap_or_default())
    }

    /// Says that the field at `path` holds a value of `kind`.
    #[must_use]
    pub fn field(mut self, path: &str, kind: FieldKind) -> Self {
        self.fields.insert(path.to_owned(), kind);
        self
    }

    /// Says that the field at `path` is measured in `unit`.
    #[must_use]
    pub fn unit(mut self, path: &str, unit: &str) -> Self {
        self.units.insert(path.to_owned(), unit.to_owned());
        self
    }

    /// Says that the editor shows an entity whose kind comes from this component with the
    /// icon named `icon` on the colour of a kind named `color` (ADR-0094).
    #[must_use]
    pub fn shown_as(mut self, icon: &str, color: &str) -> Self {
        self.kind = Some(ComponentKind {
            icon: icon.to_owned(),
            color: color.to_owned(),
        });
        self
    }

    /// The unit of the field at `path`, when the type says it.
    #[must_use]
    pub fn unit_of(&self, path: &str) -> Option<&str> {
        self.units.get(path).map(String::as_str)
    }

    /// The kind of the field at `path`, when the type says it.
    #[must_use]
    pub fn kind_of(&self, path: &str) -> Option<&FieldKind> {
        self.fields.get(path)
    }
}

/// What a field of a component holds, as far as the editor has to know it.
///
/// A field whose kind is not given is shown by its value: `true` or `false` is a flag, a
/// number is a number, a text is a text, and a list of numbers is a list of numbers.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum FieldKind {
    /// A number with a fraction.
    Number,
    /// A whole number.
    WholeNumber,
    /// `true` or `false`.
    Flag,
    /// A text.
    Text,
    /// One of a list of texts, such as the name of a variant of an enum without data.
    Choice {
        /// The texts that can be chosen.
        choices: Vec<String>,
    },
    /// A list of numbers of a fixed length, such as a position: `[x, y, z]`.
    Vector,
    /// A colour: three or four numbers from 0 to 1, red, green, blue and alpha.
    Colour,
    /// The name of an asset: its path against the folder of the project, or its identity, which
    /// the editor writes. A game finds the file with `AssetRoot::path_of`.
    Asset {
        /// The endings of the files that can be chosen, such as `glb`. Empty for any file.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        extensions: Vec<String>,
    },
    /// A list of numbers of any length.
    Numbers,
    /// Another entity of the scene, as an [`EntityRef`](crate::EntityRef) or an
    /// `Option<EntityRef>`: its id, or `null` for none.
    Entity,
}

impl FieldKind {
    /// A choice of the texts that `values` are written as, such as the variants of an enum.
    /// A value that is not written as a text is left out.
    #[must_use]
    pub fn choice_of<T: Serialize>(values: &[T]) -> Self {
        let choices = values
            .iter()
            .filter_map(|value| match serde_json::to_value(value) {
                Ok(Value::String(text)) => Some(text),
                _ => None,
            })
            .collect();
        Self::Choice { choices }
    }

    /// The name of an asset, by path or identity, of a file with one of `extensions`.
    #[must_use]
    pub fn asset(extensions: &[&str]) -> Self {
        Self::Asset {
            extensions: extensions
                .iter()
                .map(|ending| (*ending).to_owned())
                .collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[derive(Default, Serialize)]
    struct Door {
        open: bool,
        speed: f32,
    }

    #[derive(Serialize)]
    enum State {
        Open,
        Closed,
        #[allow(dead_code)]
        Stuck(u32),
    }

    #[test]
    fn a_type_written_is_read_back() {
        let types = ComponentTypes::new([ComponentType::of::<Door>("Door")
            .field("target", FieldKind::Entity)
            .field("state", FieldKind::choice_of(&[State::Open, State::Closed]))
            .field("model", FieldKind::asset(&["glb"]))]);
        let read = ComponentTypes::from_text(&types.to_text()).expect("read");
        assert_eq!(read, types);
        let door = read.get("Door").expect("Door");
        assert_eq!(door.default, json!({ "open": false, "speed": 0.0 }));
        let choices = vec!["Open".to_owned(), "Closed".to_owned()];
        assert_eq!(door.kind_of("state"), Some(&FieldKind::Choice { choices }));
    }

    #[test]
    fn req_editor_220_a_type_names_the_kind_of_its_entities() {
        let door = ComponentType::of::<Door>("Door").shown_as("door-open", "gameplay");
        let plain = ComponentType::of::<Door>("Plain");
        let types = ComponentTypes::new([door, plain]);
        let text = types.to_text();
        assert!(text.contains(r#""icon": "door-open""#), "{text}");
        assert_eq!(
            text.matches(r#""kind""#).count(),
            1,
            "left out when not set"
        );
        let read = ComponentTypes::from_text(&text).expect("read");
        assert_eq!(read, types);
        let kind = read.get("Door").and_then(|door| door.kind.as_ref());
        assert_eq!(kind.map(|kind| kind.color.as_str()), Some("gameplay"));
        assert_eq!(read.version, 1);
    }

    #[test]
    fn the_types_are_sorted_and_the_last_of_a_name_is_kept() {
        let types = ComponentTypes::new([
            ComponentType::new("B", json!(1)),
            ComponentType::new("A", json!(2)),
            ComponentType::new("B", json!(3)),
        ]);
        let names: Vec<&str> = types.components.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, ["A", "B"]);
        assert_eq!(types.get("B").map(|b| &b.default), Some(&json!(3)));
    }

    #[test]
    fn another_version_is_not_read() {
        let text = r#"{ "version": 2, "components": [] }"#;
        let error = ComponentTypes::from_text(text).expect_err("version 2");
        assert!(matches!(error, ComponentTypesError::Version(2)), "{error}");
    }

    #[test]
    fn types_of_another_list_are_added_when_their_name_is_new() {
        let own = ComponentTypes::new([ComponentType::new("A", json!(1))]);
        let other = ComponentTypes::new([
            ComponentType::new("A", json!(2)),
            ComponentType::new("B", json!(3)),
        ]);
        let both = own.and_missing_from(&other);
        assert_eq!(both.get("A").map(|a| &a.default), Some(&json!(1)));
        assert_eq!(both.get("B").map(|b| &b.default), Some(&json!(3)));
    }
}
