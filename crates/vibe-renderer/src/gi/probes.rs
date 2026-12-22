//! The probes on the GPU, and the passes that measure them.

use crate::pass::{KeptBindGroups, LightBuffers};

use wgpu::{
    BindGroup, BindGroupLayout, Buffer, CommandEncoder, ComputePipeline, Device, Queue, Sampler,
    TextureView,
};

use crate::shader;

use super::grid::{ProbeGridUniform, MAX_PROBES, PROBES_PER_FRAME, RAYS_PER_PROBE};
use super::transition::{ProbeGrids, Transition};
use super::volumes::VolumeLayout;
use super::Bvh;
use crate::work::{CountedDevice, CountedQueue};

mod resources;

pub use resources::ProbeResources;
use resources::{DEPTH_PIXELS, LIGHT_PIXELS};

/// The buffers grow for the probes of volumes by this many probes at a time.
const VOLUME_STEP: u32 = 1024;

/// The least factor of an exposure that the probes divide by.
const LEAST_EXPOSURE: f32 = 1e-30;

/// Where the light of a frame comes from.
pub struct LightSources<'a> {
    pub light: &'a LightBuffers,
    /// Cube map.
    pub sky: &'a TextureView,
    pub sky_sampler: &'a Sampler,
    /// The factor of the exposure of the camera, by which the light was multiplied.
    pub exposure: f32,
    /// Whether a covered place without a probe of use is dark, rather than lit by the sky.
    pub dark: bool,
}

/// Measures the light at the probes of a grid and of its volumes.
pub struct Probes {
    resources: ProbeResources,
    sampler: Sampler,
    rays: Buffer,
    trace: ComputePipeline,
    read_group: BindGroup,
    sources_layout: BindGroupLayout,
    update_light: ComputePipeline,
    update_depth: ComputePipeline,
    update_state: ComputePipeline,
    update_layout: BindGroupLayout,
    update_group: BindGroup,
    /// Boxes and triangles of the scene.
    scene: Option<(Buffer, Buffer)>,
    /// What the buffer of the grids holds after the grid being measured (ADR-0140).
    written: [u8; REST],
}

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
            size: u64::from(PROBES_PER_FRAME * RAYS_PER_PROBE) * 16,
            usage: wgpu::BufferUsages::STORAGE
                | wgpu::BufferUsages::COPY_SRC
                | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let trace_module = shader::create_shader_module(device, &trace_source(), "Probe Trace");
        let trace = compute_with_constants(device, &trace_module, &[("PROBE_RAYS", 1.0)]);
        let update = [
            shader_file!("probe_update.wgsl"),
            shader_file!("probe_common.wgsl"),
            shader_file!("octahedral.wgsl"),
        ]
        .concat();
        let update_module = shader::create_shader_module(device, &update, "Probe Update");
        let update_layout = update_layout(device);
        let update = |entry| compute_with(device, &update_module, entry, Some(&update_layout));
        let (update_light, update_depth, update_state) = (
            update("update_light"),
            update("update_depth"),
            update("update_state"),
        );
        Self {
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
            scene: None,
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

    /// Replaces the scene that the rays go through.
    pub fn set_scene(&mut self, device: &Device, bvh: &Bvh) {
        if bvh.triangles.is_empty() {
            self.scene = None;
            return;
        }
        let create = |label, contents| {
            device.make_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(label),
                contents,
                usage: wgpu::BufferUsages::STORAGE,
            })
        };
        self.scene = Some((
            create("Trace Boxes", bytemuck::cast_slice(&bvh.nodes)),
            create("Trace Triangles", bytemuck::cast_slice(&bvh.triangles)),
        ));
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
        let mut replaced = None;
        if needed > self.resources.capacity {
            let grown = ProbeResources::new(device, needed);
            replaced = Some(std::mem::replace(&mut self.resources, grown));
            self.written = rest_of(&ProbeGrids::none());
            self.read_group =
                create_read_group(device, &self.trace, &self.resources, &self.sampler);
            self.update_group =
                create_update_group(device, &self.update_layout, &self.resources, &self.rays);
        }
        let uniform = volumes.uniform();
        queue.upload_buffer(&self.resources.volumes, 0, bytemuck::cast_slice(&uniform));
        replaced
    }

    /// Keeps what the picture passes from (ADR-0140). When a transition starts in this
    /// frame, the probes as they are now are copied, from `replaced` if the buffers grew in
    /// it; when the buffers grew while one runs, its copy moves into the new ones.
    pub(crate) fn keep_copy(
        &self,
        queue: &Queue,
        encoder: &mut CommandEncoder,
        transition: &Transition,
        (started, replaced): (bool, Option<&ProbeResources>),
    ) {
        let Some(copy) = transition.copy() else {
            return;
        };
        let rays = &self.rays;
        if started {
            let from = replaced.unwrap_or(&self.resources);
            self.resources.copy_from(encoder, (from, false), rays);
        } else if let Some(replaced) = replaced {
            self.resources.copy_from(encoder, (replaced, true), rays);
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
        (queue, encoder): (&Queue, &mut CommandEncoder),
        (frame, transition): (&ProbeGridUniform, &Transition),
        sources: &LightSources<'_>,
    ) {
        let mut grids = transition.grids(frame, self.resources.capacity);
        // An exposure can be too small for a number that is divided by.
        grids.exposure = sources.exposure.max(LEAST_EXPOSURE);
        grids.dark = u32::from(sources.dark);
        self.resources.passing = grids.weight < 1.0;
        self.write_grids(queue, &grids);
        let Some((boxes, triangles)) = &self.scene else {
            return;
        };
        let resources = [
            boxes.as_entire_binding(),
            triangles.as_entire_binding(),
            self.rays.as_entire_binding(),
            sources.light.lighting.as_entire_binding(),
            wgpu::BindingResource::TextureView(sources.sky),
            wgpu::BindingResource::Sampler(sources.sky_sampler),
            sources.light.lamps.as_entire_binding(),
        ];
        let sources_group = groups.get(&wgpu::BindGroupDescriptor {
            label: Some("Probes"),
            layout: &self.sources_layout,
            entries: &entries(resources),
        });
        if frame.update_count == 0 {
            return;
        }
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("Indirect Light"),
            timestamp_writes: None,
        });
        pass.set_pipeline(&self.trace);
        pass.set_bind_group(0, &self.read_group, &[]);
        pass.set_bind_group(1, &sources_group, &[]);
        pass.dispatch_workgroups((frame.update_count * frame.rays).div_ceil(64), 1, 1);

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
        usage: wgpu::BufferUsages::STORAGE,
        mapped_at_creation: false,
    })
}

