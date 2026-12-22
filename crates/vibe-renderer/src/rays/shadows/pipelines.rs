//! Pipelines for the common visibility samples, separable filtering and optional history.
use wgpu::{
    BindGroup, BindGroupLayout, BindingResource, BindingType, BufferBindingType, ComputePipeline,
    Device, Queue, ShaderStages, TextureSampleType, TextureView, TextureViewDimension,
};

use super::{super::RayScene, RayShadowDenoiser, Targets};
use crate::pass::{NodeContext, NodeError, PassResources};
use crate::work::{CountedDevice, CountedQueue};

const UNIFORM: BindingType = buffer(BufferBindingType::Uniform);
const READ: BindingType = buffer(BufferBindingType::Storage { read_only: true });
const WRITE: BindingType = buffer(BufferBindingType::Storage { read_only: false });
const DEPTH: BindingType = texture(TextureSampleType::Depth, TextureViewDimension::D2);
const FLOAT: BindingType = texture(
    TextureSampleType::Float { filterable: false },
    TextureViewDimension::D2,
);
const NOISE: BindingType = texture(
    TextureSampleType::Float { filterable: false },
    TextureViewDimension::D2Array,
);

pub(super) struct Pipelines {
    trace: ComputePipeline,
    trace_layout: BindGroupLayout,
    spatial: [ComputePipeline; 2],
    spatial_layout: BindGroupLayout,
    resolve: ComputePipeline,
    resolve_layout: BindGroupLayout,
    noise: TextureView,
}

pub(super) struct Sources {
    trace: String,
    spatial: String,
    resolve: String,
}

impl Sources {
    pub fn new() -> Self {
        let common = [
            shader_file!("octahedral.wgsl"),
            shader_file!("rays/shadows/common.wgsl"),
        ]
        .concat();
        #[cfg(not(target_arch = "wasm32"))]
        let rays = super::super::pipeline::shader_source(crate::rays::RayBackend::Hardware, 0);
        #[cfg(target_arch = "wasm32")]
        let rays = super::super::pipeline::shader_source(crate::rays::RayBackend::Software, 0);
        Self {
            trace: format!(
                "{rays}\n{common}\n{}",
                shader_file!("rays/shadows/trace.wgsl")
            ),
            spatial: format!("{common}\n{}", shader_file!("rays/shadows/spatial.wgsl")),
            resolve: format!("{common}\n{}", shader_file!("rays/shadows/resolve.wgsl")),
        }
    }
}

impl Pipelines {
    pub fn new(
        device: &Device,
        queue: &Queue,
        scene: &RayScene,
        denoiser: RayShadowDenoiser,
        sources: &Sources,
    ) -> Self {
        let trace_layout = layout(
            device,
            "Ray shadow inputs",
            &[UNIFORM, DEPTH, FLOAT, NOISE, WRITE, READ, READ, FLOAT],
        );
        let spatial_layout = layout(device, "Ray shadow spatial filter", &[UNIFORM, READ, WRITE]);
        let resolve_layout = layout(
            device,
            "Ray shadow resolve",
            &[UNIFORM, READ, READ, WRITE, WRITE, DEPTH, FLOAT],
        );
        let trace = pipelines(
            device,
            &sources.trace,
            &[scene.layout(), &trace_layout],
            ["trace_shadow"],
            &[("MOVING_SAMPLES", f64::from(denoiser.moving_samples()))],
        )[0]
        .clone();
        let spatial = pipelines(
            device,
            &sources.spatial,
            &[&spatial_layout],
            ["horizontal", "vertical"],
            &[],
        );
        let resolve = pipelines(
            device,
            &sources.resolve,
            &[&resolve_layout],
            ["resolve_shadow"],
            &[],
        )[0]
        .clone();
        Self {
            trace,
            trace_layout,
            spatial,
            spatial_layout,
            resolve,
            resolve_layout,
            noise: noise(device, queue),
        }
    }

