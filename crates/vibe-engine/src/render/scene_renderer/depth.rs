//! The depth of a picture, for a program that draws something of its own over it.

use std::collections::HashSet;

use uuid::Uuid;
use vibe_renderer::ObjectDepth;
use vibe_scene::EntityIdMap;

use super::SceneRenderer;

impl SceneRenderer {
    /// Draws how far the things in the last picture are into `target`, a view of a depth
    /// texture of the format [`OBJECT_DEPTH_FORMAT`](vibe_renderer::OBJECT_DEPTH_FORMAT).
    ///
    /// A program that draws lines of its own into the picture, such as a grid, tests them
    /// against this depth, so that the things in front hide them. It is the depth of a
    /// projection from 0 at the near plane of the camera to 1 at the far plane, and 1 where
    /// nothing is. Each pixel has the value at its middle: temporal anti-aliasing does not
    /// move it. The size can be another than that of the picture.
    ///
    /// Things that are transparent hide nothing, so they are left out.
    pub fn draw_depth(&mut self, target: &wgpu::TextureView) {
        self.depth_of(target, None);
    }

    /// The same, for what the entities with the ids `entities` show, and nothing else: also
    /// where something else hides it, and also what is transparent. The pixels whose value is
    /// below 1 are the shape of these entities in the picture.
    ///
    /// An id that is not in the scene, or whose entity shows nothing, adds nothing.
    pub fn draw_depth_of(&mut self, target: &wgpu::TextureView, entities: &[Uuid]) {
        self.depth_of(target, Some(entities));
    }

    fn depth_of(&mut self, target: &wgpu::TextureView, entities: Option<&[Uuid]>) {
        let entities = entities.map(|entities| {
            let ids = self.world.get_resource::<EntityIdMap>();
            let entity = |id: &Uuid| ids?.get_entity(*id);
            entities.iter().filter_map(entity).collect::<HashSet<_>>()
        });
        let context = &self.state.context;
        let depth = self
            .depth
            .get_or_insert_with(|| ObjectDepth::new(&context.device, &context.queue));
        self.state.draw_depth(depth, target, entities.as_ref());
    }
}
