//! Scenes that a game asked to be loaded in the background (REQ-SCENE-044): a scene of the
//! pack that is not a world is read on the thread that reads the parts of worlds, and its
//! units are put into the running world within the budget that worlds have. A change of
//! scene in the background is such a scene, which takes the place of the scenes that were
//! asked for before it when its last unit is there (REQ-SCENE-045).
//!
//! [`Scenes`] has the requests and their states. What is on its way is kept here, with
//! the thread and the budget.

use std::path::PathBuf;
use std::sync::Arc;

use vibe_core::ecs::World;

use super::holding;
use super::parts::Part;
use super::reading::{ReadId, ReadScene, What};
use super::staging::{Advance, SceneHandovers, Staging};
use super::text::TextRead;
use super::Worlds;
use crate::frame_trace::{self, TraceEvent};
use crate::scene::{RuntimeEntity, SceneDocument, SceneError, SceneHandle, SceneSpawner};
use crate::scene_settings::{insert_settings_of, SettingsOf};
use crate::scenes::{SceneRequest, SceneState, Scenes};

/// A scene on its way into the running world.
pub(super) struct SceneOnItsWay {
    /// The name of the scene in the pack, or of its file.
    name: String,
    part: Part,
    /// The entities that carry a setting of the scene. The settings become resources when
    /// the last unit is in the running world.
    settings: Vec<RuntimeEntity>,
    /// Whether the scene is a change of scene: the scenes that were asked for before it
    /// are removed when it is handed over.
    alone: bool,
    /// For a change: the destination is staged until one handover (ADR-0166).
    staging: Option<Staging>,
    /// The text scene it was built from, kept as a resource once it is loaded.
    document: Option<Box<SceneDocument>>,
}

impl SceneOnItsWay {
    /// Whether the scene was read and has units that wait.
    pub fn is_putting(&self) -> bool {
        matches!(self.part, Part::Putting(_))
    }
}

/// Gives the scene `name` of the pack of the game to the thread, for a request of
/// [`Scenes`]. With `alone` the request is a change of scene. Says whether it did: a game
/// without a pack has no thread for it.
pub(crate) fn load_in_background(
    world: &mut World,
    request: SceneRequest,
    name: PathBuf,
    alone: bool,
) -> bool {
    let Some(mut worlds) = world.get_resource_mut::<Worlds>() else {
        return false;
    };
    let Some(pack) = worlds.pack.clone() else {
        return false;
    };
    let name_of = name.to_string_lossy().into_owned();
    let read = worlds.reader.send(&pack, What::Scene(name));
    worlds
        .scenes
        .insert(request, SceneOnItsWay::new(name_of, read, alone));
    true
}

/// Starts to read a text scene on the thread, for a load or a change in the background of
/// a game without a pack, or of a scene that is not in the pack (ADR-0166, decision 1).
pub(crate) fn load_text_in_background(
    world: &mut World,
    request: SceneRequest,
    name: String,
    text: TextRead,
    alone: bool,
) -> bool {
    let Some(mut worlds) = world.get_resource_mut::<Worlds>() else {
        return false;
    };
    let read = worlds.reader.send_text(text);
    worlds
        .scenes
        .insert(request, SceneOnItsWay::new(name, read, alone));
    true
}

impl SceneOnItsWay {
    fn new(name: String, read: ReadId, alone: bool) -> Self {
        Self {
            name,
            part: Part::Reading(read),
            settings: Vec::new(),
            alone,
            staging: alone.then(Staging::new),
            document: None,
        }
    }
}

/// Drops a scene that is on its way: its units that are in the running world are removed,
/// and the others never appear. Says whether the request was on its way.
pub(crate) fn drop_from_background(world: &mut World, request: SceneRequest) -> bool {
    let worlds = world.get_resource_mut::<Worlds>();
    let Some(mut scene) = worlds.and_then(|mut worlds| worlds.scenes.remove(&request)) else {
        return false;
    };
    scene.part.remove(world);
    true
}

