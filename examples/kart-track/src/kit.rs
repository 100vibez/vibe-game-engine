//! A kit: the model files of one thing, with the list of its parts.
//!
//! The list (`parts.json`, format 2) names for each part its file, its parent, its role, its
//! pivot in metres from the root of the kit, and the axis that it turns about. The file is
//! beside the list, with the part's pivot at its own origin. A kit has its nose along +Z and
//! +X at the driver's left; the engine has the nose along -Z and +X at the right, so a kit
//! is placed with half a turn about Y and is never mirrored.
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
/// The format of the list that is read here.
const FORMAT: u64 = 2;
/// The ids of a kit's entities are made from their names under this id, so the same list
/// gives the same document each time.
const IDS: Uuid = Uuid::from_u128(0x6b61_7274_2d6b_6974_2d70_6172_7473_0001);

/// One part of a kit.
#[derive(Debug, Clone, PartialEq)]
pub struct Part {
    /// Its name in the list. Two parts can have the same file.
    pub name: String,
    /// The part that it moves with. `None` for a part of the kit itself.
    pub parent: Option<String>,
    /// Its model file, beside the list.
    pub file: String,
    /// What it is: `body`, `driver`, `wheel-front-left`, `fan`, `trail` and so on.
    pub role: String,
    /// Where its origin is at rest, in metres, from the root of the kit.
    pub pivot: Vec3,
    /// How it is turned at rest, in the frame of the kit.
    pub rotation: Quat,
    /// Its size along its own axes. One for a part as its file has it.
    pub scale: Vec3,
    /// The axis that it turns about. Zero for a part that does not turn.
    pub axis: Vec3,
    /// The two ends of its turn about that axis, in degrees from how its file has it.
    pub turn: Option<[f32; 2]>,
}

impl Part {
    /// For a wheel: whether it is a front wheel, and whether it is at the driver's left.
    #[must_use]
    pub fn wheel(&self) -> Option<(bool, bool)> {
        let (end, side) = self.role.strip_prefix("wheel-")?.split_once('-')?;
        let is_front = matches!(end, "front" | "rear").then_some(end == "front")?;
        let is_left = matches!(side, "left" | "right").then_some(side == "left")?;
        Some((is_front, is_left))
    }

    /// Whether the part is shown while nothing happens. A trail is shown at speed only.
    #[must_use]
    pub fn is_shown_at_rest(&self) -> bool {
        self.role != "trail"
    }

    /// Where the part is at rest from the root of the kit: its size, then its turn, then
    /// its pivot.
    ///
    /// A fan is in its file as it is when the drift is charged, and the first end of its
    /// turn is where it is parked. This program has no charge yet, so a fan is parked.
    fn rest(&self) -> Mat4 {
        let parked = match (self.role.as_str(), self.turn, self.axis.try_normalize()) {
            ("fan", Some([parked, _]), Some(axis)) => {
                Quat::from_axis_angle(axis, parked.to_radians())
            }
            _ => Quat::IDENTITY,
        };
        Mat4::from_scale_rotation_translation(self.scale, parked * self.rotation, self.pivot)
    }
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
        if list["format"].as_u64() != Some(FORMAT) {
            let why = format!(
                "its format is {}, and format {FORMAT} is read",
                list["format"]
            );
            return Err(KitError::NotAList(why));
        }
        let list = list["parts"]
            .as_object()
            .ok_or_else(|| KitError::NotAList("it has no parts".to_owned()))?;
        let mut parts = Vec::new();
        for (name, part) in list {
            parts.push(read_part(name, part)?);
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
        // The list gives every part from the root of the kit. A part is placed from its
        // parent.
        let pivot_of = |name: &str| self.parts.iter().find(|part| part.name == name);
        for part in self.parts.iter().filter(|part| part.is_shown_at_rest()) {
            let parent = part.parent.as_deref().map_or(root, id);
            let from = part.parent.as_deref().and_then(pivot_of);
            let from = from.map_or(Mat4::IDENTITY, Part::rest);
            let (scale, rotation, position) =
                (from.inverse() * part.rest()).to_scale_rotation_translation();
            let place = Transform::from_position(position)
                .with_rotation(rotation)
                .with_scale(scale);
            let mesh = Mesh::asset(format!("{folder}/{}", part.file));
            let mesh = ComponentData::from_value(&mesh).expect("a mesh is plain data");
            let entity = EntityData::with_id(id(&part.name), &part.name)
                .with_parent(parent)
                .with_transform(place)
                .with_component("Mesh", mesh);
            parts.insert(part.name.clone(), scene.add_entity(entity));
        }
        KitScene { scene, root, parts }
    }
}

