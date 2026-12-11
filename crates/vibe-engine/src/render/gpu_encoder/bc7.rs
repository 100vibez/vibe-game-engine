//! Runs the BC7 compute shader of `block_compression` on the engine's device.
//!
//! Adapted from `src/block_compressor.rs` of block_compression 0.11.0
//! (<https://github.com/hasenbanck/block_compression>), MIT; the notice is in `mod.rs`. The
//! library's `GpuBlockCompressor` holds a list of tasks for all its formats. The engine
//! compresses only colours on the GPU, one part of a level per command, so this keeps BC7
//! and one dispatch at a time. `bc7.wgsl` is the library's shader, unchanged.

use std::num::NonZeroU64;

use block_compression::BC7Settings;
use bytemuck::{Pod, Zeroable};
use vibe_renderer::work::{CountedDevice, CountedQueue};

/// The name of the shader's function.
const ENTRY_POINT: &str = "compress_bc7";

/// What the shader reads from its uniform buffer.
#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
struct Uniforms {
    /// Width of the part in pixels.
    width: u32,
    /// Height of the part in pixels.
    height: u32,
    /// The row of the texture where the part starts.
    texture_y_offset: u32,
    /// Where the blocks of the part start in the result, in units of 4 bytes.
    blocks_offset: u32,
}

/// Rows of a level that one command compresses.
pub(super) struct Part<'a> {
    /// One level of the texture, as stored values (not sRGB).
    pub source: &'a wgpu::TextureView,
    /// Width of the level in pixels, a multiple of 4.
    pub width: u32,
    /// The first row, a multiple of 4.
    pub first_row: u32,
    /// Rows, a multiple of 4.
    pub rows: u32,
    /// The storage buffer that receives the blocks.
    pub result: &'a wgpu::Buffer,
    /// Where the blocks of the part start in `result`, in bytes.
    pub offset: u32,
    /// The effort.
    pub settings: BC7Settings,
}

/// The shader's pipeline, and the buffers that pass the size and the settings.
pub(super) struct Bc7Compressor {
    layout: wgpu::BindGroupLayout,
    pipeline: wgpu::ComputePipeline,
    uniforms: wgpu::Buffer,
    settings: wgpu::Buffer,
}

impl Bc7Compressor {
    /// Compiles the shader, which can take seconds.
    pub fn new(device: &wgpu::Device) -> Self {
        // The library creates the module with `create_shader_module_trusted`, with the
        // checks of bounds, loops and integer division on, and those of ray queries, task
        // shaders and mesh shaders off. This shader has none of the last three, so the safe
        // call, which turns every check on, gives the same code.
        let module = device.create_shader_module(wgpu::include_wgsl!("bc7.wgsl"));
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("BC7 Compression"),
            entries: &layout_entries(),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("BC7 Compression"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.make_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("BC7 Compression"),
            layout: Some(&pipeline_layout),
            module: &module,
            entry_point: Some(ENTRY_POINT),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            cache: None,
        });
        let buffer = |label, size: usize, usage| {
            device.make_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: size as u64,
                usage: usage | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        Self {
            layout,
            pipeline,
            uniforms: buffer(
                "BC7 Uniforms",
                size_of::<Uniforms>(),
                wgpu::BufferUsages::UNIFORM,
            ),
            settings: buffer(
                "BC7 Settings",
                size_of::<BC7Settings>(),
                wgpu::BufferUsages::STORAGE,
            ),
        }
    }

    /// Compresses one part, in a command of its own.
    pub fn compress(&self, device: &wgpu::Device, queue: &wgpu::Queue, part: &Part<'_>) {
        let uniforms = Uniforms {
            width: part.width,
            height: part.rows,
            texture_y_offset: part.first_row,
            blocks_offset: part.offset / 4,
        };
        // The writes reach the GPU before the command below, and after the earlier ones.
        queue.upload_buffer(&self.uniforms, 0, bytemuck::bytes_of(&uniforms));
        queue.upload_buffer(&self.settings, 0, bytemuck::bytes_of(&part.settings));
        let bind_group = device.make_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("BC7 Compression"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(part.source),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: part.result.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: self.uniforms.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: self.settings.as_entire_binding(),
                },
            ],
        });
        let mut encoder = device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_compute_pass(&Default::default());
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &bind_group, &[]);
            // A group of the shader compresses 8 by 8 blocks of 4 by 4 pixels.
            let groups = |pixels: u32| pixels.div_ceil(4).div_ceil(8);
            pass.dispatch_workgroups(groups(part.width), groups(part.rows), 1);
        }
        queue.submit([encoder.finish()]);
    }
}

/// The source texture, the result, the size and the settings.
fn layout_entries() -> [wgpu::BindGroupLayoutEntry; 4] {
    let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::COMPUTE,
        ty,
        count: None,
    };
    let buffer = |ty, min_binding_size| wgpu::BindingType::Buffer {
        ty,
        has_dynamic_offset: false,
        min_binding_size,
    };
    let settings_size = NonZeroU64::new(size_of::<BC7Settings>() as u64);
    [
        entry(
            0,
            wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
        ),
        entry(
            1,
            buffer(wgpu::BufferBindingType::Storage { read_only: false }, None),
        ),
        entry(2, buffer(wgpu::BufferBindingType::Uniform, None)),
        entry(
            3,
            buffer(
                wgpu::BufferBindingType::Storage { read_only: true },
                settings_size,
            ),
        ),
    ]
}
