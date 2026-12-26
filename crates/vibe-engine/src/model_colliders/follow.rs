//! The colliders follow the data of their models: a game can put other data under the handle
//! of a model, or change it in place, and the store of models says so (`Assets::outdated`).

use std::collections::HashSet;

use vibe_assets::{AssetNames, Assets, Model};
use vibe_core::ecs::Entity;
use vibe_physics::ModelShapeState;

use super::cook::{Done, Key};
use super::{fail, name_of, request, waits, Colliders, Cooked, ModelColliders, Request};

impl ModelColliders {
    /// Keeps a shape that was cooked, for the entities that ask for it.
    pub(super) fn keep(&mut self, done: Done) {
        let Done { key, seen, result } = done;
        self.cooked.insert(key, Cooked { seen, result });
    }

    /// Takes the shapes that the thread has finished. Returns whether the model of one of
    /// them has changed since its job was sent. Such a shape is given once, because it is
    /// newer than what the colliders have: a model that changes in every frame would
    /// otherwise never give one. [`cook_again`] then forgets it. When no shape could be
    /// made of such data, that is dropped: the colliders wait for the shape of the new data.
    pub(super) fn take_finished(&mut self, models: &Assets<Model>) -> bool {
        let mut late = false;
        for done in self.cooks.finished() {
            // Another job was sent, or the model had no data in between.
            if self.cooking.get(&done.key) != Some(&done.seen) {
                continue;
            }
            self.cooking.remove(&done.key);
            let changed = models.is_outdated(done.key.model, done.seen);
            if changed && done.result.is_err() {
                continue;
            }
            late |= changed;
            self.keep(done);
        }
        late
    }

    /// Forgets the shapes of data that the models no longer have.
    fn forget_outdated(&mut self, models: &Assets<Model>) {
        self.cooked
            .retain(|key, cooked| !models.is_outdated(key.model, cooked.seen));
    }
}

/// Looks at the store of models after it noted a change: forgets the shapes of data that is
/// gone, and notes the entities that have such a shape.
pub(super) fn look(
    work: &mut ModelColliders,
    models: &Assets<Model>,
    colliders: &Colliders<'_, '_>,
) {
    let seen = std::mem::replace(&mut work.seen, models.outdated());
    work.forget_outdated(models);
    // A shape that is cooked from data that was taken out is dropped when it arrives.
    work.cooking
        .retain(|key, _| models.share(key.model).is_some());
    renew(work, colliders, |key| models.is_outdated(key.model, seen));
}

/// After a shape arrived whose model has changed meanwhile: forgets it, and cooks the shape
/// of the data that the model has now for the entities that got it.
pub(super) fn cook_again(
    work: &mut ModelColliders,
    models: &Assets<Model>,
    colliders: &Colliders<'_, '_>,
) {
    let outdated = work.cooked.iter();
    let outdated = outdated.filter(|(key, cooked)| models.is_outdated(key.model, cooked.seen));
    let outdated: HashSet<Key> = outdated.map(|(key, _)| key.clone()).collect();
    work.forget_outdated(models);
    for key in renew(work, colliders, |key| outdated.contains(key)) {
        work.start(&key, models);
    }
}

/// Notes the entities that do not wait and whose key `is_old`, and returns their keys.
fn renew(
    work: &mut ModelColliders,
    colliders: &Colliders<'_, '_>,
    is_old: impl Fn(&Key) -> bool,
) -> HashSet<Key> {
    let mut keys = HashSet::new();
    for (entity, collider, _, _) in colliders.iter() {
        if collider.shape.model_shape().is_none() || waits(collider) {
            continue;
        }
        if let Request::Shape { key, .. } = request(colliders, entity, true) {
            if is_old(&key) {
                work.renewing.insert(entity);
                keys.insert(key);
            }
        }
    }
    keys
}

/// The model of a collider that follows it has no data, and none is on its way: the collider
/// has no shape until there is some. A collider that had one gives a warning, once. Returns
/// that it does not wait.
pub(super) fn without_data(
    names: &AssetNames,
    colliders: &mut Colliders<'_, '_>,
    entity: Entity,
    key: &Key,
) -> bool {
    let has_shape = colliders.get(entity).is_some_and(|(_, collider, _, _)| {
        matches!(
            collider.shape.model_state(),
            Some(ModelShapeState::Cooked(_))
        )
    });
    if has_shape {
        let reason = format!("the model '{}' has no data", name_of(names, key));
        fail(colliders, entity, key.convex, &reason);
    }
    true
}
