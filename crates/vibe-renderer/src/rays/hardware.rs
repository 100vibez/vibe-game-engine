//! All uses of wgpu's experimental ray-query API are confined here. No hardware types or
//! feature requests are compiled into the WebGPU backend.

use wgpu::{Adapter, Device, DeviceDescriptor, Queue};

use super::RayError;

#[cfg(not(target_arch = "wasm32"))]
use {
    super::{
        built::Built, geometry::Geometry, pipeline::RayPipelines, readback, scene::RayScene, wait,
        Coverage, Query, Ray, RayBackend, RayInstance, RayMaterial, Recording,
    },
    crate::{GpuMesh, Material, MeshData, RenderContext, Vertex},
    glam::{Mat4, Vec3},
    wgpu::{
        AccelerationStructureFlags, AccelerationStructureGeometryFlags,
        AccelerationStructureInstanceFlags, AccelerationStructureUpdateMode, Blas, BlasBuildEntry,
        BlasGeometries, BlasGeometrySizeDescriptors, BlasTriangleGeometry,
        BlasTriangleGeometrySizeDescriptor, CommandEncoder, CreateBlasDescriptor,
        CreateTlasDescriptor, Tlas, TlasInstance,
    },
};

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn raster_mesh_usage(device: &Device) -> wgpu::BufferUsages {
    if device
        .features()
        .contains(wgpu::Features::EXPERIMENTAL_RAY_QUERY)
    {
        wgpu::BufferUsages::BLAS_INPUT | wgpu::BufferUsages::COPY_SRC
    } else {
        wgpu::BufferUsages::empty()
    }
}

#[cfg(target_arch = "wasm32")]
pub(super) fn raster_mesh_usage(_device: &Device) -> wgpu::BufferUsages {
    wgpu::BufferUsages::empty()
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn descriptor(adapter: &Adapter) -> Result<DeviceDescriptor<'static>, RayError> {
    if !adapter
        .features()
        .contains(wgpu::Features::EXPERIMENTAL_RAY_QUERY)
    {
        return Err(RayError::UnsupportedHardware(format!(
            "{} {:?} adapter does not report ray queries",
            adapter.get_info().name,
            adapter.get_info().backend
        )));
    }
    let mut desc = RenderContext::device_descriptor(adapter);
    desc.required_features |= wgpu::Features::EXPERIMENTAL_RAY_QUERY;
    desc.required_limits = desc
        .required_limits
        .using_minimum_supported_acceleration_structure_values();
    if !desc.required_limits.check_limits(&adapter.limits()) {
        return Err(RayError::UnsupportedHardware(
            "adapter lacks the required acceleration structure limits".into(),
        ));
    }
    // SAFETY: Accepted ADR-0170 permits the experimental query feature. Build and query
    // calibrated structures via the validated wgpu API only,
    // and check its actual results before use.
    // On failure the feature is not used by any renderer consumer. No raw handles or unsafe
    // TLAS builds are used; any upstream driver/API bug found is reported.
    desc.experimental_features = unsafe { wgpu::ExperimentalFeatures::enabled() };
    Ok(desc)
}

#[cfg(target_arch = "wasm32")]
pub(super) fn descriptor(_adapter: &Adapter) -> Result<DeviceDescriptor<'static>, RayError> {
    Err(RayError::UnsupportedHardware(
        "ray queries are unavailable on WebGPU".into(),
    ))
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) async fn check(device: &Device, queue: &Queue) -> Result<(), RayError> {
    check_with(device, queue, &wait::of_the_device).await
}

/// [`check`], with the way to wait for the device.
#[cfg(not(target_arch = "wasm32"))]
pub(super) async fn check_with(
    device: &Device,
    queue: &Queue,
    poll: wait::Poll<'_>,
) -> Result<(), RayError> {
    if !device
        .features()
        .contains(wgpu::Features::EXPERIMENTAL_RAY_QUERY)
    {
        return Err(RayError::UnsupportedHardware(
            "device does not have ray queries enabled".into(),
        ));
    }
    // On Metal an incorrectly synchronized build has previously returned only misses.
    // In addition to validation, require actual hit, miss, cut-out and moving-hit results.
    let validate = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let internal = device.push_error_scope(wgpu::ErrorFilter::Internal);
    let memory = device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
    let result = (0..3).try_for_each(|_| probe(device, queue, poll));
    let out_of_memory = memory.pop().await;
    let internal_error = internal.pop().await;
    let validation_error = validate.pop().await;
    if let Some(error) = out_of_memory.or(internal_error).or(validation_error) {
        return Err(RayError::Hardware(format!("startup check: {error}")));
    }
    result.map_err(|error| RayError::Hardware(format!("startup check: {error}")))
}