    pub fn draw(
        &self,
        ctx: &mut NodeContext<'_>,
        resources: &PassResources,
        target: &Targets,
        scene: &RayScene,
    ) -> Result<(), NodeError> {
        let (depth, normals, motion) = inputs(resources)?;
        let size = (target.size.0.div_ceil(8), target.size.1.div_ceil(8));
        self.trace(ctx, target, scene, (depth, normals, motion), size);
        self.filter(ctx, target, size);
        self.resolve(ctx, target, depth, motion, size);
        Ok(())
    }

    fn trace(
        &self,
        ctx: &mut NodeContext<'_>,
        target: &Targets,
        scene: &RayScene,
        (depth, normals, motion): (&TextureView, &TextureView, &TextureView),
        size: (u32, u32),
    ) {
        let uniform = target.frame.as_entire_binding();
        let trace = group(
            ctx,
            &self.trace_layout,
            [
                uniform.clone(),
                BindingResource::TextureView(depth),
                BindingResource::TextureView(normals),
                BindingResource::TextureView(&self.noise),
                target.raw.as_entire_binding(),
                target.previous_models.as_entire_binding(),
                target.history[0].as_entire_binding(),
                BindingResource::TextureView(motion),
            ],
        );
        dispatch(
            ctx,
            [Some(4), Some(5)],
            &self.trace,
            &[scene.bind_group(), &trace],
            size,
        );
    }

    fn filter(&self, ctx: &mut NodeContext<'_>, target: &Targets, size: (u32, u32)) {
        let uniform = target.frame.as_entire_binding();
        let horizontal = group(
            ctx,
            &self.spatial_layout,
            [
                uniform.clone(),
                target.raw.as_entire_binding(),
                target.horizontal.as_entire_binding(),
            ],
        );
        let vertical = group(
            ctx,
            &self.spatial_layout,
            [
                uniform.clone(),
                target.horizontal.as_entire_binding(),
                target.raw.as_entire_binding(),
            ],
        );
        dispatch(
            ctx,
            [Some(6), Some(7)],
            &self.spatial[0],
            &[&horizontal],
            size,
        );
        dispatch(
            ctx,
            [Some(8), Some(9)],
            &self.spatial[1],
            &[&vertical],
            size,
        );
    }

    fn resolve(
        &self,
        ctx: &mut NodeContext<'_>,
        target: &Targets,
        depth: &TextureView,
        motion: &TextureView,
        size: (u32, u32),
    ) {
        let uniform = target.frame.as_entire_binding();
        let resolve = group(
            ctx,
            &self.resolve_layout,
            [
                uniform,
                target.raw.as_entire_binding(),
                target.history[0].as_entire_binding(),
                target.history[1].as_entire_binding(),
                target.visibility.as_entire_binding(),
                BindingResource::TextureView(depth),
                BindingResource::TextureView(motion),
            ],
        );
        dispatch(ctx, [Some(10), Some(11)], &self.resolve, &[&resolve], size);
    }
}

fn inputs(
    resources: &PassResources,
) -> Result<(&TextureView, &TextureView, &TextureView), NodeError> {
    let missing = |name: &str| NodeError::MissingResource(name.into());
    let depth = resources
        .targets
        .depth
        .as_deref()
        .ok_or_else(|| missing("ray shadow depth"))?;
    let normals = resources
        .targets
        .normals
        .as_deref()
        .ok_or_else(|| missing("ray shadow normals"))?;
    let motion = resources
        .targets
        .motion_vectors
        .as_deref()
        .ok_or_else(|| missing("ray shadow motion"))?;
    Ok((depth, normals, motion))
}

fn dispatch(
    ctx: &mut NodeContext<'_>,
    timestamps: [Option<u32>; 2],
    pipeline: &ComputePipeline,
    groups: &[&BindGroup],
    size: (u32, u32),
) {
    let [begin, end] = timestamps;
    let query = (begin.is_some() || end.is_some())
        .then(|| crate::timing::benchmark_query(false))
        .flatten();
    let mut pass = ctx
        .encoder
        .begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: None,
            timestamp_writes: query
                .as_ref()
                .map(|query_set| wgpu::ComputePassTimestampWrites {
                    query_set,
                    beginning_of_pass_write_index: begin,
                    end_of_pass_write_index: end,
                }),
        });
    pass.set_pipeline(pipeline);
    for (index, group) in groups.iter().enumerate() {
        pass.set_bind_group(index as u32, *group, &[]);
    }
    pass.dispatch_workgroups(size.0, size.1, 1);
}

