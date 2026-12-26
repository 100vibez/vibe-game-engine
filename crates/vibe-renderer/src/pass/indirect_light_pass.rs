//! Measures the indirect light of the scene. See [`crate::gi`].

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use wgpu::Device;

use glam::Vec3;

use crate::csm::cascade_center;
use crate::gi::{
    Arrival, Arrivals, LightSources, ProbeGrid, ProbeGridUniform, ProbeResources,
    ProbeVolumeUniform, Probes, Schedule, Steps, Transition, ViewLine, VolumeLayout, MAX_VOLUMES,
};
use crate::objects::ObjectTable;

use super::node::{LightBuffers, Node, NodeContext, NodeError, PassResources};

mod traced;

use traced::{take_prepared, Skipped, ToTrace, Traced};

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
    coming: Option<JoinHandle<Traced>>,
    /// The objects that lamps shine through.
    skipped: Skipped,
    /// Whether something changed after that had begun.
    outdated: bool,
    /// The frame of the table of objects that was read last.
    read: u32,
    /// The corners of the scene of the rays, from which the grid was laid.
    corners: Option<(Vec3, Vec3)>,
    /// How the probes were read in the frame before: their grid and their volumes.
    before: Option<(ProbeGridUniform, [ProbeVolumeUniform; MAX_VOLUMES])>,
    /// The picture passing from older probes (ADR-0140).
    transition: Transition,
    /// Scenes of the rays that arrive one soon after another (ADR-0140).
    arrivals: Arrivals,
    /// How often the scene of the frame took the place of another, in the last frame.
    handovers: u64,
    /// What is still missing after the probes of another scene were forgotten.
    fresh: Fresh,
    /// The most that the shown light may change in the frame.
    steps: Option<Steps>,
}

/// How far the probes are after those of another scene were forgotten (ADR-0140).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fresh {
    /// So many probes have been measured since the places of the probes changed last, in turn:
    /// not enough for each to be of use. Until the rays have the new scene there is no grid,
    /// and nothing is measured.
    Measuring(u32),
    /// Nothing is missing.
    Done,
}

/// How often each probe is measured until it is of use: it can be moved out of a wall five
/// times, and forgets each time what it measured (`MAX_MOVES`, `probe_update.wgsl`).
const ROUNDS_TO_USE: u32 = 6;

/// How often a frame that nobody sees measures, with 1024 probes each time: such a frame may
/// take up to about 30 ms, as only the menus have to answer (issue #1259).
const UNSEEN_TURNS: u32 = 12;

impl Fresh {
    /// Goes on by a frame that measures `measured` of `probes`. `moved` is whether the grid or
    /// the volumes are others than in the frame before.
    fn next_frame(&mut self, measured: u32, probes: u32, moved: bool) {
        let Self::Measuring(so_far) = self else {
            return;
        };
        let before = if moved { 0 } else { *so_far };
        *self = if before >= ROUNDS_TO_USE * probes {
            Self::Done
        } else {
            Self::Measuring(before + measured)
        };
    }
}

/// Keeps the probes up to date with the light and the scene.
pub struct IndirectLightPass {
    state: Mutex<State>,
    /// While on, a scene of the rays that has been prepared is not taken, so that tests can
    /// let changes overlap (ADR-0140).
    hold: Arc<AtomicBool>,
    /// While on, nobody sees the picture, and a frame measures [`UNSEEN_TURNS`] times.
    unseen: Arc<AtomicBool>,
}

impl IndirectLightPass {
    /// Creates the pass and its probes.
    #[must_use]
    pub fn new(device: &Device) -> Self {
        Self::with_switches(device, Arc::default(), Arc::default())
    }

