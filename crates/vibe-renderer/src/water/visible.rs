//! Which meshes of the marked entity are water in a frame.
use crate::culling::Frustum;
use crate::objects::DrawObject;
use vibe_core::ecs::Entity;

/// The numbers of the parts of `entity` in `objects` that are its water, as far as the camera, in `view`, sees
/// them from above. Which ones are water was chosen when the table was made
/// ([`DrawObject::is_water`]). The pass of the water draws and lights these and the solid surfaces
/// leave them out, so everything else of the entity stays an ordinary surface.
pub(crate) fn water_pieces<'a>(
    objects: impl Iterator<Item = (usize, &'a DrawObject)>,
    entity: Entity,
    (view, eye_y): (&Frustum, f32),
    is_seen: impl Fn(&DrawObject) -> bool,
) -> Vec<usize> {
    let is_seen_water = |object: &DrawObject| {
        let bounds = object.bounds;
        object.is_water
            && object.entity == entity
            // What only casts a shadow has no water, also where an editor shows it in its one
            // colour (REQ-RND-157).
            && object.seen
            && bounds.center.y < eye_y
            && is_seen(object)
            // The ball around a wide lake is in nearly every picture, its box is not.
            && view.intersects_aabb(bounds.center - bounds.half_size, bounds.center + bounds.half_size)
    };
    let water = objects.filter(|(_, object)| is_seen_water(object));
    water.map(|(number, _)| number).collect()
}
