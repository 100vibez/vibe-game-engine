//! The ray geometry of a raster frame, with the current transforms from its object table.

use std::sync::{Arc, Mutex, MutexGuard};

use glam::Mat4;
use wgpu::{CommandEncoder, Device};

use super::{RayError, RayScene};

/// Geometry and transforms captured together with the raster table. The scene keeps its BLASes
/// between frames. The consumer records new instance transforms before its queries, in the
/// same encoder, and earlier command buffers retain their previously bound snapshots.
#[derive(Clone)]
pub struct RasterRaySnapshot {
    scene: Arc<Mutex<RayScene>>,
    transforms: Vec<Mat4>,
}

impl RasterRaySnapshot {
    /// A frame's immutable raster transforms paired with the current ray topology.
    pub fn new(scene: Arc<Mutex<RayScene>>, transforms: Vec<Mat4>) -> Self {
        Self { scene, transforms }
    }

    /// Record any changes in the raster instance list before using the scene in this encoder.
    pub fn prepare(
        &self,
        device: &Device,
        encoder: &mut CommandEncoder,
    ) -> Result<MutexGuard<'_, RayScene>, RayError> {
        let mut scene = self.scene.lock().expect("ray snapshot lock poisoned");
        scene.move_instances(device, encoder, &self.transforms)?;
        Ok(scene)
    }
}