/// The shader that measures the light at the probes.
fn trace_source() -> String {
    [
        shader_file!("rays/bvh.wgsl"),
        shader_file!("probe_trace.wgsl"),
        shader_file!("probes_volumes.wgsl"),
        shader_file!("probes.wgsl"),
        shader_file!("probe_common.wgsl"),
        shader_file!("octahedral.wgsl"),
    ]
    .concat()
}

/// Creates the pipeline of `main`, with values for constants that the shader may override.
fn compute_with_constants(
    device: &Device,
    module: &wgpu::ShaderModule,
    constants: &[(&str, f64)],
) -> ComputePipeline {
    device.make_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some("main"),
        layout: None,
        module,
        entry_point: Some("main"),
        compilation_options: wgpu::PipelineCompilationOptions {
            constants,
            ..Default::default()
        },
        cache: None,
    })
}

/// Creates a pipeline. Without a layout, it follows from what the shader uses.
fn compute_with(
    device: &Device,
    module: &wgpu::ShaderModule,
    entry: &str,
    layout: Option<&BindGroupLayout>,
) -> ComputePipeline {
    let layout = layout.map(|layout| {
        device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some(entry),
            bind_group_layouts: &[Some(layout)],
            immediate_size: 0,
        })
    });
    device.make_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some(entry),
        layout: layout.as_ref(),
        module,
        entry_point: Some(entry),
        compilation_options: wgpu::PipelineCompilationOptions::default(),
        cache: None,
    })
}

