//! Keep the indices of the water pieces until the table or the marked entity changes.
use crate::culling::Frustum;
use crate::objects::{DrawObject, ObjectTable, SurfaceKind};
use vibe_core::ecs::Entity;
use wgpu::Buffer;

#[derive(Default)]
pub(super) struct WaterPieces {
    source: Option<(Entity, Buffer)>,
    indices: Vec<usize>,
}

impl WaterPieces {
    pub fn visible<'a>(
        &mut self,
        table: &'a ObjectTable,
        entity: Entity,
        view: &Frustum,
        eye_y: f32,
    ) -> Vec<&'a DrawObject> {
        let buffer = table.model_buffer();
        if self
            .source
            .as_ref()
            .is_none_or(|(old, rows)| *old != entity || rows != buffer)
        {
            self.indices = table
                .objects()
                .iter()
                .enumerate()
                .filter(|(_, o)| o.entity == entity)
                .map(|(i, _)| i)
                .collect();
            self.source = Some((entity, buffer.clone()));
        }
        let visible = self
            .indices
            .iter()
            .filter_map(|&i| table.objects().get(i))
            // What only casts a shadow has no water, also where an editor shows it in its
            // one colour (REQ-RND-157).
            .filter(|o| o.seen && table.is_shown(o))
            .filter(|o| {
                let b = o.bounds;
                o.kind == SurfaceKind::Opaque
                    && b.half_size.y <= 0.0001
                    && b.center.y < eye_y
                    && view.intersects_aabb(b.center - b.half_size, b.center + b.half_size)
            });
        let mut pieces: Vec<_> = visible.collect();
        if let Some(first) = pieces.first() {
            let height = first.bounds.center.y;
            pieces.retain(|p| (p.bounds.center.y - height).abs() <= 0.0001);
        }
        pieces
    }
}
