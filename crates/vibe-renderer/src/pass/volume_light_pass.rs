//! The light of the probes at each pixel of the G-buffer, for a scene with volumes of probes
//! (ADR-0119). The deferred lighting reads it with one load, so that the loop over the
//! volumes and the reading of two sets of eight probes stay out of the surface shader.

use std::sync::{Arc, Mutex};

use wgpu::{
    BindGroupLayout, Buffer, ComputePipeline, Device, PipelineLayout, Queue, Sampler, ShaderStages,
};

use crate::timing::TimedEncoder;
use crate::work::{CountedDevice, CountedQueue};

use super::node::{NodeContext, NodeError, PassResources};

/// Bytes of a pixel of the result: the two lights in RGB9E5, and their share in a half float.
const PIXEL_BYTES: u64 = 12;
/// Bytes before the pixels: their number in a row and in a column.
const HEADER_BYTES: u64 = 8;
/// Pixels along each side of a workgroup, as in `volume_light.wgsl`.
const GROUP: u32 = 8;
/// The entry points that read the samples, in the order in which they run.
const ENTRIES: [&str; 4] = ["first_volume", "second_volume", SURFACES, "grid"];
/// The one that reads the probes at surfaces, for a scene that has them (ADR-0191).
const SURFACES: &str = "surfaces";

/// Finds the light of the probes for each pixel.
pub struct VolumeLightPass {
    pipelines: [ComputePipeline; ENTRIES.len()],
    /// The same, for the copy that the picture passes from (ADR-0140).
    old_pipelines: [ComputePipeline; ENTRIES.len()],
    upsample: ComputePipeline,
    frame_layout: BindGroupLayout,
    probes_layout: BindGroupLayout,
    sampler: Sampler,
    /// The result and the samples, for a G-buffer of the size they were made for.
    target: Mutex<Option<(wgpu::Extent3d, Targets)>>,
}

impl VolumeLightPass {
    /// Creates the pass and its pipelines.
    #[must_use]
    pub fn new(device: &Device) -> Self {
        let module = crate::shader::create_shader_module(device, &source(), "Volume Light");
        let (frame_layout, probes_layout) = layouts(device);
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Volume Light"),
            bind_group_layouts: &[Some(&frame_layout), Some(&probes_layout)],
            immediate_size: 0,
        });
        let pipelines = ENTRIES.map(|entry| pipeline(device, &module, &layout, (entry, false)));
        let old_pipelines = ENTRIES.map(|entry| pipeline(device, &module, &layout, (entry, true)));
        let upsample = pipeline(device, &module, &layout, ("upsample", false));
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Volume Light Probes"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        Self {
            pipelines,
            old_pipelines,
            upsample,
            frame_layout,
            probes_layout,
            sampler,
            target: Mutex::new(None),
        }
    }

    /// The buffers for a G-buffer of `size`, made again when the size changes.
    fn targets(&self, device: &Device, queue: &Queue, size: wgpu::Extent3d) -> Targets {
        let mut target = self.target.lock().expect("volume light lock poisoned");
        if let Some((_, made)) = target.as_ref().filter(|(made, _)| *made == size) {
            return made.clone();
        }
        let half = (size.width.div_ceil(2), size.height.div_ceil(2));
        let made = Targets {
            light: light_buffer(device, queue, "Volume Light", (size.width, size.height), 1),
            // Those of the probes being measured, then those of the copy (ADR-0140).
            samples: light_buffer(device, queue, "Volume Light Samples", half, 2),
        };
        *target = Some((size, made.clone()));
        made
    }

    /// Finds the light of the probes for each pixel of the G-buffer, and returns the buffer
    /// with it. `None` when the frame has no normals or no probes yet.
    pub fn draw(
        &self,
        ctx: &mut NodeContext<'_>,
        resources: &PassResources,
    ) -> Result<Option<Arc<Buffer>>, NodeError> {
        let (Some(depth), Some(normals)) = (
            resources.targets.depth.as_ref(),
            resources.targets.normals.as_ref(),
        ) else {
            return Ok(None);
        };
        let Some(probes) = resources.outputs.borrow().probes.clone() else {
            return Ok(None);
        };
        let size = depth.texture().size();
        let targets = self.targets(ctx.device, ctx.queue, size);
        let camera = &resources.view()?.camera;
        let frame = ctx.bind_groups.get(&wgpu::BindGroupDescriptor {
            label: Some("Volume Light Frame"),
            layout: &self.frame_layout,
            entries: &entries([
                camera.as_entire_binding(),
                wgpu::BindingResource::TextureView(normals),
                wgpu::BindingResource::TextureView(depth),
                targets.light.as_entire_binding(),
                targets.samples.as_entire_binding(),
            ]),
        });
        let (passing, at_surfaces) = (probes.passing, probes.at_surfaces);
        let runs = |entry: &&str| at_surfaces || **entry != *SURFACES;
        let probes = self.probes_group(ctx.bind_groups, &probes);
        let mut pass = ctx
            .encoder
            .start_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("Volume Light"),
                timestamp_writes: None,
            });
        pass.set_bind_group(0, &frame, &[]);
        pass.set_bind_group(1, &probes, &[]);
        let half = (size.width.div_ceil(2), size.height.div_ceil(2));
        let old = ENTRIES.iter().zip(&self.old_pipelines);
        let all = (ENTRIES.iter().zip(&self.pipelines)).chain(old.filter(|_| passing));
        for (_, pipeline) in all.filter(|(entry, _)| runs(entry)) {
            pass.set_pipeline(pipeline);
            pass.dispatch_workgroups(half.0.div_ceil(GROUP), half.1.div_ceil(GROUP), 1);
        }
        pass.set_pipeline(&self.upsample);
        pass.dispatch_workgroups(size.width.div_ceil(GROUP), size.height.div_ceil(GROUP), 1);
        Ok(Some(targets.light))
    }
}

