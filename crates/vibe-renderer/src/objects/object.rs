//! A thing that the passes draw.

use std::ops::Range;
use std::sync::Arc;

use vibe_core::ecs::Entity;
use wgpu::{BindGroup, Buffer};

use super::{Bounds, InLevels, SurfaceKind};

/// A part of a mesh that is drawn with one material.
#[derive(Clone)]
pub struct DrawObject {
    /// The entity that it belongs to.
    pub entity: Entity,
    pub vertex_buffer: Arc<Buffer>,
    /// The second texture coordinates of the vertices, if the mesh has them (REQ-ASSET-044).
    pub second_coordinates: Option<Arc<Buffer>>,
    pub index_buffer: Arc<Buffer>,
    pub indices: Range<u32>,
    /// Textures of the material, or `None` for none.
    pub material: Option<Arc<BindGroup>>,
    pub kind: SurfaceKind,
    /// Whether the back of the triangles is visible.
    pub double_sided: bool,
    /// Whether the scene and the model let a view show it (REQ-RND-157). Whether one does is
    /// [`super::ObjectTable::is_seen`].
    pub seen: bool,
    /// Whether the scene and the model let it cast a shadow (REQ-RND-157). Whether it does
    /// is [`Self::is_caster`].
    pub cast_shadows: bool,
    /// Whether its material hides the repeats of its maps (REQ-RND-085). Only for solid objects.
    pub hides_repeats: bool,
    /// The layers of ground of its material, if it has any (REQ-RND-167). Only the G-buffer of a
    /// frame that is lit afterwards draws them.
    pub ground: Option<Arc<BindGroup>>,
    /// Whether it is a part of the level water of the scene. It is chosen for the whole entity
    /// when the table is made, the same for every view (REQ-RND-093).
    pub is_water: bool,
    /// Row of the table with the transform and the values of the material.
    pub row: u32,
    /// Place in the mesh.
    pub local: Bounds,
    /// Place in the world.
    pub bounds: Bounds,
    /// Whether it moved in the last frames. Kept by the table, and carried over by whoever
    /// replaces its contents.
    pub moving: bool,
    /// The levels of detail that it is a part of, if the thing has any (REQ-RND-155).
    pub in_levels: Option<InLevels>,
}

/// What has to be equal for objects to be drawn together.
pub(super) type BatchKey = (
    *const Buffer,
    *const Buffer,
    Range<u32>,
    [*const BindGroup; 2],
    SurfaceKind,
    [bool; 2],
);

impl DrawObject {
    /// Whether it is a part of the finest level of detail, or in no level. What depends on where
    /// things are, and not on what is drawn of them, takes these.
    #[must_use]
    pub fn is_finest(&self) -> bool {
        let part = self.in_levels.as_ref();
        part.is_none_or(|part| part.is_finest)
    }

    /// Whether it is drawn into the shadow maps of the sun and of the lamps: it is allowed to
    /// cast a shadow (REQ-RND-157), and it is not a blended surface.
    #[must_use]
    pub fn is_caster(&self) -> bool {
        self.cast_shadows && self.kind != SurfaceKind::Transparent
    }

    pub(super) fn batch_key(&self) -> BatchKey {
        (
            Arc::as_ptr(&self.vertex_buffer),
            Arc::as_ptr(&self.index_buffer),
            self.indices.clone(),
            [&self.material, &self.ground]
                .map(|group| group.as_ref().map_or(std::ptr::null(), Arc::as_ptr)),
            self.kind,
            [self.double_sided, self.hides_repeats],
        )
    }
}
