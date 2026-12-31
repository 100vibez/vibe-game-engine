//! Which level of detail of a thing each view draws (REQ-RND-155, ADR-0226).
//!
//! The objects of every level are in the table all the time. A list takes those of the level
//! that its view has chosen, so a change of level makes no new table, and equal levels of equal
//! things are still drawn together.

use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;

use glam::{Mat4, Vec3, Vec4};
use vibe_core::ecs::Entity;
use wgpu::Queue;

use super::{Bounds, DrawObject, ObjectTable, SurfaceKind};
use crate::csm::Cascade;
use crate::culling::Frustum;
use crate::pbr::ModelUniformPbr;
use crate::slots::MeshLevels;
use crate::work::CountedQueue;

/// How much larger than the size of a change a thing has to be for the finer level to come back.
const WAY_BACK: f32 = 1.15;

/// A shadow map takes the level that a picture would show at this part of the size.
const IN_SHADOWS: f32 = 0.5;

/// The levels of detail of a thing that an object is a part of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InLevels {
    /// The place of the thing in the list that [`ObjectTable::set_leveled`] got.
    pub thing: u32,
    pub levels: Range<usize>,
    /// Whether that is the finest level of its model that has a mesh.
    pub is_finest: bool,
}

/// A thing that has levels of detail.
#[derive(Debug, Clone)]
pub struct Leveled {
    /// The entity that it belongs to.
    pub entity: Entity,
    /// Its rows in the table.
    pub rows: Range<u32>,
    /// Its objects in the table.
    pub objects: Range<usize>,
    /// The ball around it at its finest, before its transform.
    pub local: Bounds,
    /// Its size as a part of the height of the picture at which each level gives way to the
    /// next, from large to small.
    pub sizes: Arc<[f32]>,
    /// Of each level whether it has objects. One without them shows nothing to the camera, but
    /// no other view may lose by it what the camera sees. After the last level there may be a
    /// size below which nothing is drawn.
    pub has_objects: Arc<[bool]>,
}

/// Who asks for a level.
#[derive(Debug, Clone, Copy)]
pub enum Viewer {
    /// The camera of the frame. While one level gives way to another it has both, and the
    /// shader cuts them (`level_change.wgsl`).
    Camera,
    /// What the camera sees, with each thing whole in its new level.
    Shown,
    /// The same, each thing `steps` levels coarser, but never past the last level that has
    /// objects. What the camera does not draw for its size is not there either. For a view with
    /// fewer pixels than the camera's, such as the mirror of level water.
    Coarser { steps: usize },
    /// A lamp or a reflection probe at a place. The angle that it sees makes things larger by `focal`: 1
    /// for a side of a cube.
    Place { eye: Vec3, focal: f32 },
    /// A shadow map of the sun: the distance from its middle to its edge, and the size of one
    /// of its texels.
    SunMap { reach: f32, texel: f32 },
}

impl Viewer {
    /// A shadow map of the sun. It depends on the map alone, so a map that is kept shows the
    /// levels that a new one would.
    #[must_use]
    pub fn of_sun_map(cascade: &Cascade) -> Self {
        Self::SunMap {
            reach: cascade.reach,
            texel: cascade.texel,
        }
    }

    /// A lamp that draws its map with the matrix `view_proj`.
    #[must_use]
    pub fn of_lamp(view_proj: &Mat4) -> Self {
        // The eye is the point that no place on the map belongs to.
        let eye = view_proj.inverse() * Vec4::Z;
        Self::Place {
            eye: eye.truncate() / eye.w,
            focal: view_proj.row(1).truncate().length(),
        }
    }
}

/// The level that the camera sees of a thing.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Chosen {
    level: usize,
    /// The level before, while one gives way to the other, and the part of the time that has
    /// gone.
    leaving: Option<(usize, f32)>,
    /// Whether the camera has seen the thing in a frame before.
    is_known: bool,
}

/// All things with levels, and what the camera sees of each.
#[derive(Default)]
pub(super) struct Levels {
    things: Vec<Leveled>,
    /// Parallel to `things`.
    chosen: Vec<Chosen>,
    settings: MeshLevels,
}