#[cfg(target_arch = "wasm32")]
pub(super) async fn check(_device: &Device, _queue: &Queue) -> Result<(), RayError> {
    Err(RayError::UnsupportedHardware(
        "ray queries are unavailable on WebGPU".into(),
    ))
}

#[cfg(not(target_arch = "wasm32"))]
#[derive(Clone)]
pub(super) struct HardwareScene {
    blas: Vec<Blas>,
    tlas: Tlas,
    built: Built,
}

#[cfg(not(target_arch = "wasm32"))]
impl HardwareScene {
    pub fn new(
        device: &Device,
        encoder: &mut CommandEncoder,
        geometry: &Geometry,
        raster: Option<&[GpuMesh]>,
        instances: &[RayInstance],
        masked: &[bool],
    ) -> Result<Self, RayError> {
        let sizes = geometry
            .meshes
            .iter()
            .map(geometry_size)
            .collect::<Vec<_>>();
        let blas = make_blas(device, &sizes)?;
        let entries = blas
            .iter()
            .zip(&sizes)
            .zip(&geometry.meshes)
            .enumerate()
            .map(|(i, ((blas, size), mesh))| {
                build_entry(blas, size, mesh, geometry, raster.map(|r| &r[i]))
            })
            .collect::<Vec<_>>();
        let tlas = tlas(device, &blas, instances, masked)?;
        // Both levels in ONE invocation: the Metal backend in wgpu 31 has no acceleration
        // structure barrier between separate submissions (gfx-rs/wgpu#9215).
        encoder.build_acceleration_structures(&entries, [&tlas]);
        Ok(Self {
            blas,
            tlas,
            built: Built::Yes,
        })
    }

    /// The cache only admits BLASes whose build submission completed. The first TLAS
    /// is recorded in the same encoder as its first rays.
    pub fn cached(
        device: &Device,
        meshes: &[CachedBlas],
        instances: &[RayInstance],
        masked: &[bool],
    ) -> Result<Self, RayError> {
        let blas: Vec<_> = meshes.iter().map(|mesh| mesh.0.clone()).collect();
        let tlas = tlas(device, &blas, instances, masked)?;
        Ok(Self {
            blas,
            tlas,
            built: Built::No,
        })
    }

    pub fn same_meshes(&self, meshes: &[CachedBlas]) -> bool {
        self.blas.len() == meshes.len() && self.blas.iter().zip(meshes).all(|(a, b)| a == &b.0)
    }

    /// Records the build of the TLAS unless it is built, or a recording that the queue
    /// refused held its build (REQ-RND-107).
    pub fn build_pending(&mut self, encoder: &mut CommandEncoder, recording: Recording<'_>) {
        if !self.built.holds_for(recording) {
            encoder.build_acceleration_structures([], [&self.tlas]);
            self.built = Built::recorded(recording);
        }
    }

    pub fn moved(
        &mut self,
        device: &Device,
        (encoder, recording): (&mut CommandEncoder, Recording<'_>),
        instances: &[RayInstance],
        masked: &[bool],
    ) -> Result<(), RayError> {
        // The BLAS builds of this scene precede this command on the same queue. A fresh TLAS
        // also lets previously recorded queries keep their own instance snapshot alive.
        let tlas = tlas(device, &self.blas, instances, masked)?;
        encoder.build_acceleration_structures([], [&tlas]);
        self.tlas = tlas;
        self.built = Built::recorded(recording);
        Ok(())
    }

    #[cfg(test)]
    pub fn same_tlas(&self, other: &Self) -> bool {
        self.tlas == other.tlas
    }

    pub fn binding(&self) -> wgpu::BindingResource<'_> {
        wgpu::BindingResource::AccelerationStructure(&self.tlas)
    }

    pub fn layout() -> wgpu::BindingType {
        wgpu::BindingType::AccelerationStructure {
            vertex_return: false,
        }
    }

    pub fn mesh_usage() -> wgpu::BufferUsages {
        wgpu::BufferUsages::BLAS_INPUT
    }
}

/// A mesh acceleration structure owned by the raster cache. It never has per-instance data.
#[cfg(not(target_arch = "wasm32"))]
#[derive(Clone)]
pub(super) struct CachedBlas(Blas);

