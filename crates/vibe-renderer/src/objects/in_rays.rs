//! The objects that the rays of the probes meet, and where they meet them.
//!
//! These rays go through a simplified copy of the scene that is built on another thread, and
//! all probes measure anew when it changes. So an object keeps its place there while it is
//! close to it: a crate that sinks by a millimetre when the physics begins changes no light
//! that a player can see (ADR-0138, amendment of 2026-12-22). Rays that need exact places
//! must not use this list.

use std::collections::{HashMap, HashSet};
use std::hash::Hash;
use std::sync::Arc;

use glam::{Mat4, Vec3};
use vibe_core::ecs::Entity;

use super::{DrawObject, ObjectTable};
use crate::gi::{ProxyMesh, TraceObject};
use crate::pbr::ModelUniformPbr;

/// How far the farthest corner of an object may be from its place in the scene of the rays,
/// in metres. Probes are at least 25 cm apart and their rays meet a simplified mesh, so they
/// do not resolve this. It has to be more than 1 cm: a crate is often placed a centimetre
/// above the floor, and tilts a little when it lands.
const NEAR: f32 = 0.02;

/// An object as the rays meet it.
struct InRays {
    object: TraceObject,
    owner: Entity,
    /// Which part of its entity it is, and what it passes to its far side.
    part: u32,
    through: Vec3,
    /// Its place in the scene of the rays; `None` while it moves and is not part of it.
    place: Option<Mat4>,
}

/// What a row of the table says about its object.
#[derive(Clone, Copy)]
pub(super) struct RowState {
    pub owner: Entity,
    /// Which row of its entity it is. The rows of an entity come one after another.
    pub part: u32,
    pub transform: Mat4,
    pub moving: bool,
    /// The share of the light that the surface passes to its far side.
    pub through: Vec3,
}

/// Whose object each row has, where it is, whether it moves and what light it passes. A row
/// without an object has none.
pub(super) fn row_states(
    objects: &[DrawObject],
    rows: &[ModelUniformPbr],
) -> Vec<Option<RowState>> {
    let mut states = vec![None; rows.len()];
    let mut first = (None, 0);
    for object in objects {
        if first.0 != Some(object.entity) {
            first = (Some(object.entity), object.row);
        }
        let row = object.row as usize;
        states[row] = Some(RowState {
            owner: object.entity,
            part: object.row - first.1,
            transform: Mat4::from_cols_array_2d(&rows[row].model),
            moving: object.moving,
            through: rows[row].light_through(),
        });
    }
    states
}

/// Mesh and place of an object in the scene of the rays, compared by their bits.
type Shape = (*const ProxyMesh, [u32; 16]);

impl ObjectTable {
    /// Simplified copies of the objects that the rays of the probes meet, and their places
    /// there. An object that moved by less than 2 cm is where it was.
    pub fn trace_objects(&self) -> impl Iterator<Item = (&TraceObject, Mat4)> + '_ {
        self.traced.placed()
    }

    /// The entities of [`ObjectTable::trace_objects`], in the same order.
    pub(crate) fn trace_owners(&self) -> impl Iterator<Item = Entity> + '_ {
        self.traced.owners()
    }

    /// Leaves out the glow of these entities from the light of the probes: the light of each is
    /// counted as a lamp already (REQ-RND-102). It holds until other ones are named.
    pub fn leave_out_glow(&mut self, bodies: HashSet<Entity>) {
        self.traced.dark = bodies;
    }

    /// The entities whose glow is left out. They are in [`ObjectTable::trace_objects`] with their
    /// glow: the scene of the rays stays the same when a lamp is switched.
    pub(crate) fn left_out_glow(&self) -> &HashSet<Entity> {
        &self.traced.dark
    }

    /// Whether [`ObjectTable::trace_objects`] has other objects, places or light than in the
    /// frame before.
    #[must_use]
    pub(crate) fn trace_changed(&self) -> bool {
        self.traced.changed()
    }

    /// Whether an object of [`ObjectTable::trace_objects`] holds back another part of the light
    /// than in the frame before, or sends back another colour. The rays of the probes meet all of
    /// an object, so a change of this alone is none for them.
    #[must_use]
    pub(crate) fn covers_changed(&self) -> bool {
        self.traced.covers_changed()
    }
}

