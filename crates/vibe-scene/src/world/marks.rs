//! The marks of a world (REQ-SCENE-035): what a text scene says of an entity that the
//! place of the entity does not say.

use std::any::TypeId;
use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{layers, WhyAlwaysLoaded};
use crate::{ComponentRegistry, EntityData, SceneError, TwoMarks};

/// Marks an entity of a world as always loaded: the entity and every entity under it are
/// in the part of the world that is there while the world is open, wherever the load
/// points of the game are.
///
/// It is a component without data. A text scene writes it as `"AlwaysLoaded": {}`, and an
/// instance can add it to an entity of its source and take it away, as any component.
/// It is for content without a place: an entity that holds the state of the game, or
/// music that plays everywhere. An entity with a `DirectionalLight` or a `Skybox` is
/// always loaded without it ([`ComponentRegistry::always_loaded`]), and so is, alone, an
/// entity with a setting of the scene.
///
/// A marked entity under a marked entity is an error of the build
/// ([`SceneError::MarkUnderMark`]): the mark over it holds for it already. The mark of a
/// layer ([`InLayer`](super::InLayer)) counts as a mark there.
///
/// The mark is read when a scene is built as a world ([`WorldParts`](super::WorldParts)).
/// A scene that is spawned as a scene spawns every entity, and the mark changes nothing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AlwaysLoaded {}
vibe_core::component!(AlwaysLoaded);

/// What the entities of a scene say of themselves: that they are always loaded, or that
/// they are of a layer.
pub(super) struct Marks {
    /// The entities that are always loaded for what they have, each with the reason.
    own: HashMap<Uuid, WhyAlwaysLoaded>,
    /// The entities with the mark [`InLayer`](super::InLayer), each with the name of its
    /// layer.
    layers: HashMap<Uuid, String>,
    /// The entities that have an entity of the two kinds somewhere under them, and are of
    /// neither kind themselves, each with the reason for which it is always loaded.
    over: HashMap<Uuid, WhyAlwaysLoaded>,
}

impl Marks {
    /// Reads the marks of the entities that are spawned from a scene.
    ///
    /// # Errors
    ///
    /// [`SceneError::LayerName`] for a mark of a layer without a name,
    /// [`SceneError::MarkUnderMark`] for an entity with a mark under another with a mark,
    /// and [`SceneError::LayerWithoutPlace`] for an entity of a layer that is always
    /// loaded for what it has, or for what an entity over it has.
    pub fn of(spawned: &[&EntityData], registry: &ComponentRegistry) -> Result<Self, SceneError> {
        let by_id: HashMap<Uuid, &EntityData> =
            spawned.iter().map(|entity| (entity.id, *entity)).collect();
        let own: HashMap<Uuid, WhyAlwaysLoaded> = spawned
            .iter()
            .filter_map(|entity| Some((entity.id, own_reason(entity, registry)?)))
            .collect();
        let layers = layers::named(spawned, registry)?;
        let said = Said(&own, &layers);
        let parent_of = |entity: &&EntityData| by_id.get(&entity.parent?).copied();
        let above = |entity: &&EntityData| std::iter::successors(parent_of(entity), parent_of);
        let saying = || spawned.iter().filter(|entity| said.something(entity.id));
        for entity in saying() {
            said.agrees(entity, entity)?;
            above(entity).try_for_each(|over| said.agrees(entity, over))?;
        }
        // An entity over content of both kinds has the reason of the always loaded one.
        let over_those = |of_kind: &dyn Fn(Uuid) -> bool, why: WhyAlwaysLoaded| {
            let of_kind = saying().filter(|entity| of_kind(entity.id));
            let over = of_kind.flat_map(above).map(|entity| entity.id);
            let over = over.filter(|id| !said.something(*id));
            over.map(|id| (id, why)).collect::<Vec<_>>()
        };
        let over_layers = over_those(&|id| layers.contains_key(&id), WhyAlwaysLoaded::OverLayer);
        let over_always = over_those(
            &|id| own.contains_key(&id),
            WhyAlwaysLoaded::OverAlwaysLoaded,
        );
        let over = over_layers.into_iter().chain(over_always).collect();
        Ok(Self { own, layers, over })
    }