impl Levels {
    /// Whether a part of a thing is drawn by a view that chose `level` for it. Without a choice
    /// that is the finest level that has a mesh, which need not be the first.
    fn has(&self, part: &InLevels, level: Option<usize>) -> bool {
        match self.settings {
            MeshLevels::Finest => part.is_finest,
            MeshLevels::BySize(_) => part.levels.contains(&level.unwrap_or(0)),
        }
    }

    /// Whether the camera sees a part of a thing: the new level, while one gives way to another.
    fn shows(&self, part: &InLevels) -> bool {
        let chosen = self.chosen.get(part.thing as usize);
        self.has(part, chosen.map(|chosen| chosen.level))
    }

    /// How far a part of a thing has come or gone, if one level gives way to another and only
    /// one of them has it: the part of the pixels that the new level has, and whether the part
    /// leaves.
    fn change_of(&self, part: &InLevels) -> Option<(f32, bool)> {
        let chosen = self.chosen.get(part.thing as usize)?;
        let (before, gone) = chosen.leaving?;
        let comes = part.levels.contains(&chosen.level);
        (comes != part.levels.contains(&before)).then_some((gone, !comes))
    }

    /// Whether a viewer that chose `levels` has a part of a thing.
    fn lists(&self, part: &InLevels, viewer: Viewer, levels: &[usize]) -> bool {
        if matches!(viewer, Viewer::Camera) {
            return self.shows(part) || self.change_of(part).is_some();
        }
        self.has(part, levels.get(part.thing as usize).copied())
    }
}

/// The level of a thing of the size `size`.
fn level_at(size: f32, sizes: &[f32], larger: f32) -> usize {
    sizes.iter().take_while(|at| size < **at * larger).count()
}

/// The coarsest level that is at most `steps` coarser than the one that the camera sees and has
/// objects, for a thing with these [`Leveled::has_objects`].
fn coarser(seen: usize, steps: usize, has_objects: &[bool]) -> usize {
    // What the camera does not see stays away, also where the next level has objects again: after
    // the last level, and at one without objects.
    if !has_objects.get(seen).is_some_and(|has| *has) {
        return seen;
    }
    last_with_objects(seen.saturating_add(steps), has_objects)
}

/// The last level up to `level` that has objects. Without one the thing has none there.
fn last_with_objects(level: usize, has_objects: &[bool]) -> usize {
    let mut up_to = has_objects.iter().take(level.saturating_add(1));
    up_to.rposition(|has| *has).unwrap_or(level)
}

/// The size of a ball on a picture, as a part of its height.
fn size_from(eye: Vec3, focal: f32, ball: &Bounds) -> f32 {
    let distance = ball.center.distance(eye);
    if distance <= ball.radius {
        return f32::INFINITY;
    }
    ball.radius * focal / distance
}

/// The level of a thing on a shadow map of the sun that reaches as far, with texels of a size.
fn level_on_sun_map(
    radius: f32,
    (reach, texel): (f32, f32),
    thing: &Leveled,
    larger: f32,
) -> usize {
    // The map shows no such thing.
    if radius * 2.0 < texel {
        return usize::MAX;
    }
    // The map does not know how large the picture shows the thing, so what the camera may see
    // keeps its shadow: at a level without objects that of a finer one, and before the first level
    // with objects that of the first.
    let level = level_at(radius / reach * IN_SHADOWS, &thing.sizes, larger);
    let first = thing.has_objects.iter().position(|has| *has);
    last_with_objects(level, &thing.has_objects).max(first.unwrap_or(level))
}

impl Chosen {
    /// The next choice for a thing whose level by its size is `level`, or `back` if it has to
    /// be larger by [`WAY_BACK`]. `step` is the part of a change-over that a frame takes.
    fn next(self, level: usize, back: usize, is_seen: bool, step: Option<f32>) -> Self {
        let known = |level| Self {
            level,
            leaving: None,
            is_known: true,
        };
        if !self.is_known {
            return known(level);
        }
        let level = if level < self.level {
            back.min(self.level)
        } else {
            level
        };
        let Some(step) = step.filter(|_| is_seen) else {
            return known(level);
        };
        // A jump over more than one level ends what was going on.
        let leaving = self.leaving.filter(|_| level.abs_diff(self.level) <= 1);
        if let Some((before, gone)) = leaving {
            let gone = gone + step;
            if gone < 1.0 {
                return Self {
                    leaving: Some((before, gone)),
                    ..self
                };
            }
        }
        // A change that ends makes room for the next in the same frame, so a frame in which
        // nothing changes shows the right level.
        // Over more than one level the eye jumped, and not the thing.
        let is_next = level.abs_diff(self.level) == 1;
        Self {
            leaving: is_next.then_some((self.level, 0.0)),
            ..known(level)
        }
    }
}

