//! The probes on the GPU, and the passes that measure them.

use crate::pass::{KeptBindGroups, LightBuffers};
use std::sync::Arc;

use wgpu::{
    BindGroup, BindGroupLayout, Buffer, CommandEncoder, ComputePipeline, Device, Queue, Sampler,
    TextureView,
};

use crate::shader;

use super::grid::{ProbeGridUniform, MAX_PROBES, PROBES_PER_FRAME, RAYS_PER_PROBE};
use super::volumes::{ProbeVolumeUniform, VolumeLayout, MAX_VOLUMES};
use super::Bvh;
use crate::work::{CountedDevice, CountedQueue};

/// Probes next to each other in the pictures. The shader has the same number.
const COLUMNS: u32 = 64;
const LIGHT_PIXELS: u32 = 8;
const DEPTH_PIXELS: u32 = 16;
/// Size of a `ProbeState` of the shader.
const STATE_SIZE: u64 = 32;
/// The buffers grow for the probes of volumes by this many probes at a time.
const VOLUME_STEP: u32 = 1024;

/// What surfaces read. It is the same from frame to frame.
#[derive(Clone)]
pub struct ProbeResources {
    pub grid: Arc<Buffer>,
    pub states: Arc<Buffer>,
    pub light: Arc<TextureView>,
    pub depth: Arc<TextureView>,
    /// The volumes, in the order in which they are read (`ProbeVolumeUniform`, ADR-0119).
    pub volumes: Arc<Buffer>,
    /// Probes that they hold.
    capacity: u32,
}

impl ProbeResources {
    fn new(device: &Device, probes: u32) -> Self {
        let picture = |label, pixels: u32| {
            let texture = device.make_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width: COLUMNS * pixels,
                    height: probes.div_ceil(COLUMNS) * pixels,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba16Float,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::STORAGE_BINDING,
                view_formats: &[],
                texture_binding_view_dimension: None,
            });
            Arc::new(texture.create_view(&wgpu::TextureViewDescriptor::default()))
        };
        let empty: ProbeGridUniform = bytemuck::Zeroable::zeroed();
        let grid = device.make_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Probe Grid"),
            contents: bytemuck::bytes_of(&empty),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        // Zeros, as every new buffer, until volumes are set.
        let volumes = device.make_buffer(&wgpu::BufferDescriptor {
            label: Some("Probe Volumes"),
            size: (MAX_VOLUMES * size_of::<ProbeVolumeUniform>()) as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            grid: Arc::new(grid),
            states: Arc::new(storage(device, "Probe States", probes, STATE_SIZE)),
            light: picture("Probe Light", LIGHT_PIXELS),
            depth: picture("Probe Depth", DEPTH_PIXELS),
            volumes: Arc::new(volumes),
            capacity: probes,
        }
    }
}

/// Where the light of a frame comes from.
pub struct LightSources<'a> {
    pub light: &'a LightBuffers,
    /// Cube map.
    pub sky: &'a TextureView,
    pub sky_sampler: &'a Sampler,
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
        let rays = storage(device, "Probe Rays", PROBES_PER_FRAME * RAYS_PER_PROBE, 16);

        let trace = [
            shader_file!("probe_trace.wgsl"),
            shader_file!("probes_volumes.wgsl"),
            shader_file!("probes.wgsl"),
            shader_file!("probe_common.wgsl"),
            shader_file!("octahedral.wgsl"),
        ]
        .concat();
        let trace_module = shader::create_shader_module(device, &trace, "Probe Trace");
        let trace = compute(device, &trace_module, "main");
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
        let needed = MAX_PROBES + volumes.probes().next_multiple_of(VOLUME_STEP);
        if needed > self.resources.capacity {
            self.resources = ProbeResources::new(device, needed);
            self.read_group =
                create_read_group(device, &self.trace, &self.resources, &self.sampler);
            self.update_group =
                create_update_group(device, &self.update_layout, &self.resources, &self.rays);
        }
        let uniform = volumes.uniform();
        queue.upload_buffer(&self.resources.volumes, 0, bytemuck::cast_slice(&uniform));
    }

    /// Switches the probes off for surfaces.
    pub fn disable(&self, queue: &Queue) {
        let empty: ProbeGridUniform = bytemuck::Zeroable::zeroed();
        queue.upload_buffer(&self.resources.grid, 0, bytemuck::bytes_of(&empty));
    }

    /// Measures the probes that a frame is for.
    pub(crate) fn measure(
        &self,
        groups: &mut KeptBindGroups,
        queue: &Queue,
        encoder: &mut CommandEncoder,
        frame: &ProbeGridUniform,
        sources: &LightSources<'_>,
    ) {
        queue.upload_buffer(&self.resources.grid, 0, bytemuck::bytes_of(frame));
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

fn compute(device: &Device, module: &wgpu::ShaderModule, entry: &str) -> ComputePipeline {
    compute_with(device, module, entry, None)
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
        wgpu::BindingResource::TextureView(&resources.light),
        wgpu::BindingResource::TextureView(&resources.depth),
        resources.volumes.as_entire_binding(),
    ];
    group(device, layout, bindings)
}
