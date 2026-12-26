//! Colliders whose shape is made from a mesh of a model (REQ-PHYS-025 to REQ-PHYS-028).
//!
//! A `Collider` with `ColliderShape::ModelTriMesh` or `ColliderShape::ModelConvexHull`
//! names a model: its own file, or the model that the `Mesh` of the entity draws. When the
//! model is loaded, the shape is cooked on a thread, and given to the component. Physics
//! makes the collider from it in the next fixed step. Until then the shape waits, and the
//! body of the entity does not move.
//!
//! The entities with the same model, mesh and kind share one cooked shape. A shape is kept
//! while the store of models holds the data that it was cooked from. When a game puts other
//! data under the handle of the model, or the file of the model is read again, the colliders
//! keep the shape of before until the new one is cooked, so that no body falls through a
//! floor in between. When no data is on its way they have no shape, until there is data.

// A system takes its parameters by value.
#![allow(clippy::needless_pass_by_value)]

mod cook;
mod follow;
pub(crate) mod geometry;
pub use geometry::cook_model_collider;

use std::collections::{HashMap, HashSet};

use vibe_assets::{AssetNames, Assets, Handle, LoadState, Model, StoreVersion};
use vibe_core::ecs::{Changed, Entity, Query, RemovedComponents, Res, ResMut};
use vibe_physics::{Collider, CookedShape, ModelShapeState};

use crate::asset_handles::{ColliderAssets, MeshAssets};
use cook::{Cooks, Job, Key};

/// The colliders that are made from models: the entities whose collider waits, and the
/// shapes that are cooked or being cooked.
///
/// The engine keeps it. A game reads the counts, for example to start the simulation when
/// every collider of a level is made: a body whose collider waits does not move, but a
/// body that falls onto a floor whose collider waits falls through it.
#[derive(Default)]
pub struct ModelColliders {
    /// The entities whose collider waits for its model or for its shape.
    waiting: HashSet<Entity>,
    /// The entities whose collider follows its model: it has the shape of data that the model
    /// no longer has, or none because the model has no data. It gets a shape when the model
    /// has data and the shape of it is cooked.
    renewing: HashSet<Entity>,
    /// The shapes that are cooked, or why they cannot be.
    cooked: HashMap<Key, Cooked>,
    /// The shapes that are being cooked, with the `seen` of their job.
    cooking: HashMap<Key, StoreVersion>,
    /// What `Assets::outdated` of the models answered when they were last looked at.
    seen: StoreVersion,
    /// The entities that draw another model, or none, since the last frame.
    redrawn: Vec<Entity>,
    cooks: Cooks,
}
vibe_core::resource!(ModelColliders);

/// A shape that was cooked, or why it could not be.
struct Cooked {
    /// The `seen` of the job that it was cooked in.
    seen: StoreVersion,
    result: Result<CookedShape, String>,
}

impl ModelColliders {
    /// The number of entities whose collider waits for its model to be loaded or for its
    /// shape to be cooked.
    #[must_use]
    pub fn waiting(&self) -> usize {
        self.waiting.len()
    }

    /// The number of shapes that are being cooked.
    #[must_use]
    pub fn cooking(&self) -> usize {
        self.cooking.len()
    }

    /// Whether no collider waits and no shape is being cooked.
    #[must_use]
    pub fn is_idle(&self) -> bool {
        self.waiting.is_empty() && self.cooking.is_empty()
    }

    /// Starts to cook a shape, unless it is cooked or being cooked.
    fn start(&mut self, key: &Key, models: &Assets<Model>) {
        if self.cooked.contains_key(key) || self.cooking.contains_key(key) {
            return;
        }
        let Some(model) = models.share(key.model) else {
            return;
        };
        let seen = models.outdated();
        let job = Job {
            key: key.clone(),
            seen,
            model,
        };
        match self.cooks.send(job) {
            Some(done) => {
                self.keep(done);
            }
            None => {
                self.cooking.insert(key.clone(), seen);
            }
        }
    }
}

/// What the system reads: the models and their names.
type Models<'w> = (Res<'w, Assets<Model>>, Res<'w, AssetNames>);

/// The colliders, with the handles of the models that they can be made from.
type Colliders<'w, 's> = Query<
    'w,
    's,
    (
        Entity,
        &'static mut Collider,
        Option<&'static MeshAssets>,
        Option<&'static ColliderAssets>,
    ),