/// Creates a bind group whose bindings are numbered in the order of the resources.
fn group<const N: usize>(
    device: &Device,
    layout: &BindGroupLayout,
    resources: [wgpu::BindingResource<'_>; N],
) -> BindGroup {
    device.make_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("Probes"),
        layout,
        entries: &entries(resources),
    })
}

/// Bindings that are numbered in the order of the resources.
fn entries<const N: usize>(
    resources: [wgpu::BindingResource<'_>; N],
) -> Vec<wgpu::BindGroupEntry<'_>> {
    (0..)
        .zip(resources)
        .map(|(binding, resource)| wgpu::BindGroupEntry { binding, resource })
        .collect()
}

fn create_read_group(
    device: &Device,
    trace: &ComputePipeline,
    resources: &ProbeResources,
    sampler: &Sampler,
) -> BindGroup {
    let bindings = [
        resources.grid.as_entire_binding(),
        resources.states.as_entire_binding(),
        wgpu::BindingResource::TextureView(&resources.light),
        wgpu::BindingResource::TextureView(&resources.depth),
        wgpu::BindingResource::Sampler(sampler),
        resources.volumes.as_entire_binding(),
    ];
    group(device, &trace.get_bind_group_layout(0), bindings)
}

/// The layout of the three passes that add the rays to the probes. They share a group.
fn update_layout(device: &Device) -> BindGroupLayout {
    let buffer = |ty| wgpu::BindingType::Buffer {
        ty,
        has_dynamic_offset: false,
        min_binding_size: None,
    };
    let writable = || buffer(wgpu::BufferBindingType::Storage { read_only: false });
    let picture = || wgpu::BindingType::StorageTexture {
        access: wgpu::StorageTextureAccess::WriteOnly,
        format: wgpu::TextureFormat::Rgba16Float,
        view_dimension: wgpu::TextureViewDimension::D2,
    };
    let types = [
        buffer(wgpu::BufferBindingType::Uniform),
        writable(),
        buffer(wgpu::BufferBindingType::Storage { read_only: true }),
        writable(),
        writable(),
        picture(),
        picture(),
        buffer(wgpu::BufferBindingType::Storage { read_only: true }),
    ];
    let entries: Vec<_> = (0..)
        .zip(types)
        .map(|(binding, ty)| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty,
            count: None,
        })
        .collect();
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Probe Update Layout"),
        entries: &entries,
    })
}

fn create_update_group(
    device: &Device,
    layout: &BindGroupLayout,
    resources: &ProbeResources,
    rays: &Buffer,
) -> BindGroup {
    let light = storage(
        device,
        "Probe Light Memory",
        resources.capacity * LIGHT_PIXELS.pow(2),
        16,
    );
    let depth = storage(
        device,
        "Probe Depth Memory",
        resources.capacity * DEPTH_PIXELS.pow(2),
        8,
    );
    let bindings = [
        resources.grid.as_entire_binding(),
        resources.states.as_entire_binding(),
        rays.as_entire_binding(),
        light.as_entire_binding(),
        depth.as_entire_binding(),
        wgpu::BindingResource::TextureView(&resources.measured_light),
        wgpu::BindingResource::TextureView(&resources.measured_depth),
        resources.volumes.as_entire_binding(),
    ];
    group(device, layout, bindings)
}

#[cfg(test)]
mod mix_tests;
#[cfg(test)]
mod tests {
    use wgpu::naga;

    // ADR-0140: the rays of the probes are told apart from the surfaces by a constant that only
    // their pipeline sets, so the shader has to declare it.
    #[test]
    fn the_shader_of_the_rays_is_valid_and_declares_its_constant() {
        let module = naga::front::wgsl::parse_str(&super::trace_source()).expect("parses");
        let flags = naga::valid::ValidationFlags::all();
        naga::valid::Validator::new(flags, naga::valid::Capabilities::all())
            .validate(&module)
            .expect("valid");
        let names: Vec<_> = module
            .overrides
            .iter()
            .filter_map(|(_, o)| o.name.as_deref())
            .collect();
        assert_eq!(names, ["PROBE_RAYS"]);
    }
}
