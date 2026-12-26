//! A scene that a game asks for by its identity (REQ-ASSET-014, REQ-EDITOR-299).

use std::sync::Arc;

use vibe_core::ecs::World;

use super::{Ask, SceneRequest, SceneState, Scenes};
use crate::asset_identities::place_of_scene;
use crate::game::SceneSource;
use crate::scene::SceneError;

impl Scenes {
    /// The request as it is done: a scene that is named by its identity has its place now.
    /// `None` for a request that cannot be done, which has failed then.
    pub(super) fn accepted(
        &mut self,
        world: &World,
        request: SceneRequest,
        mut ask: Ask,
    ) -> Option<Ask> {
        if let Err(error) = self.place(world, &mut ask) {
            log::error!("The scene is not loaded: {error}");
            self.note(request, SceneState::Failed(Arc::new(error)));
            return None;
        }
        (!self.refused(world, request, &ask)).then_some(ask)
    }

    fn place(&self, world: &World, ask: &mut Ask) -> Result<(), SceneError> {
        let (Ask::Load(SceneSource::File(scene))
        | Ask::LoadInBackground(SceneSource::File(scene))
        | Ask::Change(SceneSource::File(scene))
        | Ask::ChangeInBackground(SceneSource::File(scene))) = ask
        else {
            return Ok(());
        };
        *scene = place_of_scene(world, std::mem::take(scene), self.pack.is_some())?;
        Ok(())
    }
}