>;

/// What changed since the last frame: colliders, and the models that entities draw.
type Changes<'w, 's> = (
    Query<'w, 's, (Entity, &'static Collider), Changed<Collider>>,
    Query<'w, 's, Entity, Changed<MeshAssets>>,
    RemovedComponents<'w, 's, MeshAssets>,
);

/// Notes the colliders that wait for a model since the last frame, and the entities that
/// draw another model or none. It runs in the phase `Derive`, before
/// [`make_model_colliders`].
pub(crate) fn note_model_colliders(
    mut work: ResMut<ModelColliders>,
    (changed, drawn, mut undrawn): Changes<'_, '_>,
) {
    let waiting = changed.iter().filter(|(_, collider)| waits(collider));
    let waiting: Vec<Entity> = waiting.map(|(entity, _)| entity).collect();
    let redrawn: Vec<Entity> = drawn.iter().chain(undrawn.read()).collect();
    if !waiting.is_empty() {
        work.waiting.extend(waiting);
    }
    if !redrawn.is_empty() {
        work.redrawn.extend(redrawn);
    }
}

/// Gives each collider that waits for a model the shape cooked from it, once the model is
/// loaded and the shape is cooked. It runs in the phase `Derive`, after the assets were
/// loaded.
///
/// A model that failed gives no shape, and no log line of its own: the loader has written
/// one for the file. A model without the mesh, a mesh without a triangle and an entity
/// without a model give no shape, and a warning, once for each change of the collider.
pub(crate) fn make_model_colliders(
    mut work: ResMut<ModelColliders>,
    (models, names): Models<'_>,
    mut colliders: Colliders<'_, '_>,
) {
    if !work.redrawn.is_empty() {
        let redrawn = std::mem::take(&mut work.redrawn);
        let forgot = redrawn
            .into_iter()
            .filter(|e| forget_drawn_model(&mut colliders, *e));
        let forgot: Vec<Entity> = forgot.collect();
        work.waiting.extend(forgot);
    }
    // The resource is written only when there is something to do.
    if work.seen != models.outdated() {
        follow::look(&mut work, &models, &colliders);
    }
    let late = work.cooks.pending() > 0 && work.take_finished(&models);
    if !work.waiting.is_empty() || !work.renewing.is_empty() {
        make_all(&mut work, (&models, &names), &mut colliders);
    }
    if late {
        follow::cook_again(&mut work, &models, &colliders);
    }
}

/// Gives a shape to each collider that waits or is to be renewed, if its shape is cooked.
fn make_all(
    work: &mut ModelColliders,
    assets: (&Assets<Model>, &AssetNames),
    colliders: &mut Colliders<'_, '_>,
) {
    let mut entities: Vec<Entity> = work.waiting.union(&work.renewing).copied().collect();
    entities.sort_unstable();
    for entity in entities {
        if make(work, assets, colliders, entity) {
            work.waiting.remove(&entity);
        }
    }
}

/// Whether the shape of a collider is made from a model and waits.
fn waits(collider: &Collider) -> bool {
    matches!(collider.shape.model_state(), Some(ModelShapeState::Waiting))
}

/// The entity draws another model, or none. A collider that is made from the model that
/// the entity draws forgets its shape, and waits. Returns whether it does.
fn forget_drawn_model(colliders: &mut Colliders<'_, '_>, entity: Entity) -> bool {
    let Some((_, collider, _, _)) = colliders.get(entity) else {
        return false;
    };
    let from_drawn = collider
        .shape
        .model_shape()
        .is_some_and(|(shape, _)| shape.model.is_none());
    if !from_drawn {
        return false;
    }
    if !waits(collider) {
        if let Some((_, mut collider, _, _)) = colliders.get_mut(entity) {
            if let Some((shape, _)) = collider.shape.model_shape_mut() {
                shape.set_waiting();
            }
        }
    }
    true
}

/// What the collider of an entity asks for.
enum Request {
    /// Nothing: the entity has no collider made from a model, or it has its shape.
    Nothing,
    /// The handle of its own model file is not there yet.
    Wait,
    /// The shape of the model that the entity draws, and the entity draws none.
    NoModel { convex: bool },
    /// The shape of a model.
    Shape { model: Handle<Model>, key: Key },
}

/// What the collider of an entity asks for. `renew` is whether a shape that it has is of
/// data that its model no longer has.
fn request(colliders: &Colliders<'_, '_>, entity: Entity, renew: bool) -> Request {
    let Some((_, collider, drawn, own)) = colliders.get(entity) else {
        return Request::Nothing;
    };
    let Some((shape, convex)) = collider.shape.model_shape() else {
        return Request::Nothing;
    };
    if !renew && !matches!(shape.state(convex), ModelShapeState::Waiting) {
        return Request::Nothing;
    }
    let model = match (&shape.model, own, drawn) {
        (Some(_), Some(own), _) => own.model(),
        (None, _, Some(drawn)) => drawn.model(),
        (Some(_), None, _) => return Request::Wait,
        (None, _, None) => return Request::NoModel { convex },
    };
    let key = Key {
        model: model.id(),
        mesh: shape.mesh.clone(),
        convex,
    };
    Request::Shape { model, key }
}

/// Gives the collider of an entity its shape, or notes that it has none. Returns `false`
/// while the collider still waits.
fn make(
    work: &mut ModelColliders,
    (models, names): (&Assets<Model>, &AssetNames),
    colliders: &mut Colliders<'_, '_>,
    entity: Entity,
) -> bool {
    let renew = work.renewing.contains(&entity) && !work.waiting.contains(&entity);
    let (model, key) = match request(colliders, entity, renew) {
        Request::Nothing => {
            work.renewing.remove(&entity);
            return true;
        }
        Request::Wait => return false,
        Request::NoModel { convex } => {
            work.renewing.remove(&entity);
            return fail(colliders, entity, convex, "the entity draws no model");
        }
        Request::Shape { model, key } => (model, key),
    };
    match models.load_state(&model) {
        // New data is on its way, and a collider that has a shape keeps it. That is so also
        // when a game took the data out: the collider uses the model, so its file is read
        // again in the next frame (REQ-ASSET-030), and the model fails when there is none.
        LoadState::NotLoaded | LoadState::Loading => false,
        LoadState::Failed(_) if renew => follow::without_data(names, colliders, entity, &key),
        // The loader has written why, once for the file. The game can still give data.
        LoadState::Failed(_) => {
            work.renewing.insert(entity);
            give(colliders, entity, key.convex, None)
        }
        LoadState::Loaded => {
            work.start(&key, models);
            give_cooked(work, names, colliders, entity, &key)
        }
    }
}

/// Gives the shape of `key` when it is cooked. Returns `false` while it is being cooked.
fn give_cooked(
    work: &mut ModelColliders,
    names: &AssetNames,
    colliders: &mut Colliders<'_, '_>,
    entity: Entity,
    key: &Key,
) -> bool {
    let Some(cooked) = work.cooked.get(key) else {
        return false;
    };
    work.renewing.remove(&entity);
    match &cooked.result {
        Ok(cooked) => give(colliders, entity, key.convex, Some(cooked.clone())),
        Err(reason) => {
            let reason = format!("{reason}, in the model '{}'", name_of(names, key));
            fail(colliders, entity, key.convex, &reason)
        }
    }
}

/// The name of the model of a key, for the log.
fn name_of(names: &AssetNames, key: &Key) -> String {
    let name = names.name_of(key.model);
    name.map(ToString::to_string).unwrap_or_default()
}

/// Notes that the collider of an entity has no shape, with a warning.
fn fail(colliders: &mut Colliders<'_, '_>, entity: Entity, convex: bool, reason: &str) -> bool {
    log::warn!("the collider of the entity {entity:?} has no shape: {reason}");
    give(colliders, entity, convex, None)
}

/// Gives the collider of an entity its cooked shape, or `None` when it has none.
fn give(
    colliders: &mut Colliders<'_, '_>,
    entity: Entity,
    convex: bool,
    cooked: Option<CookedShape>,
) -> bool {
    let Some((_, mut collider, _, _)) = colliders.get_mut(entity) else {
        return true;
    };
    if let Some((shape, _)) = collider.shape.model_shape_mut() {
        match cooked {
            Some(cooked) => shape.set_cooked(cooked),
            None => shape.set_failed(convex),
        }
    }
    true
}
