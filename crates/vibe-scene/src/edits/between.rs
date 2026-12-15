//! The comparison of a scene before and after a change, entity by entity by id.

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};

use uuid::Uuid;
use vibe_core::Transform;

use super::{merge_patch, EntityEdit, SceneEdit};
use crate::{EntityData, SceneDocument, SceneError, SceneSources};

impl SceneEdit {
    /// Compares the scene `before` with the scene `after`, as the running game sees them: the
    /// entities that the spawner spawns of each (enabled, with every ancestor enabled,
    /// REQ-SCENE-005), by id. Both have to be valid: no id twice and no entity under itself
    /// ([`SceneDocument::validate`]).
    ///
    /// An entity spawned before and after gives an [`EntityEdit`] of the parts that differ,
    /// in [`SceneEdit::changed`]. One spawned only after is in [`SceneEdit::added`], with
    /// its data, a parent before the entities under it; one spawned only before is in
    /// [`SceneEdit::removed`], in the order of the document before. An instance whose scene
    /// changed is both: the running game spawns it again. The entities that an instance
    /// puts in are not looked at; [`SceneEdit::between_with_instances`] does.
    ///
    /// The settings of the scene ([`SCENE_SETTINGS`](super::SCENE_SETTINGS)) are not
    /// changes of an entity: those that differ are in [`SceneEdit::settings`], whole, as
    /// [`scene_settings`](super::scene_settings) gives them.
    #[must_use]
    pub fn between(before: &SceneDocument, after: &SceneDocument) -> Self {
        let mut edit = Self::between_entities(before, after);
        edit.take_settings(before, after);
        edit
    }

    /// The comparison of [`SceneEdit::between`], with the settings of the scene left in the
    /// changes of the entities that carry them.
    fn between_entities(before: &SceneDocument, after: &SceneDocument) -> Self {
        let old: HashMap<Uuid, &EntityData> = spawned(before);
        let mut edit = Self {
            scene: after.id,
            ..Self::default()
        };
        let mut kept = HashSet::new();
        let mut added = Vec::new();
        for entity in after.spawned_entities() {
            let Some(old) = old.get(&entity.id) else {
                added.push(entity);
                continue;
            };
            if old.instance != entity.instance {
                // The entities of the instance are others: the game spawns it again.
                added.push(entity);
                continue;
            }
            kept.insert(entity.id);
            edit.changed.extend(EntityEdit::between(old, entity));
        }
        edit.added = parents_first(&added).into_iter().cloned().collect();
        let gone = before.spawned_entities().into_iter();
        edit.removed = gone
            .map(|entity| entity.id)
            .filter(|id| !kept.contains(id))
            .collect();
        edit
    }

    /// Compares two versions of a scene as [`SceneEdit::between`] does, with the entities
    /// of every instance put in ([`SceneDocument::without_instances`]), from `sources`.
    ///
    /// So an instance that is added comes with the entities that it puts in, by their
    /// derived ids, and one that is removed takes them along; a change of an instance's
    /// changes to its source (REQ-SCENE-020) is a change of the entities that it puts in;
    /// and an instance whose scene changed keeps its entity and changes the entities under
    /// it. The settings of the scene are those of its own entities, as
    /// [`SceneEdit::between`] gives them.
    ///
    /// # Errors
    ///
    /// Those of [`SceneDocument::without_instances`]: a source that cannot be read or is not
    /// a valid scene, and a scene inside itself.
    pub fn between_with_instances(
        before: &SceneDocument,
        after: &SceneDocument,
        sources: &SceneSources,
    ) -> Result<Self, SceneError> {
        let (put_before, put_after) = (put_in(before, sources)?, put_in(after, sources)?);
        let mut edit = Self::between_entities(&put_before, &put_after);
        edit.take_settings(before, after);
        Ok(edit)
    }
}

/// The scene with the entities of its instances put in; a scene without one as it is.
fn put_in<'a>(
    scene: &'a SceneDocument,
    sources: &SceneSources,
) -> Result<Cow<'a, SceneDocument>, SceneError> {
    if !scene.has_instances() {
        return Ok(Cow::Borrowed(scene));
    }
    let (scene, _) = scene.without_instances_reporting(sources)?;
    Ok(Cow::Owned(scene))
}

/// The entities that the spawner spawns of `scene`, by id.
fn spawned(scene: &SceneDocument) -> HashMap<Uuid, &EntityData> {
    let entities = scene.spawned_entities().into_iter();
    entities.map(|entity| (entity.id, entity)).collect()
}

/// The entities in their order, but each parent that is among them before the entities
/// under it. Ends also for a parent that is under its child.
pub(crate) fn parents_first<'a>(entities: &[&'a EntityData]) -> Vec<&'a EntityData> {
    let index: HashMap<Uuid, usize> = entities
        .iter()
        .enumerate()
        .map(|(at, entity)| (entity.id, at))
        .collect();
    let mut placed = vec![false; entities.len()];
    let mut order = Vec::with_capacity(entities.len());
    for start in 0..entities.len() {
        // The entity and its ancestors among them that are not placed, upwards.
        let mut chain = Vec::new();
        let mut at = Some(start);
        while let Some(here) = at.filter(|here| !placed[*here]) {
            placed[here] = true;
            chain.push(entities[here]);
            at = entities[here].parent.and_then(|id| index.get(&id).copied());
        }
        order.extend(chain.into_iter().rev());
    }
    order
}

impl EntityEdit {
    /// The changes of an entity from `before` to `after`, two versions of the same entity;
    /// `None` when none of the parts of an [`EntityEdit`] changed. Whether it is enabled,
    /// and the scene of an instance, are not parts of it: they add or remove entities in the
    /// running game ([`SceneEdit::between`]).
    #[must_use]
    pub fn between(before: &EntityData, after: &EntityData) -> Option<Self> {
        let mut edit = Self::new(after.id);
        edit.name = (before.name != after.name).then(|| after.name.clone());
        edit.parent = (before.parent != after.parent).then_some(after.parent);
        edit.tags = (before.tags != after.tags).then(|| after.tags.clone());
        edit.set_transform(&before.transform, &after.transform);
        for (name, data) in &after.components {
            let patch = match before.components.get(name) {
                Some(old) if old == data => continue,
                Some(old) => merge_patch(old.as_json(), data.as_json()),
                None => data.as_json().clone(),
            };
            edit.set.insert(name.clone(), patch);
        }
        let removed = before.components.keys();
        let removed = removed.filter(|name| !after.components.contains_key(*name));
        edit.remove = removed.cloned().collect();
        (!edit.is_empty()).then_some(edit)
    }

    /// The edit of the entity `id` whose transform went from `before` to `after`; `None`
    /// when it is the same.
    #[must_use]
    pub fn of_transform(id: Uuid, before: &Transform, after: &Transform) -> Option<Self> {
        let mut edit = Self::new(id);
        edit.set_transform(before, after);
        edit.moves().then_some(edit)
    }

    /// Takes the parts of the transform that differ between `before` and `after`.
    fn set_transform(&mut self, before: &Transform, after: &Transform) {
        self.position = (before.position != after.position).then_some(after.position);
        self.rotation = (before.rotation != after.rotation).then_some(after.rotation);
        self.scale = (before.scale != after.scale).then_some(after.scale);
    }
}
