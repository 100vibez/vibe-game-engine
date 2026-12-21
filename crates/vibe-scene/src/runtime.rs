//! The runtime scene: the form of a scene that a game loads (REQ-SCENE-026).
//!
//! A text scene is what people edit. A runtime scene is built from it: the entities that
//! are spawned, with no instance left to put in, and each component in the binary encoding
//! of its type (REQ-SCENE-027).

mod build;
mod instance;
mod kept;
mod spawn;
mod units;

use serde::{Deserialize, Serialize};
use uuid::Uuid;
use vibe_core::Transform;

pub use build::{BuiltScene, KeptAsText};
pub(crate) use kept::TypeOfBuild;
pub use kept::{KeptScenes, SceneOfBuild, SCENE_BUILD_VERSION};

use crate::{EncodedComponent, SceneError};

/// The version of the form of a runtime scene. It changes when [`RuntimeScene`] or
/// [`RuntimeEntity`] changes, in its fields or in what a game relies on in them; older
/// bytes are then refused and the scene is built again.
///
/// Version 5: every runtime scene says which of its entities are put into a world together
/// ([`RuntimeScene::together`], REQ-SCENE-044). Before, only a part of a world did.
///
/// Version 6: 3D colliders carry a local position and rotation (REQ-SCENE-050).
pub const RUNTIME_SCENE_VERSION: u32 = 6;

/// The first bytes of a runtime scene.
const MAGIC: &[u8; 4] = b"VSCN";
/// The encoding of the bytes after the header, and its version.
const ENCODING: &str = "postcard";
const ENCODING_VERSION: u32 = 1;

/// A scene in the form that a game loads.
///
/// [`RuntimeScene::build`] makes it from a text scene.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RuntimeScene {
    /// The id of the text scene.
    pub id: Uuid,
    /// The name of the text scene.
    pub name: String,
    /// The entities that are spawned, in the order of the text scene, with the entities of
    /// every instance put in.
    pub entities: Vec<RuntimeEntity>,
    /// Pairs of entities of the scene that are put into a world together, because a
    /// component of the first names the second: [`RuntimeScene::into_units`] reads it. A
    /// scene that the build step made has every such pair, in the order of its entities
    /// (REQ-SCENE-044). A part of a built world has those that keep its units whole
    /// (REQ-SCENE-039, REQ-SCENE-040).
    pub together: Vec<(Uuid, Uuid)>,
}

/// An entity of a runtime scene.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RuntimeEntity {
    /// The id of the entity. For an entity of an instance it is the derived id.
    pub id: Uuid,
    /// Where an entity of an instance comes from: the ids on the way to it, each as it is
    /// written in its own file. The first is the id of the instance in the text scene; the
    /// rest are the `source_ids` of [`derived_id`](crate::derived_id), which give `id`.
    /// Empty for an entity that the text scene has itself.
    pub source_ids: Vec<Uuid>,
    /// The name of the entity.
    pub name: String,
    /// The id of the parent, which is an entity of the same runtime scene. In a cell of a
    /// built world it can also be an entity of the always loaded part of the world.
    pub parent: Option<Uuid>,
    /// The transform, relative to the parent.
    pub transform: Transform,
    /// The tags, in the order of the text scene.
    pub tags: Vec<String>,
    /// The components and the settings of the scene that the entity carries, by name, in
    /// the order of the names.
    pub components: Vec<(String, EncodedComponent)>,
    /// The texts that name an entity, in the components that are carried as text. They
    /// get another id when the scene is spawned as an instance from code.
    pub ids_in_text: Vec<IdInText>,
}

/// A text, in the data of a component that a runtime scene carries as text, that names an
/// entity of the scene.
///
/// The text has the id for a scene that is spawned as it is. In an instance from code
/// with the id `instance`, the text is [`derived_id`](crate::derived_id) of `instance` and
/// `way`, as the spawner of a text scene writes it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct IdInText {
    /// The name of the component.
    pub component: String,
    /// Which text of the data it is: the place among all texts of the data, from 0, in
    /// the order of the data.
    pub text: u32,
    /// The ids on the way to the entity that is named, each as it is written in its own
    /// file: its `source_ids` when it comes from an instance, and its id alone when the
    /// text scene has it itself.
    pub way: Vec<Uuid>,
}

impl PartialEq for RuntimeEntity {
    fn eq(&self, other: &Self) -> bool {
        // `Transform` has no `PartialEq`, so its parts are compared.
        let parts = |entity: &Self| {
            let transform = entity.transform;
            let placed = (transform.position, transform.rotation, transform.scale);
            (entity.id, entity.parent, placed)
        };
        parts(self) == parts(other)
            && self.source_ids == other.source_ids
            && self.name == other.name
            && self.tags == other.tags
            && self.components == other.components
            && self.ids_in_text == other.ids_in_text
    }
}

