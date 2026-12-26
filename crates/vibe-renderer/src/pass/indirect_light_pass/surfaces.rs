//! The probes at the surfaces around the camera, in a scene too large for one grid (ADR-0191).

use glam::Vec3;
use wgpu::{Device, Queue};

use super::super::node::NodeContext;
use super::State;
use crate::gi::{LiveSurfaces, ProbeGrid, ProbeResources, VolumeLayout};
use crate::pass::PassResources;

impl State {
    /// Brings the volumes of probes up to date with the scene's. Returns whether they changed, and
    /// the buffers of the probes if they had to grow for them, or for the probes at surfaces.
    pub(super) fn update_volumes(
        &mut self,
        (device, queue): (&Device, &Queue),
        resources: &PassResources,
        eye: Vec3,
    ) -> (bool, Option<ProbeResources>) {
        let follows = self.grid.is_some_and(|grid| grid.follows());
        let room = follows
            .then(|| (self.probes).make_room_for_surfaces((device, queue), &self.volumes))
            .flatten();
        let volumes = VolumeLayout::lay_out(&resources.probe_volumes, eye, &self.volumes);
        if volumes == self.volumes {
            return (false, room);
        }
        let grown = self.probes.replace_volumes(device, queue, &volumes);
        log::debug!(
            "Indirect light: {} volumes, {} probes",
            volumes.volumes().len(),
            volumes.probes()
        );
        self.volumes = volumes;
        (true, room.or(grown))
    }

    /// Brings the probes at surfaces up to date: only a scene whose grid follows the view has
    /// them. Returns whether some are new.
    pub(super) fn follow_surfaces(
        &mut self,
        ctx: &mut NodeContext<'_>,
        grid: &ProbeGrid,
        (eye, scene_changed): (Vec3, bool),
    ) -> bool {
        if !grid.follows() {
            self.forget_surfaces(ctx.queue);
            return false;
        }
        let first = self.volumes.probes();
        let surfaces = (self.surfaces).get_or_insert_with(|| LiveSurfaces::new(first));
        let share = self.steps.map(|steps| steps.share);
        let settled = surfaces.next_frame(eye, (scene_changed, first), share);
        let encoding = (ctx.device, ctx.queue, &mut *ctx.encoder);
        let new = (self.probes).look_around(ctx.bind_groups, encoding, surfaces, eye);
        self.probes.set_surfaces(ctx.queue, surfaces, eye);
        new || settled
    }

    /// The scene has no probes at its surfaces.
    pub(super) fn forget_surfaces(&mut self, queue: &Queue) {
        self.surfaces = None;
        self.probes.forget_surfaces(queue);
    }

    /// All probes: those of `grid`, of the volumes and at surfaces.
    pub(super) fn all_probes(&self, grid: &ProbeGrid) -> u32 {
        grid.probes() + self.volumes.probes() + self.at_surfaces()
    }

    pub(super) fn at_surfaces(&self) -> u32 {
        self.surfaces.as_ref().map_or(0, LiveSurfaces::count)
    }
}
