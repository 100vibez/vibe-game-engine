//! Cache for the live raster scene. New BLASes are submitted asynchronously; only completed
//! BLASes are admitted to a TLAS, and the raster table can keep drawing while they build.

mod arena;
mod coverage;
mod meshes;
mod rows;

use std::collections::HashSet;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};

use glam::Mat4;
use vibe_core::ecs::Entity;
use wgpu::{AddressMode, Device, FilterMode, TextureView};

use crate::{GpuMesh, Material};

use super::{
    geometry::Geometry, hardware::CachedBlas, RasterInstanceKey, RayBackend, RayDevice, RayError,
    RayScene,
};
use coverage::Materials;
use meshes::{MeshKey, Meshes};
use rows::Rows;

/// The raster view and its source owner. Weak references in the cache let it give back
/// packed coverage storage when the raster asset is released or reloaded.
#[derive(Clone, Copy)]
pub struct CachedRasterCoverage<'a> {
    pub view: &'a Arc<TextureView>,
    pub size: [u32; 2],
    pub filter: FilterMode,
    pub edges: AddressMode,
}

/// One accepted raster piece, even if its BLAS is still pending.
pub struct CachedRasterPiece<'a> {
    pub entity: Entity,
    pub piece: u32,
    pub mesh: &'a GpuMesh,
    pub material: &'a Material,
    pub coverage: Option<CachedRasterCoverage<'a>>,
    pub transform: Mat4,
}

/// Observations of persistent cached allocations and work since construction. Driver BLAS
/// bytes are unavailable through the safe API, so count those structures and their triangles.
#[derive(Clone, Copy, Debug, Default)]
pub struct RayCacheStats {
    pub meshes: usize,
    pub triangles: u64,
    pub coverage_planes: usize,
    pub storage_bytes: u64,
    pub blas_builds: u64,
    pub geometry_copy_bytes: u64,
    pub coverage_packs: u64,
}

/// The ray scene and the source piece indices of its instance rows, in the same order.
pub struct CachedRasterScene {
    pub scene: RayScene,
    pub pieces: Vec<usize>,
    pub keys: Vec<RasterInstanceKey>,
    pub pending: bool,
}

pub(super) struct CachedGeometry {
    pub geometry: Geometry,
    pub blas: Vec<CachedBlas>,
    pub radii: Vec<f32>,
}

pub(super) struct CachedMaterials {
    pub buffer: wgpu::Buffer,
    pub masked: Vec<bool>,
}

/// One cache per live raster renderer. The caller publishes raster rows independently, then
/// republishes ray rows when pending meshes complete. No waits for GPU completion are made.
pub struct RasterRayCache {
    meshes: Meshes,
    materials: Materials,
    pending: Vec<MeshKey>,
    reported_materials: HashSet<String>,
}

impl RasterRayCache {
    /// A cache on the already checked native ray device.
    pub fn new(device: &RayDevice) -> Result<Self, RayError> {
        if device.backend() != RayBackend::Hardware {
            return Err(RayError::Hardware(
                "raster ray cache requires ray queries".into(),
            ));
        }
        let gpu = device.device();
        log::info!("Raster ray cache limits: each of three storage arenas at most {} MiB, {} BLASes, {} triangles; driver BLAS bytes unavailable",
            arena::MAX_BYTES_PER_ARENA / (1024 * 1024), meshes::MAX_MESHES, meshes::MAX_TRIANGLES);
        Ok(Self {
            meshes: Meshes::new(gpu),
            materials: Materials::new(gpu),
            pending: Vec::new(),
            reported_materials: HashSet::new(),
        })
    }

    /// Whether a currently requested piece is waiting for its BLAS submission.
    pub fn pending(&self) -> bool {
        !self.pending.is_empty()
    }

    /// Reclaim dead cache resources and check for completed builds without blocking, even
    /// when the raster table has stopped changing. A true result calls for new ray rows.
    pub fn admission_ready(&mut self, device: &Device) -> bool {
        if self.meshes.has_pending() {
            let result = device.poll(wgpu::PollType::Poll);
            if let Err(error) = result {
                log::warn!("Polling raster ray builds: {error}");
            }
        }
        let room_for_refused = self.meshes.prune_dead();
        self.materials.prune();
        room_for_refused || self.pending.iter().any(|&key| self.meshes.ready(key))
    }

