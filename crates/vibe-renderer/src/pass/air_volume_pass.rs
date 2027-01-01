//! Fills the volume of the air between the camera and the surfaces (ADR-0072, REQ-RND-055).
//!
//! The volume is fitted to the view: columns and rows across the picture, slices away from
//! the camera (Hillaire 2020, section 5.4). One thread marches along each column through the
//! air of the sky and writes every slice that it passes: the light that the air scattered
//! towards the camera and the optical depth, both per kilometre of the way.

use std::sync::{Arc, Mutex};

use bytemuck::{Pod, Zeroable};
use wgpu::{BindGroupLayout, ComputePipeline, Device, Sampler, Texture, TextureView};

use crate::air_volume::AirVolumeSettings;
use crate::place_of_depth::way_from_picture;
use crate::shader;
use crate::timing::TimedEncoder;
use crate::work::CountedDevice;

use super::kept_uniform::KeptUniform;
use super::node::{Node, NodeContext, NodeError, PassResources};

/// The format of the volume: light, and optical depth, in half floats.
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
/// Threads of a group, along both sides of the picture.
const GROUP: u32 = 8;

/// The numbers of a frame as the shader reads them (`AirParams`).
#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct Params {
    way_from_picture: [[f32; 4]; 4],
    camera: [f32; 4],
    sun: [f32; 4],
    size: [u32; 4],
}

/// Fills the volume of the air in every frame.
pub struct AirVolumePass {
    settings: AirVolumeSettings,
    layout: BindGroupLayout,
    pipeline: ComputePipeline,
    params: Mutex<KeptUniform>,
    /// The volume, for this pass to write.
    write: TextureView,
    /// The whole volume, for the shaders of surfaces.
    read: Arc<TextureView>,
    /// Between the middles of texels, and never past the edges.
    sampler: Arc<Sampler>,
    /// Stands in for the tables of the air in a frame without them.
    no_table: TextureView,
}

impl AirVolumePass {
    /// Creates the pass and its volume.
    #[must_use]
    pub fn new(device: &Device, settings: AirVolumeSettings) -> Self {
        let settings = settings.usable();
        let layout = create_layout(device);
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Air Volume"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let source = [
            shader_file!("atmosphere.wgsl"),
            shader_file!("air_volume.wgsl"),
            shader_file!("air_range.wgsl"),
        ]
        .concat();
        let module = shader::create_shader_module(device, &source, "Air Volume");
        let pipeline = device.make_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("Air Volume"),
            layout: Some(&pipeline_layout),
            module: &module,
            entry_point: Some("fill"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            cache: None,
        });
        let volume = create_volume(device, settings);
        let read = Arc::new(volume.create_view(&wgpu::TextureViewDescriptor::default()));
        Self {
            settings,
            layout,
            pipeline,
            params: Mutex::new(KeptUniform::new(
                device,
                "Air Volume Parameters",
                std::mem::size_of::<Params>(),
            )),
            write: volume.create_view(&wgpu::TextureViewDescriptor::default()),
            read,
            sampler: Arc::new(create_sampler(device)),
            no_table: create_no_table(device),
        }
    }

    /// The numbers of this frame.
    fn params(&self, resources: &PassResources) -> Params {
        let way = way_from_picture(resources.camera_view, resources.camera_projection);
        let sun = resources.air.as_ref().and_then(|air| air.sun);
        let sun = sun.filter(|(towards, light)| towards.length_squared() > 0.0 && *light > 0.0);
        let sun = sun.map_or([0.0; 4], |(towards, light)| {
            towards.normalize().extend(light).to_array()
        });
        let s = self.settings;
        Params {
            way_from_picture: way.to_cols_array_2d(),
            camera: resources.camera_position.extend(1.0).to_array(),
            sun,
            size: [s.columns, s.rows, s.slices, s.steps],
        }
    }
}

/// The volume: twice as many columns as the settings, for the light on the left and the
/// optical depth on the right.
fn create_volume(device: &Device, settings: AirVolumeSettings) -> Texture {
    device.make_texture(&wgpu::TextureDescriptor {
        label: Some("Air Volume"),
        size: wgpu::Extent3d {
            width: settings.columns * 2,
            height: settings.rows,
            depth_or_array_layers: settings.slices,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D3,
        format: FORMAT,
        usage: wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::STORAGE_BINDING
            // The light in the air has it in a texture of its own (ADR-0174).
            | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}

/// Reads between the middles of texels, and never past the edges.
fn create_sampler(device: &Device) -> Sampler {
    device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("Air Volume"),
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        ..Default::default()
    })
}

/// A texel that stands in for each table of the air in a frame without them.
fn create_no_table(device: &Device) -> TextureView {
    device
        .make_texture(&wgpu::TextureDescriptor {
            label: Some("No Table of the Air"),
            size: wgpu::Extent3d::default(),
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
        .create_view(&wgpu::TextureViewDescriptor::default())
}

fn create_layout(device: &Device) -> BindGroupLayout {
    let table = wgpu::BindingType::Texture {
        sample_type: wgpu::TextureSampleType::Float { filterable: true },
        view_dimension: wgpu::TextureViewDimension::D2,
        multisampled: false,
    };
    let types = [
        wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        table,
        table,
        table,
        wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
        wgpu::BindingType::StorageTexture {
            access: wgpu::StorageTextureAccess::WriteOnly,
            format: FORMAT,
            view_dimension: wgpu::TextureViewDimension::D3,
        },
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
        label: Some("Air Volume"),
        entries: &entries,
    })
}

impl Node for AirVolumePass {
    fn name(&self) -> &str {
        "air_volume"
    }

    fn run(&self, ctx: &mut NodeContext<'_>, resources: &PassResources) -> Result<(), NodeError> {
        let params = self.params(resources);
        let mut buffer = self.params.lock().expect("air parameters lock poisoned");
        buffer.write(ctx.queue, bytemuck::bytes_of(&params));
        let (tables, sampler) = match resources.air.as_ref() {
            Some(air) => (air.tables.each_ref().map(|t| &**t), &*air.sampler),
            None => ([&self.no_table; 3], &*self.sampler),
        };
        let resources_of = [
            buffer.buffer().as_entire_binding(),
            wgpu::BindingResource::TextureView(tables[0]),
            wgpu::BindingResource::TextureView(tables[1]),
            wgpu::BindingResource::TextureView(tables[2]),
            wgpu::BindingResource::Sampler(sampler),
            wgpu::BindingResource::TextureView(&self.write),
        ];
        let entries: Vec<_> = (0..)
            .zip(resources_of)
            .map(|(binding, resource)| wgpu::BindGroupEntry { binding, resource })
            .collect();
        let group = ctx.bind_groups.get(&wgpu::BindGroupDescriptor {
            label: Some("Air Volume"),
            layout: &self.layout,
            entries: &entries,
        });
        {
            let mut pass = ctx
                .encoder
                .start_compute_pass(&wgpu::ComputePassDescriptor {
                    label: Some("Air Volume"),
                    timestamp_writes: None,
                });
            pass.set_bind_group(0, &group, &[]);
            pass.set_pipeline(&self.pipeline);
            let s = self.settings;
            pass.dispatch_workgroups(s.columns.div_ceil(GROUP), s.rows.div_ceil(GROUP), 1);
        }
        resources.outputs.borrow_mut().air =
            Some((Arc::clone(&self.read), Arc::clone(&self.sampler)));
        Ok(())
    }
}
