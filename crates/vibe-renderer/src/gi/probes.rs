//! The probes on the GPU, and the passes that measure them.

use crate::pass::{create_exposure_buffer, KeptBindGroups, LightBuffers, NO_EXPOSURE};

use wgpu::{
    BindGroup, BindGroupLayout, Buffer, CommandEncoder, ComputePipeline, Device, Queue, Sampler,
    TextureView,
};

use crate::light_uniform::LampUniform;
use crate::shader;

use super::grid::{ProbeGridUniform, MAX_PROBES, PROBES_PER_FRAME, RAYS_PER_PROBE};
use super::layers::{Layers, GRID_EVERY, LAYERS};
use super::transition::{ProbeGrids, Transition};
use super::volumes::VolumeLayout;
use super::{Bvh, GlowTree, Steps};
use crate::timing::TimedEncoder;
use crate::work::{CountedDevice, CountedQueue};

mod bindings;
mod changes;
mod choose;
mod look;
mod mixed;
mod picture;
mod report;
mod resources;
mod scene;
mod sources;
mod surfaces;

use bindings::{
    compute_with, compute_with_constants, create_read_group, create_update_group, entries,
    update_layout,
};
use changes::Changes;
use choose::{Choose, RAYS_AT};
use mixed::{MixedProbes, Shown};
pub(crate) use picture::Picture;
use report::Report;
pub use resources::ProbeResources;
use resources::{COPY, SHOWN};
pub(crate) use scene::skip_table;
use scene::TracedScene;
use sources::{trace_source, update_source};
use surfaces::OnSurfaces;

/// The buffers grow for the probes of volumes by this many probes at a time.
const VOLUME_STEP: u32 = 1024;

/// The least factor of an exposure that the probes divide by.
const LEAST_EXPOSURE: f32 = 1e-30;

/// The largest light that a probe can hold, before the exposure (`PROBE_LIGHT_UNIT`).
const LARGEST_LIGHT: f32 = 65504.0 * 16.0;

/// Where the light of a frame comes from.
pub struct LightSources<'a> {
    pub light: &'a LightBuffers,
    /// Cube map.
    pub sky: &'a TextureView,
    pub sky_sampler: &'a Sampler,
    pub(crate) picture: Picture,
    /// The factor of the automatic exposure in the frame before, if there is one.
    pub(crate) automatic: Option<&'a Buffer>,
    /// Whether a covered place without a probe of use is dark, rather than lit by the sky.
    pub dark: bool,
    /// The most that the shown light may change, or `None` when it may change at once, as
    /// while nobody sees the picture.
    pub(crate) steps: Option<Steps>,
    /// How often a probe counts as measured when what it measures has arrived.
    pub(crate) arrived: f32,
    /// In how many measurements after that the average until then gives way to a new one.
    pub(crate) passage: f32,
    /// How often a probe is measured before it rests.
    pub(crate) rounds: f32,
    /// Whether what is measured can still be far from the light at rest.
    pub(crate) arrives: bool,
    /// All probes: those of the grid, of the volumes and at surfaces.
    pub(crate) probes: u32,
    /// The lamps and suns, at rest and changed.
    pub(crate) layers: &'a Layers,
    /// Whether this is the first turn of the frame, which adds layers to others.
    pub(crate) first_turn: bool,
}

/// Measures the light at the probes of a grid and of its volumes.
pub struct Probes {
    resources: ProbeResources,
    sampler: Sampler,
    rays: Buffer,
    choose: Choose,
    changes: Changes,
    trace: ComputePipeline,
    read_group: BindGroup,
    sources_layout: BindGroupLayout,
    update_light: ComputePipeline,
    update_depth: ComputePipeline,
    update_state: ComputePipeline,
    update_layout: BindGroupLayout,
    update_group: BindGroup,
    mixed: MixedProbes,
    shown: Shown,
    report: Report,
    /// A copy of the factor of the automatic exposure, and whether it has one. The buffer of
    /// the exposure itself is there only from the second frame on.
    automatic: (Buffer, bool),
    scene: Option<TracedScene>,
    /// The first box of an older scene of the rays behind it, or 0.
    older_scene: u32,
    on_surfaces: OnSurfaces,
    /// What the buffer of the grids holds after the grid being measured (ADR-0140).
    written: [u8; REST],
}

/// Rays of a probe in one frame that look at glowing bodies.
const GLOW_RAYS: u32 = 8;
/// What the rays of a probe bring in a frame: the light at rest and that of each layer, and two rows
/// for each ray towards a glowing body (`probe_turns.wgsl`).
const ROWS_OF_PROBE: u32 = RAYS_PER_PROBE * (1 + LAYERS as u32) + 2 * GLOW_RAYS;