/// The requests of the scenes that are on their way, in the order in which they were made.
pub(crate) fn in_background(world: &World) -> Vec<SceneRequest> {
    let worlds = world.get_resource::<Worlds>();
    worlds.map_or_else(Vec::new, |worlds| worlds.scenes.keys().copied().collect())
}

impl Worlds {
    /// Takes a scene that the thread has read: its units wait from now on to be put into
    /// the running world. A read of a scene that was dropped since is passed over.
    pub(super) fn scene_was_read(
        &mut self,
        world: &mut World,
        id: ReadId,
        read: Result<ReadScene, SceneError>,
    ) {
        let is_it =
            |scene: &SceneOnItsWay| matches!(scene.part, Part::Reading(known) if known == id);
        let found = self.scenes.iter().find(|(_, scene)| is_it(scene));
        let Some(request) = found.map(|(request, _)| *request) else {
            return;
        };
        match read {
            Ok(read) => {
                let scene = self.scenes.get_mut(&request);
                if let Some(scene) = scene {
                    let name = &scene.name;
                    read.warnings
                        .iter()
                        .for_each(|w| log::warn!("Scene '{name}': {w}"));
                    scene.part = Part::read(read.units);
                    scene.settings = read.settings;
                    scene.document = read.document;
                }
                frame_trace::note(world, TraceEvent::Read(request));
            }
            Err(error) => {
                self.scenes.remove(&request);
                fail(world, request, Arc::new(error));
            }
        }
    }

    /// Puts one unit of a scene into the running world. Says whether the scene has more.
    /// With its last unit the request is loaded. A unit that cannot be spawned fails the
    /// request, and what is in the running world of the scene is removed.
    pub(super) fn put_unit_of_scene(&mut self, world: &mut World, request: SceneRequest) -> bool {
        let Some(scene) = self.scenes.get_mut(&request) else {
            return false;
        };
        let staged = scene.staging.as_mut().map(|staging| &mut staging.ids);
        let unit = scene
            .part
            .put_next_into(world, "Scene", &scene.name, staged);
        if let Some(staging) = &mut scene.staging {
            staging.put(world, request, &unit);
        }
        let put = match &scene.part {
            Part::Putting(_) => return true,
            Part::Loaded(_) if scene.staging.is_some() => {
                scene.staging.as_mut().map(Staging::all_put);
                frame_trace::note(world, TraceEvent::LastUnitPut(request));
                return false;
            }
            Part::Loaded(spawn) => Ok(*spawn),
            Part::Failed(error) => Err(Arc::clone(error)),
            Part::NotLoaded | Part::Reading(_) | Part::Removing(_) => return false,
        };
        let Some(scene) = self.scenes.remove(&request) else {
            return false;
        };
        match put {
            Ok(spawn) => self.scene_is_loaded(world, request, &scene, spawn),
            Err(error) => fail(world, request, error),
        }
        false
    }

    /// The last unit of a scene is in the running world: a change of scene takes the
    /// place of the scenes before it, the settings of the scene become resources, and the
    /// request is loaded.
    fn scene_is_loaded(
        &self,
        world: &mut World,
        request: SceneRequest,
        scene: &SceneOnItsWay,
        spawn: SceneHandle,
    ) {
        if scene.alone {
            remove_scenes_before(world, request);
        }
        let entities = SceneSpawner::entities(world, spawn).map_or(0, |all| all.len());
        log::info!(
            "Spawned {entities} entities from the runtime scene '{}'",
            scene.name
        );
        let (of, open) = (SettingsOf::Scene(spawn), self.open_requests());
        for warning in insert_settings_of(world, &scene.settings, of, &open) {
            log::warn!("Scene '{}': {warning}", scene.name);
        }
        if let Some(document) = &scene.document {
            world.insert_resource((**document).clone());
        }
        note(world, request, SceneState::Loaded(spawn));
    }