/// The simplified copies of all objects.
#[derive(Default)]
pub(super) struct RayObjects {
    all: Vec<InRays>,
    /// The number of the object of each row.
    by_row: Vec<Option<usize>>,
    changed: bool,
    covers_changed: bool,
    /// The entities whose glow is left out.
    dark: HashSet<Entity>,
}

impl RayObjects {
    /// Whether the scene of the rays is another one since this frame.
    pub fn changed(&self) -> bool {
        self.changed
    }

    /// Whether what they hold back of the light is another part since this frame.
    pub fn covers_changed(&self) -> bool {
        self.covers_changed
    }

    pub fn begin_frame(&mut self) {
        self.changed = false;
        self.covers_changed = false;
    }

    /// The copies that are part of the scene of the rays, and their places in it.
    pub fn placed(&self) -> impl Iterator<Item = (&TraceObject, Mat4)> + '_ {
        let all = self.all.iter();
        all.filter_map(|known| known.place.map(|place| (&known.object, place)))
    }

    /// The entities of [`Self::placed`], in the same order.
    pub fn owners(&self) -> impl Iterator<Item = Entity> + '_ {
        let placed = self.all.iter().filter(|known| known.place.is_some());
        placed.map(|known| known.owner)
    }

    /// Takes the contents of a new table. An object that was there before keeps its place
    /// in the scene of the rays while it is near it. The parts of an entity come one after
    /// another.
    ///
    /// Returns whether a part of an entity reflects, sends out or passes other light than
    /// before. Only the same part of the same entity is compared, as the order of the entities
    /// changes with their components. What appears or disappears is found by its place.
    pub fn replace(
        &mut self,
        traced: Vec<TraceObject>,
        state: impl Fn(u32) -> Option<RowState>,
    ) -> bool {
        let before = std::mem::take(&mut self.all);
        let mut first = HashMap::with_capacity(before.len());
        for (index, known) in before.iter().enumerate() {
            first.entry(known.owner).or_insert(index);
        }
        let known = |object: TraceObject| {
            let state = state(object.row)?;
            let parts = first.get(&state.owner).map_or(&[][..], |i| &before[*i..]);
            Some(InRays::new(object, state, parts))
        };
        self.all = traced.into_iter().filter_map(known).collect();
        self.by_row.clear();
        for (index, known) in self.all.iter().enumerate() {
            let row = known.object.row as usize;
            self.by_row.resize(self.by_row.len().max(row + 1), None);
            self.by_row[row] = Some(index);
        }
        self.changed = differ(&before, &self.all, InRays::look);
        self.covers_changed = differ(&before, &self.all, InRays::held_back);
        light_differs(&before, &first, &self.all)
    }

    /// The object of a row, if the rays can meet it.
    fn of_row(&mut self, row: u32) -> Option<&mut InRays> {
        let index = *self.by_row.get(row as usize)?;
        index.map(|index| &mut self.all[index])
    }

    /// Notes that the object of a row is at another place. Far from its place in the scene
    /// of the rays, it leaves that scene until it has settled.
    pub fn moved(&mut self, row: u32, transform: &Mat4) {
        let Some(known) = self.of_row(row) else {
            return;
        };
        let near = |place: &Mat4| known.is_near(place, transform);
        if known.place.as_ref().is_none_or(near) {
            return;
        }
        known.place = None;
        self.changed = true;
    }

    /// Notes that the object of a row has not moved for a while.
    pub fn settled(&mut self, row: u32, transform: Mat4) {
        let Some(known) = self.of_row(row) else {
            return;
        };
        if known.place.is_none() {
            known.place = Some(transform);
            self.changed = true;
        }
    }
}

