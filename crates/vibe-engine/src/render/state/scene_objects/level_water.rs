//! Which parts of an entity are the level water of the scene (REQ-RND-093, REQ-RND-163).

use std::sync::{Arc, Weak};

use glam::{Mat4, Vec3};
use vibe_renderer::gi::ProxyMesh;
use vibe_renderer::objects::{Bounds, SurfaceKind};
use vibe_renderer::{GpuMesh, MeshChunk};

use super::super::RenderState;
use super::new_table::Piece;
use crate::render::extraction::{InWater, RenderableEntity};

/// How far a level part may be from flat, and from the height of the first one, in metres.
const LEVEL: f32 = 0.0001;

/// The level parts of an entity at the height of the first one. It is chosen once for the whole
/// entity, whatever a view sees of it, so that no two views and no shadow take different parts
/// for the water.
#[derive(Default)]
pub(super) struct Sheet {
    /// Each mesh in its pieces, and whether it may be water at all.
    meshes: Vec<(bool, Arc<[MeshChunk]>)>,
    /// Which pieces of all meshes, one after another, are water.
    pieces: Vec<bool>,
    /// Whether the bed is seen through them.
    over_bed: bool,
}

impl Sheet {
    /// The water of an entity, which draws these meshes. Only what is solid and is seen can be
    /// water.
    pub fn of<'a>(
        entity: &RenderableEntity,
        meshes: impl Iterator<Item = (&'a GpuMesh, SurfaceKind)>,
    ) -> Self {
        if entity.water == InWater::No {
            return Self::default();
        }
        let is_seen = entity.shadow.is_seen();
        let meshes = meshes.map(|(mesh, kind)| {
            let can_be = is_seen && mesh.seen && kind == SurfaceKind::Opaque;
            (can_be, Arc::clone(&mesh.chunks))
        });
        let meshes: Vec<_> = meshes.collect();
        Self {
            pieces: level_pieces(&meshes, &entity.transform),
            meshes,
            over_bed: entity.water == InWater::OverBed,
        }
    }

    /// Whether the same parts are water at another place. A sheet that is tilted has none.
    pub fn is_same_at(&self, place: &Mat4) -> bool {
        self.meshes.is_empty() || self.pieces == level_pieces(&self.meshes, place)
    }

    /// What of a mesh is water.
    pub fn of_mesh(&self, mesh: usize) -> WaterInMesh {
        let Some((_, chunks)) = self.meshes.get(mesh) else {
            return WaterInMesh::default();
        };
        let first: usize = self.meshes[..mesh].iter().map(|mesh| mesh.1.len()).sum();
        WaterInMesh {
            pieces: self.pieces[first..first + chunks.len()].to_vec(),
            is_over_bed: self.over_bed,
        }
    }
}

/// Which pieces of a mesh are the level water of the scene.
#[derive(Default)]
pub(super) struct WaterInMesh {
    /// Empty if the entity is no water.
    pub pieces: Vec<bool>,
    /// Whether the bed is seen through that water.
    is_over_bed: bool,
}

fn level_pieces(meshes: &[(bool, Arc<[MeshChunk]>)], place: &Mat4) -> Vec<bool> {
    let mut height = None;
    let mut is_water = |can_be: bool, bounds: &Bounds| {
        let bounds = bounds.transformed(place);
        can_be && bounds.half_size.y <= LEVEL && {
            let height = *height.get_or_insert(bounds.center.y);
            (bounds.center.y - height).abs() <= LEVEL
        }
    };
    let pieces = meshes.iter().flat_map(|(can_be, chunks)| {
        let chunks = chunks.iter();
        chunks.map(|chunk| (*can_be, &chunk.bounds))
    });
    pieces
        .map(|(can_be, bounds)| is_water(can_be, bounds))
        .collect()
}

/// What is left of a mesh without the pieces that are water. It is kept while the table has it,
/// so that the scene for rays knows it again.
pub(super) struct Rest {
    whole: Weak<wgpu::Buffer>,
    water: Vec<bool>,
    proxy: Arc<ProxyMesh>,
    /// For exact rays, once they are wanted.
    mesh: Option<GpuMesh>,
    is_used: bool,
}

