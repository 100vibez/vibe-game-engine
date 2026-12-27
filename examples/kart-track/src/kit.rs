//! A kit: the model files of one thing, with the list of its parts.
//!
//! The list (`parts.json`) names for each part its parent, its pivot in metres and the axis
//! that it turns about. The file of a part is `<name>.glb` beside the list, with the part's
//! pivot at its own origin. A kit has its nose along +Z; the engine has it along -Z.
//!
//! The engine has no reader for such a list and needs none: the list becomes a scene
//! document, with an entity for each part under its parent, and the engine places a scene
//! any number of times.

use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};

use serde_json::Value;
use uuid::Uuid;
use vibe_engine::prelude::*;
use vibe_engine::scene::{ComponentData, EntityData, SceneDocument};

/// The variable of the environment that names the folder of the unpacked kits.
pub const FOLDER: &str = "KART_KITS";
/// The name that a part gives as its parent when it has none.
const ROOT: &str = "root";
/// The ids of a kit's entities are made from their names under this id, so the same list
/// gives the same document each time.
const IDS: Uuid = Uuid::from_u128(0x6b61_7274_2d6b_6974_2d70_6172_7473_0001);

/// One part of a kit.
#[derive(Debug, Clone, PartialEq)]
pub struct Part {
    /// Its name, which is the name of its file without `.glb`.
    pub name: String,
    /// The part that it moves with. `None` for a part of the kit itself.
    pub parent: Option<String>,
    /// Where its origin is, in metres, from the root of the kit.
    pub pivot: Vec3,
    /// The axis that it turns about. Zero for a part that does not turn.
    pub axis: Vec3,
}

/// What is wrong with a list of parts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KitError {
    /// The text is not a list of parts.
    NotAList(String),
    /// A part lacks a field, or the field is not what it has to be.
    Field {
        /// The part.
        part: String,
        /// The field.
        field: &'static str,
    },
    /// A part names a parent that is not in the list.
    MissingParent {
        /// The part.
        part: String,
        /// The parent that it names.
        parent: String,
    },
}

impl std::fmt::Display for KitError {
    fn fmt(&self, text: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotAList(why) => write!(text, "not a list of parts: {why}"),
            Self::Field { part, field } => {
                write!(text, "the part `{part}` has no usable `{field}`")
            }
            Self::MissingParent { part, parent } => {
                write!(
                    text,
                    "the part `{part}` names the parent `{parent}`, which is not in the list"
                )
            }
        }
    }
}

/// The parts of a kit.
#[derive(Debug, Clone, PartialEq)]
pub struct Kit {
    /// The parts, in the order of their names.
    pub parts: Vec<Part>,
}

/// A kit as a scene of the engine.
#[derive(Debug, Clone)]
pub struct KitScene {
    /// The scene: one entity for the kit, and one for each part.
    pub scene: SceneDocument,
    /// The id of the entity of the kit. It has no mesh; every part is under it.
    pub root: Uuid,
    /// The id of the entity of each part, by its name.
    pub parts: BTreeMap<String, Uuid>,
}

impl Kit {
    /// Reads the text of a `parts.json`.
    ///
    /// # Errors
    ///
    /// When the text is not a list of parts, when a part lacks its parent, its pivot or its
    /// axis, and when a part names a parent that is not in the list.
    pub fn read(text: &str) -> Result<Self, KitError> {
        let list: Value =
            serde_json::from_str(text).map_err(|error| KitError::NotAList(error.to_string()))?;
        let list = list
            .as_object()
            .ok_or_else(|| KitError::NotAList("it is not an object".to_owned()))?;
        let mut parts = Vec::new();
        for (name, part) in list {
            let field = |field| KitError::Field {
                part: name.clone(),
                field,
            };
            let parent = part["parent"].as_str().ok_or_else(|| field("parent"))?;
            parts.push(Part {
                name: name.clone(),
                parent: (parent != ROOT).then(|| parent.to_owned()),
                pivot: three(&part["pivot"]).ok_or_else(|| field("pivot"))?,
                axis: three(&part["axis"]).ok_or_else(|| field("axis"))?,
            });
        }
        parts.sort_by(|a: &Part, b: &Part| a.name.cmp(&b.name));
        for part in &parts {
            let Some(parent) = &part.parent else { continue };
            if !parts.iter().any(|other| &other.name == parent) {
                return Err(KitError::MissingParent {
                    part: part.name.clone(),
                    parent: parent.clone(),
                });
            }
        }
        Ok(Self { parts })
    }

    /// The scene of the kit. `folder` is where its files are, from the folder of the assets:
    /// the mesh of the part `shell` is `<folder>/shell.glb`.
    #[must_use]
    pub fn scene(&self, folder: &str) -> KitScene {
        let id = |name: &str| Uuid::new_v5(&IDS, name.as_bytes());
        let root = id(ROOT);
        let mut scene = SceneDocument::new(folder);
        scene.add_entity(EntityData::with_id(root, folder));
        let mut parts = BTreeMap::new();
        // The list gives every pivot from the root of the kit. A part is placed from its
        // parent.
        let pivot_of = |name: &str| self.parts.iter().find(|part| part.name == name);
        for part in &self.parts {
            let parent = part.parent.as_deref().map_or(root, id);
            let from = part.parent.as_deref().and_then(pivot_of);
            let place = part.pivot - from.map_or(Vec3::ZERO, |parent| parent.pivot);
            let mesh = Mesh::asset(format!("{folder}/{}.glb", part.name));
            let mesh = ComponentData::from_value(&mesh).expect("a mesh is plain data");
            let entity = EntityData::with_id(id(&part.name), &part.name)
                .with_parent(parent)
                .with_transform(Transform::from_position(place))
                .with_component("Mesh", mesh);
            parts.insert(part.name.clone(), scene.add_entity(entity));
        }
        KitScene { scene, root, parts }
    }
}

