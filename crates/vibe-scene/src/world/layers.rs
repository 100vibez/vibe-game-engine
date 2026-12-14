//! The layers of a world (REQ-SCENE-035): content that belongs together by a name. A game
//! has the content of a layer only while the layer is on.

use std::any::TypeId;
use std::collections::HashMap;
use std::fmt;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::WhyAlwaysLoaded;
use crate::{ComponentData, ComponentRegistry, EntityData, SceneError};

/// Puts an entity of a world into a named layer: the entity and every entity under it.
///
/// It is a component with the name of the layer. A text scene writes it as
/// `"InLayer": { "name": "after the fire" }`, and an instance can add it to an entity of
/// its source, change its name and take it away, as any component. A name is any text
/// that is not empty. Two entities are in the same layer when they name it with the same
/// text.
///
/// The content of a layer has a place: the build step divides it into units and puts them
/// into cells as it does with other content ([`WorldParts`](super::WorldParts)), and a
/// cell has the content of each layer apart. So an entity of a layer that the build step
/// would make always loaded stops the build ([`SceneError::LayerWithoutPlace`]), and so
/// does an entity with a mark of its own under an entity with a mark
/// ([`SceneError::MarkUnderMark`]).
///
/// The mark is read when a scene is built as a world, and when a game opens a world from
/// its text scene. A scene that is spawned as a scene spawns every entity, and the mark
/// changes nothing.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct InLayer {
    /// The name of the layer.
    pub name: String,
}
vibe_core::component!(InLayer);

impl InLayer {
    /// The mark of the layer with a name.
    pub fn new(name: impl Into<String>) -> Self {
        Self { name: name.into() }
    }
}

/// The data of the mark [`InLayer`] of an entity that has it.
fn mark_of<'a>(entity: &'a EntityData, registry: &ComponentRegistry) -> Option<&'a ComponentData> {
    let mark = TypeId::of::<InLayer>();
    let mut marks = entity.components.iter();
    let found = marks.find(|(name, _)| registry.type_id_of(name) == Some(mark));
    found.map(|(_, data)| data)
}

/// The layer that each entity names that has the mark [`InLayer`].
///
/// # Errors
///
/// [`SceneError::LayerName`] for a mark whose data is not the name of a layer.
pub(super) fn named(
    spawned: &[&EntityData],
    registry: &ComponentRegistry,
) -> Result<HashMap<Uuid, String>, SceneError> {
    let mut layers = HashMap::new();
    for entity in spawned {
        let Some(data) = mark_of(entity, registry) else {
            continue;
        };
        let no_layer = |why: String| SceneError::LayerName {
            entity: entity.id,
            name: entity.name.clone(),
            why,
        };
        let mark: InLayer = data
            .to_value()
            .map_err(|error| no_layer(error.to_string()))?;
        if mark.name.is_empty() {
            return Err(no_layer("the name is empty".to_owned()));
        }
        layers.insert(entity.id, mark.name);
    }
    Ok(layers)
}

/// The layer of each entity that is of one: an entity with the mark [`InLayer`], and every
/// entity under it, is of the layer that the nearest mark names, its own or one over it.
/// `spawned` are the entities that are spawned from a scene.
///
/// # Errors
///
/// [`SceneError::LayerName`] for a mark whose data is not the name of a layer.
pub(crate) fn of_entities(
    spawned: &[&EntityData],
    registry: &ComponentRegistry,
) -> Result<HashMap<Uuid, String>, SceneError> {
    let named = named(spawned, registry)?;
    let by_id: HashMap<Uuid, &EntityData> =
        spawned.iter().map(|entity| (entity.id, *entity)).collect();
    let mut layers = HashMap::new();
    for entity in spawned {
        let parent_of = |entity: &&EntityData| by_id.get(&entity.parent?).copied();
        let mut up = std::iter::successors(Some(*entity), parent_of);
        if let Some(layer) = up.find_map(|entity| named.get(&entity.id)) {
            layers.insert(entity.id, layer.clone());
        }
    }
    Ok(layers)
}

/// The error for an entity of a layer that would be always loaded.
pub(super) fn without_place(
    entity: Uuid,
    name: &str,
    layer: &str,
    why: WhyAlwaysLoaded,
) -> SceneError {
    SceneError::LayerWithoutPlace {
        entity,
        name: name.to_owned(),
        layer: layer.to_owned(),
        why,
    }
}

impl fmt::Display for WhyAlwaysLoaded {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(match self {
            Self::Marked => "it is marked as always loaded",
            Self::ReachesEverywhere => "it has a component that reaches everywhere",
            Self::UnderAlwaysLoaded => "it is under an entity that is always loaded",
            Self::HasSetting => "it has a setting of the scene",
            Self::OverAlwaysLoaded => "an entity under it is always loaded",
            Self::OverLayer => "an entity under it names a layer",
            Self::TooLarge => "its box is longer than a cell of the highest level",
            Self::OutOfTheGrid => "the grid has no cell so far from the origin",
            Self::JoinedTooLarge => {
                "references join its unit with others, and their box is longer than a cell of \
                 the highest level"
            }
            Self::NamedByAlwaysLoaded => "an entity that is always loaded names its unit",
        })
    }
}
