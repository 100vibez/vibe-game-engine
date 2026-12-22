//! Query layouts and pipelines, shared by scene revisions on the same device.

use wgpu::{
    BindGroupLayout, BindGroupLayoutEntry, BindingType, BufferBindingType, ComputePipeline, Device,
    ShaderStages,
};

use super::RayBackend;
use crate::work::CountedDevice;

fn storage_entry(binding: u32, read_only: bool) -> BindGroupLayoutEntry {
    BindGroupLayoutEntry {
        binding,
        visibility: ShaderStages::COMPUTE,
        ty: BindingType::Buffer {
            ty: BufferBindingType::Storage { read_only },
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

fn layout(device: &Device, backend: RayBackend) -> BindGroupLayout {
    let mut entries: Vec<_> = (0..4).map(|i| storage_entry(i, true)).collect();
    match backend {
        RayBackend::Software => entries.extend([storage_entry(4, true), storage_entry(5, true)]),
        #[cfg(not(target_arch = "wasm32"))]
        RayBackend::Hardware => entries.push(BindGroupLayoutEntry {
            binding: 4,
            visibility: ShaderStages::COMPUTE,
            ty: super::hardware::HardwareScene::layout(),
            count: None,
        }),
        #[cfg(target_arch = "wasm32")]
        RayBackend::Hardware => unreachable!("hardware was rejected"),
    }
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Ray scene layout"),
        entries: &entries,
    })
}

pub(super) fn shader_source(backend: RayBackend, group: u32) -> String {
    let mapping = shader_file!("texture_mapping.wgsl");
    let common = shader_file!("rays/common.wgsl");
    let source = match backend {
        RayBackend::Software => format!(
            "{mapping}\n{common}\n{}\n{}",
            shader_file!("rays/bvh.wgsl"),
            shader_file!("rays/software.wgsl")
        ),
        #[cfg(not(target_arch = "wasm32"))]
        RayBackend::Hardware => super::hardware::shader_source(&mapping, &common),
        #[cfg(target_arch = "wasm32")]
        RayBackend::Hardware => unreachable!("hardware was rejected"),
    };
    source.replace("RAY_SCENE_GROUP", &group.to_string())
}

/// Layout and query pipeline shared by all scene revisions on the selected device.
#[derive(Debug)]
pub(super) struct RayPipelines {
    pub backend: RayBackend,
    pub layout: BindGroupLayout,
    pub batch: Batch,
    #[cfg(not(target_arch = "wasm32"))]
    alpha_pack: std::sync::OnceLock<super::raster_materials::AlphaPacker>,
}

impl RayPipelines {
    pub fn new(device: &Device, backend: RayBackend) -> Self {
        let layout = layout(device, backend);
        let batch = Batch::new(device, &layout, backend);
        Self {
            backend,
            layout,
            batch,
            #[cfg(not(target_arch = "wasm32"))]
            alpha_pack: std::sync::OnceLock::new(),
        }
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub fn alpha_pack(&self, device: &Device) -> &super::raster_materials::AlphaPacker {
        self.alpha_pack
            .get_or_init(|| super::raster_materials::AlphaPacker::new(device))
    }
}

#[derive(Debug)]
pub(super) struct Batch {
    pub layout: BindGroupLayout,
    pub nearest: ComputePipeline,
    pub any: ComputePipeline,
}

impl Batch {
    fn new(device: &Device, scene: &BindGroupLayout, backend: RayBackend) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Ray batch layout"),
            entries: &[storage_entry(0, true), storage_entry(1, false)],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Ray batch pipeline layout"),
            bind_group_layouts: &[Some(scene), Some(&layout)],
            immediate_size: 0,
        });
        let source = format!(
            "{}\n{}",
            shader_source(backend, 0),
            shader_file!("rays/batch.wgsl")
        );
        let module = crate::shader::create_shader_module(device, &source, "Ray batch");
        let create = |name| {
            device.make_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(name),
                layout: Some(&pipeline_layout),
                module: &module,
                entry_point: Some(name),
                compilation_options: Default::default(),
                cache: None,
            })
        };
        Self {
            nearest: create("nearest_batch"),
            any: create("any_batch"),
            layout,
        }
    }
}
