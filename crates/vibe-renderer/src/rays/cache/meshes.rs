//! Mesh copies and completed BLASes are shared by all raster pieces of a mesh.

use std::collections::{HashMap, HashSet};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Weak,
};

use wgpu::{Buffer, CommandEncoder, Device};

use crate::{GpuMesh, Vertex};

use super::super::{
    geometry::{raster_range, Geometry, MeshRange},
    hardware::{raster_mesh_usage, CachedBlas},
    RayError,
};
use super::{arena::Arena, CachedGeometry, CachedRasterPiece};

// The safe wgpu API does not expose a BLAS's driver allocation size. Bound both the
// number of acceleration structures and their total primitive count, alongside the
// exact storage-buffer limits. Geometry exceeding the cache budget stays raster-only.
pub(super) const MAX_MESHES: usize = 4096;
pub(super) const MAX_TRIANGLES: u64 = 8_000_000;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(super) struct MeshKey(usize, usize);

impl MeshKey {
    pub fn of(mesh: &GpuMesh) -> Self {
        Self(
            Arc::as_ptr(&mesh.vertex_buffer) as usize,
            Arc::as_ptr(&mesh.index_buffer) as usize,
        )
    }
}

struct Entry {
    vertex: Weak<Buffer>,
    index: Weak<Buffer>,
    range: MeshRange,
    blas: CachedBlas,
    ready: Arc<AtomicBool>,
    radius: f32,
    version: u64,
}

impl Entry {
    fn live(&self) -> bool {
        self.vertex.strong_count() != 0 && self.index.strong_count() != 0
    }
}

struct Refusal {
    vertex: Weak<Buffer>,
    index: Weak<Buffer>,
    retry_when_room: bool,
    retry_now: bool,
}

pub(super) struct Meshes {
    vertices: Arena,
    indices: Arena,
    entries: HashMap<MeshKey, Entry>,
    refused: HashMap<MeshKey, Refusal>,
    triangles: u64,
    pub builds: u64,
    pub copied_bytes: u64,
}

impl Meshes {
    pub fn new(device: &Device) -> Self {
        Self {
            vertices: Arena::new(device, "Ray vertex", size_of::<Vertex>() as u64),
            indices: Arena::new(device, "Ray index", 4),
            entries: HashMap::new(),
            refused: HashMap::new(),
            triangles: 0,
            builds: 0,
            copied_bytes: 0,
        }
    }

    pub fn prune_dead(&mut self) -> bool {
        let before = self.entries.len();
        let (vertices, indices, triangles) =
            (&mut self.vertices, &mut self.indices, &mut self.triangles);
        self.entries.retain(|_, entry| {
            // Pending builds still count against the cache budget, including their ranges.
            if entry.live() || !entry.ready.load(Ordering::Acquire) {
                return true;
            }
            let range = entry.range;
            vertices.release(range.first_vertex..range.first_vertex + range.vertices);
            indices.release(range.first_index..range.first_index + range.indices);
            *triangles -= u64::from(range.indices / 3);
            false
        });
        let mut retry = false;
        if self.entries.len() != before {
            for refusal in self
                .refused
                .values_mut()
                .filter(|refusal| refusal.retry_when_room)
            {
                refusal.retry_now = true;
                retry = true;
            }
        }
        retry
    }

    pub fn prune(&mut self, current: &HashSet<MeshKey>) {
        self.prune_dead();
        self.refused.retain(|key, refusal| {
            current.contains(key)
                && refusal.vertex.strong_count() != 0
                && refusal.index.strong_count() != 0
        });
    }

    pub fn request(
        &mut self,
        device: &Device,
        encoder: &mut CommandEncoder,
        piece: &CachedRasterPiece<'_>,
        ready: &Arc<AtomicBool>,
    ) {
        let mesh = piece.mesh;
        let key = MeshKey::of(mesh);
        if self.entries.contains_key(&key)
            || self
                .refused
                .get(&key)
                .is_some_and(|refusal| !refusal.retry_now)
        {
            return;
        }
        match self.build(device, encoder, mesh, ready) {
            Ok(entry) => {
                self.triangles += u64::from(entry.range.indices / 3);
                self.entries.insert(key, entry);
                self.refused.remove(&key);
                self.builds += 1;
            }
            Err(error) => {
                if !self.refused.contains_key(&key) {
                    log::warn!(
                        "Ray mesh for entity {} piece {} omitted: {error}",
                        piece.entity,
                        piece.piece
                    );
                }
                self.refused.insert(
                    key,
                    Refusal {
                        vertex: Arc::downgrade(&mesh.vertex_buffer),
                        index: Arc::downgrade(&mesh.index_buffer),
                        retry_when_room: matches!(error, RayError::Limit(_)),
                        retry_now: false,
                    },
                );
            }
        }
    }