    /// Moves each staged change on by a frame, and hands over those that are ready
    /// (ADR-0166, decision 4).
    pub(super) fn advance_staged(&mut self, world: &mut World) {
        let staged: Vec<(SceneRequest, SceneHandle)> = self
            .scenes
            .iter()
            .filter(|(_, scene)| scene.staging.is_some())
            .filter_map(|(request, scene)| match scene.part {
                Part::Loaded(spawn) => Some((*request, spawn)),
                _ => None,
            })
            .collect();
        for (request, spawn) in staged {
            self.advance_one(world, request, spawn);
        }
    }

    fn advance_one(&mut self, world: &mut World, request: SceneRequest, spawn: SceneHandle) {
        let scene = self.scenes.get_mut(&request);
        let Some(staging) = scene.and_then(|scene| scene.staging.as_mut()) else {
            return;
        };
        match staging.advance(world, request, spawn) {
            Advance::Wait => {}
            Advance::Fail(error) => self.fail_staged(world, request, error),
            Advance::HandOver => self.hand_over(world, request, spawn),
        }
    }

    fn fail_staged(&mut self, world: &mut World, request: SceneRequest, error: SceneError) {
        if let Some(mut scene) = self.scenes.remove(&request) {
            scene.part.remove(world);
        }
        fail(world, request, Arc::new(error));
    }

    /// Drops the scenes asked for before `request` that are still on their way: a change
    /// that waits for its assets can be overtaken by a later one, which then stays alone.
    fn drop_earlier(&mut self, world: &mut World, request: SceneRequest) {
        let earlier: Vec<SceneRequest> = self
            .scenes
            .keys()
            .filter(|r| **r < request)
            .copied()
            .collect();
        for dropped in earlier {
            if let Some(mut scene) = self.scenes.remove(&dropped) {
                scene.part.remove(world);
            }
            if let Some(mut scenes) = world.get_resource_mut::<Scenes>() {
                scenes.forget(dropped);
            }
        }
    }

    fn hand_over(&mut self, world: &mut World, request: SceneRequest, spawn: SceneHandle) {
        let Some(mut scene) = self.scenes.remove(&request) else {
            return;
        };
        // Nothing is removed before it is sure that the ids of the change can be live.
        if let Some(clash) = scene.staging.as_ref().and_then(|s| s.clash(world, request)) {
            scene.part.remove(world);
            fail(world, request, Arc::new(clash));
            return;
        }
        self.drop_earlier(world, request);
        remove_scenes_before(world, request);
        let staging = scene.staging.take();
        if let Some(Err(error)) = staging.map(|staging| staging.hand_over(world)) {
            scene.part.remove(world);
            fail(world, request, Arc::new(error));
            return;
        }
        scene.alone = false;
        SceneHandovers::count(world);
        self.scene_is_loaded(world, request, &scene, spawn);
        frame_trace::note(world, TraceEvent::HandedOver(request));
        holding::begin(world, request);
    }
}

/// Removes every scene that was asked for before `request` and is loaded now. Those still
/// on their way were dropped just before ([`Worlds::drop_earlier`]).
fn remove_scenes_before(world: &mut World, request: SceneRequest) {
    if let Some(mut scenes) = world.remove_resource::<Scenes>() {
        scenes.remove_loaded_before(world, request);
        world.insert_resource(scenes);
    }
}

/// Writes that a scene is not loaded to the log, once, and to its request.
fn fail(world: &mut World, request: SceneRequest, error: Arc<SceneError>) {
    log::error!("The scene is not loaded: {error}");
    note(world, request, SceneState::Failed(error));
}

fn note(world: &mut World, request: SceneRequest, state: SceneState) {
    if let Some(mut scenes) = world.get_resource_mut::<Scenes>() {
        scenes.note(request, state);
    }
}
