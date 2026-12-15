//! The edits of the scene that the editor sends while the game plays in its Viewport
//! (REQ-CORE-021, REQ-CORE-022, REQ-CORE-023, ADR-0115, ADR-0120).

use std::collections::HashSet;

use uuid::Uuid;
use vibe_core::ecs::World;
use vibe_scene::{EditProblem, SceneEdit, SceneHandle, SceneSpawner};

use crate::scene_settings::apply_edited_settings;
use crate::scenes::{SceneState, Scenes};

/// What the loop keeps of the edits: those that came before the game's scene was there, and
/// the entities whose absence was told.
#[derive(Default)]
pub(super) struct Edits {
    /// Whether the app ran a frame, so that the scene of Play is spawned.
    started: bool,
    /// The edits that came before the first frame, in their order.
    waiting: Vec<SceneEdit>,
    /// The entities that an edit named and the world did not have: told once each.
    missing: HashSet<Uuid>,
}

impl Edits {
    /// Puts `edit` on the world, or keeps it until the first frame has spawned the scene.
    /// Gives the warnings that it wrote.
    pub(super) fn receive(&mut self, world: &mut World, edit: SceneEdit) -> Vec<String> {
        if !self.started {
            self.waiting.push(edit);
            return Vec::new();
        }
        self.apply(world, &edit)
    }

    /// After a frame: the first puts the edits that waited on the world. Gives the warnings
    /// that it wrote.
    pub(super) fn frame_ran(&mut self, world: &mut World) -> Vec<String> {
        if self.started {
            return Vec::new();
        }
        self.started = true;
        let waiting = std::mem::take(&mut self.waiting);
        waiting
            .iter()
            .flat_map(|edit| self.apply(world, edit))
            .collect()
    }

    /// Puts `edit` on the world, the entities that it adds into the spawn of the scene of
    /// Play and its settings of the scene into the resources (REQ-CORE-023), and writes what it could not put there to the log as a warning, which the
    /// editor shows in its Console. An entity that the world does not have is told once.
    /// Gives the warnings.
    fn apply(&mut self, world: &mut World, edit: &SceneEdit) -> Vec<String> {
        let mut told = Vec::new();
        let into = spawn_of_play(world);
        for warning in SceneSpawner::apply_edit(world, edit, into) {
            let missing = warning.problem == EditProblem::NotInWorld;
            if missing && !self.missing.insert(warning.entity) {
                continue;
            }
            told.push(warning.to_string());
        }
        let settings = apply_edited_settings(world, &edit.settings);
        told.extend(settings.iter().map(ToString::to_string));
        for line in &mut told {
            *line = format!("An edit of the scene: {line}");
            log::warn!("{line}");
        }
        told
    }
}

/// The spawn of the scene of Play: the scene that was given to the game, while it is loaded.
fn spawn_of_play(world: &World) -> Option<SceneHandle> {
    let scenes = world.get_resource::<Scenes>()?;
    match scenes.state(scenes.initial()?) {
        SceneState::Loaded(handle) => Some(handle),
        _ => None,
    }
}
