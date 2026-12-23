//! Dense ray instance/material rows and the matching stable raster piece identities.

use std::collections::HashMap;

use super::super::{materials::WORDS, RasterInstanceKey, RayInstance};
use super::{meshes::MeshKey, CachedRasterPiece};

pub(super) struct Rows {
    pub meshes: Vec<MeshKey>,
    mesh_indices: HashMap<MeshKey, usize>,
    pub instances: Vec<RayInstance>,
    pub headers: Vec<u32>,
    pub masked: Vec<bool>,
    pub admitted: Vec<usize>,
    pub keys: Vec<RasterInstanceKey>,
}

impl Rows {
    pub fn new(count: usize) -> Self {
        Self {
            meshes: Vec::new(),
            mesh_indices: HashMap::new(),
            instances: Vec::with_capacity(count),
            headers: Vec::with_capacity(count * WORDS),
            masked: Vec::with_capacity(count),
            admitted: Vec::with_capacity(count),
            keys: Vec::with_capacity(count),
        }
    }

    pub fn push(
        &mut self,
        index: usize,
        piece: &CachedRasterPiece<'_>,
        key: MeshKey,
        version: u64,
        record: [u32; WORDS],
    ) {
        let mesh = *self.mesh_indices.entry(key).or_insert_with(|| {
            self.meshes.push(key);
            self.meshes.len() - 1
        });
        self.instances.push(RayInstance {
            mask: piece.mask,
            ..RayInstance::new(mesh, self.admitted.len(), piece.transform)
        });
        self.headers.extend(record);
        self.masked.push(
            piece
                .material
                .alpha_cutoff
                .is_some_and(|cutoff| cutoff > 0.0),
        );
        self.admitted.push(index);
        self.keys.push(RasterInstanceKey {
            entity: piece.entity,
            piece: piece.piece,
            mesh_version: version,
        });
    }
}
