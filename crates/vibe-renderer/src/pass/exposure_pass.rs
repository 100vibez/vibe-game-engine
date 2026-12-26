//! Chooses the exposure from the brightness of the picture.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use bytemuck::{Pod, Zeroable};
use wgpu::{BindGroupLayout, Buffer, BufferUsages, ComputePipeline, Device};

use crate::pipeline_config::AutoExposure;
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
    lowest: f32,
    highest: f32,
    to_darker: f32,
    to_brighter: f32,
    is_first: u32,
    _padding: u32,
}

/// What the buffer of an exposure holds without one: a factor of 1.
pub(crate) const NO_EXPOSURE: [f32; 4] = [1.0, 0.0, 0.0, 0.0];

/// Creates the buffer with the factor for the light, at first 1.
pub(crate) fn create_exposure_buffer(device: &Device) -> Buffer {
    device.make_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("Exposure"),
        contents: bytemuck::bytes_of(&NO_EXPOSURE),
        usage: BufferUsages::UNIFORM
            | BufferUsages::STORAGE
            | BufferUsages::COPY_SRC
            | BufferUsages::COPY_DST,
    })
}

/// Measures the picture, and writes the exposure that bloom and tone mapping read.
pub struct ExposurePass {
    settings: AutoExposure,
    layout: BindGroupLayout,
    count: ComputePipeline,
    choose: ComputePipeline,
    params: Mutex<KeptUniform>,
    bins: Buffer,
    exposure: Arc<Buffer>,
    is_first: AtomicBool,
}

impl ExposurePass {
    /// Number of bins in the shader.
    const BINS: u64 = 128;
    /// Pixels of the picture for one that counts, in both directions, and the size of a
    /// group in the shader.
    const PIXELS_PER_GROUP: u32 = 4 * 8;

    /// Creates the pass.
    #[must_use]
    pub fn new(device: &Device, settings: AutoExposure) -> Self {
        let layout = create_layout(device);
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Exposure"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let source = shader_file!("exposure.wgsl");
        let module = shader::create_shader_module(device, &source, "Exposure");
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
        Self {
            settings,
            count: pipeline("count"),
            choose: pipeline("choose"),
            layout,
            params: Mutex::new(KeptUniform::new(
                device,
                "Exposure Parameters",
                std::mem::size_of::<Params>(),
            )),
            bins: device.make_buffer(&wgpu::BufferDescriptor {
                label: Some("Histogram"),
                size: Self::BINS * 4,
                usage: BufferUsages::STORAGE,
                mapped_at_creation: false,
            }),
            exposure: Arc::new(create_exposure_buffer(device)),
            is_first: AtomicBool::new(true),
        }
    }

    /// Changes the limits and speeds. The exposure goes on from where it is.
    pub fn set_settings(&mut self, settings: AutoExposure) {
        self.settings = settings;
    }
}

fn create_layout(device: &Device) -> BindGroupLayout {
    let buffer = |ty| wgpu::BindingType::Buffer {
        ty,
        has_dynamic_offset: false,
        min_binding_size: None,
    };
    let storage = wgpu::BufferBindingType::Storage { read_only: false };
    let types = [
        buffer(wgpu::BufferBindingType::Uniform),
        wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: false },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        buffer(storage),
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
        label: Some("Exposure"),
        entries: &entries,
    })
}

impl Node for ExposurePass {
    fn name(&self) -> &str {
        "exposure"
    }

    fn run(&self, ctx: &mut NodeContext<'_>, resources: &PassResources) -> Result<(), NodeError> {
        // Keep both the last measurement and the first-frame flag. The
        // first player picture may arrive only after an inspection view.
        if !resources.hold_exposure {
            self.meter(ctx, resources)?;
        }
        resources.outputs.borrow_mut().exposure = Some(Arc::clone(&self.exposure));
        Ok(())
    }
}

impl ExposurePass {
    fn meter(&self, ctx: &mut NodeContext<'_>, resources: &PassResources) -> Result<(), NodeError> {
        let hdr = resources.targets.hdr.as_ref();
        let hdr = hdr.ok_or_else(|| NodeError::MissingResource("hdr_view".into()))?;
        let (width, height) = (hdr.texture().width(), hdr.texture().height());
        // The rest of the way to the right exposure shrinks by the same part in each second.
        let part = |speed: f32| 1.0 - (-speed.max(0.0) * ctx.delta_time).exp();
        let settings = &self.settings;
        let params = Params {
            size: [width, height],
            lowest: settings.lowest,
            highest: settings.highest.max(settings.lowest),
            to_darker: part(settings.speed_to_bright),
            to_brighter: part(settings.speed_to_dark),
            is_first: u32::from(self.is_first.swap(false, Ordering::Relaxed)),
            _padding: 0,
        };
        let mut buffer = self
            .params
            .lock()
            .expect("exposure parameters lock poisoned");
        buffer.write(ctx.queue, bytemuck::bytes_of(&params));
        let bindings = [
            buffer.buffer().as_entire_binding(),
            wgpu::BindingResource::TextureView(hdr),
            self.bins.as_entire_binding(),
            self.exposure.as_entire_binding(),
        ];
        let entries: Vec<_> = (0..)
            .zip(bindings)
            .map(|(binding, resource)| wgpu::BindGroupEntry { binding, resource })
            .collect();
        let group = ctx.bind_groups.get(&wgpu::BindGroupDescriptor {
            label: Some("Exposure"),
            layout: &self.layout,
            entries: &entries,
        });
        {
            let mut pass = ctx
                .encoder
                .start_compute_pass(&wgpu::ComputePassDescriptor {
                    label: Some("Exposure"),
                    timestamp_writes: None,
                });
            pass.set_bind_group(0, &group, &[]);
            pass.set_pipeline(&self.count);
            let groups = [width, height].map(|side| side.div_ceil(Self::PIXELS_PER_GROUP));
            pass.dispatch_workgroups(groups[0], groups[1], 1);
            pass.set_pipeline(&self.choose);
            pass.dispatch_workgroups(1, 1, 1);
        }
        Ok(())
    }
}