fn group<'a, const N: usize>(
    ctx: &mut NodeContext<'_>,
    layout: &BindGroupLayout,
    resources: [BindingResource<'a>; N],
) -> BindGroup {
    let entries: Vec<_> = resources
        .into_iter()
        .enumerate()
        .map(|(index, resource)| wgpu::BindGroupEntry {
            binding: index as u32,
            resource,
        })
        .collect();
    ctx.bind_groups.get(&wgpu::BindGroupDescriptor {
        label: Some("Ray shadow pass"),
        layout,
        entries: &entries,
    })
}

fn layout(device: &Device, name: &str, types: &[BindingType]) -> BindGroupLayout {
    let entries: Vec<_> = types
        .iter()
        .enumerate()
        .map(|(index, &ty)| wgpu::BindGroupLayoutEntry {
            binding: index as u32,
            visibility: ShaderStages::COMPUTE,
            ty,
            count: None,
        })
        .collect();
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some(name),
        entries: &entries,
    })
}

fn pipelines<const N: usize>(
    device: &Device,
    source: &str,
    groups: &[&BindGroupLayout],
    entries: [&str; N],
    constants: &[(&str, f64)],
) -> [ComputePipeline; N] {
    let module = crate::shader::create_shader_module(device, source, "Sized lamp shadows");
    let layouts: Vec<_> = groups.iter().copied().map(Some).collect();
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("Sized lamp shadows"),
        bind_group_layouts: &layouts,
        immediate_size: 0,
    });
    entries.map(|entry| {
        device.make_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some(entry),
            layout: Some(&layout),
            module: &module,
            entry_point: Some(entry),
            compilation_options: wgpu::PipelineCompilationOptions {
                constants,
                ..Default::default()
            },
            cache: None,
        })
    })
}

const fn buffer(ty: BufferBindingType) -> BindingType {
    BindingType::Buffer {
        ty,
        has_dynamic_offset: false,
        min_binding_size: None,
    }
}

const fn texture(
    sample_type: TextureSampleType,
    view_dimension: TextureViewDimension,
) -> BindingType {
    BindingType::Texture {
        sample_type,
        view_dimension,
        multisampled: false,
    }
}

fn noise(device: &Device, queue: &Queue) -> TextureView {
    let size = wgpu::Extent3d {
        width: 32,
        height: 32,
        depth_or_array_layers: 16,
    };
    let texture = device.make_texture(&wgpu::TextureDescriptor {
        label: Some("Spatiotemporal shadow blue noise"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        texture_binding_view_dimension: Some(wgpu::TextureViewDimension::D2Array),
        format: wgpu::TextureFormat::Rg8Unorm,
        usage: wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    queue.upload_texture(
        texture.as_image_copy(),
        include_bytes!("noise.rg8"),
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(64),
            rows_per_image: Some(32),
        },
        size,
    );
    texture.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(TextureViewDimension::D2Array),
        ..Default::default()
    })
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use wgpu::naga;

    #[test]
    fn req_rnd_027_sized_lamp_shaders_validate() {
        let sources = super::Sources::new();
        for source in [sources.trace, sources.spatial, sources.resolve] {
            let module = naga::front::wgsl::parse_str(&source)
                .unwrap_or_else(|error| panic!("{}", error.emit_to_string(&source)));
            naga::valid::Validator::new(
                naga::valid::ValidationFlags::all(),
                naga::valid::Capabilities::all(),
            )
            .validate(&module)
            .unwrap_or_else(|error| panic!("{}", error.emit_to_string(&source)));
        }
    }
}