    fn build(
        &mut self,
        device: &Device,
        encoder: &mut CommandEncoder,
        mesh: &GpuMesh,
        ready: &Arc<AtomicBool>,
    ) -> Result<Entry, RayError> {
        let range = self.reserve(device, encoder, mesh)?;
        let blas = match CachedBlas::build(device, encoder, mesh, &range) {
            Ok(blas) => blas,
            Err(error) => {
                self.vertices
                    .release(range.first_vertex..range.first_vertex + range.vertices);
                self.indices
                    .release(range.first_index..range.first_index + range.indices);
                return Err(error);
            }
        };
        self.copy(encoder, mesh, range);
        Ok(Entry {
            vertex: Arc::downgrade(&mesh.vertex_buffer),
            index: Arc::downgrade(&mesh.index_buffer),
            range,
            blas,
            ready: Arc::clone(ready),
            radius: mesh.radius(),
            version: self.builds,
        })
    }

    fn reserve(
        &mut self,
        device: &Device,
        encoder: &mut CommandEncoder,
        mesh: &GpuMesh,
    ) -> Result<MeshRange, RayError> {
        let mut range = raster_range(mesh, raster_mesh_usage(device), 0, 0)?;
        let triangles = u64::from(range.indices / 3);
        if self.entries.len() >= MAX_MESHES || self.triangles + triangles > MAX_TRIANGLES {
            return Err(RayError::Limit(format!(
                "ray mesh cache ({MAX_MESHES} meshes, {MAX_TRIANGLES} triangles)"
            )));
        }
        if triangles > u64::from(device.limits().max_blas_primitive_count) {
            return Err(RayError::Limit("BLAS primitive count".into()));
        }
        let vertices = self.vertices.allocate(device, encoder, range.vertices)?;
        let indices = match self.indices.allocate(device, encoder, range.indices) {
            Ok(indices) => indices,
            Err(error) => {
                self.vertices.release(vertices);
                return Err(error);
            }
        };
        range.first_vertex = vertices.start;
        range.first_index = indices.start;
        Ok(range)
    }

    fn copy(&mut self, encoder: &mut CommandEncoder, mesh: &GpuMesh, range: MeshRange) {
        let vertex_bytes = u64::from(range.vertices) * size_of::<Vertex>() as u64;
        let index_bytes = u64::from(range.indices) * 4;
        encoder.copy_buffer_to_buffer(
            &mesh.vertex_buffer,
            0,
            self.vertices.buffer(),
            self.vertices.offset(range.first_vertex),
            vertex_bytes,
        );
        encoder.copy_buffer_to_buffer(
            &mesh.index_buffer,
            0,
            self.indices.buffer(),
            self.indices.offset(range.first_index),
            index_bytes,
        );
        self.copied_bytes += vertex_bytes + index_bytes;
    }

    pub fn version(&self, key: MeshKey) -> u64 {
        self.entries[&key].version
    }

    pub fn ready(&self, key: MeshKey) -> bool {
        self.entries
            .get(&key)
            .is_some_and(|entry| entry.ready.load(Ordering::Acquire))
    }

    pub fn has_pending(&self) -> bool {
        self.entries
            .values()
            .any(|entry| !entry.ready.load(Ordering::Acquire))
    }

    pub fn pending(&self, key: MeshKey) -> bool {
        self.entries
            .get(&key)
            .is_some_and(|entry| !entry.ready.load(Ordering::Acquire))
    }

    pub fn geometry(&self, keys: &[MeshKey]) -> CachedGeometry {
        let mut ranges = Vec::with_capacity(keys.len());
        let mut blas = Vec::with_capacity(keys.len());
        let mut radii = Vec::with_capacity(keys.len());
        for key in keys {
            let entry = &self.entries[key];
            assert!(
                entry.ready.load(Ordering::Acquire),
                "only completed BLASes enter the TLAS"
            );
            ranges.push(entry.range);
            blas.push(entry.blas.clone());
            radii.push(entry.radius);
        }
        CachedGeometry {
            geometry: Geometry {
                vertices: self.vertices.buffer().clone(),
                indices: self.indices.buffer().clone(),
                meshes: ranges,
            },
            blas,
            radii,
        }
    }

    pub fn take_grew(&mut self) -> bool {
        let vertices = self.vertices.take_grew();
        let indices = self.indices.take_grew();
        vertices || indices
    }

    pub fn total_copied_bytes(&self) -> u64 {
        self.copied_bytes + self.vertices.copied_bytes + self.indices.copied_bytes
    }

    pub fn bytes(&self) -> u64 {
        self.vertices.bytes() + self.indices.bytes()
    }
    pub fn len(&self) -> usize {
        self.entries.len()
    }
    pub fn triangles(&self) -> u64 {
        self.triangles
    }
}