    /// Creates the pass with the switches that its renderer keeps: whether prepared scenes
    /// are held back, and whether nobody sees the picture.
    pub(crate) fn with_switches(
        device: &Device,
        hold: Arc<AtomicBool>,
        unseen: Arc<AtomicBool>,
    ) -> Self {
        Self {
            hold,
            unseen,
            state: Mutex::new(State {
                probes: Probes::new(device),
                grid: None,
                volumes: VolumeLayout::default(),
                schedule: Schedule::default(),
                light: 0,
                built: false,
                coming: None,
                skipped: Skipped::default(),
                outdated: false,
                read: 0,
                corners: None,
                before: None,
                transition: Transition::default(),
                arrivals: Arrivals::default(),
                handovers: 0,
                fresh: Fresh::Done,
                steps: None,
            }),
        }
    }
}

impl IndirectLightPass {
    /// Whether the probes rest: they have measured the light of the scene as it is, the picture
    /// shows it, no newer scene for their rays is being prepared, and no arrival waits.
    #[must_use]
    pub fn rests(&self) -> bool {
        let state = self.state.lock().expect("probes lock poisoned");
        rests(
            &state.schedule,
            state.coming.is_some() || state.outdated,
            state.transition.copy().is_some() || (state.grid.is_some() && !state.probes.settled()),
            &state.arrivals,
        )
    }

    /// How often each probe has measured the scene that the rays have now: `u32::MAX` at rest, 0
    /// while a newer scene is being prepared, `None` without surfaces, and so without probes.
    #[must_use]
    pub fn rounds(&self) -> Option<u32> {
        let state = self.state.lock().expect("probes lock poisoned");
        let coming = state.coming.is_some() || state.outdated;
        let Some(grid) = state.grid.filter(|_| !coming) else {
            return (coming || state.fresh != Fresh::Done).then_some(0);
        };
        let probes = grid.probes() + state.volumes.probes();
        Some(state.schedule.rounds(probes))
    }
}

/// Whether probes with `schedule` rest, when a newer scene is `coming` or not, a
/// `transition` runs or not, and with their `arrivals`.
fn rests(schedule: &Schedule, coming: bool, transition: bool, arrivals: &Arrivals) -> bool {
    schedule.rests() && !coming && !transition && !arrivals.following()
}

impl State {
    /// Brings the scene of the rays up to date. Returns whether it changed.
    ///
    /// The first time, the frame waits for it. Later, it is prepared in the background, and the
    /// rays use the old one until then. Of moving objects, only those within 2 cm of their place
    /// there are part of it.
    ///
    /// While `held`, a scene that has been prepared waits.
    fn update_scene(
        &mut self,
        device: &Device,
        table: &ObjectTable,
        view: ViewLine,
        held: bool,
    ) -> bool {
        // One after the other: both have to happen.
        let missed = table.missed_since(&mut self.read);
        self.outdated |= missed || table.trace_changed();
        let mut ready = take_prepared(&mut self.coming, held, &mut self.outdated);
        if !self.built || (self.outdated && self.coming.is_none()) {
            let scene = ToTrace::new(table);
            self.outdated = false;
            if self.built {
                self.coming = Some(std::thread::spawn(move || scene.build()));
            } else {
                self.built = true;
                ready = Some(scene.build());
            }
        }
        let Some(Traced { bvh, owners }) = ready else {
            return false;
        };
        self.probes.set_scene(device, &bvh);
        self.skipped.new_scene(owners);
        // A grid that follows the view keeps its place while the corners stay (ADR-0140).
        let corners = bvh.corners();
        self.grid = grid_for(corners, (self.corners, self.grid), view);
        self.corners = corners;
        log::debug!(
            "Indirect light: {} triangles, {:?}",
            bvh.triangles.len(),
            self.grid
        );
        true
    }