fn unreadable(why: impl Into<String>) -> SceneError {
    SceneError::RuntimeScene(why.into())
}

impl RuntimeScene {
    /// Writes the runtime scene as bytes: a header that names the version of the form, the
    /// encoding and the version of the encoding, and then the scene.
    ///
    /// The same scene gives the same bytes.
    ///
    /// # Errors
    ///
    /// [`SceneError::RuntimeScene`] when the encoding refuses the scene.
    pub fn to_bytes(&self) -> Result<Vec<u8>, SceneError> {
        postcard::to_extend(self, head(MAGIC, RUNTIME_SCENE_VERSION))
            .map_err(|error| unreadable(format!("it cannot be written: {error}")))
    }

    /// Reads a runtime scene from the bytes of [`Self::to_bytes`].
    ///
    /// # Errors
    ///
    /// [`SceneError::RuntimeScene`] for bytes that are not a runtime scene, that have
    /// another version of the form or another encoding than this engine reads, or that are
    /// damaged. A scene with another version is built again from its text.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, SceneError> {
        if bytes.starts_with(crate::world::WORLD_MARK) {
            let world = "the bytes are the header of a world, which is opened as a world";
            return Err(unreadable(world));
        }
        let rest = after_head(bytes, MAGIC, RUNTIME_SCENE_VERSION, "a runtime scene");
        rest.and_then(body).map_err(unreadable)
    }
}

/// The first bytes of a form that the build step writes: its mark, its version, and the
/// encoding of what follows with the version of the encoding.
pub(crate) fn head(mark: &[u8; 4], version: u32) -> Vec<u8> {
    let mut bytes = mark.to_vec();
    bytes.extend(version.to_le_bytes());
    bytes.push(ENCODING.len() as u8);
    bytes.extend(ENCODING.as_bytes());
    bytes.extend(ENCODING_VERSION.to_le_bytes());
    bytes
}

/// Checks the first bytes of a form, as [`head`] writes them, and gives the bytes after
/// them. `what` names the form in an error: "a runtime scene".
pub(crate) fn after_head<'a>(
    bytes: &'a [u8],
    mark: &[u8; 4],
    version: u32,
    what: &str,
) -> Result<&'a [u8], String> {
    let mut rest = bytes;
    if take(&mut rest, mark.len()) != Some(mark) {
        return Err(format!("the bytes are not {what}"));
    }
    let cut = || "the header is cut short".to_owned();
    let found = take_u32(&mut rest).ok_or_else(cut)?;
    if found != version {
        return Err(format!(
            "it has the version {found} and this engine reads {version}; build it again"
        ));
    }
    let length = take(&mut rest, 1).ok_or_else(cut)?[0];
    let encoding = take(&mut rest, usize::from(length)).ok_or_else(cut)?;
    let encoding_version = take_u32(&mut rest).ok_or_else(cut)?;
    if encoding != ENCODING.as_bytes() || encoding_version != ENCODING_VERSION {
        let encoding = String::from_utf8_lossy(encoding);
        return Err(format!(
            "it has the encoding '{encoding}' {encoding_version} and this engine reads \
             '{ENCODING}' {ENCODING_VERSION}; build it again"
        ));
    }
    Ok(rest)
}

/// Reads what follows the first bytes of a form. Nothing is left over.
pub(crate) fn body<T: serde::de::DeserializeOwned>(rest: &[u8]) -> Result<T, String> {
    let (value, left) =
        postcard::take_from_bytes::<T>(rest).map_err(|error| format!("it is damaged: {error}"))?;
    if left.is_empty() {
        Ok(value)
    } else {
        Err(format!("{} bytes are left over", left.len()))
    }
}

/// Takes the first `count` bytes off `rest`.
fn take<'a>(rest: &mut &'a [u8], count: usize) -> Option<&'a [u8]> {
    let (taken, left) = rest.split_at_checked(count)?;
    *rest = left;
    Some(taken)
}

fn take_u32(rest: &mut &[u8]) -> Option<u32> {
    let bytes = take(rest, 4)?.try_into().ok()?;
    Some(u32::from_le_bytes(bytes))
}

/// The name of the encoding of the bytes of a runtime scene, and its version.
pub(crate) fn encoding() -> (&'static str, u32) {
    (ENCODING, ENCODING_VERSION)
}
