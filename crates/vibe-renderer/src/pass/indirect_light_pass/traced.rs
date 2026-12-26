//! The scene of the rays as it is prepared, and the objects that lamps shine through in it.

use std::collections::HashSet;
use std::sync::Arc;
use std::thread::JoinHandle;

use vibe_core::ecs::Entity;
use wgpu::{Device, Queue};

use crate::gi::{scene_triangles, skip_table, Bvh, GlowTree, Probes, Rounds, TraceTriangle};
use crate::objects::ObjectTable;

/// A scene of the rays, and the entity of each of its objects.
pub(super) struct Traced {
    pub bvh: Bvh,
    pub glow: GlowTree,
    pub rounds: Rounds,
    pub owners: Vec<Entity>,
}

/// What a [`Traced`] is made from.
pub(super) struct ToTrace {
    pub triangles: Vec<TraceTriangle>,
    pub owners: Vec<Entity>,
}

impl ToTrace {
    pub fn new(table: &ObjectTable) -> Self {
        Self {
            triangles: scene_triangles(table.trace_objects()),
            owners: table.trace_owners().collect(),
        }
    }

    /// Takes long for a large scene.
    pub fn build(self) -> Traced {
        let rounds = Rounds::of(&self.triangles);
        let mut bvh = Bvh::new(self.triangles);
        Traced {
            glow: GlowTree::new(&mut bvh.triangles),
            bvh,
            rounds,
            owners: self.owners,
        }
    }
}

/// The scene of the rays that has been prepared, unless `held`, when it waits. One that could
/// not be prepared is prepared again: `outdated` is set (ADR-0140).
pub(super) fn take_prepared(
    coming: &mut Option<JoinHandle<Traced>>,
    held: bool,
    outdated: &mut bool,
) -> Option<Traced> {
    let prepared = coming.take_if(|coming| !held && coming.is_finished())?;
    let joined = prepared.join();
    if joined.is_err() {
        log::error!("The scene for indirect light could not be prepared");
        *outdated = true;
    }
    joined.ok()
}

/// The objects of the scene of the rays that throw no shadow of a lamp (REQ-RND-090), and those
/// whose glow a lamp stands for (REQ-RND-102).
#[derive(Default)]
pub(super) struct Skipped {
    owners: Vec<Entity>,
    sets: Vec<Arc<HashSet<Entity>>>,
    /// The entities whose glow is left out, once the scene knows it.
    dark: Option<HashSet<Entity>>,
}

impl Skipped {
    /// Takes the entities of a scene that the rays have from now on.
    pub fn new_scene(&mut self, owners: Vec<Entity>) {
        self.owners = owners;
        // The new scene has no table yet.
        self.sets.clear();
        self.dark = None;
    }

    /// Leaves out the glow of these entities. Returns whether others glow than before, which is a
    /// change of the light: the scene stays as it is.
    pub fn leave_out_glow(
        &mut self,
        queue: &Queue,
        probes: &mut Probes,
        bodies: &HashSet<Entity>,
    ) -> bool {
        if self.dark.as_ref() == Some(bodies) {
            return false;
        }
        self.dark = Some(bodies.clone());
        let owners = &self.owners;
        probes.leave_out_glow(queue, |object| {
            let owner = owners.get(object as usize);
            owner.is_some_and(|owner| bodies.contains(owner))
        })
    }

    /// Hands the rays the sets of this frame. Returns whether they are others than before, so
    /// that the light of the lamps reaches other places. The scene stays as it is.
    pub fn update(
        &mut self,
        device: &Device,
        probes: &mut Probes,
        sets: &[Arc<HashSet<Entity>>],
    ) -> bool {
        if self.sets == sets {
            return false;
        }
        self.sets = sets.to_vec();
        probes.set_skipped(device, &skip_table(sets, &self.owners));
        true
    }
}
