//! The edits of the scene that the editor sends while the game plays in its Viewport
//! (REQ-CORE-021, REQ-CORE-022, REQ-CORE-023, ADR-0115, ADR-0120), and its restarts of the
//! scene (REQ-CORE-025).

use std::collections::HashSet;
use std::time::{Duration, Instant};

use uuid::Uuid;
use vibe_core::ecs::{Entity, World};
use vibe_physics::{RigidBodyType, Velocity};
use vibe_scene::{EditProblem, EntityIdMap, SceneDocument, SceneEdit, SceneHandle, SceneSpawner};

use crate::scene_settings::apply_edited_settings;
use crate::scenes::{restart_initial_scene, SceneState, Scenes};

/// What waits for the game's first frame.
enum Waiting {
    Edit(SceneEdit),
    Restart(Box<SceneDocument>),
}

/// What the loop keeps of the edits: those that came before the game's scene was there, and
/// the entities whose absence was told.
#[derive(Default)]
pub(super) struct Edits {
    /// Whether the app ran a frame, so that the scene of Play is spawned.
    started: bool,
    /// The edits and restarts that came before the first frame, in their order.
    waiting: Vec<Waiting>,
    /// The entities that an edit named and the world did not have: told once each.
    missing: HashSet<Uuid>,
}

impl Edits {
    /// Puts `edit` on the world, or keeps it until the first frame has spawned the scene.
    /// Gives the warnings that it wrote.
    pub(super) fn receive(&mut self, world: &mut World, edit: SceneEdit) -> Vec<String> {
        if !self.started {
            self.waiting.push(Waiting::Edit(edit));
            return Vec::new();
        }
        self.apply(world, &edit)
    }

    /// Spawns `scene` in place of the scene of Play (REQ-CORE-025), or keeps it until the
    /// first frame has spawned the scene, in place of the edits that came before it. Gives
    /// how long the game took to remove the spawn and spawn the scene again, when it did so
    /// now and the scene could be spawned.
    pub(super) fn restart(&mut self, world: &mut World, scene: SceneDocument) -> Option<Duration> {
        if !self.started {
            self.waiting.clear();
            self.waiting.push(Waiting::Restart(Box::new(scene)));
            return None;
        }
        self.restart_now(world, scene)
    }

    /// After a frame: the first puts the edits and restarts that waited on the world. Gives
    /// the warnings that it wrote.
    pub(super) fn frame_ran(&mut self, world: &mut World) -> Vec<String> {
        if self.started {
            return Vec::new();
        }
        self.started = true;
        let mut told = Vec::new();
        for waiting in std::mem::take(&mut self.waiting) {
            match waiting {
                Waiting::Edit(edit) => told.extend(self.apply(world, &edit)),
                Waiting::Restart(scene) => {
                    self.restart_now(world, *scene);
                }
            }
        }
        told
    }

    /// Removes the spawn of the scene of Play and spawns `scene` in its place, and writes
    /// to the log how long it took, or why the scene could not be spawned.
    fn restart_now(&mut self, world: &mut World, scene: SceneDocument) -> Option<Duration> {
        let start = Instant::now();
        let name = scene.name.clone();
        let restarted = restart_initial_scene(world, scene);
        let took = start.elapsed();
        // The world has the scene's entities anew: an entity that was missing may be back.
        self.missing.clear();
        match restarted {
            Ok(handle) => {
                let entities = SceneSpawner::entities(world, handle).map_or(0, |all| all.len());
                let ms = took.as_secs_f64() * 1000.0;
                log::info!("Restarted the scene '{name}': {entities} entities in {ms:.1} ms");
                Some(took)
            }
            Err(error) => {
                log::warn!("The scene '{name}' cannot be restarted: {error}");
                None
            }
        }
    }

    /// Puts `edit` on the world, the entities that it adds into the spawn of the scene of
    /// Play and its settings of the scene into the resources (REQ-CORE-023), and writes what
    /// it could not put there to the log as a warning, which the editor shows in its
    /// Console. An entity that the world does not have is told once. Gives the warnings.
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
        stop_moved_bodies(world, edit);
        if let Some(spawn) = into {
            let settings = apply_edited_settings(world, &edit.settings, spawn);
            told.extend(settings.iter().map(ToString::to_string));
        } else if !edit.settings.is_empty() {
            let names: Vec<&str> = edit.settings.keys().map(String::as_str).collect();
            let names = names.join(", ");
            told.push(format!(
                "the scene of Play is not loaded, so {names} did not change"
            ));
        }
        for line in &mut told {
            *line = format!("An edit of the scene: {line}");
            log::warn!("{line}");
        }
        told
    }
}

/// Stops each moving body whose place the edit set: it is at rest where the edit put it, as a
/// body that a gizmo holds is, and does not fall faster at each frame of the drag
/// (REQ-CORE-027).
fn stop_moved_bodies(world: &mut World, edit: &SceneEdit) {
    let Some(ids) = world.get_resource::<EntityIdMap>() else {
        return;
    };
    let placed = edit.changed.iter().filter(|change| {
        change.position.is_some() || change.rotation.is_some() || change.scale.is_some()
    });
    let moved: Vec<Entity> = placed
        .filter_map(|change| ids.get_entity(change.id))
        .collect();
    for entity in moved {
        if world.get::<RigidBodyType>(entity) == Some(&RigidBodyType::Dynamic) {
            world.insert(entity, Velocity::default());
        }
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