impl VolumeLightPass {
    /// The group of the probes: the grid, the states, the pictures and the volumes.
    fn probes_group(
        &self,
        groups: &mut super::kept_bind_groups::KeptBindGroups,
        probes: &crate::gi::ProbeResources,
    ) -> wgpu::BindGroup {
        groups.get(&wgpu::BindGroupDescriptor {
            label: Some("Volume Light Probes"),
            layout: &self.probes_layout,
            entries: &entries([
                probes.grid.as_entire_binding(),
                probes.states.as_entire_binding(),
                wgpu::BindingResource::TextureView(&probes.light),
                wgpu::BindingResource::TextureView(&probes.depth),
                wgpu::BindingResource::Sampler(&self.sampler),
                probes.volumes.as_entire_binding(),
            ]),
        })
    }
}

/// The shader of the pass.
fn source() -> String {
    [
        shader_file!("volume_light.wgsl"),
        shader_file!("place_of_depth.wgsl"),
        shader_file!("rgb9e5.wgsl"),
        shader_file!("probes_volumes.wgsl"),
        shader_file!("probes_surfaces.wgsl"),
        shader_file!("probe_tables.wgsl"),
        shader_file!("probe_cells.wgsl"),
        shader_file!("probes.wgsl"),
        shader_file!("probe_common.wgsl"),
        shader_file!("octahedral.wgsl"),
    ]
    .concat()
}

/// The light of each pixel, and of each sample.
#[derive(Clone)]
struct Targets {
    light: Arc<Buffer>,
    samples: Arc<Buffer>,
}

/// A buffer for the light of `sets` times `width` × `height` pixels, which begins with the
/// width.
fn light_buffer(
    device: &Device,
    queue: &Queue,
    label: &str,
    (width, height): (u32, u32),
    sets: u64,
) -> Arc<Buffer> {
    let pixels = sets * u64::from(width) * u64::from(height);
    let buffer = device.make_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size: HEADER_BYTES + pixels * PIXEL_BYTES,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    queue.upload_buffer(&buffer, 0, bytemuck::cast_slice(&[width, height]));
    Arc::new(buffer)
}

/// The pipeline of an entry point, which reads the probes being measured or, with `old`, the
/// copy that the picture passes from.
fn pipeline(
    device: &Device,
    module: &wgpu::ShaderModule,
    layout: &PipelineLayout,
    (entry, old): (&str, bool),
) -> ComputePipeline {
    let constants = [("PROBE_SET_OLD", f64::from(u8::from(old)))];
    device.make_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some(entry),
        layout: Some(layout),
        module,
        entry_point: Some(entry),
        compilation_options: wgpu::PipelineCompilationOptions {
            constants: &constants,
            ..Default::default()
        },
        cache: None,
    })
}

/// The layouts of the frame's group (the camera, the G-buffer and the result) and of the
/// probes' group, which the three entry points share.
fn layouts(device: &Device) -> (BindGroupLayout, BindGroupLayout) {
    use wgpu::BindingType as T;
    let buffer = |ty| T::Buffer {
        ty,
        has_dynamic_offset: false,
        min_binding_size: None,
    };
    let texture = |sample_type| T::Texture {
        sample_type,
        view_dimension: wgpu::TextureViewDimension::D2,
        multisampled: false,
    };
    // The pictures of the probes: layer 0 for those being measured, 1 for the copy.
    let layers = T::Texture {
        sample_type: wgpu::TextureSampleType::Float { filterable: true },
        view_dimension: wgpu::TextureViewDimension::D2Array,
        multisampled: false,
    };
    let read_only = wgpu::BufferBindingType::Storage { read_only: true };
    let frame = [
        buffer(wgpu::BufferBindingType::Uniform),
        texture(wgpu::TextureSampleType::Float { filterable: false }),
        texture(wgpu::TextureSampleType::Depth),
        buffer(wgpu::BufferBindingType::Storage { read_only: false }),
        buffer(wgpu::BufferBindingType::Storage { read_only: false }),
    ];
    let probes = [
        buffer(wgpu::BufferBindingType::Uniform),
        buffer(read_only),
        layers,
        layers,
        T::Sampler(wgpu::SamplerBindingType::Filtering),
        buffer(read_only),
    ];
    (
        layout(device, "Volume Light Frame", &frame),
        layout(device, "Volume Light Probes", &probes),
    )
}

fn layout(device: &Device, label: &str, types: &[wgpu::BindingType]) -> BindGroupLayout {
    let entries: Vec<_> = (0..)
        .zip(types)
        .map(|(binding, ty)| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: ShaderStages::COMPUTE,
            ty: *ty,
            count: None,
        })
        .collect();
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some(label),
        entries: &entries,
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

#[cfg(test)]
mod tests {
    use wgpu::naga;

    // ADR-0140: the entry points read the probes being measured or the copy, as a constant of
    // their pipeline says, so the shader has to declare it.
    #[test]
    fn the_shader_is_valid_and_declares_its_constants() {
        let module = naga::front::wgsl::parse_str(&super::source()).expect("parses");
        let flags = naga::valid::ValidationFlags::all();
        naga::valid::Validator::new(flags, naga::valid::Capabilities::all())
            .validate(&module)
            .expect("valid");
        let mut names: Vec<_> = module
            .overrides
            .iter()
            .filter_map(|(_, o)| o.name.as_deref())
            .collect();
        names.sort_unstable();
        assert_eq!(names, ["PROBE_RAYS", "PROBE_SET_OLD"]);
    }
}
