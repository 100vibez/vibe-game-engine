//! A coherent GPU ray scene and the shared query entry points.

use glam::Mat4;
use wgpu::{
    BindGroup, BindGroupLayout, BindGroupLayoutEntry, BindingResource, BindingType, Buffer,
    BufferBinding, BufferBindingType, BufferUsages, CommandEncoder, ComputePipeline, Device,
    ShaderStages,
};

use super::{
    geometry::Geometry, materials, software::SoftwareScene, Hit, Query, Ray, RayBackend, RayDevice,
    RayError, RayInstance, RayMaterial,
};
use crate::{work::CountedDevice, MeshData};

/// The buffers of a scene and its chosen backend. The hit identities belong to this scene's
/// instance list. Lighting shaders can use [`Self::shader_source`] and [`Self::bind_group`]
/// directly, or dispatch a batch through [`Self::encode`].
pub struct RayScene {
    backend: BackendScene,
    #[cfg(not(target_arch = "wasm32"))]
    geometry: Geometry,
    instances: Vec<RayInstance>,
    #[cfg(not(target_arch = "wasm32"))]
    instance_buffer: Buffer,
    #[cfg(not(target_arch = "wasm32"))]
    materials: Buffer,
    #[cfg(not(target_arch = "wasm32"))]
    masked: Vec<bool>,
    layout: BindGroupLayout,
    group: BindGroup,
    batch: Batch,
}

enum BackendScene {
    Software(SoftwareScene),
    #[cfg(not(target_arch = "wasm32"))]
    Hardware(super::hardware::HardwareScene),
}

impl BackendScene {
    fn kind(&self) -> RayBackend {
        match self {
            Self::Software(_) => RayBackend::Software,
            #[cfg(not(target_arch = "wasm32"))]
            Self::Hardware(_) => RayBackend::Hardware,
        }
    }
}

impl RayScene {
    /// Build a scene on a checked device. Hardware builds finish before this initial loading
    /// call returns, so later submissions can build TLASes without a Metal BLAS/TLAS race.
    /// Software uses the current world-space BVH and keeps the original triangle identifiers.
    pub fn new(
        device: &RayDevice,
        meshes: &[MeshData],
        materials: &[RayMaterial<'_>],
        instances: &[RayInstance],
    ) -> Result<Self, RayError> {
        let mut encoder = device.device.create_command_encoder(&Default::default());
        let scene = Self::build(
            &device.device,
            &mut encoder,
            device.backend(),
            meshes,
            materials,
            instances,
        )?;
        let submission = device.queue.submit([encoder.finish()]);
        #[cfg(not(target_arch = "wasm32"))]
        if device.backend() == RayBackend::Hardware {
            super::hardware::finish_build(
                &device.device,
                submission
                    .ok_or_else(|| RayError::Hardware("initial build submission failed".into()))?,
            )?;
        }
        #[cfg(target_arch = "wasm32")]
        let _ = submission;
        Ok(scene)
    }

    pub(super) fn build(
        device: &Device,
        encoder: &mut CommandEncoder,
        backend: RayBackend,
        meshes: &[MeshData],
        sources: &[RayMaterial<'_>],
        instances: &[RayInstance],
    ) -> Result<Self, RayError> {
        let usage = mesh_usage(backend)?;
        let geometry = Geometry::new(device, meshes, usage)?;
        let instance_buffer = geometry.instances(device, instances, sources.len())?;
        let materials = materials::buffer(device, sources)?;
        #[cfg(not(target_arch = "wasm32"))]
        let masked = sources.iter().map(|m| m.masked()).collect::<Vec<_>>();
        let backend = match backend {
            RayBackend::Software => {
                BackendScene::Software(SoftwareScene::new(device, meshes, instances)?)
            }
            #[cfg(not(target_arch = "wasm32"))]
            RayBackend::Hardware => BackendScene::Hardware(super::hardware::HardwareScene::new(
                device, encoder, &geometry, instances, &masked,
            )?),
            #[cfg(target_arch = "wasm32")]
            RayBackend::Hardware => unreachable!("rejected above"),
        };
        #[cfg(target_arch = "wasm32")]
        let _ = encoder;
        let layout = layout(device, backend.kind());
        let group = bind(
            device,
            &layout,
            &geometry,
            &instance_buffer,
            &materials,
            &backend,
        );
        let batch = Batch::new(device, &layout, backend.kind());
        Ok(Self {
            backend,
            #[cfg(not(target_arch = "wasm32"))]
            geometry,
            instances: instances.to_vec(),
            #[cfg(not(target_arch = "wasm32"))]
            instance_buffer,
            #[cfg(not(target_arch = "wasm32"))]
            materials,
            #[cfg(not(target_arch = "wasm32"))]
            masked,
            layout,
            group,
            batch,
        })
    }

    /// Replace the rigid transforms before recording a consumer's rays in this encoder.
    /// Submit this encoder before, or with, any later rays that use the new snapshot.
    /// Hardware retains its BLASes. The software scene is static in this implementation.
    /// The caller can retain a bind group from an earlier snapshot until its GPU work completes.
    pub fn move_instances(
        &mut self,
        device: &Device,
        encoder: &mut CommandEncoder,
        transforms: &[Mat4],
    ) -> Result<(), RayError> {
        if transforms.len() != self.instances.len() {
            return Err(RayError::Scene(
                "transform count differs from instance count".into(),
            ));
        }
        #[cfg(not(target_arch = "wasm32"))]
        if let BackendScene::Hardware(hardware) = &mut self.backend {
            let mut instances = self.instances.clone();
            for (instance, transform) in instances.iter_mut().zip(transforms) {
                instance.transform = *transform;
            }
            let buffer = self
                .geometry
                .instances(device, &instances, self.masked.len())?;
            hardware.moved(device, encoder, &instances, &self.masked)?;
            self.instances = instances;
            self.instance_buffer = buffer;
            self.group = bind(
                device,
                &self.layout,
                &self.geometry,
                &self.instance_buffer,
                &self.materials,
                &self.backend,
            );
            return Ok(());
        }
        #[cfg(target_arch = "wasm32")]
        let _ = (device, encoder);
        Err(RayError::Hardware(
            "moving exact ray scenes require hardware; use raster shadows".into(),
        ))
    }

    /// The selected backend of this scene.
    #[must_use]
    pub fn backend(&self) -> RayBackend {
        self.backend.kind()
    }

    /// WGSL declarations and functions for this scene. The consumer may call `nearest(ray)`
    /// or `occluded(ray)` and bind the scene as the supplied group index. Use this source first
    /// so that the optional WGSL enable directive precedes other declarations.
    #[must_use]
    pub fn shader_source(&self, group: u32) -> String {
        shader_source(self.backend(), group)
    }

    /// The layout of this scene, for compute pipelines which cast rays inline.
    #[must_use]
    pub fn layout(&self) -> &BindGroupLayout {
        &self.layout
    }

    /// The current scene snapshot's bindings. Clone to retain the group if recording another
    /// snapshot before submitting previously recorded rays.
    #[must_use]
    pub fn bind_group(&self) -> &BindGroup {
        &self.group
    }

    /// Encode a batch of rays into a caller-owned storage buffer of `Hit` values. Both buffer
    /// bindings start at byte zero. The first `count` entries are read and written.
    pub fn encode(
        &self,
        device: &Device,
        encoder: &mut CommandEncoder,
        rays: &Buffer,
        hits: &Buffer,
        count: u32,
        query: Query,
    ) -> Result<(), RayError> {
        if count == 0 {
            return Ok(());
        }
        let sizes = [
            u64::from(count) * size_of::<Ray>() as u64,
            u64::from(count) * size_of::<Hit>() as u64,
        ];
        for (buffer, size) in [rays, hits].into_iter().zip(sizes) {
            if buffer.size() < size || !buffer.usage().contains(BufferUsages::STORAGE) {
                return Err(RayError::Query(
                    "batch buffers must contain count storage elements".into(),
                ));
            }
            super::geometry::check_size(device, "ray batch", size)?;
        }
        let groups = count.div_ceil(64);
        if groups > device.limits().max_compute_workgroups_per_dimension {
            return Err(RayError::Limit("ray batch dispatch count".into()));
        }
        let group = device.make_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Ray batch buffers"),
            layout: &self.batch.layout,
            entries: &[
                entry(0, buffer_binding(rays, sizes[0])),
                entry(1, buffer_binding(hits, sizes[1])),
            ],
        });
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("Ray batch"),
            timestamp_writes: None,
        });
        pass.set_pipeline(match query {
            Query::Nearest => &self.batch.nearest,
            Query::Any => &self.batch.any,
        });
        pass.set_bind_group(0, &self.group, &[]);
        pass.set_bind_group(1, &group, &[]);
        pass.dispatch_workgroups(groups, 1, 1);
        Ok(())
    }
}

