//! A change of scene whose scene is in the world and whose picture is not shown yet
//! (ADR-0166, amendment of 2026-12-22). For the game its request is still loading; for the
//! engine it is loaded, so that a later change and a removal take it away as any other.

use super::{SceneRequest, SceneState, Scenes};

impl Scenes {
    /// Whether the scene of a request is in the world and the scenes that it replaces are
    /// gone. After a change in the background that is some frames before the request is
    /// [`SceneState::Loaded`], while the picture of the scene before is still shown. A game
    /// that makes the camera of a scene itself makes it as soon as this is true, so that the
    /// scene is prepared for the view that the player will see. A change that is removed after
    /// this leaves no scene.
    #[must_use]
    pub fn has_taken_over(&self, request: SceneRequest) -> bool {
        self.in_world(request).is_loaded()
    }

    /// Sets the change whose picture is not shown yet.
    pub(crate) fn hold(&mut self, request: Option<SceneRequest>) {
        self.held = request;
    }

    /// Whether the scene of a request is in the world and its picture is not shown yet.
    pub(crate) fn is_held(&self, request: SceneRequest) -> bool {
        self.held == Some(request) && self.in_world(request).is_loaded()
    }

    /// What became of a request, with a held change as loaded.
    pub(super) fn in_world(&self, request: SceneRequest) -> SceneState {
        let state = self.states.get(&request).cloned();
        state.unwrap_or(SceneState::Removed)
    }

    /// The requests whose scenes are in the world, with a held change, in their order.
    pub(super) fn all_in_world(&self) -> Vec<SceneRequest> {
        let loaded = self.states.iter().filter(|(_, state)| state.is_loaded());
        let mut loaded: Vec<SceneRequest> = loaded.map(|(request, _)| *request).collect();
        loaded.sort_unstable();
        loaded
    }
}
