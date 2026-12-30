//! What is different between the former and the new contents of the table.

use std::collections::HashMap;
use std::hash::{Hash, Hasher};

use super::{BatchKey, Bounds, DrawObject, SurfaceKind};
use crate::gi::TraceObject;
use crate::pbr::ModelUniformPbr;
use crate::TextureFlags;

/// Objects, and the rows of the table that they use.
type Contents<'a> = (&'a [DrawObject], &'a [ModelUniformPbr]);

/// Everything about an object that its shadow depends on, and whether a view shows it: a
/// picture that is kept, as that of a reflection probe, is made again when that changes,
/// and a shadow map is not ([`casting_on`], REQ-RND-157). Numbers are compared by their bits.
#[derive(PartialEq, Eq)]
struct Look {
    entity: vibe_core::ecs::Entity,
    mesh_and_material: BatchKey,
    place: [u32; 4],
    transform: [u32; 16],
    moving: bool,
    is_caster: bool,
    seen: bool,
    holes: Option<[u32; 6]>,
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

/// The values of the material of a masked object that say where it has holes, by their bits.
pub(super) fn holes_of(object: &DrawObject, rows: &[ModelUniformPbr]) -> Option<[u32; 6]> {
    let row = &rows[object.row as usize];
    // Where a masked object has holes depends on the values of its material that the shadow
    // pass reads: its alpha, whether its base map is read, its cutoff and where its maps lie.
    // What only colours it, as the map of the light that it sends out, makes no hole.
    (object.kind == SurfaceKind::Masked).then(|| {
        let [flags, _, cutoff, _] = row.texture_params;
        let base_map = (flags as u32 & TextureFlags::HAS_BASE_COLOR) as f32;
        let [across, down, mode, _] = row.texture_mapping;
        [row.base_color[3], base_map, cutoff, across, down, mode].map(f32::to_bits)
    })
}

fn look(object: &DrawObject, rows: &[ModelUniformPbr]) -> Look {
    let row = &rows[object.row as usize];
    let holes = holes_of(object, rows);
    let Bounds { center, radius, .. } = object.bounds;
    Look {
        entity: object.entity,
        mesh_and_material: object.batch_key(),
        place: center.extend(radius).to_array().map(f32::to_bits),
        transform: bytemuck::cast(row.model),
        moving: object.moving,
        is_caster: object.is_caster(),
        seen: object.seen,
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
    let come: Vec<_> = new().filter(|object| take(look(object, after.1))).collect();
    let casts_on = casting_on((&gone, before.1), (&come, after.1));
    let changed = gone.into_iter().chain(come).zip(casts_on);
    changed
        .map(|(object, casts_on)| {
            let caster = object.is_caster() && !casts_on;
            (
                object.bounds,
                object.moving,
                caster.then_some(object.entity),
            )
        })
        .collect()
}

/// For each object that is `gone` and then for each that has `come`, whether it casts the
/// shadow that it cast: an object that only stops or begins to be seen. No shadow map is
/// drawn again for it (REQ-RND-157), while a picture that shows it is.
fn casting_on(
    gone: (&[&DrawObject], &[ModelUniformPbr]),
    come: (&[&DrawObject], &[ModelUniformPbr]),
) -> Vec<bool> {
    // The look that a shadow map has of a caster, whether it is seen or not.
    let shadow = |object: &DrawObject, rows| {
        object.is_caster().then(|| Look {
            seen: true,
            ..look(object, rows)
        })
    };
    let mut former: HashMap<Look, usize> = HashMap::new();
    for look in gone.0.iter().filter_map(|object| shadow(object, gone.1)) {
        *former.entry(look).or_default() += 1;
    }
    // Those of `former` that an object that has come casts on.
    let mut stayed: HashMap<Look, usize> = HashMap::new();
    let come: Vec<bool> = (come.0.iter())
        .map(|object| {
            let look = shadow(object, come.1).filter(|look| take_one(&mut former, look));
            let stays = look.is_some();
            if let Some(look) = look {
                *stayed.entry(look).or_default() += 1;
            }
            stays
        })
        .collect();
    let gone = gone.0.iter().map(|object| {
        let look = shadow(object, gone.1);
        look.is_some_and(|look| take_one(&mut stayed, &look))
    });
    gone.chain(come).collect()
}

/// Takes one of the `looks` that are counted away, if there is one.
fn take_one(looks: &mut HashMap<Look, usize>, look: &Look) -> bool {
    match looks.get_mut(look) {
        Some(count) if *count > 0 => {
            *count -= 1;
            true
        }
        _ => false,
    }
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