    /// Brings the volumes of probes up to date with the scene's. Returns whether they
    /// changed, and the buffers of the probes if they had to grow for them.
    fn update_volumes(
        &mut self,
        device: &Device,
        queue: &wgpu::Queue,
        resources: &PassResources,
        eye: Vec3,
    ) -> (bool, Option<ProbeResources>) {
        let volumes = VolumeLayout::lay_out(&resources.probe_volumes, eye, &self.volumes);
        if volumes == self.volumes {
            return (false, None);
        }
        let replaced = self.probes.replace_volumes(device, queue, &volumes);
        log::debug!(
            "Indirect light: {} volumes, {} probes",
            volumes.volumes().len(),
            volumes.probes()
        );
        self.volumes = volumes;
        (true, replaced)
    }
}

impl State {
    /// Forgets the probes when another scene took the place of the one that they measured
    /// (ADR-0140). Nothing is measured until the rays have the new scene, which is prepared in
    /// the background, so that no frame waits for it.
    fn follow_handovers(&mut self, handovers: u64, encoder: &mut wgpu::CommandEncoder) {
        if std::mem::replace(&mut self.handovers, handovers) == handovers || !self.built {
            return;
        }
        self.probes.forget(encoder);
        self.schedule.stop();
        self.transition.stop();
        self.arrivals.forget();
        self.before = None;
        // One that is being prepared may be of the scene before.
        self.coming = None;
        self.outdated = true;
        self.grid = None;
        self.fresh = Fresh::Measuring(0);
    }

    /// Whether the lamps, the sky, or the objects that lamps shine through are others than in
    /// the frame before.
    fn follow_light(&mut self, device: &Device, resources: &PassResources) -> bool {
        let sets = &resources.lamp_exclusions;
        let others = self.skipped.update(device, &mut self.probes, sets);
        let before = std::mem::replace(&mut self.light, resources.light_version);
        others || before != self.light
    }

    /// Tells the schedule what changed in this frame: the scene of the rays, the volumes,
    /// the light, or the place of the grid.
    fn plan(&mut self, grid: &ProbeGrid, changes: Changes) {
        let probes = (grid.probes(), self.volumes.probes());
        let transition = self.transition.copy().is_some();
        let planned = (&mut self.schedule, &mut self.arrivals);
        plan(planned, probes, transition, changes);
    }

    /// Measures the next probes in turn. `moved` is whether the grid or the volumes are others.
    fn measure_turn(
        &mut self,
        ctx: &mut NodeContext<'_>,
        (grid, moved): (&ProbeGrid, bool),
        replaced: Option<&ProbeResources>,
        (light, (sky, sky_sampler), resources): FrameLight<'_>,
    ) {
        let probes = grid.probes() + self.volumes.probes();
        let arrives = self.schedule.arrives(probes);
        let frame = self.schedule.next_frame(grid, &self.volumes);
        self.fresh.next_frame(frame.update_count, probes, moved);
        let sources = LightSources {
            light,
            sky,
            sky_sampler,
            exposure: resources.reflection_probes.exposure,
            dark: self.fresh != Fresh::Done,
            steps: self.steps,
            arrives,
        };
        self.measure(ctx, &frame, replaced, &sources);
    }

    /// Measures the probes of a frame, and keeps what the picture passes from when they
    /// began anew in it (ADR-0140). `replaced` are the buffers of the probes, if they grew
    /// in this frame.
    fn measure(
        &mut self,
        ctx: &mut NodeContext<'_>,
        frame: &ProbeGridUniform,
        replaced: Option<&ProbeResources>,
        sources: &LightSources<'_>,
    ) {
        // A scene arrived, the volumes changed, or the scene begins anew once more from the
        // first probe.
        let began_anew = self
            .before
            .is_some_and(|(last, _)| last.scene_epoch != frame.scene_epoch);
        let before = self.before.as_ref();
        let started = self.transition.next_frame(began_anew, before);
        let volumes = self.volumes.uniform();
        let parted = self.transition.compare_places(frame, &volumes, before);
        let transition = &self.transition;
        let kept = (started || parted, replaced);
        self.probes
            .keep_copy(ctx.queue, ctx.encoder, transition, kept);
        let encoding = (ctx.queue, &mut *ctx.encoder);
        self.probes
            .measure(ctx.bind_groups, encoding, (frame, transition), sources);
        self.before = Some((*frame, volumes));
    }

