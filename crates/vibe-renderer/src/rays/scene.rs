//! A coherent GPU ray scene and the shared query entry points.

use std::sync::Arc;

use wgpu::{
    BindGroup, BindGroupLayout, BindingResource, Buffer, BufferBinding, BufferUsages,
    CommandEncoder, Device,
};

use super::{
    geometry::Geometry,
    materials,
    pipeline::{shader_source, RayPipelines},
    software::SoftwareScene,
    Hit, Query, Ray, RayBackend, RayDevice, RayError, RayInstance, RayMaterial,
};
use crate::timing::TimedEncoder;
use crate::{work::CountedDevice, MeshData};

#[cfg(not(target_arch = "wasm32"))]
mod cached;
mod instances;

/// The buffers of a scene and its chosen backend. The hit identities belong to this scene's
/// instance list. Lighting shaders can use [`Self::shader_source`] and [`Self::bind_group`]
/// directly, or dispatch a batch through [`Self::encode`].
pub struct RayScene {
    backend: BackendScene,
    buffers: SceneBuffers,
    #[cfg(not(target_arch = "wasm32"))]
    raster: Option<super::raster_transforms::RasterTransforms>,
    instances: Vec<RayInstance>,
    pipelines: Arc<RayPipelines>,
    group: BindGroup,
}

struct SceneBuffers {
    geometry: Geometry,
    instance_buffer: Buffer,
    materials: Buffer,
    masked: Vec<bool>,
}

impl SceneBuffers {
    fn new(
        device: &Device,
        geometry: Geometry,
        sources: &[RayMaterial<'_>],
        instances: &[RayInstance],
    ) -> Result<Self, RayError> {
        let instance_buffer = geometry.instances(device, instances, sources.len(), false)?;
        let materials = materials::buffer(device, sources)?;
        Ok(Self {
            geometry,
            instance_buffer,
            materials,
            masked: sources.iter().map(|m| m.masked()).collect(),
        })
    }
    #[cfg(not(target_arch = "wasm32"))]
    fn new_raster(
        device: &Device,
        encoder: &mut CommandEncoder,
        pipelines: &RayPipelines,
        geometry: Geometry,
        sources: &[super::RasterRayMaterial<'_>],
        instances: &[RayInstance],
    ) -> Result<Self, RayError> {
        let instance_buffer = geometry.instances(device, instances, sources.len(), true)?;
        let materials = super::raster_materials::buffer(device, encoder, pipelines, sources)?;
        Ok(Self {
            geometry,
            instance_buffer,
            materials,
            masked: sources.iter().map(|m| m.masked()).collect(),
        })
    }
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
            device.pipelines(),
            meshes,
            materials,
            instances,
        )?;
        let submission = device.queue.submit([encoder.finish()]);
        #[cfg(not(target_arch = "wasm32"))]
        if device.backend() == RayBackend::Hardware {
            let submission = submission
                .ok_or_else(|| RayError::Hardware("initial build submission failed".into()))?;
            super::wait::until_built(&device.device, submission, &super::wait::of_the_device)?;
        }
        #[cfg(target_arch = "wasm32")]
        let _ = submission;
        Ok(scene)
    }

    pub(super) fn build(
        device: &Device,
        encoder: &mut CommandEncoder,
        pipelines: Arc<RayPipelines>,
        meshes: &[MeshData],
        sources: &[RayMaterial<'_>],
        instances: &[RayInstance],
    ) -> Result<Self, RayError> {
        let backend = pipelines.backend;
        let usage = mesh_usage(backend)?;
        let geometry = Geometry::new(device, meshes, usage)?;
        let buffers = SceneBuffers::new(device, geometry, sources, instances)?;
        let backend = match backend {
            RayBackend::Software => {
                BackendScene::Software(SoftwareScene::new(device, meshes, instances)?)
            }
            #[cfg(not(target_arch = "wasm32"))]
            RayBackend::Hardware => BackendScene::Hardware(super::hardware::HardwareScene::new(
                device,
                encoder,
                &buffers.geometry,
                None,
                instances,
                &buffers.masked,
            )?),
            #[cfg(target_arch = "wasm32")]
            RayBackend::Hardware => unreachable!("rejected above"),
        };
        #[cfg(target_arch = "wasm32")]
        let _ = encoder;
        Ok(Self::from_buffers(
            device, buffers, instances, backend, pipelines,
        ))
    }

    /// Build the hardware scene from raster mesh buffers. The triangles have the same indices
    /// as the raster's chunk-sorted mesh. The device must have passed ray selection before the
    /// meshes were created, so the vertex and index buffers support acceleration structures.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn from_raster(
        device: &RayDevice,
        meshes: &[crate::GpuMesh],
        materials: &[super::RasterRayMaterial<'_>],
        instances: &[RayInstance],
    ) -> Result<Self, RayError> {
        if device.backend() != RayBackend::Hardware {
            return Err(RayError::Hardware(
                "exact raster scene requires ray queries".into(),
            ));
        }
        let gpu = device.device();
        let mut encoder = gpu.create_command_encoder(&Default::default());
        let geometry = Geometry::from_raster(gpu, &mut encoder, meshes)?;
        let mut raster = super::raster_transforms::RasterTransforms::new(meshes);
        let (metadata, hardware) = raster.prepare(instances)?;
        let pipelines = device.pipelines();
        let buffers = SceneBuffers::new_raster(
            gpu,
            &mut encoder,
            &pipelines,
            geometry,
            materials,
            &metadata,
        )?;
        let backend = BackendScene::Hardware(super::hardware::HardwareScene::new(
            gpu,
            &mut encoder,
            &buffers.geometry,
            Some(meshes),
            &hardware,
            &buffers.masked,
        )?);
        let mut scene = Self::from_buffers(gpu, buffers, instances, backend, pipelines);
        scene.raster = Some(raster);
        let submission = device
            .queue
            .submit([encoder.finish()])
            .ok_or_else(|| RayError::Hardware("raster build submission failed".into()))?;
        super::wait::until_built(gpu, submission, &super::wait::of_the_device)?;
        Ok(scene)
    }

    fn from_buffers(
        device: &Device,
        buffers: SceneBuffers,
        instances: &[RayInstance],
        backend: BackendScene,
        pipelines: Arc<RayPipelines>,
    ) -> Self {
        let group = bind(
            device,
            &pipelines.layout,
            &buffers.geometry,
            &buffers.instance_buffer,
            &buffers.materials,
            &backend,
        );
        Self {
            backend,
            buffers,
            #[cfg(not(target_arch = "wasm32"))]
            raster: None,
            instances: instances.to_vec(),
            pipelines,
            group,
        }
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
        &self.pipelines.layout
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
            layout: &self.pipelines.batch.layout,
            entries: &[
                entry(0, buffer_binding(rays, sizes[0])),
                entry(1, buffer_binding(hits, sizes[1])),
            ],
        });
        let mut pass = encoder.start_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("Ray batch"),
            timestamp_writes: None,
        });
        pass.set_pipeline(match query {
            Query::Nearest => &self.pipelines.batch.nearest,
            Query::Any => &self.pipelines.batch.any,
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
