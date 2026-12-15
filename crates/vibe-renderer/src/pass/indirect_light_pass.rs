//! Measures the indirect light of the scene. See [`crate::gi`].

use std::sync::Mutex;
use std::thread::JoinHandle;

use wgpu::Device;

use glam::Vec3;

use crate::csm::cascade_center;
use crate::gi::{
    scene_triangles, Bvh, LightSources, ProbeGrid, Probes, Schedule, ViewLine, VolumeLayout,
};
use crate::objects::ObjectTable;

use super::node::{Node, NodeContext, NodeError, PassResources};

struct State {
    probes: Probes,
    grid: Option<ProbeGrid>,
    /// The volumes of probes that are read, and where their probes are (ADR-0119).
    volumes: VolumeLayout,
    schedule: Schedule,
    /// Lamps and sky of the last frame.
    light: u64,
    /// Whether the rays have a scene.
    built: bool,
    /// A newer scene that is being prepared.
    coming: Option<JoinHandle<Bvh>>,
    /// Whether something changed after that had begun.
    outdated: bool,
}

/// Keeps the probes up to date with the light and the scene.
pub struct IndirectLightPass {
    state: Mutex<State>,
}

impl IndirectLightPass {
    /// Creates the pass and its probes.
    #[must_use]
    pub fn new(device: &Device) -> Self {
        Self {
            state: Mutex::new(State {
                probes: Probes::new(device),
                grid: None,
                volumes: VolumeLayout::default(),
                schedule: Schedule::default(),
                light: 0,
                built: false,
                coming: None,
                outdated: false,
            }),
        }
    }
}

impl IndirectLightPass {
    /// Whether the probes rest: they have measured the light of the scene as it is, and no
    /// newer scene for their rays is being prepared.
    #[must_use]
    pub fn rests(&self) -> bool {
        let state = self.state.lock().expect("probes lock poisoned");
        state.schedule.rests() && state.coming.is_none() && !state.outdated
    }
}

impl State {
    /// Brings the scene of the rays up to date. Returns whether it changed.
    ///
    /// The first time, the frame waits for it. Later, it is prepared in the background, and
    /// the rays use the old one until then. Objects that move are not part of it.
    fn update_scene(&mut self, device: &Device, table: &ObjectTable, view: ViewLine) -> bool {
        self.outdated |= !table.still_changes().is_empty()
            || !table.settled().is_empty()
            || table.surfaces_changed();
        let mut ready = None;
        if let Some(coming) = self.coming.take_if(|coming| coming.is_finished()) {
            match coming.join() {
                Ok(bvh) => ready = Some(bvh),
                Err(_) => log::error!("The scene for indirect light could not be prepared"),
            }
        }
        if !self.built || (self.outdated && self.coming.is_none()) {
            let triangles = scene_triangles(table.trace_objects());
            self.outdated = false;
            if self.built {
                self.coming = Some(std::thread::spawn(move || Bvh::new(triangles)));
            } else {
                self.built = true;
                ready = Some(Bvh::new(triangles));
            }
        }
        let Some(bvh) = ready else {
            return false;
        };
        self.probes.set_scene(device, &bvh);
        self.grid = bvh
            .corners()
            .map(|(min, max)| ProbeGrid::for_scene(min, max, view));
        log::debug!(
            "Indirect light: {} triangles, {:?}",
            bvh.triangles.len(),
            self.grid
        );
        true
    }

    /// Brings the volumes of probes up to date with the scene's. Returns whether they
    /// changed.
    fn update_volumes(
        &mut self,
        device: &Device,
        queue: &wgpu::Queue,
        resources: &PassResources,
        eye: Vec3,
    ) -> bool {
        let volumes = VolumeLayout::lay_out(&resources.probe_volumes, eye, &self.volumes);
        if volumes == self.volumes {
            return false;
        }
        self.probes.set_volumes(device, queue, &volumes);
        log::debug!(
            "Indirect light: {} volumes, {} probes",
            volumes.volumes().len(),
            volumes.probes()
        );
        self.volumes = volumes;
        true
    }
}

/// The line along which the camera looks, from the camera, or for an orthographic camera
/// from where its view meets the scene, as for the shadows of the sun (REQ-RND-006).
fn view_line(resources: &PassResources, table: &ObjectTable) -> ViewLine {
    let view = &resources.camera_view;
    let shown = table
        .objects()
        .iter()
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

impl Node for IndirectLightPass {
    fn name(&self) -> &str {
        "indirect_light"
    }

    fn run(&self, ctx: &mut NodeContext<'_>, resources: &PassResources) -> Result<(), NodeError> {
        let light = resources.light_buffers()?;
        let (Some(sky), Some(sky_sampler)) = (
            &resources.ibl_prefilter_view,
            &resources.ibl_prefilter_sampler,
        ) else {
            return Err(NodeError::MissingResource("sky".into()));
        };
        let table = resources.object_table()?;
        let mut state = self.state.lock().expect("probes lock poisoned");

        let view = view_line(resources, &table);
        let scene_changed = state.update_scene(ctx.device, &table, view);
        let volumes_changed = state.update_volumes(ctx.device, ctx.queue, resources, view.from);
        let light_changed = state.light != resources.light_version;
        state.light = resources.light_version;
        if let Some(mut grid) = state.grid {
            let moved = grid.follow(view);
            state.grid = Some(grid);
            let volumes = state.volumes.probes();
            let probes = grid.probes() + volumes;
            if scene_changed || volumes_changed {
                state.schedule.begin_anew(probes, volumes > 0);
            } else if light_changed {
                state.schedule.restart(probes);
            } else if moved {
                state.schedule.resume(probes);
            }
            let state = &mut *state;
            let frame = state.schedule.next_frame(&grid, &state.volumes);
            let sources = LightSources {
                light: &light,
                sky,
                sky_sampler,
            };
            state
                .probes
                .measure(ctx.bind_groups, ctx.queue, ctx.encoder, &frame, &sources);
        } else {
            // A scene without surfaces has no probes, so what was left to measure of the
            // scene before is not measured any more (issue #791).
            state.schedule.stop();
            if scene_changed {
                state.probes.disable(ctx.queue);
            }
        }

        resources.outputs.borrow_mut().probes = Some(state.probes.resources().clone());
        Ok(())
    }
}