/// One part of a list.
fn read_part(name: &str, part: &Value) -> Result<Part, KitError> {
    let field = |field| KitError::Field {
        part: name.to_owned(),
        field,
    };
    let parent = part["parent"].as_str().ok_or_else(|| field("parent"))?;
    let file = part["file"].as_str().ok_or_else(|| field("file"))?;
    // A file is beside its list: a name that leads elsewhere is not followed.
    if file.is_empty() || file.contains(['/', '\\']) || file.contains("..") {
        return Err(field("file"));
    }
    // A turn and a size at rest are there for the parts that have them.
    let rotation = match &part["rotation"] {
        Value::Null => Quat::IDENTITY,
        turn => {
            let turn: [f32; 4] = numbers(turn).ok_or_else(|| field("rotation"))?;
            let turn = Quat::from_array(turn);
            // A turn of length one, or near it: one of no length is no turn.
            if turn.length() < 0.5 {
                return Err(field("rotation"));
            }
            turn.normalize()
        }
    };
    let scale = match &part["scale"] {
        Value::Null => Vec3::ONE,
        scale => Vec3::from(numbers::<3>(scale).ok_or_else(|| field("scale"))?),
    };
    Ok(Part {
        name: name.to_owned(),
        parent: (parent != ROOT).then(|| parent.to_owned()),
        file: file.to_owned(),
        role: part["role"]
            .as_str()
            .ok_or_else(|| field("role"))?
            .to_owned(),
        pivot: Vec3::from(numbers::<3>(&part["pivot"]).ok_or_else(|| field("pivot"))?),
        rotation,
        scale,
        axis: Vec3::from(numbers::<3>(&part["axis"]).ok_or_else(|| field("axis"))?),
        turn: match &part["turn"] {
            Value::Null => None,
            turn => Some(numbers::<2>(turn).ok_or_else(|| field("turn"))?),
        },
    })
}

