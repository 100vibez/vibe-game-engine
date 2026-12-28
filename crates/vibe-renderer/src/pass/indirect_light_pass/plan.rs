//! What a frame measures anew, and where the grid of the probes stands.

use glam::Vec3;

use crate::csm::cascade_center;
use crate::gi::{Arrival, Arrivals, ProbeGrid, Schedule, ViewLine};
use crate::objects::ObjectTable;
use crate::pass::node::PassResources;

/// What changed in a frame: the scene of the rays, the volumes, the light, and the place of
/// the grid.
pub(super) type Changes = (bool, bool, bool, bool);

/// Tells `schedule` what changed in a frame, through the `arrivals` of scenes of the rays.
/// `probes` are those of the grid and of the volumes, and `transition` is whether the picture
/// passes from older probes.
pub(super) fn plan(
    (schedule, arrivals): (&mut Schedule, &mut Arrivals),
    (grid_probes, volume_probes): (u32, u32),
    transition: bool,
    (scene, volumes, light, moved): Changes,
) {
    let probes = grid_probes + volume_probes;
    match arrivals.next_frame(scene, volumes, transition) {
        Arrival::AsDecided => {}
        Arrival::Follow => {
            schedule.follow(probes);
            return;
        }
        Arrival::BeginOnce => {
            // Once, from the first probe, with a transition.
            schedule.begin_anew(probes, true);
            log::debug!("Indirect light: the probes begin anew after following arrivals");
            return;
        }
    }
    if scene || volumes {
        // Only a change of the volumes begins with them (ADR-0119); other arrivals go on in
        // turn, so that none of the probes waits (ADR-0140).
        schedule.begin_anew(probes, volumes && volume_probes > 0);
    } else if light {
        schedule.restart(probes);
    } else if moved {
        schedule.resume(probes);
    }
}

/// The corners of a scene of the rays, if it has any surface.
pub(super) type Corners = Option<(Vec3, Vec3)>;

/// The grid for a scene of the rays with `corners`. One that follows the view keeps its
/// place while the corners stay those it was laid from (ADR-0140).
pub(super) fn grid_for(
    corners: Corners,
    (laid_from, grid): (Corners, Option<ProbeGrid>),
    view: ViewLine,
) -> Option<ProbeGrid> {
    if corners == laid_from && grid.is_some() {
        return grid;
    }
    corners.map(|(min, max)| ProbeGrid::for_scene(min, max, view))
}

/// The line along which the camera looks, from the camera, or for an orthographic camera
/// from where its view meets the scene, as for the shadows of the sun (REQ-RND-006).
pub(super) fn view_line(resources: &PassResources, table: &ObjectTable) -> ViewLine {
    let view = &resources.camera_view;
    let shown = table
        .objects()
        .iter()
        .filter(|object| object.is_finest())
        .map(|object| (object.bounds.center, object.bounds.radius));
    let from = cascade_center(
        resources.camera_position,
        (view, &resources.camera_projection_unjittered),
        (resources.camera_near, resources.camera_far),
        shown,
    );
    let direction = view.inverse().transform_vector3(Vec3::NEG_Z);
    ViewLine {
        from,
        direction: direction.normalize_or_zero(),
    }
}
