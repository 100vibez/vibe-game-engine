//! A change of scene staged inactive until one handover (ADR-0166, decisions 2 to 4).
//!
//! The units of the change are put with their own map of ids and start inactive, marked
//! [`Staged`]. Once the last unit is in and no staged entity waits for an asset, the staged
//! roots are asked to be on; at the next frame boundary they are, and in the next `Input`
//! the old scenes go, the ids become live and the request is loaded.

use std::collections::HashSet;

use uuid::Uuid;
use vibe_core::ecs::{Entity, World};

use crate::asset_marks::WaitingForAssets;
use crate::frame_trace::{self, TraceEvent};
use crate::scene::{EntityIdMap, InScene, SceneError, SceneHandle, SceneSpawner};
use crate::scenes::{SceneRequest, Scenes};

/// How often a change of scene was handed over in this world. The renderer forgets the bounced
/// light of the scene before when it goes up (ADR-0140).
#[derive(Debug, Default)]
pub(crate) struct SceneHandovers(u64);
vibe_core::resource!(SceneHandovers);

impl SceneHandovers {
    /// The number for `world`.
    pub fn of(world: &World) -> u64 {
        world.get_resource::<Self>().map_or(0, |count| count.0)
    }

    /// Counts one more.
    pub fn count(world: &mut World) {
        let next = Self(Self::of(world) + 1);
        world.insert_resource(next);
    }
}

/// An entity of a change of scene that is not shown yet. Until the handover it is inactive, and
/// its id is not in the `EntityIdMap` of the world; from then on it is active and drawn unseen. A game that runs systems while a change loads
/// leaves such entities alone (`Without<Staged>`). The engine adds and removes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Staged(pub SceneRequest);
vibe_core::component!(Staged);

/// Where a staged change is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    /// Units are still being put.
    Putting,
    /// The last unit is in; marks of assets are set after `Input`, so wait a frame.
    LastUnitPut,
    /// Waiting for the assets of staged entities.
    WaitingForAssets,
    /// The roots are asked to be on; the handover is in the next `Input`.
    TurningOn,
}

/// The state of a staged change.
pub(super) struct Staging {
    /// The ids of the staged entities.
    pub ids: EntityIdMap,
    /// The staged entities without a parent, which start inactive.
    roots: Vec<Entity>,
    step: Step,
}

/// What a staged change does in a frame.
pub(super) enum Advance {
    /// Nothing yet.
    Wait,
    /// Failed: the staged entities go.
    Fail(SceneError),
    /// Hand over now.
    HandOver,
}

impl Staging {
    pub fn new() -> Self {
        Self {
            ids: EntityIdMap::new(),
            roots: Vec::new(),
            step: Step::Putting,
        }
    }

    /// Marks the entities of a unit that was just put, and starts its roots inactive.
    pub fn put(&mut self, world: &mut World, request: SceneRequest, unit: &[(Uuid, Option<Uuid>)]) {
        for (id, parent) in unit {
            let Some(entity) = self.ids.get_entity(*id) else {
                continue;
            };
            world.insert(entity, Staged(request));
            if parent.is_none() {
                world.start_inactive(entity);
                self.roots.push(entity);
            }
        }
    }

    /// Notes that the last unit is in.
    pub fn all_put(&mut self) {
        if self.step == Step::Putting {
            self.step = Step::LastUnitPut;
        }
    }

    /// Moves the change on by a frame: waits for assets, checks the ids against what will
    /// stay, and turns the roots on.
    pub fn advance(
        &mut self,
        world: &mut World,
        request: SceneRequest,
        spawn: SceneHandle,
    ) -> Advance {
        if self.step != Step::Putting {
            super::holding::want_picture(world);
        }
        match self.step {
            Step::Putting => Advance::Wait,
            Step::LastUnitPut => {
                self.step = Step::WaitingForAssets;
                Advance::Wait
            }
            Step::WaitingForAssets => self.when_assets_are_in(world, request, spawn),
            Step::TurningOn => Advance::HandOver,
        }
    }

    fn when_assets_are_in(
        &mut self,
        world: &mut World,
        request: SceneRequest,
        spawn: SceneHandle,
    ) -> Advance {
        // An asset that failed does not hold the change (REQ-ASSET-007): the store of the
        // asset keeps the reason, and the scene plays without it, as after `Scenes::load`.
        let entities = SceneSpawner::entities(world, spawn).unwrap_or_default();
        if entities
            .iter()
            .any(|e| world.get::<WaitingForAssets>(*e).is_some())
        {
            return Advance::Wait;
        }
        if let Some(clash) = self.clash(world, request) {
            return Advance::Fail(clash);
        }
        for root in &self.roots {
            world.set_active(*root, true);
        }
        self.step = Step::TurningOn;
        frame_trace::note(world, TraceEvent::AssetsReady(request));
        Advance::Wait
    }

    /// An id of the change that an entity has that stays after the handover: one that is
    /// not of a scene that the change removes. Checked when the roots are turned on, and
    /// again at the handover before anything is removed, for what came in between.
    pub fn clash(&self, world: &World, request: SceneRequest) -> Option<SceneError> {
        let leaving = replaced_handles(world, request);
        let gone = |entity: Entity| {
            let scene = world.get::<InScene>(entity);
            scene.is_some_and(|scene| leaving.contains(&scene.0))
        };
        SceneSpawner::live_clash(world, &self.ids, gone)
    }

    /// The handover, after the old scenes are removed: the ids become live. The marks go when
    /// the scene is shown (`holding::show`).
    pub fn hand_over(self, world: &mut World) -> Result<(), SceneError> {
        SceneSpawner::adopt_ids(world, self.ids)
    }
}

/// The spawns of the scenes that a change asked for as `request` removes.
fn replaced_handles(world: &World, request: SceneRequest) -> HashSet<SceneHandle> {
    let scenes = world.get_resource::<Scenes>();
    scenes.map_or_else(HashSet::new, |scenes| scenes.replaced_by(request).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::SceneSource;
    use crate::Game;

    /// Asks for an empty scene, and updates until it is loaded.
    fn load(app: &mut vibe_core::App, ask: fn(&mut Scenes, SceneSource) -> SceneRequest) {
        let scene = crate::scene::SceneDocument::new("Level");
        let mut scenes = app.world_mut().resource_mut::<Scenes>();
        let request = ask(&mut scenes, SceneSource::Document(scene));
        for _ in 0..1000 {
            app.update();
            let scenes = app.world().resource::<Scenes>();
            if scenes.state(request).is_loaded() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        panic!("the scene is loaded");
    }

    // ADR-0140: the renderer forgets the bounced light when a scene takes the place of another,
    // and not when one is added.
    #[test]
    fn a_change_of_scene_is_counted_and_an_added_scene_is_not() {
        let mut app = Game::new().into_app();
        load(&mut app, Scenes::load_in_background);
        assert_eq!(SceneHandovers::of(app.world()), 0);
        load(&mut app, Scenes::change_to_in_background);
        assert_eq!(SceneHandovers::of(app.world()), 1);
        load(&mut app, Scenes::load);
        assert_eq!(SceneHandovers::of(app.world()), 1);
        load(&mut app, Scenes::change_to);
        assert_eq!(SceneHandovers::of(app.world()), 2);
    }
}