impl ObjectTable {
    /// Says which things of a table that [`Self::replace`] has made have levels of detail. What
    /// the camera saw of an entity before goes on, unless it has another model now.
    pub fn set_leveled(&mut self, things: Vec<Leveled>) {
        let old = std::mem::take(&mut self.levels);
        let entities = old.things.iter().map(|thing| thing.entity);
        let seen = old.things.iter().map(|thing| &thing.sizes).zip(old.chosen);
        let before: HashMap<Entity, _> = entities.zip(seen).collect();
        let chosen = |thing: &Leveled| {
            let before = before.get(&thing.entity);
            // Each load of a model has sizes of its own.
            let same = before.filter(|(sizes, _)| Arc::ptr_eq(sizes, &thing.sizes));
            same.map(|(_, chosen)| *chosen).unwrap_or_default()
        };
        self.levels = Levels {
            chosen: things.iter().map(chosen).collect(),
            things,
            settings: old.settings,
        };
    }

    /// Chooses the level of each thing for the camera of a frame, which `seconds` have passed
    /// before. Other views follow from it or choose for themselves ([`Viewer`]). `at_once` is an
    /// entity whose levels have no change-over.
    pub fn choose_levels(
        &mut self,
        queue: &Queue,
        (view, projection, eye): (&Mat4, &Mat4, Vec3),
        (settings, at_once): (MeshLevels, Option<Entity>),
        seconds: f32,
    ) {
        if settings != std::mem::replace(&mut self.levels.settings, settings) {
            self.note_new_settings();
        }
        let MeshLevels::BySize(by_size) = settings else {
            self.finish_changes(queue);
            return;
        };
        let frustum = Frustum::from_view_proj(&(*projection * *view));
        let is_flat = projection.w_axis.w != 0.0;
        let focal = projection.y_axis.y.abs();
        let step = (by_size.change_seconds > 0.0).then(|| seconds / by_size.change_seconds);
        let mut changing = Vec::new();
        for index in 0..self.levels.things.len() {
            let ball = self.ball_of(index);
            let size = if is_flat {
                ball.radius * focal
            } else {
                size_from(eye, focal, &ball)
            };
            let Leveled { entity, sizes, .. } = &self.levels.things[index];
            let step = step.filter(|_| at_once != Some(*entity));
            let level = level_at(size, sizes, by_size.nearer);
            let back = level_at(size, sizes, by_size.nearer * WAY_BACK);
            let is_seen = frustum.intersects_sphere(ball.center, ball.radius);
            let old = self.levels.chosen[index];
            let new = old.next(level, back, is_seen, step);
            self.levels.chosen[index] = new;
            // A new table has rows that say nothing of a change.
            if old.leaving.is_some() || new.leaving.is_some() {
                changing.push(index);
            }
        }
        self.write_changes(queue, &changing);
    }

    /// Whether one level gives way to another somewhere, which takes more frames.
    #[must_use]
    pub fn changes_levels(&self) -> bool {
        let mut chosen = self.levels.chosen.iter();
        chosen.any(|chosen| chosen.leaving.is_some())
    }

    /// The ball around a thing, in the world.
    fn ball_of(&self, thing: usize) -> Bounds {
        let thing = &self.levels.things[thing];
        let row = &self.rows[thing.rows.start as usize];
        thing
            .local
            .transformed(&Mat4::from_cols_array_2d(&row.model))
    }

    /// With other settings every map that is kept shows other levels. A coarse level may lie
    /// outside of the finest.
    fn note_new_settings(&mut self) {
        for object in self.objects.iter().filter(|o| o.in_levels.is_some()) {
            self.still_changes.push(object.bounds);
            self.still_casters.changes.push(object.bounds);
            self.changes.push(object.bounds);
            self.changed_entities.push(Some(object.entity));
        }
    }

