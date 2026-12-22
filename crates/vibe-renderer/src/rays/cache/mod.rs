//! Cache for the live raster scene. New BLASes are submitted asynchronously; only completed
//! BLASes are admitted to a TLAS, and the raster table can keep drawing while they build.

mod arena;
mod coverage;
mod meshes;
mod rows;

use std::collections::{HashMap, HashSet};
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
    /// Initial visibility bits of the instance in the new topology.
    pub mask: u8,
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

fn instance_capacity(device: &Device) -> usize {
    let limits = device.limits();
    let storage_rows = limits
        .max_buffer_size
        .min(limits.max_storage_buffer_binding_size)
        / size_of::<super::geometry::InstanceData>() as u64;
    storage_rows.min(u64::from(limits.max_tlas_instance_count.min(0x00ff_ffff))) as usize
}

/// One cache per live raster renderer. The caller publishes raster rows independently, then
/// republishes ray rows when pending meshes complete. No waits for GPU completion are made.
pub struct RasterRayCache {
    meshes: Meshes,
    materials: Materials,
    pending: Vec<MeshKey>,
    reported_materials: HashMap<(Entity, u32), String>,
    material_waiting: bool,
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
            reported_materials: HashMap::new(),
            material_waiting: false,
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
        let room_for_materials = self.materials.prune() && self.material_waiting;
        room_for_refused
            || room_for_materials
            || self.pending.iter().any(|&key| self.meshes.ready(key))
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
        let current = self.prune_sources(pieces);
        let mut encoder = gpu.create_command_encoder(&Default::default());
        let completed = Arc::new(AtomicBool::new(false));
        let before = self.meshes.builds;
        for piece in pieces {
            self.meshes.request(gpu, &mut encoder, piece, &completed);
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

    fn prune_sources(&mut self, pieces: &[CachedRasterPiece<'_>]) -> HashSet<MeshKey> {
        let current: HashSet<_> = pieces.iter().map(|piece| MeshKey::of(piece.mesh)).collect();
        self.meshes.prune(&current);
        self.materials.prune();
        if !self.reported_materials.is_empty() {
            let current_materials: HashSet<_> = pieces
                .iter()
                .map(|piece| (piece.entity, piece.piece))
                .collect();
            self.reported_materials
                .retain(|key, _| current_materials.contains(key));
        }
        current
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
        let count = count.min(instance_capacity(gpu));
        let capacity = self
            .materials
            .reserve(gpu, encoder, count, self.material_waiting)?;
        self.material_waiting = false;
        let mut rows = Rows::new(capacity);
        for (index, piece) in pieces.iter().enumerate() {
            let key = MeshKey::of(piece.mesh);
            if !ready.contains(&key) {
                continue;
            }
            if rows.admitted.len() == capacity {
                self.report_material(
                    piece,
                    RayError::Limit("ray scene material or instance row capacity".into()),
                );
                continue;
            }
            let Some(record) = self.material_record(gpu, encoder, &pipelines, piece) else {
                continue;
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

    fn material_record(
        &mut self,
        device: &Device,
        encoder: &mut wgpu::CommandEncoder,
        pipelines: &super::pipeline::RayPipelines,
        piece: &CachedRasterPiece<'_>,
    ) -> Option<[u32; super::materials::WORDS]> {
        match self
            .materials
            .record(device, encoder, pipelines, piece.material, piece.coverage)
        {
            Ok(record) => {
                self.reported_materials.remove(&(piece.entity, piece.piece));
                Some(record)
            }
            Err(error) => {
                self.report_material(piece, error);
                None
            }
        }
    }

    fn report_material(&mut self, piece: &CachedRasterPiece<'_>, error: RayError) {
        self.material_waiting |= matches!(error, RayError::Limit(_));
        let reason = error.to_string();
        let key = (piece.entity, piece.piece);
        if self.reported_materials.get(&key) != Some(&reason) {
            log::warn!(
                "Ray material for entity {} piece {} omitted: {reason}",
                piece.entity,
                piece.piece
            );
            self.reported_materials.insert(key, reason);
        }
    }

    #[cfg(test)]
    pub(super) fn coverage_limit_for_test(&mut self, words: u32) {
        self.materials.limit_for_test(words);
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