    /// Why the entity is always loaded with every entity under it: its mark, or a
    /// component that reaches everywhere. `None` for an entity that has neither.
    pub fn whole(&self, entity: Uuid) -> Option<WhyAlwaysLoaded> {
        let own = self.own.get(&entity).copied();
        own.filter(|why| *why != WhyAlwaysLoaded::HasSetting)
    }

    /// Why the entity is always loaded alone, whatever its size: a setting of the scene,
    /// or an entity somewhere under it that is always loaded for what it has or that names
    /// a layer. `None` for an entity with none of these.
    pub fn alone(&self, entity: Uuid) -> Option<WhyAlwaysLoaded> {
        let own = self.own.get(&entity).copied();
        own.or(self.over.get(&entity).copied())
    }

    /// The layer that the entity names with its mark.
    pub fn layer(&self, entity: Uuid) -> Option<&str> {
        self.layers.get(&entity).map(String::as_str)
    }
}

/// What each entity says of itself: why it is always loaded, and the layer that it names.
struct Said<'a>(
    &'a HashMap<Uuid, WhyAlwaysLoaded>,
    &'a HashMap<Uuid, String>,
);

impl Said<'_> {
    fn something(&self, entity: Uuid) -> bool {
        self.0.contains_key(&entity) || self.1.contains_key(&entity)
    }

    /// Refuses what an entity says of itself when it cannot hold with what `over` says,
    /// which is the entity itself or an entity over it.
    ///
    /// Two marks, one under the other, are refused: the mark over an entity holds for it
    /// already. So is an entity of a layer that is always loaded for what it has, or for a
    /// component of an entity over it that reaches everywhere: the content of a layer has
    /// a place. An entity that is always loaded for a component under an entity with the
    /// mark [`AlwaysLoaded`] is no error, and neither is that mark under such a component.
    fn agrees(&self, entity: &EntityData, over: &EntityData) -> Result<(), SceneError> {
        let of = |entity: &EntityData| (self.0.get(&entity.id).copied(), self.1.get(&entity.id));
        let ((why, layer), (over_why, over_layer)) = (of(entity), of(over));
        let without_place =
            |layer: &str, why| Err(layers::without_place(entity.id, &entity.name, layer, why));
        if entity.id == over.id {
            return match (why, layer) {
                (Some(why), Some(layer)) => without_place(layer, why),
                _ => Ok(()),
            };
        }
        let marked =
            |why, layer: Option<&String>| why == Some(WhyAlwaysLoaded::Marked) || layer.is_some();
        if marked(why, layer) && marked(over_why, over_layer) {
            return Err(SceneError::MarkUnderMark(Box::new(TwoMarks {
                entity: entity.id,
                name: entity.name.clone(),
                layer: layer.cloned(),
                over: over.id,
                over_name: over.name.clone(),
                over_layer: over_layer.cloned(),
            })));
        }
        match (why, layer, over_why, over_layer) {
            (Some(why), _, _, Some(layer)) => without_place(layer, why),
            (_, Some(layer), Some(WhyAlwaysLoaded::ReachesEverywhere), _) => {
                without_place(layer, WhyAlwaysLoaded::UnderAlwaysLoaded)
            }
            _ => Ok(()),
        }
    }
}

/// Why an entity is always loaded for what it has itself. The mark comes first, and a
/// component that reaches everywhere before a setting: an entity with the mark and a
/// light is marked.
fn own_reason(entity: &EntityData, registry: &ComponentRegistry) -> Option<WhyAlwaysLoaded> {
    let mark = TypeId::of::<AlwaysLoaded>();
    let has = |is: &dyn Fn(&str) -> bool| entity.components.iter().any(|(name, _)| is(name));
    if has(&|name| registry.type_id_of(name) == Some(mark)) {
        return Some(WhyAlwaysLoaded::Marked);
    }
    if has(&|name| registry.is_always_loaded(name)) {
        return Some(WhyAlwaysLoaded::ReachesEverywhere);
    }
    has(&|name| registry.is_setting(name)).then_some(WhyAlwaysLoaded::HasSetting)
}
