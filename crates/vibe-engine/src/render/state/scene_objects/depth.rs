//! Draws the depth of the objects of the last frame into a texture of the caller.

use std::collections::HashSet;

use vibe_core::ecs::Entity;
use vibe_renderer::objects::SurfaceKind;
use vibe_renderer::ObjectDepth;

use super::super::RenderState;

impl RenderState {
    /// Draws the depth of everything that hides what is behind it, or of all that `entities`
    /// show, as the camera of the last frame saw it, without the jitter of the frame.
    pub(in crate::render) fn draw_depth(
        &self,
        depth: &ObjectDepth,
        target: &wgpu::TextureView,
        entities: Option<&HashSet<Entity>>,
    ) {
        let rows: Option<HashSet<u32>> = entities.map(|entities| {
            let known = self.known.entities.iter();
            let chosen = known.filter(|known| entities.contains(&known.entity));
            chosen
                .flat_map(|known| known.rows.iter().map(|(row, _)| *row))
                .collect()
        });
        let mut table = self.objects.write().expect("object table lock poisoned");
        let gpu = (&self.context.device, &self.context.queue);
        // The ground hides what is behind it; it is not among chosen entities.
        let ground = self.terrain.last().filter(|_| entities.is_none());
        depth.draw(
            gpu,
            (&mut table, ground),
            &self.prev_view_proj,
            target,
            |object| match &rows {
                Some(rows) => rows.contains(&object.row),
                None => object.kind != SurfaceKind::Transparent,
            },
        );
    }
}
