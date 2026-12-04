//! Measures the indirect light of the scene. See [`crate::gi`].

use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use wgpu::Device;

use crate::gi::{Bvh, LightSources, ProbeGrid, Probes, Schedule};
use crate::objects::ObjectTable;

use super::node::{resources, Node, NodeContext, NodeError, PassResources};

struct State {
    probes: Probes,
    grid: Option<ProbeGrid>,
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
                schedule: Schedule::default(),
                light: 0,
                built: false,
                coming: None,
                outdated: false,
            }),
        }
    }
}

impl State {
    /// Brings the scene of the rays up to date. Returns whether it changed.
    ///
    /// The first time, the frame waits for it. Later, it is prepared in the background, and
    /// the rays use the old one until then. Objects that move are not part of it.
    fn update_scene(
        &mut self,
        device: &Device,
        table: &ObjectTable,
        resources: &PassResources,
    ) -> bool {
        self.outdated |= !table.still_changes().is_empty();
        let mut ready = None;
        if let Some(coming) = self.coming.take_if(|coming| coming.is_finished()) {
            match coming.join() {
                Ok(bvh) => ready = Some(bvh),
                Err(_) => log::error!("The scene for indirect light could not be prepared"),
            }
        }
        if !self.built || (self.outdated && self.coming.is_none()) {
            let still = table.trace_objects();
            let triangles: Vec<_> = still
                .flat_map(|(object, transform)| object.triangles(transform))
                .collect();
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
            .map(|(min, max)| ProbeGrid::for_scene(min, max, resources.camera_position));
        log::debug!(
            "Indirect light: {} triangles, {:?}",
            bvh.triangles.len(),
            self.grid
        );
        true
    }
}

impl Node for IndirectLightPass {
    fn name(&self) -> &str {
        "indirect_light"
    }

    fn run(&self, ctx: &mut NodeContext<'_>, resources: &PassResources) -> Result<(), NodeError> {
        let lamps = resources
            .get_buffer(resources::LIGHTING)
            .ok_or_else(|| NodeError::MissingResource("lighting buffer".into()))?;
        let (Some(sky), Some(sky_sampler)) = (
            &resources.ibl_prefilter_view,
            &resources.ibl_prefilter_sampler,
        ) else {
            return Err(NodeError::MissingResource("sky".into()));
        };
        let table = resources.object_table()?;
        let mut state = self.state.lock().expect("probes lock poisoned");

        let scene_changed = state.update_scene(ctx.device, &table, resources);
        let light_changed = state.light != resources.light_version;
        state.light = resources.light_version;
        if let Some(mut grid) = state.grid {
            let moved = grid.follow(resources.camera_position);
            state.grid = Some(grid);
            if scene_changed || light_changed || moved {
                state.schedule.restart(grid.probes());
            }
            let frame = state.schedule.next_frame(&grid);
            let sources = LightSources {
                lamps: &lamps,
                sky,
                sky_sampler,
            };
            state
                .probes
                .measure(ctx.device, ctx.queue, ctx.encoder, &frame, &sources);
        } else if scene_changed {
            state.probes.disable(ctx.queue);
        }

        let probes = state.probes.resources();
        resources.add_buffer_output(resources::PROBE_GRID, Arc::clone(&probes.grid));
        resources.add_buffer_output(resources::PROBE_STATES, Arc::clone(&probes.states));
        resources.add_texture_output(resources::PROBE_LIGHT, Arc::clone(&probes.light));
        resources.add_texture_output(resources::PROBE_DEPTH, Arc::clone(&probes.depth));
        Ok(())
    }

    fn outputs(&self) -> Vec<&'static str> {
        vec![
            resources::PROBE_GRID,
            resources::PROBE_STATES,
            resources::PROBE_LIGHT,
            resources::PROBE_DEPTH,
        ]
    }
}
