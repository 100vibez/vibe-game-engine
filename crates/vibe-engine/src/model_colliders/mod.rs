//! Colliders whose shape is made from a mesh of a model (REQ-PHYS-025 to REQ-PHYS-028).
//!
//! A `Collider` with `ColliderShape::ModelTriMesh` or `ColliderShape::ModelConvexHull`
//! names a model: its own file, or the model that the `Mesh` of the entity draws. When the
//! model is loaded, the shape is cooked on a thread, and given to the component. Physics
//! makes the collider from it in the next fixed step. Until then the shape waits, and the
//! body of the entity does not move.
//!
//! The entities with the same model, mesh and kind share one cooked shape. A shape is kept
//! while its model is loaded.

// A system takes its parameters by value.
#![allow(clippy::needless_pass_by_value)]

mod cook;
pub(crate) mod geometry;
pub use geometry::cook_model_collider;

use std::collections::{HashMap, HashSet};

use vibe_assets::{AssetNames, Assets, GltfScene, Handle, LoadState};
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
    /// The shapes that are cooked, or why they cannot be.
    cooked: HashMap<Key, Result<CookedShape, String>>,
    /// The shapes that are being cooked.
    cooking: HashSet<Key>,
    /// The entities that draw another model, or none, since the last frame.
    redrawn: Vec<Entity>,
    cooks: Cooks,
}
vibe_core::resource!(ModelColliders);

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

    /// Takes the shapes that the thread has finished.
    fn take_finished(&mut self) {
        for done in self.cooks.finished() {
            self.cooking.remove(&done.key);
            self.cooked.insert(done.key, done.result);
        }
    }

    /// Whether a shape is kept whose model is no longer loaded.
    fn has_unloaded(&self, models: &Assets<GltfScene>) -> bool {
        !self.cooked.keys().all(|key| is_loaded(models, key))
    }

    /// Forgets the shapes of the models that are no longer loaded.
    fn forget_unloaded(&mut self, models: &Assets<GltfScene>) {
        self.cooked.retain(|key, _| is_loaded(models, key));
    }

    /// Starts to cook a shape, unless it is cooked or being cooked.
    fn start(&mut self, key: &Key, models: &Assets<GltfScene>) {
        if self.cooked.contains_key(key) || self.cooking.contains(key) {
            return;
        }
        let Some(model) = models.share(key.model) else {
            return;
        };
        let job = Job {
            key: key.clone(),
            model,
        };
        match self.cooks.send(job) {
            Some(done) => {
                self.cooked.insert(done.key, done.result);
            }
            None => {
                self.cooking.insert(key.clone());
            }
        }
    }
}

fn is_loaded(models: &Assets<GltfScene>, key: &Key) -> bool {
    models.load_state(&Handle::new(key.model)) == LoadState::Loaded
}

/// What the system reads: the models and their names.
type Models<'w> = (Res<'w, Assets<GltfScene>>, Res<'w, AssetNames>);

/// The colliders, with the handles of the models that they can be made from.
type Colliders<'w, 's> = Query<
    'w,
    's,
    (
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
    if work.cooks.pending() > 0 {
        work.take_finished();
    }
    if work.has_unloaded(&models) {
        work.forget_unloaded(&models);
    }
    if work.waiting.is_empty() {
        return;
    }
    let mut waiting: Vec<Entity> = work.waiting.iter().copied().collect();
    waiting.sort_unstable();
    for entity in waiting {
        let made = make(&mut work, (&models, &names), &mut colliders, entity);
        if made {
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
    let Some((collider, _, _)) = colliders.get(entity) else {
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
        if let Some((mut collider, _, _)) = colliders.get_mut(entity) {
            if let Some((shape, _)) = collider.shape.model_shape_mut() {
                shape.set_waiting();
            }
        }
    }
    true
}

/// What the collider of an entity asks for.
enum Request {
    /// Nothing: the entity has no collider made from a model, or it does not wait.
    Nothing,
    /// The handle of its own model file is not there yet.
    Wait,
    /// The shape of the model that the entity draws, and the entity draws none.
    NoModel { convex: bool },
    /// The shape of a model.
    Shape { model: Handle<GltfScene>, key: Key },
}

fn request(colliders: &Colliders<'_, '_>, entity: Entity) -> Request {
    let Some((collider, drawn, own)) = colliders.get(entity) else {
        return Request::Nothing;
    };
    let Some((shape, convex)) = collider.shape.model_shape() else {
        return Request::Nothing;
    };
    if !matches!(shape.state(convex), ModelShapeState::Waiting) {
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
    (models, names): (&Assets<GltfScene>, &AssetNames),
    colliders: &mut Colliders<'_, '_>,
    entity: Entity,
) -> bool {
    let (model, key) = match request(colliders, entity) {
        Request::Nothing => return true,
        Request::Wait => return false,
        Request::NoModel { convex } => {
            return fail(colliders, entity, convex, "the entity draws no model");
        }
        Request::Shape { model, key } => (model, key),
    };
    match models.load_state(&model) {
        LoadState::NotLoaded | LoadState::Loading => false,
        // The loader has written why, once for the file.
        LoadState::Failed(_) => give(colliders, entity, key.convex, None),
        LoadState::Loaded => {
            work.start(&key, models);
            give_cooked(work, names, colliders, entity, &key)
        }
    }
}

/// Gives the shape of `key` when it is cooked. Returns `false` while it is being cooked.
fn give_cooked(
    work: &ModelColliders,
    names: &AssetNames,
    colliders: &mut Colliders<'_, '_>,
    entity: Entity,
    key: &Key,
) -> bool {
    match work.cooked.get(key) {
        None => false,
        Some(Ok(cooked)) => give(colliders, entity, key.convex, Some(cooked.clone())),
        Some(Err(reason)) => {
            let name = names.name_of(key.model).map(ToString::to_string);
            let reason = format!("{reason}, in the model '{}'", name.unwrap_or_default());
            fail(colliders, entity, key.convex, &reason)
        }
    }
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
    let Some((mut collider, _, _)) = colliders.get_mut(entity) else {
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