/// Three numbers of a list as a vector.
fn three(value: &Value) -> Option<Vec3> {
    let numbers = value.as_array()?;
    let number = |index: usize| Some(numbers.get(index)?.as_f64()? as f32);
    (numbers.len() == 3).then_some(())?;
    Some(Vec3::new(number(0)?, number(1)?, number(2)?))
}

/// The folder of the kits in the repository (`games/README.md`).
pub const OWN: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../games/gust-guild/kits");

/// The folder of the unpacked kits: the one that the environment names, or the one of the
/// repository when it is there. `None` when there is neither, and the kart is the grey box.
#[must_use]
pub fn folder() -> Option<PathBuf> {
    let named = std::env::var_os(FOLDER).map(PathBuf::from);
    named.or_else(|| Some(PathBuf::from(OWN)).filter(|own| own.is_dir()))
}

/// The newest version of a kit in a folder of kits: of the folders `<name>-<number>`, the
/// one with the highest number.
#[must_use]
pub fn newest(folder: &Path, name: &str) -> Option<String> {
    let version = |entry: std::fs::DirEntry| {
        let file = entry.file_name().into_string().ok()?;
        let number = file
            .strip_prefix(name)?
            .strip_prefix('-')?
            .parse::<u32>()
            .ok()?;
        Some((number, file))
    };
    let versions = std::fs::read_dir(folder)
        .ok()?
        .flatten()
        .filter_map(version);
    versions.max().map(|(_, file)| file)
}

/// Whether a file is a model, and not the pointer that a checkout without Git LFS has in
/// its place: a model starts with the four letters of its format.
#[must_use]
pub fn is_model(file: &Path) -> bool {
    let mut start = [0_u8; 4];
    let read = std::fs::File::open(file).and_then(|mut file| file.read_exact(&mut start));
    read.is_ok() && &start == b"glTF"
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIST: &str = r#"{
        "shell": { "parent": "root", "pivot": [0.0, 0.0, 0.0], "axis": [0, 0, 0], "triangles": 9 },
        "driver": { "parent": "root", "pivot": [0.024, 0.526, -0.164], "axis": [0.0, 0.0, 1.0] },
        "head": { "parent": "driver", "pivot": [0.059, 0.963, -0.064], "axis": [0.0, 1.0, 0.0] }
    }"#;

    #[test]
    fn a_list_becomes_a_scene_with_each_part_at_its_pivot_under_its_parent() {
        let kit = Kit::read(LIST).expect("the list is a list");
        let placed = kit.scene("kart/mid");
        assert_eq!(placed.scene.entity_count(), 4);
        let entity = |name: &str| {
            let id = placed.parts[name];
            placed
                .scene
                .get_entity(id)
                .expect("the part is in the scene")
        };
        assert_eq!(entity("shell").parent, Some(placed.root));
        assert_eq!(entity("driver").parent, Some(placed.root));
        assert_eq!(entity("head").parent, Some(placed.parts["driver"]));
        // The pivots of the list are from the root: the head is placed from the driver.
        let from_driver = entity("head").transform.position;
        assert!(from_driver.abs_diff_eq(Vec3::new(0.035, 0.437, 0.1), 1.0e-6));
        let mesh = entity("head").get_component("Mesh").expect("a mesh");
        let wanted = ComponentData::from_value(&Mesh::asset("kart/mid/head.glb"));
        assert_eq!(mesh.0, wanted.expect("a mesh is plain data").0);
        let root = placed.scene.get_entity(placed.root).expect("the kit");
        assert!(root.parent.is_none() && !root.has_component("Mesh"));
    }

    #[test]
    fn the_same_list_gives_the_same_scene_each_time() {
        let kit = Kit::read(LIST).expect("the list is a list");
        assert_eq!(kit.scene("kart/mid").parts, kit.scene("kart/mid").parts);
        assert_eq!(kit.scene("kart/mid").root, kit.scene("kart/low").root);
    }

    #[test]
    fn a_part_with_a_parent_that_is_not_in_the_list_is_named() {
        let list = LIST.replace("\"parent\": \"driver\"", "\"parent\": \"hips\"");
        let error = Kit::read(&list).expect_err("the parent is missing");
        let wanted = KitError::MissingParent {
            part: "head".to_owned(),
            parent: "hips".to_owned(),
        };
        assert_eq!(error, wanted);
        assert!(error.to_string().contains("`head`") && error.to_string().contains("`hips`"));
    }

    #[test]
    fn a_part_without_a_pivot_is_named() {
        let list = LIST.replace("\"pivot\": [0.035, 0.437, 0.1],", "");
        let wanted = KitError::Field {
            part: "head".to_owned(),
            field: "pivot",
        };
        assert_eq!(Kit::read(&list), Err(wanted));
    }
}
