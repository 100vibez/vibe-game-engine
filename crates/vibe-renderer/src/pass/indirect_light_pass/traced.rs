//! The scene of the rays as it is prepared, and the objects that lamps shine through in it.

use std::collections::HashSet;
use std::sync::Arc;
use std::thread::JoinHandle;

use vibe_core::ecs::Entity;
use wgpu::{Device, Queue};

use crate::gi::{scene_triangles, skip_table, Bvh, GlowTree, Probes, Rounds, TraceTriangle};
use crate::objects::ObjectTable;

/// A scene of the rays, and the entity of each of its objects.
pub(super) struct RayScene {
    pub bvh: Bvh,
    pub owners: Vec<Entity>,
}

/// A scene of the rays that has been prepared.
pub(super) struct Traced {
    pub scene: Arc<RayScene>,
    pub glow: GlowTree,
    pub rounds: Rounds,
    /// The scene with an older one behind it, for the case that it is measured as a change of that.
    behind: Option<(Arc<RayScene>, Bvh)>,
}

/// An older scene, and the entities whose glow is left out in it.
pub(super) type Older = (Arc<RayScene>, HashSet<Entity>);

impl RayScene {
    /// This scene with an older one behind it. It copies both, so it takes long for large ones.
    fn and(&self, (older, dark): &Older) -> Bvh {
        let is_dark = |object: u32| {
            let owner = older.owners.get(object as usize);
            owner.is_some_and(|owner| dark.contains(owner))
        };
        let objects = self.owners.len() as u32;
        self.bvh.and_older(&older.bvh, objects, is_dark)
    }
}

impl Traced {
    /// Prepares the case that this scene is measured as a change of an older one.
    pub fn with(mut self, older: Option<Older>) -> Self {
        self.behind = older.map(|older| {
            let both = self.scene.and(&older);
            (older.0, both)
        });
        self
    }

    /// The scene with `older` behind it, as it was prepared unless that was with another one.
    pub fn behind(&mut self, older: &Older) -> Bvh {
        match self.behind.take() {
            Some((prepared, both)) if Arc::ptr_eq(&prepared, &older.0) => both,
            _ => self.scene.and(older),
        }
    }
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
        let glow = GlowTree::new(&mut bvh.triangles);
        let owners = self.owners;
        Traced {
            scene: Arc::new(RayScene { bvh, owners }),
            glow,
            rounds,
            behind: None,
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
    /// The entities of the scene of the rays, and after them those of an older one behind it.
    owners: Vec<Entity>,
    sets: Vec<Arc<HashSet<Entity>>>,
    /// The entities whose glow is left out.
    dark: HashSet<Entity>,
    /// Whether the scene has no tables yet.
    is_new: [bool; 2],
}

impl Skipped {
    /// Takes the entities of a scene that the rays have from now on.
    pub fn new_scene(&mut self, owners: Vec<Entity>) {
        self.owners = owners;
        self.is_new = [true; 2];
    }

    /// The entities whose glow is left out.
    pub fn dark(&self) -> &HashSet<Entity> {
        &self.dark
    }

    /// Leaves out the glow of these entities. Returns whether others glow than before, which is a
    /// change of the light: the scene stays as it is.
    pub fn leave_out_glow(
        &mut self,
        queue: &Queue,
        probes: &mut Probes,
        bodies: &HashSet<Entity>,
    ) -> bool {
        let is_new = std::mem::take(&mut self.is_new[0]);
        let others = self.dark != *bodies;
        if !is_new && !others {
            return false;
        }
        self.dark.clone_from(bodies);
        let owners = &self.owners;
        let glow = probes.leave_out_glow(queue, |object| {
            let owner = owners.get(object as usize);
            owner.is_some_and(|owner| bodies.contains(owner))
        });
        // A new scene knows of none, but that is no change of the light.
        glow && others
    }

    /// Hands the rays the sets of this frame. Returns whether they are others than before, so
    /// that the light of the lamps reaches other places. The scene stays as it is.
    pub fn update(
        &mut self,
        device: &Device,
        probes: &mut Probes,
        sets: &[Arc<HashSet<Entity>>],
    ) -> bool {
        let is_new = std::mem::take(&mut self.is_new[1]);
        let others = self.sets != sets;
        if is_new || others {
            self.sets = sets.to_vec();
            probes.set_skipped(device, &skip_table(sets, &self.owners));
        }
        others
    }
}
