//! Removal requests and exclusion of a packed entry until its last unit leaves.

use super::{name_in_pack, Ask, ReadScene, SceneRequest, SceneState, Scenes};
use crate::game::SceneSource;
use crate::scene::{EntityIdMap, SceneError, SceneHandle, SceneSpawner};
use std::sync::Arc;
use vibe_assets::AssetPath;
use vibe_core::ecs::World;

impl Scenes {
    /// Requests removal of a loaded packed scene under the shared unit budget.
    /// Returns false without queuing anything for any other scene or if already
    /// queued for removal. Wait for [`SceneState::Removed`] before reloading
    /// the entry. An ordinary [`Self::remove`] finishes the removal at once
    /// in the next request phase.
    #[must_use]
    pub fn remove_gradually(&mut self, scene: SceneRequest) -> bool {
        let queued = self
            .asked
            .iter()
            .any(|(id, ask)| *id == scene && matches!(ask, Ask::Remove | Ask::Gradual));
        if queued || !self.state(scene).is_loaded() || !self.entries.contains_key(&scene) {
            return false;
        }
        self.asked.push((scene, Ask::Gradual));
        true
    }

    /// Starts a gradual removal of a scene that is loaded.
    pub(super) fn start_removal(&mut self, world: &mut World, request: SceneRequest) {
        if let SceneState::Loaded(handle) = self.state(request) {
            self.note(request, SceneState::Removing(handle));
            crate::scene_settings::note_leaving(world, handle);
            crate::open_worlds::queue_scene(world, request, handle);
        }
    }

    /// The spawns of the scenes that a change asked for as `request` removes at its
    /// handover: those loaded or draining that were asked for before it.
    pub(crate) fn replaced_by(
        &self,
        request: SceneRequest,
    ) -> impl Iterator<Item = SceneHandle> + '_ {
        let before = self.replacing().into_iter().filter(move |id| *id < request);
        before.filter_map(|id| match self.in_world(id) {
            SceneState::Loaded(handle) | SceneState::Removing(handle) => Some(handle),
            _ => None,
        })
    }

    /// Notes that a request still in the background was dropped by a later change.
    pub(crate) fn forget(&mut self, request: SceneRequest) {
        self.entries.remove(&request);
        self.states.insert(request, SceneState::Removed);
    }

    pub(super) fn replacing(&self) -> Vec<SceneRequest> {
        let mut loaded = self.all_in_world();
        loaded.extend(self.draining().map(|(id, _)| id));
        loaded
    }

    fn draining(&self) -> impl Iterator<Item = (SceneRequest, SceneHandle)> + '_ {
        self.states.iter().filter_map(|(id, state)| match state {
            SceneState::Removing(handle) => Some((*id, *handle)),
            _ => None,
        })
    }

    // An immediate change can reuse IDs. Keep independently draining entities
    // alive until spawn succeeds: a conflict with a game-owned ID can still
    // fail after the file passed validation. No systems run in this interval.
    pub(super) fn replace(
        &mut self,
        world: &mut World,
        scene: ReadScene,
    ) -> Result<SceneHandle, SceneError> {
        self.remove_all(world);
        let draining: Vec<_> = self.draining().collect();
        let mut released = EntityIdMap::new();
        for (_, handle) in &draining {
            release_ids(world, *handle, &mut released);
        }
        let spawned = scene.spawn(world);
        if spawned.is_ok() {
            for (id, _) in draining {
                self.remove_now(world, id);
            }
        } else if let Some(mut ids) = world.get_resource_mut::<EntityIdMap>() {
            ids.extend(released);
        }
        spawned
    }

    pub(super) fn refused(&mut self, world: &World, request: SceneRequest, ask: &Ask) -> bool {
        let (Ask::Load(from)
        | Ask::LoadInBackground(from)
        | Ask::Change(from)
        | Ask::ChangeInBackground(from)) = ask
        else {
            return false;
        };
        let (Some(_), SceneSource::File(path)) = (&self.pack, from) else {
            return false;
        };
        let name = AssetPath::new(name_in_pack(world, path).to_string_lossy());
        let removing = self.entries.iter().any(|(id, entry)| {
            entry == &name && matches!(self.state(*id), SceneState::Removing(_))
        });
        if removing && !matches!(ask, Ask::Change(_)) {
            let why = format!("scene '{}' is being removed", name.as_str());
            log::error!("The scene is not loaded: {why}");
            self.note(
                request,
                SceneState::Failed(Arc::new(SceneError::RuntimeScene(why))),
            );
            return true;
        }
        self.entries.insert(request, name);
        false
    }
}

fn release_ids(world: &mut World, handle: SceneHandle, released: &mut EntityIdMap) {
    let alive = SceneSpawner::entities(world, handle).unwrap_or_default();
    let Some(mut ids) = world.get_resource_mut::<EntityIdMap>() else {
        return;
    };
    for entity in alive {
        let Some(id) = ids.remove_by_entity(entity) else {
            continue;
        };
        released.insert(id, entity);
    }
}