fn mesh_usage(backend: RayBackend) -> Result<BufferUsages, RayError> {
    match backend {
        RayBackend::Software => Ok(BufferUsages::empty()),
        #[cfg(not(target_arch = "wasm32"))]
        RayBackend::Hardware => Ok(super::hardware::HardwareScene::mesh_usage()),
        #[cfg(target_arch = "wasm32")]
        RayBackend::Hardware => Err(RayError::Hardware(
            "ray queries are unavailable on WebGPU".into(),
        )),
    }
}

fn buffer_binding(buffer: &Buffer, size: u64) -> BindingResource<'_> {
    BindingResource::Buffer(BufferBinding {
        buffer,
        offset: 0,
        size: wgpu::BufferSize::new(size),
    })
}

fn entry(binding: u32, resource: BindingResource<'_>) -> wgpu::BindGroupEntry<'_> {
    wgpu::BindGroupEntry { binding, resource }
}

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

fn bind(
    device: &Device,
    layout: &BindGroupLayout,
    geometry: &Geometry,
    instances: &Buffer,
    materials: &Buffer,
    backend: &BackendScene,
) -> BindGroup {
    let mut entries = vec![
        entry(0, instances.as_entire_binding()),
        entry(1, geometry.vertices.as_entire_binding()),
        entry(2, geometry.indices.as_entire_binding()),
        entry(3, materials.as_entire_binding()),
    ];
    match backend {
        BackendScene::Software(scene) => entries.extend([
            entry(4, scene.nodes.as_entire_binding()),
            entry(5, scene.triangles.as_entire_binding()),
        ]),
        #[cfg(not(target_arch = "wasm32"))]
        BackendScene::Hardware(scene) => entries.push(entry(4, scene.binding())),
    }
    device.make_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("Ray scene"),
        layout,
        entries: &entries,
    })
}

fn shader_source(backend: RayBackend, group: u32) -> String {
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

struct Batch {
    layout: BindGroupLayout,
    nearest: ComputePipeline,
    any: ComputePipeline,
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
