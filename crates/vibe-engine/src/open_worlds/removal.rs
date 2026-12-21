//! One FIFO for opt-in scenes, distant cells and packed world closes (REQ-SCENE-054).
//! The handle identifies the original spawn even across a layer switch or handover.

use std::collections::VecDeque;

use vibe_core::ecs::World;

use super::cells::load_points;
use super::parts::Part;
use super::{settings_of, WorldRequest, WorldState, Worlds};
use crate::scene::{SceneHandle, SceneSpawner};
use crate::scenes::{SceneRequest, SceneState, Scenes};

#[derive(Clone, Copy)]
enum Owner {
    Scene(SceneRequest),
    World(WorldRequest, Option<usize>),
}

#[derive(Clone, Copy)]
pub(super) struct Removal {
    owner: Owner,
    handle: SceneHandle,
}

pub(crate) fn queue_scene(world: &mut World, request: SceneRequest, handle: SceneHandle) {
    if let Some(mut worlds) = world.get_resource_mut::<Worlds>() {
        worlds.removing.push_back(Removal {
            owner: Owner::Scene(request),
            handle,
        });
    }
}

fn queue(queue: &mut VecDeque<Removal>, part: &mut Part, owner: Owner) {
    if matches!(part, Part::Failed(_) | Part::Removing(_)) {
        return;
    }
    if let Some(handle) = part.spawn() {
        queue.push_back(Removal { owner, handle });
        *part = Part::Removing(handle);
    } else {
        *part = Part::NotLoaded;
    }
}

impl Worlds {
    pub(super) fn prepare_removals(&mut self, world: &mut World) {
        let points = load_points(world);
        let settings = settings_of(world);
        for (&request, open) in &mut self.open {
            let close = self.closing.contains_key(&request);
            queue_cells(
                world,
                open,
                &mut self.removing,
                request,
                close,
                &points,
                settings,
            );
            if close {
                let owner = Owner::World(request, None);
                queue(&mut self.removing, &mut open.always_loaded, owner);
            }
        }
        self.open.retain(|id, _| !self.closing.contains_key(id));
        // Empty spawns and work already finished by immediate operations take no turn.
        let mut ready = VecDeque::new();
        while let Some(job) = self.removing.pop_front() {
            if SceneSpawner::has_units(world, job.handle) {
                ready.push_back(job);
            } else {
                let _ = SceneSpawner::despawn(world, job.handle);
                self.finish_part(world, job);
            }
        }
        self.removing = ready;
    }

    pub(super) fn discard_retired_scenes(&mut self, world: &World) {
        self.removing.retain(|job| match job.owner {
            Owner::Scene(_) => SceneSpawner::has_units(world, job.handle),
            Owner::World(..) => true,
        });
    }

    pub(super) fn finish_closes(&mut self) {
        if self.closing.is_empty() {
            return;
        }
        let mut pending = std::collections::HashSet::new();
        for job in &self.removing {
            if let Owner::World(id, _) = job.owner {
                pending.insert(id);
            }
        }
        self.closing.retain(|id, _| {
            if pending.contains(id) {
                return true;
            }
            self.states.insert(*id, WorldState::Closed);
            false
        });
    }

    pub(super) fn remove_unit(&mut self, world: &mut World) {
        let Some(job) = self.removing.front().copied() else {
            return;
        };
        if !matches!(SceneSpawner::despawn_last_unit(world, job.handle), Ok(true)) {
            self.removing.pop_front();
            self.finish_part(world, job);
        }
    }

    fn finish_part(&mut self, world: &mut World, job: Removal) {
        match job.owner {
            Owner::Scene(request) => {
                let Some(mut scenes) = world.get_resource_mut::<Scenes>() else {
                    return;
                };
                let removing = scenes.state(request);
                if matches!(removing, SceneState::Removing(h) if h == job.handle) {
                    scenes.note(request, SceneState::Removed);
                }
            }
            Owner::World(id, Some(index)) => {
                let Some(open) = self.open.get_mut(&id) else {
                    return;
                };
                let cell = &mut open.cells[index];
                if matches!(cell.part, Part::Removing(h) if h == job.handle) {
                    cell.part = Part::NotLoaded;
                    // Recheck interest after placement, but never reread this frame.
                    cell.returning = true;
                }
            }
            Owner::World(_, None) => {}
        }
    }
}

fn queue_cells(
    world: &mut World,
    open: &mut super::OpenWorld,
    jobs: &mut VecDeque<Removal>,
    request: WorldRequest,
    close: bool,
    points: &[crate::math::Vec3],
    settings: super::WorldLoadSettings,
) {
    for (index, cell) in open.cells.iter_mut().enumerate() {
        cell.returning = false;
        if !cell.enabled(&open.layers) {
            cell.part.remove(world);
        } else if close || cell.beyond(points, settings) {
            let owner = Owner::World(request, Some(index));
            queue(jobs, &mut cell.part, owner);
        }
    }
}
