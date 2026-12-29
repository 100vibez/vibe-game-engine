//! Which meshes of the marked entity are water in a frame.
use crate::culling::Frustum;
use crate::objects::DrawObject;
use vibe_core::ecs::Entity;

/// The numbers of the flat meshes of `entity` that the camera, in `view`, sees from above, all at the height
/// of the first. The pass of the water draws and lights these and the solid surfaces leave them
/// out, so everything else of the entity stays an ordinary surface.
pub(crate) fn water_pieces(
    objects: &[DrawObject],
    entity: Entity,
    (view, eye_y): (&Frustum, f32),
    is_seen: impl Fn(&DrawObject) -> bool,
) -> Vec<usize> {
    let is_water = |object: &DrawObject| {
        let bounds = object.bounds;
        // What only casts a shadow has no water, also where an editor shows it in its one
        // colour (REQ-RND-157).
        object.entity == entity
            && object.seen
            && bounds.half_size.y <= 0.0001
            && bounds.center.y < eye_y
            && is_seen(object)
            // The ball around a wide lake is in nearly every picture, its box is not.
            && view.intersects_aabb(bounds.center - bounds.half_size, bounds.center + bounds.half_size)
    };
    let numbers = 0..objects.len();
    let mut pieces: Vec<_> = numbers.filter(|i| is_water(&objects[*i])).collect();
    if let Some(first) = pieces.first() {
        let height = objects[*first].bounds.center.y;
        pieces.retain(|i| (objects[*i].bounds.center.y - height).abs() <= 0.0001);
    }
    pieces
}