    /// Update geometry and materials, submitting only uploads and new BLAS builds here. The
    /// scene's TLAS is built by its consumer, before its rays in the frame encoder.
    /// The caller must submit the earlier frame before calling this method again.
    pub fn update(
        &mut self,
        device: &RayDevice,
        pieces: &[CachedRasterPiece<'_>],
        previous: Option<&RayScene>,
    ) -> Result<CachedRasterScene, RayError> {
        let gpu = device.device();
        let current: HashSet<_> = pieces.iter().map(|piece| MeshKey::of(piece.mesh)).collect();
        self.meshes.prune(&current);
        self.materials.prune();
        let mut encoder = gpu.create_command_encoder(&Default::default());
        let completed = Arc::new(AtomicBool::new(false));
        let before = self.meshes.builds;
        for piece in pieces {
            self.meshes
                .request(gpu, &mut encoder, piece.mesh, &completed);
        }
        let ready: HashSet<_> = current
            .iter()
            .copied()
            .filter(|&key| self.meshes.ready(key))
            .collect();
        self.pending = current
            .into_iter()
            .filter(|key| !ready.contains(key) && self.meshes.pending(*key))
            .collect();
        let result = self.scene(device, &mut encoder, pieces, &ready, previous);
        // Even when admission fails, submit any recorded copies: arenas may already have
        // grown and their new buffers must contain all prior live ranges.
        let meshes_grew = self.meshes.take_grew();
        let materials_dirty = self.materials.take_dirty();
        if meshes_grew || materials_dirty || self.meshes.builds != before {
            device
                .queue()
                .submit([encoder.finish()])
                .ok_or_else(|| RayError::Hardware("ray cache upload submission failed".into()))?;
        }
        if self.meshes.builds != before {
            // gfx-rs/wgpu#9215: Metal lacks an AS barrier between separately recorded BLAS
            // and TLAS builds. Admission waits for the callback, never for a CPU/GPU wait.
            device
                .queue()
                .on_submitted_work_done(move || completed.store(true, Ordering::Release));
        }
        result
    }

    fn scene(
        &mut self,
        device: &RayDevice,
        encoder: &mut wgpu::CommandEncoder,
        pieces: &[CachedRasterPiece<'_>],
        ready: &HashSet<MeshKey>,
        previous: Option<&RayScene>,
    ) -> Result<CachedRasterScene, RayError> {
        let gpu = device.device();
        let pipelines = device.pipelines();
        let count = pieces
            .iter()
            .filter(|piece| ready.contains(&MeshKey::of(piece.mesh)))
            .count();
        self.materials.reserve(gpu, encoder, count)?;
        let mut rows = Rows::new(count);
        for (index, piece) in pieces.iter().enumerate() {
            let key = MeshKey::of(piece.mesh);
            if !ready.contains(&key) {
                continue;
            }
            let record = match self.materials.record(
                gpu,
                encoder,
                &pipelines,
                piece.material,
                piece.coverage,
            ) {
                Ok(record) => record,
                Err(error) => {
                    self.report_material(error);
                    continue;
                }
            };
            rows.push(index, piece, key, self.meshes.version(key), record);
        }
        let geometry = self.meshes.geometry(&rows.meshes);
        let materials = CachedMaterials {
            buffer: self.materials.write(gpu, encoder, rows.headers),
            masked: rows.masked,
        };
        let scene = RayScene::from_cache(
            gpu,
            pipelines,
            geometry,
            materials,
            &rows.instances,
            &rows.keys,
            previous,
        )?;
        Ok(CachedRasterScene {
            scene,
            pieces: rows.admitted,
            keys: rows.keys,
            pending: !self.pending.is_empty(),
        })
    }

    fn report_material(&mut self, error: RayError) {
        let reason = error.to_string();
        if self.reported_materials.insert(reason.clone()) {
            log::warn!("Ray material omitted: {reason}");
        }
    }

    /// Current allocation bounds and cumulative cache work for the renderer's tests and
    /// performance measurements.
    pub fn stats(&self) -> RayCacheStats {
        RayCacheStats {
            meshes: self.meshes.len(),
            triangles: self.meshes.triangles(),
            coverage_planes: self.materials.len(),
            storage_bytes: self.meshes.bytes() + self.materials.bytes(),
            blas_builds: self.meshes.builds,
            geometry_copy_bytes: self.meshes.total_copied_bytes(),
            coverage_packs: self.materials.packs,
        }
    }
}