    /// While the rays wait for the scene that took the place of another there is no light. A
    /// scene without surfaces has no probes, so what was left to measure of the scene before
    /// is not measured any more (issue #791), and the picture passes from nothing.
    fn measure_nothing(&mut self, queue: &wgpu::Queue, scene_changed: bool) {
        self.schedule.stop();
        self.transition.stop();
        self.arrivals.forget();
        self.before = None;
        if scene_changed {
            self.fresh = Fresh::Done;
            self.probes.switch_off(queue);
        } else if self.fresh != Fresh::Done {
            self.probes.give_no_light(queue);
        }
    }
}

/// The light of a frame: its buffers, its sky with the sampler, and the resources of its passes.
type FrameLight<'a> = (
    &'a LightBuffers,
    (&'a wgpu::TextureView, &'a wgpu::Sampler),
    &'a PassResources,
);

/// Gives the GPU what the frame recorded so far, and goes on in a new encoder.
fn submit_so_far(ctx: &mut NodeContext<'_>) {
    let label = Some("Indirect Light Of An Unseen Frame");
    let next = wgpu::CommandEncoderDescriptor { label };
    let next = ctx.device.create_command_encoder(&next);
    let recorded = std::mem::replace(ctx.encoder, next);
    ctx.queue.submit([recorded.finish()]);
}

/// What changed in a frame: the scene of the rays, the volumes, the light, and the place of
/// the grid.
type Changes = (bool, bool, bool, bool);

/// Tells `schedule` what changed in a frame, through the `arrivals` of scenes of the rays.
/// `probes` are those of the grid and of the volumes, and `transition` is whether the picture
/// passes from older probes.
fn plan(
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
type Corners = Option<(Vec3, Vec3)>;

/// The grid for a scene of the rays with `corners`. One that follows the view keeps its
/// place while the corners stay those it was laid from (ADR-0140).
fn grid_for(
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
        let unseen = self.unseen.load(Ordering::Relaxed);
        let steps = resources.bounced_light.steps(ctx.delta_time);
        state.steps = steps.filter(|_| !unseen);

        let handovers = resources.reflection_probes.handovers;
        state.follow_handovers(handovers, ctx.encoder);
        let view = view_line(resources, &table);
        let held = self.hold.load(Ordering::Relaxed);
        let laid = state.grid;
        let scene_changed = state.update_scene(ctx.device, &table, view, held);
        let (volumes_changed, replaced) =
            state.update_volumes(ctx.device, ctx.queue, resources, view.from);
        let light_changed = state.follow_light(ctx.device, resources);
        if let Some(mut grid) = state.grid {
            let moved = grid.follow(view);
            state.grid = Some(grid);
            // The volumes may have changed while the scene was prepared.
            let volumes = volumes_changed || state.fresh == Fresh::Measuring(0);
            state.plan(&grid, (scene_changed, volumes, light_changed, moved));
            let state = &mut *state;
            let elsewhere = laid != state.grid || volumes_changed;
            let light: FrameLight<'_> = (&light, (&**sky, &**sky_sampler), resources);
            state.measure_turn(ctx, (&grid, elsewhere), replaced.as_ref(), light);
            let more = unseen && !state.schedule.rests();
            for _ in 1..if more { UNSEEN_TURNS } else { 1 } {
                // Each turn writes the same uniforms, so the one before has to be on its way.
                submit_so_far(ctx);
                state.measure_turn(ctx, (&grid, false), None, light);
            }
        } else {
            state.measure_nothing(ctx.queue, scene_changed);
        }

        resources.outputs.borrow_mut().probes = Some(state.probes.resources().clone());
        Ok(())
    }
}

#[cfg(test)]
mod tests;