/// Whether a part of an entity has other light than the same part had. `first` is where the parts
/// of each entity begin in `before`; they are in the order of their numbers on both sides.
fn light_differs(before: &[InRays], first: &HashMap<Entity, usize>, after: &[InRays]) -> bool {
    let mut at = (None, 0);
    after.iter().any(|new| {
        if at.0 != Some(new.owner) {
            at = (
                Some(new.owner),
                first.get(&new.owner).copied().unwrap_or(before.len()),
            );
        }
        let is_own = |known: &&InRays| known.owner == new.owner;
        while before
            .get(at.1)
            .filter(is_own)
            .is_some_and(|known| known.part < new.part)
        {
            at.1 += 1;
        }
        let same = before.get(at.1).filter(is_own);
        same.is_some_and(|old| old.part == new.part && old.light() != new.light())
    })
}

/// Whether the scene of the rays differs in what `look` says of an object. An object that only has
/// another number, or that was replaced by an equal one, is not a difference.
fn differ<L: Eq + Hash>(
    before: &[InRays],
    after: &[InRays],
    look: impl Fn(&InRays) -> Option<L>,
) -> bool {
    let placed = |all: &[InRays]| all.iter().filter(|known| known.place.is_some()).count();
    if placed(before) != placed(after) {
        return true;
    }
    // Most objects keep their number, and are not looked for.
    let looks = |all| <[InRays]>::iter(all).filter_map(&look);
    let mut counts: HashMap<L, i32> = HashMap::new();
    for (before, after) in looks(before).zip(looks(after)) {
        if before != after {
            *counts.entry(before).or_default() += 1;
            *counts.entry(after).or_default() -= 1;
        }
    }
    counts.values().any(|count| *count != 0)
}

impl InRays {
    /// An object of a new table. `before` begins with what was known of the parts of its
    /// entity.
    fn new(object: TraceObject, state: RowState, before: &[InRays]) -> Self {
        let RowState {
            owner,
            part,
            transform,
            moving,
            through,
        } = state;
        let mut new = Self {
            object,
            owner,
            part,
            through,
            place: None,
        };
        // The parts of an entity move together, so a new mesh follows the others.
        let parts = || before.iter().take_while(|known| known.owner == owner);
        let same = parts().find(|known| Arc::ptr_eq(&known.object.mesh, &new.object.mesh));
        let known = same.or_else(|| parts().find(|known| known.place.is_some()));
        new.place = match known.or_else(|| parts().next()).map(|known| known.place) {
            Some(Some(place)) if new.is_near(&place, &transform) => Some(place),
            Some(_) if moving => None,
            // An object that arrives is met where it is, also while it settles.
            _ => Some(transform),
        };
        new
    }

    /// The light that it reflects, sends out and passes to its far side.
    fn light(&self) -> [Vec3; 3] {
        [self.object.albedo, self.object.emissive, self.through]
    }

    /// The mesh that the rays meet and where, if they do.
    fn shape(&self) -> Option<Shape> {
        let place = self.place?.to_cols_array().map(f32::to_bits);
        Some((Arc::as_ptr(&self.object.mesh), place))
    }

    /// How the rays of the probes meet it: its shape and its light.
    fn look(&self) -> Option<(Shape, [u32; 6])> {
        let [r, g, b] = self.object.albedo.to_array().map(f32::to_bits);
        let [x, y, z] = self.object.emissive.to_array().map(f32::to_bits);
        Some((self.shape()?, [r, g, b, x, y, z]))
    }

    /// Its shape, the part of the light that it holds back, and the colour of what it sends back.
    /// They are looked at together: of two cards at one place the colour of the drawn one counts.
    fn held_back(&self) -> Option<(Shape, u32, u32)> {
        let object = &self.object;
        Some((self.shape()?, object.cover.to_bits(), object.colour()))
    }

    /// Whether no corner of the box around the mesh is farther than [`NEAR`] from where it is
    /// with `place`. The corners say it for all points between them, for a turn and another
    /// scale as well.
    fn is_near(&self, place: &Mat4, transform: &Mat4) -> bool {
        let away = |corner| {
            let there = place.transform_point3(corner);
            there.distance_squared(transform.transform_point3(corner))
        };
        let mut corners = self.object.mesh.bounds().corners().into_iter();
        corners.all(|corner| away(corner) <= NEAR * NEAR)
    }
}

#[cfg(test)]
mod tests;
