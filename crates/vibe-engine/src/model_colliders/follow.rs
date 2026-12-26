//! The colliders follow the data of their models: a game can put other data under the handle
//! of a model, or change it in place, and the store of models says so (`Assets::outdated`).

use std::collections::HashSet;

use vibe_assets::{AssetId, Assets, Model};

use super::cook::{Done, Key};
use super::{request, waits, Colliders, Cooked, ModelColliders, Request};

impl ModelColliders {
    /// Keeps a shape that was cooked, for the entities that ask for it.
    pub(super) fn keep(&mut self, done: Done) {
        let Done { key, seen, result } = done;
        self.cooked.insert(key, Cooked { seen, result });
    }

    /// Takes the shapes that the thread has finished. Returns whether the model of one of
    /// them has changed since its job was sent. Such a shape is given once, because it is
    /// newer than what the colliders have: a model that changes in every frame would
    /// otherwise never give one. [`cook_again`] then forgets it.
    pub(super) fn take_finished(&mut self, models: &Assets<Model>) -> bool {
        let mut late = false;
        for done in self.cooks.finished() {
            // Another job was sent, or the model had no data in between.
            if self.cooking.get(&done.key) != Some(&done.seen) {
                continue;
            }
            self.cooking.remove(&done.key);
            late |= models.is_outdated(done.key.model, done.seen);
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
    renew(work, colliders, |model| models.is_outdated(model, seen));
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
    let outdated: HashSet<AssetId> = outdated.map(|(key, _)| key.model).collect();
    work.forget_outdated(models);
    for key in renew(work, colliders, |model| outdated.contains(&model)) {
        work.start(&key, models);
    }
}

/// Notes the entities that have a shape of a model whose data `is_old`, and returns what
/// their colliders ask for.
fn renew(
    work: &mut ModelColliders,
    colliders: &Colliders<'_, '_>,
    is_old: impl Fn(AssetId) -> bool,
) -> HashSet<Key> {
    let mut keys = HashSet::new();
    for (entity, collider, _, _) in colliders.iter() {
        if collider.shape.model_shape().is_none() || waits(collider) {
            continue;
        }
        if let Request::Shape { key, .. } = request(colliders, entity, true) {
            if is_old(key.model) {
                work.renewing.insert(entity);
                keys.insert(key);
            }
        }
    }
    keys
}