/// The bytes of the grids after the grid being measured: the copy and its weight.
const REST: usize = size_of::<ProbeGrids>() - size_of::<ProbeGridUniform>();

fn rest_of(grids: &ProbeGrids) -> [u8; REST] {
    let bytes = &bytemuck::bytes_of(grids)[size_of::<ProbeGridUniform>()..];
    bytes.try_into().expect("the rest of the grids")
}

impl Probes {
    /// Creates the probes and their pipelines.
    #[must_use]
    pub fn new(device: &Device) -> Self {
        let resources = ProbeResources::new(device, MAX_PROBES);
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Probe Sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        // It also carries the states when the probes are copied (ADR-0140).
        let rays = device.make_buffer(&wgpu::BufferDescriptor {
            label: Some("Probe Rays"),
            size: u64::from(RAYS_AT + PROBES_PER_FRAME * ROWS_OF_PROBE) * 16,
            usage: wgpu::BufferUsages::STORAGE
                | wgpu::BufferUsages::COPY_SRC
                | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let trace_module = shader::create_shader_module(device, &trace_source(), "Probe Trace");
        let trace = compute_with_constants(device, &trace_module, &[("PROBE_RAYS", 1.0)]);
        let update_module = shader::create_shader_module(device, &update_source(), "Probe Update");
        let update_layout = update_layout(device);
        let update = |entry| compute_with(device, &update_module, entry, Some(&update_layout));
        let (update_light, update_depth, update_state) = (
            update("update_light"),
            update("update_depth"),
            update("update_state"),
        );
        Self {
            choose: Choose::new(device, &resources, &rays),
            changes: Changes::new(device),
            read_group: create_read_group(device, &trace, &resources, &sampler),
            sources_layout: trace.get_bind_group_layout(1),
            update_group: create_update_group(device, &update_layout, &resources, &rays),
            update_layout,
            trace,
            update_light,
            update_depth,
            update_state,
            resources,
            sampler,
            rays,
            mixed: MixedProbes::new(device),
            shown: Shown::default(),
            report: Report::new(device),
            automatic: (create_exposure_buffer(device), false),
            scene: None,
            older_scene: 0,
            on_surfaces: OnSurfaces::default(),
            written: rest_of(&ProbeGrids::none()),
        }
    }

    #[must_use]
    pub fn resources(&self) -> &ProbeResources {
        &self.resources
    }

    #[must_use]
    pub fn sampler(&self) -> &Sampler {
        &self.sampler
    }

    /// Replaces the scene that the rays go through. All its objects stop the light of lamps.
    /// `older` is the first box of an older scene behind it ([`Bvh::and_older`]), or 0.
    pub(crate) fn set_scene(&mut self, device: &Device, bvh: &Bvh, glow: GlowTree, older: u32) {
        self.scene = TracedScene::new(device, bvh, glow);
        self.older_scene = older;
    }

    /// Hands the rays another list of lights ([`Layers::new_lights`]).
    pub(crate) fn set_lights(&mut self, device: &Device, queue: &Queue, lights: &[LampUniform]) {
        self.changes.set_lights(device, queue, lights);
    }

    /// Leaves out the glow of the objects of the scene of the rays for which `dark` says so, by
    /// their numbers in the triangles. Returns whether others glow than before.
    pub(crate) fn leave_out_glow(&mut self, queue: &Queue, dark: impl Fn(u32) -> bool) -> bool {
        let scene = self.scene.as_mut();
        scene.is_some_and(|scene| scene.leave_out_glow(queue, dark))
    }

    /// Tells the rays which objects of their scene each lamp shines through ([`skip_table`]).
    pub(crate) fn set_skipped(&mut self, device: &Device, table: &[u32]) {
        if let Some(scene) = &mut self.scene {
            scene.set_skipped(device, table);
        }
    }

    /// Makes room for the probes of `volumes` and hands them to the shaders. When the
    /// buffers grow, every probe begins anew in them; they do not shrink.
    pub fn set_volumes(&mut self, device: &Device, queue: &Queue, volumes: &VolumeLayout) {
        self.replace_volumes(device, queue, volumes);
    }

    /// [`Self::set_volumes`], which returns the buffers that were replaced, whose probes
    /// [`Self::keep_copy`] can still copy in this frame (ADR-0140).
    pub(crate) fn replace_volumes(
        &mut self,
        device: &Device,
        queue: &Queue,
        volumes: &VolumeLayout,
    ) -> Option<ProbeResources> {
        let needed = MAX_PROBES + volumes.probes().next_multiple_of(VOLUME_STEP);
        let replaced = self.grow(device, needed);
        self.shown.volumes_changed();
        let uniform = volumes.uniform();
        queue.upload_buffer(&self.resources.volumes, 0, bytemuck::cast_slice(&uniform));
        replaced
    }

    /// Makes room for `needed` probes. Returns the buffers that were too small.
    fn grow(&mut self, device: &Device, needed: u32) -> Option<ProbeResources> {
        if needed <= self.resources.capacity {
            return None;
        }
        let grown = ProbeResources::new(device, needed);
        let replaced = std::mem::replace(&mut self.resources, grown);
        self.written = rest_of(&ProbeGrids::none());
        self.on_surfaces = OnSurfaces::default();
        self.read_group = create_read_group(device, &self.trace, &self.resources, &self.sampler);
        self.update_group =
            create_update_group(device, &self.update_layout, &self.resources, &self.rays);
        self.choose
            .set_resources(device, &self.resources, &self.rays);
        Some(replaced)
    }

    /// Keeps what the picture passes from (ADR-0140). When a transition starts in this
    /// frame, the probes as they were shown last are copied, from `replaced` if the buffers
    /// grew in it; when the buffers grew while one runs, its copy moves into the new ones.
    pub(crate) fn keep_copy(
        &self,
        queue: &Queue,
        encoder: &mut CommandEncoder,
        transition: &Transition,
        (started, replaced): (bool, Option<&ProbeResources>),
    ) {
        let rays = &self.rays;
        if let Some(replaced) = replaced {
            self.resources.go_on_from(encoder, replaced, rays);
        }
        let Some(copy) = transition.copy() else {
            return;
        };
        if started {
            let from = replaced.unwrap_or(&self.resources);
            self.resources.copy_from(encoder, (from, SHOWN), COPY, rays);
        } else if let Some(replaced) = replaced {
            self.resources
                .copy_from(encoder, (replaced, COPY), COPY, rays);
        } else {
            return;
        }
        self.resources.set_old_volumes(queue, &copy.volumes);
    }

    /// Forgets what the probes measured: none is of use until it is measured again.
    pub(crate) fn forget(&self, encoder: &mut CommandEncoder) {
        encoder.clear_buffer(&self.resources.states, 0, None);
    }

    /// Makes every place dark that asks for the light of the probes, until the next
    /// [`Self::measure`] or [`Self::switch_off`].
    pub(crate) fn give_no_light(&mut self, queue: &Queue) {
        self.resources.passing = false;
        self.write_grids(queue, &ProbeGrids::dark());
    }

    /// Switches the probes off for surfaces.
    pub fn disable(&self, queue: &Queue) {
        let empty: ProbeGridUniform = bytemuck::Zeroable::zeroed();
        queue.upload_buffer(&self.resources.grid, 0, bytemuck::bytes_of(&empty));
    }

    /// [`Self::disable`], which also ends a passage from older probes (ADR-0140).
    pub(crate) fn switch_off(&mut self, queue: &Queue) {
        self.resources.passing = false;
        self.write_grids(queue, &ProbeGrids::none());
    }

    /// Hands surfaces the grids: the grid being measured in every frame, as before
    /// ADR-0140, and the copy and its weight only when they changed, so that a frame
    /// without a passage uploads no more than it did.
    fn write_grids(&mut self, queue: &Queue, grids: &ProbeGrids) {
        queue.upload_buffer(&self.resources.grid, 0, bytemuck::bytes_of(&grids.now));
        let rest = rest_of(grids);
        if rest != self.written {
            let offset = size_of::<ProbeGridUniform>() as u64;
            queue.upload_buffer(&self.resources.grid, offset, &rest);
            self.written = rest;
        }
    }

    /// Measures the probes that a frame is for, and hands surfaces their grid and the copy
    /// that the picture passes from, if any.
    pub(crate) fn measure(
        &mut self,
        groups: &mut KeptBindGroups,
        (device, queue, encoder): (&Device, &Queue, &mut CommandEncoder),
        (frame, transition): (&ProbeGridUniform, &Transition),
        sources: &LightSources<'_>,
    ) {
        let mut grids = transition.grids(frame, self.resources.capacity);
        // An exposure can be too small for a number that is divided by.
        grids.exposure = sources.picture.exposure.max(LEAST_EXPOSURE);
        grids.picture = sources.picture.after.max(LEAST_EXPOSURE);
        grids.contrast = sources.picture.contrast;
        (grids.arrived, grids.passage) = (sources.arrived, sources.passage);
        grids.rounds = sources.rounds;
        grids.dark = u32::from(sources.dark);
        grids.at_once = u32::from(sources.steps.is_none());
        if let Some(steps) = sources.steps {
            grids.light_step = steps.light;
            grids.share_step = steps.share;
        }
        grids.grid_every = GRID_EVERY;
        sources.layers.tell(&mut grids, sources.first_turn);
        if sources.layers.spans() {
            grids.older_scene = self.older_scene;
        }
        self.resources.passing = grids.weight < 1.0 && grids.mixed == 0;
        self.write_grids(queue, &grids);
        self.measure_turn(groups, encoder, frame, sources);
        let changes = sources.arrives || transition.copy().is_some();
        if changes || frame.update_count > 0 {
            self.report.forget();
        }
        let changes = (changes, self.report.next_frame(device));
        let picture = (sources.steps, &sources.picture);
        let (goes_on, forgotten) = self.shown.next_frame(frame, changes, picture);
        if let Some(first) = forgotten {
            self.resources.forget_shown(encoder, first);
            self.report.forget();
        }
        if goes_on {
            self.take_exposure(queue, encoder, sources.automatic);
            let automatic = &self.automatic.0;
            let (mixed, resources) = (&self.mixed, &self.resources);
            let what = (sources.probes, automatic, &self.report.flag.clone());
            let mut mix = |encoder: &mut _| mixed.mix(groups, encoder, resources, what);
            if frame.update_count > 0 {
                mix(encoder);
            } else {
                self.report.ask(encoder, mix);
            }
        }
    }

    /// Copies the factor of the automatic exposure, which is 1 without one.
    fn take_exposure(
        &mut self,
        queue: &Queue,
        encoder: &mut CommandEncoder,
        automatic: Option<&Buffer>,
    ) {
        let (own, had) = &mut self.automatic;
        if let Some(automatic) = automatic {
            encoder.copy_buffer_to_buffer(automatic, 0, own, 0, own.size());
        } else if *had {
            queue.upload_buffer(own, 0, bytemuck::bytes_of(&NO_EXPOSURE));
        }
        *had = automatic.is_some();
    }

    /// Whether surfaces read what was measured, and no light on its way to it.
    pub(crate) fn settled(&self) -> bool {
        self.shown.settled()
    }

    /// Measures the probes that a frame is for.
    fn measure_turn(
        &self,
        groups: &mut KeptBindGroups,
        encoder: &mut CommandEncoder,
        frame: &ProbeGridUniform,
        sources: &LightSources<'_>,
    ) {
        let Some(scene) = &self.scene else {
            return;
        };
        let resources = [
            scene.boxes(),
            scene.triangles(),
            self.rays.as_entire_binding(),
            sources.light.lighting.as_entire_binding(),
            wgpu::BindingResource::TextureView(sources.sky),
            wgpu::BindingResource::Sampler(sources.sky_sampler),
            self.changes.lights().as_entire_binding(),
            scene.skipped(),
            scene.glows(),
        ];
        let sources_group = groups.get(&wgpu::BindGroupDescriptor {
            label: Some("Probes"),
            layout: &self.sources_layout,
            entries: &entries(resources),
        });
        if frame.update_count == 0 {
            return;
        }
        let mut pass = encoder.start_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("Indirect Light"),
            timestamp_writes: None,
        });
        if sources.first_turn && sources.layers.has_steps() {
            self.changes.merge(groups, &mut pass, &self.resources);
        }
        self.choose.run(&mut pass, sources.probes);
        pass.set_pipeline(&self.trace);
        pass.set_bind_group(0, &self.read_group, &[]);
        pass.set_bind_group(1, &sources_group, &[]);
        pass.dispatch_workgroups(
            (frame.update_count * (frame.rays + GLOW_RAYS)).div_ceil(64),
            1,
            1,
        );

        pass.set_bind_group(0, &self.update_group, &[]);
        for (pipeline, groups) in [
            (&self.update_light, frame.update_count),
            (&self.update_depth, frame.update_count),
            (&self.update_state, frame.update_count.div_ceil(64)),
        ] {
            pass.set_pipeline(pipeline);
            pass.dispatch_workgroups(groups, 1, 1);
        }
    }
}

fn storage(device: &Device, label: &str, count: u32, size: u64) -> Buffer {
    device.make_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size: u64::from(count) * size,
        usage: wgpu::BufferUsages::STORAGE
            | wgpu::BufferUsages::COPY_SRC
            | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

#[cfg(test)]
mod mix_tests;
#[cfg(test)]
pub(super) use mix_tests::read_back;
#[cfg(test)]
mod stamp_tests;
