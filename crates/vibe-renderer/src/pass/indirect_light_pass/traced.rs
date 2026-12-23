//! The scene of the rays as it is prepared, and the objects that lamps shine through in it.

use std::collections::HashSet;
use std::sync::Arc;
use std::thread::JoinHandle;

use vibe_core::ecs::Entity;
use wgpu::Device;

use crate::gi::{scene_triangles, skip_table, Bvh, Probes, TraceTriangle};
use crate::objects::ObjectTable;

/// A scene of the rays, and the entity of each of its objects.
pub(super) struct Traced {
    pub bvh: Bvh,
    pub owners: Vec<Entity>,
}

/// What a [`Traced`] is made from.
pub(super) struct ToTrace {
    triangles: Vec<TraceTriangle>,
    owners: Vec<Entity>,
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
        Traced {
            bvh: Bvh::new(self.triangles),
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

/// The objects of the scene of the rays that throw no shadow of a lamp (REQ-RND-090).
#[derive(Default)]
pub(super) struct Skipped {
    owners: Vec<Entity>,
    sets: Vec<Arc<HashSet<Entity>>>,
}

impl Skipped {
    /// Takes the entities of a scene that the rays have from now on.
    pub fn new_scene(&mut self, owners: Vec<Entity>) {
        self.owners = owners;
        // The new scene has no table yet.
        self.sets.clear();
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
