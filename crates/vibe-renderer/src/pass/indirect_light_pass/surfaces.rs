//! The probes at the surfaces around the camera, in a scene too large for one grid (ADR-0191).

use glam::{Mat4, Vec3};
use wgpu::{Device, Queue};

use super::super::node::NodeContext;
use super::State;
use crate::gi::{LiveSurfaces, ProbeGrid, ProbeResources, ViewLine, VolumeLayout};
use crate::pass::PassResources;

/// Half the height that a camera with perspective shows, for each metre of its distance: the
/// tangent of half of 60 degrees.
const HALF_HEIGHT: f32 = 0.577_350_3;
/// The farthest that the looks of an orthographic camera begin before what it shows, in metres. The
/// cells in the middle of the picture are then 2 m wide, about as fine as the grid, from however
/// far away it is seen.
const MOST_BEFORE: f32 = 15.0;

/// The place from which the surfaces are looked for.
///
/// It is the place of a camera with perspective. The line of an orthographic camera begins in the
/// middle of the nearest object, from where rays find only the inside of that object. So they
/// begin before it: as far as a camera with perspective stands that shows the same height, but
/// not behind the near plane, and at most [`MOST_BEFORE`].
pub(super) fn looks_from(resources: &PassResources, view: ViewLine) -> Vec3 {
    let camera = (resources.camera_position, resources.camera_near);
    before_the_objects(view, camera, &resources.camera_projection_unjittered)
}

/// [`looks_from`] for a camera at a place, with its near plane.
fn before_the_objects(view: ViewLine, (place, near): (Vec3, f32), projection: &Mat4) -> Vec3 {
    // Only a projection with perspective divides by the depth.
    if projection.z_axis.w != 0.0 {
        return view.from;
    }
    let half_height = 1.0 / projection.y_axis.y.abs().max(f32::MIN_POSITIVE);
    let depth = (view.from - place).dot(view.direction);
    let room = (depth - near).max(0.0);
    let before = (half_height / HALF_HEIGHT).min(MOST_BEFORE).min(room);
    view.from - view.direction * before
}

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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::camera::Camera;

    /// How far above the middle of a box at the origin a camera 100 m above it looks from, when it
    /// shows `height` metres and nothing nearer than `near`.
    fn above_the_box(height: f32, near: f32) -> f32 {
        let view = ViewLine {
            from: Vec3::ZERO,
            direction: Vec3::NEG_Y,
        };
        let camera = Camera::orthographic(height, near, 200.0);
        let place = (Vec3::Y * 100.0, near);
        before_the_objects(view, place, &camera.projection_matrix(16.0 / 9.0)).y
    }

    // REQ-RND-110: from inside the nearest object the rays would find nothing else.
    #[test]
    fn req_rnd_110_an_orthographic_camera_looks_from_before_the_nearest_object() {
        for (height, near, right, why) in [
            (
                11.547,
                0.1,
                10.0,
                "a view of 60 degrees shows this height from 10 m",
            ),
            (30.0, 0.1, MOST_BEFORE, "the cells do not get wider"),
            (300.0, 0.1, MOST_BEFORE, "the cells do not get wider"),
            (300.0, 95.0, 5.0, "not from behind the near plane"),
        ] {
            let above = above_the_box(height, near);
            assert!((above - right).abs() < 0.01, "{why}: {above}, not {right}");
        }
    }
}
