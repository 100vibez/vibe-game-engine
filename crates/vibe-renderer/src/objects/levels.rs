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
}

/// A thing that has levels of detail.
#[derive(Debug, Clone)]
pub struct Leveled {
    /// The entity that it belongs to.
    pub entity: Entity,
    /// Its rows in the table.
    pub rows: Range<u32>,
    /// The ball around it at its finest, before its transform.
    pub local: Bounds,
    /// Its size as a part of the height of the picture at which each level gives way to the
    /// next, from large to small.
    pub sizes: Arc<[f32]>,
    /// How many levels have objects. After the last there may be a size below which nothing is
    /// drawn.
    pub count: usize,
}

/// Who asks for a level.
#[derive(Debug, Clone, Copy)]
pub enum Viewer {
    /// The camera of the frame.
    Camera,
    /// A lamp at a place. The angle that it sees makes things larger by `focal`: 1
    /// for a side of a cube.
    Place { eye: Vec3, focal: f32 },
    /// A probe at a place. It draws with the shader of the camera's surfaces, so of a thing that
    /// changes its level it has both, as the camera has.
    Probe { eye: Vec3 },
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

/// The level of a thing of the size `size`.
fn level_at(size: f32, sizes: &[f32], larger: f32) -> usize {
    sizes.iter().take_while(|at| size < **at * larger).count()
}

/// The size of a ball on a picture, as a part of its height.
fn size_from(eye: Vec3, focal: f32, ball: &Bounds) -> f32 {
    let distance = ball.center.distance(eye);
    if distance <= ball.radius {
        return f32::INFINITY;
    }
    ball.radius * focal / distance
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
        if let Some((before, gone)) = self.leaving {
            let gone = gone + step;
            return Self {
                leaving: (gone < 1.0).then_some((before, gone)),
                ..self
            };
        }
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
    /// the camera saw of an entity before goes on.
    pub fn set_leveled(&mut self, things: Vec<Leveled>) {
        let old = std::mem::take(&mut self.levels);
        let entities = old.things.iter().map(|thing| thing.entity);
        let before: HashMap<Entity, Chosen> = entities.zip(old.chosen).collect();
        let chosen = |thing: &Leveled| {
            let chosen = before.get(&thing.entity).copied().unwrap_or_default();
            let is_there = |level: usize| level <= thing.sizes.len();
            let leaving = chosen.leaving.filter(|(level, _)| is_there(*level));
            if is_there(chosen.level) {
                Chosen { leaving, ..chosen }
            } else {
                Chosen::default()
            }
        };
        self.levels = Levels {
            chosen: things.iter().map(chosen).collect(),
            things,
            settings: old.settings,
        };
    }

    /// Chooses the level of each thing for the camera of a frame, which `seconds` have passed
    /// before. Other views follow from it or choose for themselves ([`Viewer`]).
    pub fn choose_levels(
        &mut self,
        queue: &Queue,
        (view, projection, eye): (&Mat4, &Mat4, Vec3),
        settings: MeshLevels,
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
        for index in 0..self.levels.things.len() {
            let ball = self.ball_of(index);
            let size = if is_flat {
                ball.radius * focal
            } else {
                size_from(eye, focal, &ball)
            };
            let sizes = &self.levels.things[index].sizes;
            let level = level_at(size, sizes, by_size.nearer);
            let back = level_at(size, sizes, by_size.nearer * WAY_BACK);
            let is_seen = frustum.intersects_sphere(ball.center, ball.radius);
            let old = self.levels.chosen[index];
            let new = old.next(level, back, is_seen, step);
            self.levels.chosen[index] = new;
            // A new table has rows that say nothing of a change.
            if old.leaving.is_some() || new.leaving.is_some() {
                self.write_change(queue, index);
            }
        }
    }

    /// The ball around a thing, in the world.
    fn ball_of(&self, thing: usize) -> Bounds {
        let thing = &self.levels.things[thing];
        let row = &self.rows[thing.rows.start as usize];
        thing
            .local
            .transformed(&Mat4::from_cols_array_2d(&row.model))
    }

    /// With other settings every map that is kept shows other levels.
    fn note_new_settings(&mut self) {
        for index in 0..self.levels.things.len() {
            let ball = self.ball_of(index);
            self.still_changes.push(ball);
            self.changes.push(ball);
            let entity = self.levels.things[index].entity;
            self.changed_entities.push(Some(entity));
        }
    }

    /// Ends the change-overs, and shows the finest level of everything.
    fn finish_changes(&mut self, queue: &Queue) {
        for index in 0..self.levels.chosen.len() {
            let old = std::mem::take(&mut self.levels.chosen[index]);
            if old.leaving.is_some() {
                self.write_change(queue, index);
            }
        }
    }

    /// Writes how far a change of level has come into the rows of a thing.
    fn write_change(&mut self, queue: &Queue, thing: usize) {
        let rows = self.levels.things[thing].rows.clone();
        let (first, last) = (rows.start as usize, rows.end as usize);
        for row in first..last {
            self.rows[row].set_change(None);
        }
        let objects = self.objects.iter();
        let parts = objects.filter(|o| {
            o.in_levels
                .as_ref()
                .is_some_and(|l| l.thing == thing as u32)
        });
        for object in parts {
            let change = self.change_of(object);
            self.rows[object.row as usize].set_change(change);
        }
        let offset = first * std::mem::size_of::<ModelUniformPbr>();
        let bytes = bytemuck::cast_slice(&self.rows[first..last]);
        queue.upload_buffer(&self.rows_buffer, offset as u64, bytes);
    }

    /// How far an object has come or gone, if one level gives way to another and only one of
    /// them has it: the part of the pixels that the new level has, and whether the object
    /// leaves.
    fn change_of(&self, object: &DrawObject) -> Option<(f32, bool)> {
        let part = object.in_levels.as_ref()?;
        let chosen = self.levels.chosen.get(part.thing as usize)?;
        let (before, gone) = chosen.leaving?;
        let comes = part.levels.contains(&chosen.level);
        (comes != part.levels.contains(&before)).then_some((gone, !comes))
    }

    /// Whether the camera sees the object cut into a pattern of pixels, because one level of
    /// detail gives way to another.
    pub(super) fn is_changing(&self, object: &DrawObject) -> bool {
        self.change_of(object).is_some()
    }

    /// How the camera draws the object: a solid one that comes or goes has holes.
    pub(super) fn kind_now(&self, object: &DrawObject) -> SurfaceKind {
        match object.kind {
            SurfaceKind::Opaque if self.is_changing(object) => SurfaceKind::Masked,
            kind => kind,
        }
    }

    /// Whether the object is a part of the level of detail that the camera sees, or is in no
    /// level. While one level gives way to another, that is the new one.
    #[must_use]
    pub fn is_shown(&self, object: &DrawObject) -> bool {
        object.in_levels.as_ref().is_none_or(|part| {
            let chosen = self.levels.chosen.get(part.thing as usize);
            part.levels
                .contains(&chosen.map_or(0, |chosen| chosen.level))
        })
    }

    /// Whether a viewer that chose `levels` has the object.
    pub(super) fn is_listed(&self, object: &DrawObject, viewer: Viewer, levels: &[usize]) -> bool {
        let Some(part) = object.in_levels.as_ref() else {
            return true;
        };
        let thing = part.thing as usize;
        let changes = |chosen: &Chosen| chosen.leaving.is_some();
        match viewer {
            Viewer::Camera => self.is_shown(object) || self.is_changing(object),
            Viewer::Probe { .. } if self.levels.chosen.get(thing).is_some_and(changes) => {
                self.is_shown(object) || self.is_changing(object)
            }
            _ => part
                .levels
                .contains(&levels.get(thing).copied().unwrap_or(0)),
        }
    }

    /// The level of each thing for a viewer.
    pub(super) fn levels_for(&self, viewer: Viewer) -> Vec<usize> {
        let MeshLevels::BySize(by_size) = self.levels.settings else {
            return vec![0; self.levels.things.len()];
        };
        let level_for = |(index, thing): (usize, &Leveled)| {
            let level = |size| level_at(size, &thing.sizes, by_size.nearer);
            match viewer {
                Viewer::Camera => self.levels.chosen[index].level,
                Viewer::Probe { eye } => level(size_from(eye, 1.0, &self.ball_of(index))),
                Viewer::Place { eye, focal } => level(size_from(eye, focal, &self.ball_of(index))),
                // The map shows no such thing.
                Viewer::SunMap { texel, .. } if self.ball_of(index).radius < texel => usize::MAX,
                // The map does not know how large the picture shows the thing, so what the
                // camera may see keeps its shadow.
                Viewer::SunMap { reach, .. } => {
                    level(self.ball_of(index).radius / reach * IN_SHADOWS).min(thing.count - 1)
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