impl Piece<'_> {
    /// The kind of one of its pieces. Through water with a bed the bed is seen, so the water is
    /// in no depth, and the bed gets the light of the sun (REQ-RND-163).
    pub fn kind_of(&self, is_water: bool) -> SurfaceKind {
        if is_water && self.water.is_over_bed {
            SurfaceKind::Transparent
        } else {
            self.kind
        }
    }

    /// Whether light meets all of it, a part of it or nothing: not the water over its bed.
    fn solid(&self) -> Solid {
        if self.kind == SurfaceKind::Transparent {
            return Solid::Nothing;
        }
        let has = |is_water| self.water.is_over_bed && self.water.pieces.contains(&is_water);
        match (has(true), has(false)) {
            (false, _) => Solid::All,
            (true, true) => Solid::Part,
            (true, false) => Solid::Nothing,
        }
    }

    /// The simplified copy of what is no water. It depends on the pieces alone and not on where
    /// the entity is, since it is kept while that changes.
    fn proxy_without_water(&self) -> ProxyMesh {
        let chunks = || self.mesh.chunks.iter().zip(&self.water.pieces);
        let of_kind = |water| {
            let of_kind = chunks().filter(move |(_, is_water)| **is_water == water);
            of_kind.map(|(chunk, _)| chunk)
        };
        self.mesh.proxy_of(of_kind(false)).unwrap_or_else(|| {
            // No piece of the mesh is flat, but the scale of the entity makes one so. What lies in
            // the box of water alone is left out.
            self.mesh.proxy.without(|corners| {
                let middle = corners.iter().sum::<Vec3>() / 3.0;
                let holds = |chunk: &MeshChunk| chunk.bounds.box_distance(middle) <= 0.0;
                of_kind(true).any(holds) && !of_kind(false).any(holds)
            })
        })
    }
}

enum Solid {
    All,
    Part,
    Nothing,
}

impl RenderState {
    /// What bounced light meets of a piece, if it meets any of it.
    pub(super) fn solid_proxy(&mut self, piece: &Piece<'_>) -> Option<Arc<ProxyMesh>> {
        match piece.solid() {
            Solid::All => Some(Arc::clone(&piece.mesh.proxy)),
            Solid::Part => Some(Arc::clone(&self.rest_of(piece).proxy)),
            Solid::Nothing => None,
        }
    }

    /// What the exact rays of a lamp meet of a piece, if they meet any of it.
    pub(super) fn solid_mesh(&mut self, piece: &Piece<'_>) -> Option<GpuMesh> {
        match piece.solid() {
            Solid::All => Some(piece.mesh.clone()),
            Solid::Nothing => None,
            Solid::Part => {
                let (device, queue) = (self.context.device.clone(), self.context.queue.clone());
                let rest = self.rest_of(piece);
                let mesh = rest.mesh.get_or_insert_with(|| {
                    let chunks = piece.mesh.chunks.iter().zip(&piece.water.pieces);
                    let solid = chunks.filter(|(_, is_water)| !**is_water);
                    let solid: Vec<_> = solid.map(|(chunk, _)| chunk.clone()).collect();
                    piece.mesh.with_only(&device, &queue, &solid)
                });
                Some(mesh.clone())
            }
        }
    }

    fn rest_of(&mut self, piece: &Piece<'_>) -> &mut Rest {
        let whole = &piece.mesh.index_buffer;
        let rests = &mut self.known.rests;
        let known = rests.iter().position(|known| {
            std::ptr::eq(known.whole.as_ptr(), Arc::as_ptr(whole))
                && known.water == piece.water.pieces
        });
        let index = known.unwrap_or_else(|| {
            rests.push(Rest {
                whole: Arc::downgrade(whole),
                water: piece.water.pieces.clone(),
                proxy: Arc::new(piece.proxy_without_water()),
                mesh: None,
                is_used: true,
            });
            rests.len() - 1
        });
        rests[index].is_used = true;
        &mut rests[index]
    }

    /// Forgets the rests of meshes that the new table does not have.
    pub(super) fn drop_unused_rests(&mut self) {
        let rests = &mut self.known.rests;
        rests.retain_mut(|rest| std::mem::take(&mut rest.is_used));
    }
}
