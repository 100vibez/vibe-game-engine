//! What the demo is doing: showing the title, playing a level, paused, loading the next
//! scene, showing why a scene did not load (REQ-DEMO-004, REQ-DEMO-005), or showing the End
//! (REQ-DEMO-017).
//!
//! The gameplay systems of the demo run only while it plays ([`Mode::plays`]), and the
//! physics is held still in every other mode (`hold_still`). A pause therefore keeps the
//! poses, velocities, held object, puzzle state and timers of the level, and a resume does
//! not catch up on the paused time: the fixed steps of the pause are not replayed.

use vibe_engine::physics::PhysicsConfig;
use vibe_engine::prelude::*;

use crate::change::SceneChanges;

/// What the demo is doing. A resource.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mode {
    /// Before the first frame: the start scene decides between the title and a level.
    #[default]
    Starting,
    /// The title over the moving view of the Courtyard, with Start and Quit.
    Title,
    /// A level is played.
    Playing,
    /// The pause menu over a level that is held still.
    Paused,
    /// A change of scene is under way; the loading view is shown.
    Loading,
    /// A change of scene failed; its reason is shown with Retry, Main menu and Quit.
    Failed,
    /// The End: thanks and credits, with the way back to the title (REQ-DEMO-017).
    Ending,
}
vibe_engine::resource!(Mode);

impl Mode {
    /// Whether the gameplay of the level runs: the player, carrying, plates, doors,
    /// platforms, lamps and exits.
    #[must_use]
    pub fn plays(self) -> bool {
        self == Self::Playing
    }
}

/// Decides the first mode at startup: the title when the game starts on it
/// ([`SceneChanges::starting_in`]), and a level otherwise, as for a direct start, a scene
/// the editor plays or a game made without [`crate::game`].
pub(crate) fn start_in_scene(mut mode: ResMut<Mode>, changes: Res<SceneChanges>) {
    if *mode != Mode::Starting {
        return;
    }
    *mode = if changes.starts_on_title() {
        Mode::Title
    } else {
        Mode::Playing
    };
}

/// Holds the physics still in every mode but [`Mode::Playing`]. Bodies keep their poses and
/// velocities, and a character its place.
pub(crate) fn hold_still(mode: Res<Mode>, mut config: ResMut<PhysicsConfig>) {
    let still = !mode.plays();
    if config.paused != still {
        config.paused = still;
    }
}
