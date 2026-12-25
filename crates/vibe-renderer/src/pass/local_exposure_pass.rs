//! Finds the base brightness of the picture for local exposure (ADR-0125).

use std::sync::{Arc, Mutex};

use bytemuck::{Pod, Zeroable};
use wgpu::{BindGroupLayout, Buffer, BufferUsages, ComputePipeline, Device, TextureView};

use crate::local_exposure::{GRID_DEPTH, GRID_HEIGHT, GRID_WIDTH};
use crate::shader;

use super::kept_uniform::KeptUniform;
use super::node::{Node, NodeContext, NodeError, PassResources};
use crate::timing::TimedEncoder;
use crate::work::CountedDevice;

/// The numbers of a frame as the shader reads them.
#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct Params {
    size: [u32; 2],
    _padding: [u32; 2],
}

/// The format of the grid and of the wide blur: a sum of stops and a sum of weights.
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

/// Counts the brightness of the picture in a bilateral grid, blurs it, and gives the tone
/// mapping the grid and a wide blur of the brightness.
pub struct LocalExposurePass {
    layout: BindGroupLayout,
    gather: ComputePipeline,
    blur: [ComputePipeline; 3],
    wide: ComputePipeline,
    params: Mutex<KeptUniform>,
    cells: Buffer,
    spare: Buffer,
    columns: Buffer,
    grid: Arc<TextureView>,
    wide_blur: Arc<TextureView>,
}

impl LocalExposurePass {
    /// Creates the pass, with its grid.
    #[must_use]
    pub fn new(device: &Device) -> Self {
        let layout = create_layout(device);
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Local Exposure"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let source = shader_file!("local_exposure.wgsl");
        let module = shader::create_shader_module(device, &source, "Local Exposure");
        let pipeline = |entry_point| {
            device.make_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(entry_point),
                layout: Some(&pipeline_layout),
                module: &module,
                entry_point: Some(entry_point),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                cache: None,
            })
        };
        let cells = u64::from(GRID_WIDTH * GRID_HEIGHT);
        let bins = cells * u64::from(GRID_DEPTH);
        Self {
            gather: pipeline("gather"),
            blur: [pipeline("blur_x"), pipeline("blur_y"), pipeline("blur_z")],
            wide: pipeline("wide"),
            layout,
            params: Mutex::new(KeptUniform::new(
                device,
                "Local Exposure Parameters",
                std::mem::size_of::<Params>(),
            )),
            cells: storage(device, "Local Exposure Cells", bins * 8),
            spare: storage(device, "Local Exposure Blur Step", bins * 8),
            columns: storage(device, "Local Exposure Columns", cells * 16),
            grid: grid_texture(device, "Local Exposure Grid", GRID_DEPTH),
            wide_blur: grid_texture(device, "Local Exposure Blur", 1),
        }
    }
}

/// A storage buffer of `size` bytes.
fn storage(device: &Device, label: &str, size: u64) -> Buffer {
    device.make_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size,
        usage: BufferUsages::STORAGE,
        mapped_at_creation: false,
    })
}

/// A texture with a texel for each cell of the grid, and `depth` layers: the grid itself
/// (3D) or one value for each cell (2D).
fn grid_texture(device: &Device, label: &str, depth: u32) -> Arc<TextureView> {
    let dimension = if depth > 1 {
        wgpu::TextureDimension::D3
    } else {
        wgpu::TextureDimension::D2
    };
    let size = wgpu::Extent3d {
        width: GRID_WIDTH,
        height: GRID_HEIGHT,
        depth_or_array_layers: depth,
    };
    let texture = device.make_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension,
        format: FORMAT,
        usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    Arc::new(texture.create_view(&wgpu::TextureViewDescriptor::default()))
}

fn create_layout(device: &Device) -> BindGroupLayout {
    let buffer = |ty| wgpu::BindingType::Buffer {
        ty,
        has_dynamic_offset: false,
        min_binding_size: None,
    };
    let storage = wgpu::BufferBindingType::Storage { read_only: false };
    let written = |view_dimension| wgpu::BindingType::StorageTexture {
        access: wgpu::StorageTextureAccess::WriteOnly,
        format: FORMAT,
        view_dimension,
    };
    let types = [
        buffer(wgpu::BufferBindingType::Uniform),
        wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: false },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        buffer(storage),
        buffer(storage),
        written(wgpu::TextureViewDimension::D3),
        written(wgpu::TextureViewDimension::D2),
        buffer(storage),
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
        label: Some("Local Exposure"),
        entries: &entries,
    })
}

impl Node for LocalExposurePass {
    fn name(&self) -> &str {
        "local exposure"
    }

    fn run(&self, ctx: &mut NodeContext<'_>, resources: &PassResources) -> Result<(), NodeError> {
        let hdr = resources.targets.hdr.as_ref();
        let hdr = hdr.ok_or_else(|| NodeError::MissingResource("hdr_view".into()))?;
        let params = Params {
            size: [hdr.texture().width(), hdr.texture().height()],
            _padding: [0; 2],
        };
        let mut buffer = self.params.lock().expect("local exposure lock poisoned");
        buffer.write(ctx.queue, bytemuck::bytes_of(&params));
        let bindings = [
            buffer.buffer().as_entire_binding(),
            wgpu::BindingResource::TextureView(hdr),
            self.cells.as_entire_binding(),
            self.columns.as_entire_binding(),
            wgpu::BindingResource::TextureView(&self.grid),
            wgpu::BindingResource::TextureView(&self.wide_blur),
            self.spare.as_entire_binding(),
        ];
        let entries: Vec<_> = (0..)
            .zip(bindings)
            .map(|(binding, resource)| wgpu::BindGroupEntry { binding, resource })
            .collect();
        let group = ctx.bind_groups.get(&wgpu::BindGroupDescriptor {
            label: Some("Local Exposure"),
            layout: &self.layout,
            entries: &entries,
        });
        {
            let mut pass = ctx
                .encoder
                .start_compute_pass(&wgpu::ComputePassDescriptor {
                    label: Some("Local Exposure"),
                    timestamp_writes: None,
                });
            pass.set_bind_group(0, &group, &[]);
            pass.set_pipeline(&self.gather);
            pass.dispatch_workgroups(GRID_WIDTH, GRID_HEIGHT, 1);
            for blur in &self.blur {
                pass.set_pipeline(blur);
                pass.dispatch_workgroups(GRID_WIDTH / 4, GRID_HEIGHT / 4, GRID_DEPTH / 4);
            }
            pass.set_pipeline(&self.wide);
            pass.dispatch_workgroups(GRID_WIDTH / 8, GRID_HEIGHT / 8, 1);
        }
        let views = (Arc::clone(&self.grid), Arc::clone(&self.wide_blur));
        resources.outputs.borrow_mut().local_exposure = Some(views);
        Ok(())
    }
}