#[cfg(not(target_arch = "wasm32"))]
impl CachedBlas {
    pub fn build(
        device: &Device,
        encoder: &mut CommandEncoder,
        mesh: &GpuMesh,
        range: &super::geometry::MeshRange,
    ) -> Result<Self, RayError> {
        let size = geometry_size(range);
        let blas = make_blas(device, std::slice::from_ref(&size))?
            .pop()
            .expect("one mesh BLAS");
        let entry = triangle_entry(
            &blas,
            &size,
            (&mesh.vertex_buffer, &mesh.index_buffer, 0, 0),
        );
        encoder.build_acceleration_structures([&entry], []);
        Ok(Self(blas))
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn geometry_size(mesh: &super::geometry::MeshRange) -> BlasTriangleGeometrySizeDescriptor {
    BlasTriangleGeometrySizeDescriptor {
        vertex_format: wgpu::VertexFormat::Float32x3,
        vertex_count: mesh.vertices,
        index_format: Some(wgpu::IndexFormat::Uint32),
        index_count: Some(mesh.indices),
        // Instance material selects opacity, allowing the same BLAS to be reused by cut-outs.
        flags: AccelerationStructureGeometryFlags::empty(),
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn make_blas(
    device: &Device,
    sizes: &[BlasTriangleGeometrySizeDescriptor],
) -> Result<Vec<Blas>, RayError> {
    if sizes
        .iter()
        .any(|s| s.index_count.expect("indexed") / 3 > device.limits().max_blas_primitive_count)
    {
        return Err(RayError::Limit("BLAS primitive count".into()));
    }
    Ok(sizes
        .iter()
        .map(|size| {
            device.create_blas(
                &CreateBlasDescriptor {
                    label: Some("Ray mesh BLAS"),
                    flags: AccelerationStructureFlags::PREFER_FAST_TRACE,
                    update_mode: AccelerationStructureUpdateMode::Build,
                },
                BlasGeometrySizeDescriptors::Triangles {
                    descriptors: vec![size.clone()],
                },
            )
        })
        .collect())
}

#[cfg(not(target_arch = "wasm32"))]
fn build_entry<'a>(
    blas: &'a Blas,
    size: &'a BlasTriangleGeometrySizeDescriptor,
    mesh: &super::geometry::MeshRange,
    geometry: &'a Geometry,
    raster: Option<&'a GpuMesh>,
) -> BlasBuildEntry<'a> {
    let (vertices, indices, first_vertex, first_index) = match raster {
        Some(mesh) => (
            mesh.vertex_buffer.as_ref(),
            mesh.index_buffer.as_ref(),
            0,
            0,
        ),
        None => (
            &geometry.vertices,
            &geometry.indices,
            mesh.first_vertex,
            mesh.first_index,
        ),
    };
    triangle_entry(blas, size, (vertices, indices, first_vertex, first_index))
}

#[cfg(not(target_arch = "wasm32"))]
fn triangle_entry<'a>(
    blas: &'a Blas,
    size: &'a BlasTriangleGeometrySizeDescriptor,
    (vertices, indices, first_vertex, first_index): (&'a wgpu::Buffer, &'a wgpu::Buffer, u32, u32),
) -> BlasBuildEntry<'a> {
    BlasBuildEntry {
        blas,
        geometry: BlasGeometries::TriangleGeometries(vec![BlasTriangleGeometry {
            size,
            vertex_buffer: vertices,
            first_vertex,
            vertex_stride: size_of::<Vertex>() as u64,
            index_buffer: Some(indices),
            first_index: Some(first_index),
            transform_buffer: None,
            transform_buffer_offset: None,
        }]),
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn tlas(
    device: &Device,
    blas: &[Blas],
    instances: &[RayInstance],
    masked: &[bool],
) -> Result<Tlas, RayError> {
    let count = instances.len() as u32;
    if count.max(1) > device.limits().max_tlas_instance_count {
        return Err(RayError::Limit("TLAS instance count".into()));
    }
    let mut result = device.create_tlas(&CreateTlasDescriptor {
        label: Some("Ray scene TLAS"),
        max_instances: count.max(1),
        flags: AccelerationStructureFlags::PREFER_FAST_BUILD,
        update_mode: AccelerationStructureUpdateMode::Build,
    });
    for (index, instance) in instances.iter().enumerate() {
        let m = instance.transform.transpose().to_cols_array();
        let transform = m[..12].try_into().expect("3 by 4 transform");
        let opacity = if masked[instance.material] {
            AccelerationStructureInstanceFlags::FORCE_NO_OPAQUE
        } else {
            AccelerationStructureInstanceFlags::FORCE_OPAQUE
        };
        let flags = opacity | AccelerationStructureInstanceFlags::FRONT_FACE_CCW;
        result[index] = Some(TlasInstance::new(
            &blas[instance.mesh],
            transform,
            index as u32,
            instance.mask,
            0,
            flags,
        ));
    }
    Ok(result)
}

#[cfg(not(target_arch = "wasm32"))]
fn probe_mesh() -> MeshData {
    let vertex = |position, uv| Vertex {
        position,
        uv,
        normal: [0., 0., 1.],
        tangent: [1., 0., 0., 1.],
    };
    MeshData {
        vertices: vec![
            vertex([-1., -1., 0.], [0., 0.]),
            vertex([1., -1., 0.], [1., 0.]),
            vertex([0., 1., 0.], [0.5, 1.]),
        ],
        indices: vec![0, 1, 2],
    }
}

/// The startup control is also exercised repeatedly on the M5 independently of device selection.
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn probe(device: &Device, queue: &Queue, poll: wait::Poll<'_>) -> Result<(), RayError> {
    let material = Material::default().with_alpha_cutoff(0.5);
    let coverage = Coverage {
        size: [2, 1],
        alpha: &[0, 255],
        filter: wgpu::FilterMode::Nearest,
        edges: wgpu::AddressMode::ClampToEdge,
    };
    let opaque = Material::default();
    let materials = [
        RayMaterial::new(&material, Some(coverage)),
        RayMaterial::new(&opaque, None),
    ];
    let instances = [
        RayInstance::new(0, 0, Mat4::from_translation(Vec3::Z * 2.0)),
        RayInstance::new(0, 1, Mat4::from_translation(Vec3::new(5.0, 0.0, 2.0))),
    ];
    let mut encoder = device.create_command_encoder(&Default::default());
    let mut scene = RayScene::build(
        device,
        &mut encoder,
        std::sync::Arc::new(RayPipelines::new(device, RayBackend::Hardware)),
        &[probe_mesh()],
        &materials,
        &instances,
    )?;
    let gpu = (device, queue, poll);
    let first = probe_rays(gpu, encoder, &scene, &[0.25, -0.25, 2.0, 4.75])?;
    let mut encoder = device.create_command_encoder(&Default::default());
    scene.move_instances(
        device,
        &mut encoder,
        &[
            Mat4::from_translation(Vec3::new(3.0, 0.0, 2.0)),
            instances[1].transform,
        ],
    )?;
    let moved = probe_rays(gpu, encoder, &scene, &[0.25, 3.25, 4.75])?;
    verify_probe(&first, &moved)
}

#[cfg(not(target_arch = "wasm32"))]
fn verify_probe(first: &[super::Hit], moved: &[super::Hit]) -> Result<(), RayError> {
    let hit = |h: &super::Hit, instance| {
        h.found()
            && h.instance == instance
            && h.material == instance
            && h.primitive == 0
            && (h.distance - 2.0).abs() < 1e-4
    };
    if !hit(&first[0], 0)
        || first[1].found()
        || first[2].found()
        || !hit(&first[3], 1)
        || moved[0].found()
        || !hit(&moved[1], 0)
        || !hit(&moved[2], 1)
    {
        return Err(RayError::Query(format!(
            "known cut-out, opaque triangle, hole, miss or move returned wrong answers: {first:?}, {moved:?}"
        )));
    }
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
fn probe_rays(
    (device, queue, poll): (&Device, &Queue, wait::Poll<'_>),
    mut encoder: CommandEncoder,
    scene: &RayScene,
    xs: &[f32],
) -> Result<Vec<super::Hit>, RayError> {
    let rays = xs
        .iter()
        .map(|&x| Ray::new(Vec3::X * x, Vec3::Z, 0.0, 10.0))
        .collect::<Vec<_>>();
    let buffer = readback::encode(device, &mut encoder, scene, &rays, Query::Nearest)?;
    let submission = queue
        .submit([encoder.finish()])
        .ok_or_else(|| RayError::Query("startup submission failed".into()))?;
    readback::read_with(device, &buffer, submission, poll)
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn shader_source(mapping: &str, common: &str) -> String {
    format!(
        "enable wgpu_ray_query;\n{mapping}\n{common}\n{}",
        shader_file!("rays/hardware.wgsl")
    )
}