    /// Ends the change-overs, and shows the finest level of everything.
    fn finish_changes(&mut self, queue: &Queue) {
        let chosen = self.levels.chosen.iter_mut().enumerate();
        let changed = chosen.filter_map(|(index, chosen)| {
            let old = std::mem::take(chosen);
            old.leaving.map(|_| index)
        });
        let changed: Vec<usize> = changed.collect();
        self.write_changes(queue, &changed);
    }

    /// Writes how far the change of level of these things has come into their rows. The things
    /// are in the order of the table.
    fn write_changes(&mut self, queue: &Queue, things: &[usize]) {
        for &thing in things {
            for index in self.levels.things[thing].objects.clone() {
                let change = self.change_of(&self.objects[index]);
                let row = self.objects[index].row as usize;
                self.rows[row].set_change(change);
            }
        }
        let rows = |thing: &usize| &self.levels.things[*thing].rows;
        for run in things.chunk_by(|a, b| rows(b).start - rows(a).end <= 4) {
            let first = rows(&run[0]).start as usize;
            let last = rows(&run[run.len() - 1]).end as usize;
            let offset = first * std::mem::size_of::<ModelUniformPbr>();
            let bytes = bytemuck::cast_slice(&self.rows[first..last]);
            queue.upload_buffer(&self.rows_buffer, offset as u64, bytes);
        }
    }

    /// How far an object has come or gone, if one level gives way to another and only one of
    /// them has it: the part of the pixels that the new level has, and whether the object
    /// leaves.
    fn change_of(&self, object: &DrawObject) -> Option<(f32, bool)> {
        self.levels.change_of(object.in_levels.as_ref()?)
    }

    /// Whether the camera sees the object cut into a pattern of pixels, because one level of
    /// detail gives way to another.
    pub(super) fn is_changing(&self, object: &DrawObject) -> bool {
        self.change_of(object).is_some()
    }

    /// How the camera draws the object: a solid one that comes or goes has holes.
    pub(crate) fn kind_now(&self, object: &DrawObject) -> SurfaceKind {
        match object.kind {
            SurfaceKind::Opaque if self.is_changing(object) => SurfaceKind::Masked,
            kind => kind,
        }
    }

    /// Whether the object is a part of the level of detail that the camera sees, or is in no
    /// level. While one level gives way to another, that is the new one.
    #[must_use]
    pub fn is_shown(&self, object: &DrawObject) -> bool {
        let part = object.in_levels.as_ref();
        part.is_none_or(|part| self.levels.shows(part))
    }

    /// Whether the camera draws the object. While one level of detail gives way to another it
    /// draws both, and the shader cuts them.
    pub(crate) fn is_drawn(&self, object: &DrawObject) -> bool {
        self.is_shown(object) || self.is_changing(object)
    }

    /// Whether objects of this mesh may be cut in this frame. All objects of a batch are in the
    /// same levels, so one of them answers for all.
    pub(crate) fn may_be_cut(&self, object: &DrawObject) -> bool {
        object.in_levels.is_some() && self.changes_levels()
    }

    /// Whether a viewer that chose `levels` has the object.
    pub(super) fn is_listed(&self, object: &DrawObject, viewer: Viewer, levels: &[usize]) -> bool {
        let part = object.in_levels.as_ref();
        part.is_none_or(|part| self.levels.lists(part, viewer, levels))
    }

    /// The level of each thing for a viewer. Empty when no level is chosen.
    pub(super) fn levels_for(&self, viewer: Viewer) -> Vec<usize> {
        let MeshLevels::BySize(by_size) = self.levels.settings else {
            return Vec::new();
        };
        let level_for = |(index, thing): (usize, &Leveled)| {
            let level = |size| level_at(size, &thing.sizes, by_size.nearer);
            match viewer {
                Viewer::Camera | Viewer::Shown => self.levels.chosen[index].level,
                Viewer::Coarser { steps } => {
                    coarser(self.levels.chosen[index].level, steps, &thing.has_objects)
                }
                Viewer::Place { eye, focal } => level(size_from(eye, focal, &self.ball_of(index))),
                Viewer::SunMap { reach, texel } => {
                    let radius = self.ball_of(index).radius;
                    level_on_sun_map(radius, (reach, texel), thing, by_size.nearer)
                }
            }
        };
        self.levels
            .things
            .iter()
            .enumerate()
            .map(level_for)
            .collect()
    }
}

#[cfg(test)]
mod tests;