/// The numbers of a list of a known length.
fn numbers<const N: usize>(value: &Value) -> Option<[f32; N]> {
    let list = value.as_array()?;
    (list.len() == N).then_some(())?;
    let mut numbers = [0.0; N];
    for (number, value) in numbers.iter_mut().zip(list) {
        *number = value.as_f64()? as f32;
    }
    Some(numbers)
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

/// The tier of the kits that are drawn: the one that `KART_KIT_TIER` names, or `mid`.
#[must_use]
pub fn tier() -> String {
    std::env::var("KART_KIT_TIER").unwrap_or_else(|_| "mid".into())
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
    use std::f32::consts::PI;

    use super::*;

    const LIST: &str = r#"{ "format": 2, "kit": "kart", "tier": "mid", "parts": {
        "shell": { "parent": "root", "file": "kart-mid-shell.glb", "role": "body",
            "pivot": [0.0, 0.0, 0.0], "axis": [0, 0, 0], "triangles": 9 },
        "driver": { "parent": "root", "file": "kart-mid-pip.glb", "role": "driver",
            "pivot": [0.024, 0.526, -0.164], "axis": [0.0, 0.0, 1.0] },
        "head": { "parent": "driver", "file": "kart-mid-head.glb", "role": "head",
            "pivot": [0.059, 0.963, -0.064], "axis": [0.0, 1.0, 0.0] },
        "wheel1_1": { "parent": "root", "file": "kart-mid-wheel.glb", "role": "wheel-front-left",
            "pivot": [0.61, 0.3, 0.6], "axis": [1, 0, 0] },
        "wheel-1_-1": { "parent": "root", "file": "kart-mid-wheel.glb", "role": "wheel-rear-right",
            "pivot": [-0.63, 0.3, -0.6], "axis": [1, 0, 0],
            "rotation": [0, 1, 0, 0], "scale": [1, 1, 2] },
        "fan1": { "parent": "root", "file": "kart-mid-fan.glb", "role": "fan",
            "pivot": [-0.049, 0.505, -0.927], "axis": [0, 0, 1], "turn": [-55, 0] },
        "silk1": { "parent": "root", "file": "kart-mid-silk.glb", "role": "trail",
            "pivot": [0.63, 0.252, -0.892], "axis": [0, 0, 0] }
    } }"#;

    #[test]
    fn a_list_becomes_a_scene_with_each_part_at_its_pivot_under_its_parent() {
        let kit = Kit::read(LIST).expect("the list is a list");
        let placed = kit.scene("kart/mid");
        // The kit, and six parts: the trail is not shown at rest.
        assert_eq!(placed.scene.entity_count(), 7);
        assert!(!placed.parts.contains_key("silk1"));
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
        let wanted = ComponentData::from_value(&Mesh::asset("kart/mid/kart-mid-head.glb"));
        assert_eq!(mesh.0, wanted.expect("a mesh is plain data").0);
        let root = placed.scene.get_entity(placed.root).expect("the kit");
        assert!(root.parent.is_none() && !root.has_component("Mesh"));
        // Two parts of one file, each with its own turn and size at rest.
        let (left, right) = (entity("wheel1_1"), entity("wheel-1_-1"));
        assert_eq!(
            left.get_component("Mesh").map(|mesh| &mesh.0),
            right.get_component("Mesh").map(|mesh| &mesh.0)
        );
        assert_eq!(left.transform.rotation, Quat::IDENTITY);
        assert!(right
            .transform
            .rotation
            .abs_diff_eq(Quat::from_rotation_y(PI), 1.0e-6));
        assert!(right
            .transform
            .scale
            .abs_diff_eq(Vec3::new(1.0, 1.0, 2.0), 1.0e-6));
    }

    #[test]
    fn a_fan_is_parked_at_the_first_end_of_its_turn() {
        let kit = Kit::read(LIST).expect("the list is a list");
        let placed = kit.scene("kart/mid");
        let fan = placed
            .scene
            .get_entity(placed.parts["fan1"])
            .expect("a fan");
        let parked = Quat::from_rotation_z((-55.0_f32).to_radians());
        assert!(fan.transform.rotation.abs_diff_eq(parked, 1.0e-6));
        // A wheel has a turn too, and stays as its file has it.
        let wheel = placed
            .scene
            .get_entity(placed.parts["wheel1_1"])
            .expect("a wheel");
        assert_eq!(wheel.transform.rotation, Quat::IDENTITY);
    }

    #[test]
    fn a_wheel_says_by_its_role_where_it_is() {
        let kit = Kit::read(LIST).expect("the list is a list");
        let wheel = |name: &str| kit.parts.iter().find(|part| part.name == name)?.wheel();
        assert_eq!(wheel("wheel1_1"), Some((true, true)));
        assert_eq!(wheel("wheel-1_-1"), Some((false, false)));
        assert_eq!(wheel("shell"), None);
    }

    #[test]
    fn a_list_of_another_format_and_a_file_that_leads_elsewhere_are_refused() {
        let old = LIST.replace("\"format\": 2", "\"format\": 1");
        assert!(matches!(Kit::read(&old), Err(KitError::NotAList(_))));
        let bare = r#"{ "shell": { "parent": "root", "pivot": [0, 0, 0], "axis": [0, 0, 0] } }"#;
        assert!(matches!(Kit::read(bare), Err(KitError::NotAList(_))));
        let away = LIST.replace("kart-mid-shell.glb", "../shell.glb");
        let wanted = KitError::Field {
            part: "shell".to_owned(),
            field: "file",
        };
        assert_eq!(Kit::read(&away), Err(wanted));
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
        let list = LIST.replace("\"pivot\": [0.059, 0.963, -0.064],", "");
        let wanted = KitError::Field {
            part: "head".to_owned(),
            field: "pivot",
        };
        assert_eq!(Kit::read(&list), Err(wanted));
    }
}
