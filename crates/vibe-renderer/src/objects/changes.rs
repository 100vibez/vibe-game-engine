//! What is different between the former and the new contents of the table.

use std::collections::HashMap;
use std::hash::{Hash, Hasher};

use super::{BatchKey, Bounds, DrawObject, SurfaceKind};
use crate::gi::TraceObject;
use crate::pbr::ModelUniformPbr;

/// Objects, and the rows of the table that they use.
type Contents<'a> = (&'a [DrawObject], &'a [ModelUniformPbr]);

/// Everything about an object that its shadow depends on. Numbers are compared by their bits.
#[derive(PartialEq, Eq)]
struct Look {
    entity: vibe_core::ecs::Entity,
    mesh_and_material: BatchKey,
    place: [u32; 4],
    transform: [u32; 16],
    moving: bool,
    is_caster: bool,
    holes: Option<[u32; 8]>,
}

/// Only the place and the transform, mixed into one number. They tell nearly all objects
/// apart, and hashing everything takes several milliseconds for 10,000 objects that move.
impl Hash for Look {
    fn hash<H: Hasher>(&self, state: &mut H) {
        let bits = self.place.iter().chain(&self.transform);
        let mixed = bits.fold(0_u64, |mixed, bits| {
            (mixed.rotate_left(5) ^ u64::from(*bits)).wrapping_mul(0x517c_c1b7_2722_0a95)
        });
        state.write_u64(mixed);
    }
}

fn look(object: &DrawObject, rows: &[ModelUniformPbr]) -> Look {
    let row = &rows[object.row as usize];
    // Where a masked object has holes depends on the values of its material.
    let holes = (object.kind == SurfaceKind::Masked).then(|| {
        let [a, b, c, d] = row.texture_params;
        let [across, down, mode, _] = row.texture_mapping;
        [row.base_color[3], a, b, c, d, across, down, mode].map(f32::to_bits)
    });
    let Bounds { center, radius, .. } = object.bounds;
    Look {
        entity: object.entity,
        mesh_and_material: object.batch_key(),
        place: center.extend(radius).to_array().map(f32::to_bits),
        transform: bytemuck::cast(row.model),
        moving: object.moving,
        is_caster: object.is_caster(),
        holes,
    }
}

/// Whether a surface reflects or sends out other light than before. Objects that appear
/// or disappear are found by their place.
pub(super) fn surfaces_differ<'a>(
    before: impl Iterator<Item = &'a TraceObject>,
    after: impl Iterator<Item = &'a TraceObject>,
) -> bool {
    let mut pairs = before.zip(after);
    pairs.any(|(a, b)| a.albedo != b.albedo || a.emissive != b.emissive)
}

/// Where two sets of objects differ, and whether what is there moves.
///
/// An object that only has another number is not a difference. When an entity is removed,
/// the world puts another one in its place, and the order of the objects changes.
pub(super) fn changed_places(
    before: Contents<'_>,
    after: Contents<'_>,
) -> Vec<(Bounds, bool, Option<vibe_core::ecs::Entity>)> {
    let is_kept = |index: usize| match (before.0.get(index), after.0.get(index)) {
        (Some(a), Some(b)) => look(a, before.1) == look(b, after.1),
        _ => false,
    };
    // Most objects keep their number, and are not looked for.
    let others: Vec<usize> = (0..before.0.len().max(after.0.len()))
        .filter(|index| !is_kept(*index))
        .collect();
    let former = || others.iter().filter_map(|index| before.0.get(*index));
    let new = || others.iter().filter_map(|index| after.0.get(*index));

    let mut unmatched: HashMap<Look, usize> = HashMap::with_capacity(others.len());
    for object in new() {
        *unmatched.entry(look(object, after.1)).or_default() += 1;
    }
    // Whether there is one more object with this look, which is then used up.
    let mut take = |look: Look| match unmatched.get_mut(&look) {
        Some(count) if *count > 0 => {
            *count -= 1;
            true
        }
        _ => false,
    };
    let gone: Vec<_> = former()
        .filter(|object| !take(look(object, before.1)))
        .collect();
    let come = new().filter(|object| take(look(object, after.1)));
    let changed = gone.into_iter().chain(come);
    changed
        .map(|object| {
            (
                object.bounds,
                object.moving,
                object.is_caster().then_some(object.entity),
            )
        })
        .collect()
}

/// The changes of a frame among the still objects that cast a shadow. What casts none
/// changes no shadow map (REQ-RND-157).
#[derive(Default)]
pub(super) struct StillCasters {
    /// Places where a still caster appeared or disappeared in this frame.
    pub changes: Vec<Bounds>,
    /// Places of the casters that count as still from this frame on.
    pub settled: Vec<Bounds>,
}

impl StillCasters {
    pub(super) fn clear(&mut self) {
        self.changes.clear();
        self.settled.clear();
    }
}

impl super::ObjectTable {
    /// As [`Self::still_changes`] and [`Self::settled`], of the objects that cast a shadow.
    pub(crate) fn still_casters(&self) -> (&[Bounds], &[Bounds]) {
        (&self.still_casters.changes, &self.still_casters.settled)
    }

    pub(crate) fn caster_changes(&self) -> impl Iterator<Item = (vibe_core::ecs::Entity, &Bounds)> {
        self.changed_entities
            .iter()
            .zip(&self.changes)
            .filter_map(|(entity, bounds)| Some(((*entity)?, bounds)))
    }
}
