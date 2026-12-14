//! The marks of a world (REQ-SCENE-035): what a text scene says of an entity that the
//! place of the entity does not say.

use std::any::TypeId;
use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::WhyAlwaysLoaded;
use crate::{ComponentRegistry, EntityData, SceneError};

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
/// ([`SceneError::MarkUnderMark`]): the mark over it holds for it already.
///
/// The mark is read when a scene is built as a world ([`WorldParts`](super::WorldParts)).
/// A scene that is spawned as a scene spawns every entity, and the mark changes nothing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AlwaysLoaded {}
vibe_core::component!(AlwaysLoaded);

/// What the entities of a scene say of themselves about being always loaded.
pub(super) struct Marks {
    /// The entities that are always loaded for what they have, each with the reason.
    own: HashMap<Uuid, WhyAlwaysLoaded>,
    /// The entities that have such an entity somewhere under them, and are not such an
    /// entity themselves.
    over: HashSet<Uuid>,
}

impl Marks {
    /// Reads the marks of the entities that are spawned from a scene.
    ///
    /// # Errors
    ///
    /// [`SceneError::MarkUnderMark`] for an entity with the component [`AlwaysLoaded`]
    /// under another that has it.
    pub fn of(spawned: &[&EntityData], registry: &ComponentRegistry) -> Result<Self, SceneError> {
        let by_id: HashMap<Uuid, &EntityData> =
            spawned.iter().map(|entity| (entity.id, *entity)).collect();
        let own: HashMap<Uuid, WhyAlwaysLoaded> = spawned
            .iter()
            .filter_map(|entity| Some((entity.id, own_reason(entity, registry)?)))
            .collect();
        let parent_of = |entity: &&EntityData| by_id.get(&entity.parent?).copied();
        let above = |entity: &&EntityData| std::iter::successors(parent_of(entity), parent_of);
        let always = || spawned.iter().filter(|entity| own.contains_key(&entity.id));
        for entity in always() {
            above(entity).try_for_each(|over| no_mark_under_mark(&own, entity, over))?;
        }
        let over = always().flat_map(above).map(|entity| entity.id);
        let over = over.filter(|id| !own.contains_key(id)).collect();
        Ok(Self { own, over })
    }

    /// Why the entity is always loaded with every entity under it: its mark, or a
    /// component that reaches everywhere. `None` for an entity that has neither.
    pub fn whole(&self, entity: Uuid) -> Option<WhyAlwaysLoaded> {
        let own = self.own.get(&entity).copied();
        own.filter(|why| *why != WhyAlwaysLoaded::HasSetting)
    }

    /// Why the entity is always loaded alone, whatever its size: a setting of the scene,
    /// or an entity somewhere under it that is always loaded for what it has. `None` for
    /// an entity with neither.
    pub fn alone(&self, entity: Uuid) -> Option<WhyAlwaysLoaded> {
        let over = self.over.contains(&entity);
        let own = self.own.get(&entity).copied();
        own.or(over.then_some(WhyAlwaysLoaded::OverAlwaysLoaded))
    }
}

/// Refuses an entity with the mark under another with the mark. Two entities of which
/// one is always loaded for another reason are no error.
fn no_mark_under_mark(
    own: &HashMap<Uuid, WhyAlwaysLoaded>,
    entity: &EntityData,
    over: &EntityData,
) -> Result<(), SceneError> {
    let is_marked = |entity: &EntityData| own.get(&entity.id) == Some(&WhyAlwaysLoaded::Marked);
    if !(is_marked(entity) && is_marked(over)) {
        return Ok(());
    }
    Err(SceneError::MarkUnderMark {
        entity: entity.id,
        name: entity.name.clone(),
        over: over.id,
        over_name: over.name.clone(),
    })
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
