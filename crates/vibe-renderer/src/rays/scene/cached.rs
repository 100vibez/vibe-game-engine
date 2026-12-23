//! Construct a ray scene from GPU cache allocations, reusing a compatible TLAS for a
//! material-only edit. New TLASes are built just before their first ray use.

use super::{BackendScene, RayPipelines, RayScene, SceneBuffers};
use crate::rays::{
    cache::{CachedGeometry, CachedMaterials},
    hardware::HardwareScene,
    raster_transforms::RasterTransforms,
    RasterInstanceKey, RayError, RayInstance,
};
use std::sync::Arc;
use wgpu::Device;

impl RayScene {
    #[cfg(test)]
    pub(in crate::rays) fn same_cached_tlas(&self, other: &Self) -> bool {
        match (&self.backend, &other.backend) {
            (BackendScene::Hardware(a), BackendScene::Hardware(b)) => a.same_tlas(b),
            _ => false,
        }
    }

    pub(in crate::rays) fn from_cache(
        device: &Device,
        pipelines: Arc<RayPipelines>,
        geometry: CachedGeometry,
        materials: CachedMaterials,
        instances: &[RayInstance],
        keys: &[RasterInstanceKey],
        previous: Option<&RayScene>,
    ) -> Result<Self, RayError> {
        if let Some((old, hardware)) =
            previous.and_then(|old| reusable(old, &geometry, &materials, instances))
        {
            let buffers = SceneBuffers {
                geometry: geometry.geometry,
                instance_buffer: old.buffers.instance_buffer.clone(),
                materials: materials.buffer,
                masked: materials.masked,
            };
            let mut scene = Self::from_buffers(
                device,
                buffers,
                &old.instances,
                BackendScene::Hardware(hardware),
                pipelines,
            );
            scene.raster = Some(RasterTransforms::for_cache(
                geometry.radii,
                keys,
                old.raster.as_ref(),
            ));
            return Ok(scene);
        }
        let mut raster = RasterTransforms::for_cache(
            geometry.radii,
            keys,
            previous.and_then(|old| old.raster.as_ref()),
        );
        let (metadata, hardware) = raster.prepare(instances)?;
        let buffers = SceneBuffers {
            instance_buffer: geometry.geometry.instances(
                device,
                &metadata,
                materials.masked.len(),
                true,
            )?,
            geometry: geometry.geometry,
            materials: materials.buffer,
            masked: materials.masked,
        };
        let hardware = HardwareScene::cached(device, &geometry.blas, &hardware, &buffers.masked)?;
        let mut scene = Self::from_buffers(
            device,
            buffers,
            instances,
            BackendScene::Hardware(hardware),
            pipelines,
        );
        scene.raster = Some(raster);
        Ok(scene)
    }
}

fn reusable<'a>(
    old: &'a RayScene,
    geometry: &CachedGeometry,
    materials: &CachedMaterials,
    instances: &[RayInstance],
) -> Option<(&'a RayScene, HardwareScene)> {
    let BackendScene::Hardware(hardware) = &old.backend else {
        return None;
    };
    if old.raster.is_none()
        || !hardware.same_meshes(&geometry.blas)
        || old.buffers.masked != materials.masked
        || old.instances.len() != instances.len()
    {
        return None;
    }
    let same_rows = old
        .instances
        .iter()
        .zip(instances)
        .all(|(a, b)| a.mesh == b.mesh && a.material == b.material && a.mask == b.mask);
    same_rows.then(|| (old, hardware.clone()))
}
