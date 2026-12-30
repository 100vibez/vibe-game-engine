//! What glows in the band around the edge of the picture, and what hides or covers it.

use std::ops::Range;

use glam::Vec3;

use super::band::Band;
use super::hidden::{rows_behind, Small};
use super::wider::{Enlarged, Sight, Wider};
use super::LEAST_WIDTH;
use crate::objects::{DrawObject, ObjectTable, SurfaceKind};
use crate::sprite::SpriteFrame;

/// What glows in the band.
#[derive(Default)]
pub(super) struct Glowing {
    /// By row.
    pub enlarged: Vec<Enlarged>,
    /// The solid ones that are drawn wider than they are.
    small: Vec<Small>,
    /// The rows of the solid ones that are drawn as wide as they are.
    large: Vec<usize>,
    /// By row, whether a small one may hide it. Empty when that is so for none.
    behind: Vec<bool>,
    /// The rows that are in it.
    pub rows: Range<usize>,
    /// The distance of the farthest that glows.
    farthest: f32,
    /// [`Band::sides`] of all that glow. 0 when nothing does.
    pub sides: u32,
    /// Whether a transparent body is in the band, glowing or not.
    pub is_seen_through: bool,
}

impl Glowing {
    pub fn of(table: &ObjectTable, band: &Band) -> Self {
        let mut all = Self::default();
        for object in table
            .objects()
            .iter()
            .filter(|o| table.is_seen(o) && table.is_drawn(o))
        {
            let is_solid = object.kind != SurfaceKind::Transparent;
            if table.glows(object) {
                all.add(object, table.half_sides(object), band);
            } else if !is_solid && band.has(object.bounds.center, object.bounds.radius) {
                // It covers what is behind it.
                let as_it_is = Wider::none(object.bounds.radius);
                all.write(object, &as_it_is);
            }
        }
        for object in table.glowing_places() {
            all.add(&object, table.half_sides(&object), band);
        }
        let mut behind = Vec::new();
        let hidden = all.large.iter().copied();
        let hidden = hidden.filter(|&row| all.hides_large(row, band));
        for row in rows_behind(&all.small).chain(hidden) {
            behind.resize(all.enlarged.len(), false);
            behind[row] = true;
        }
        all.behind = behind;
        all
    }

    /// Adds a body that glows, if it reaches into the band.
    fn add(&mut self, object: &DrawObject, half_sides: [Vec3; 3], band: &Band) {
        let (middle, ball) = (object.bounds.center, object.bounds.radius);
        let sight = |beside: Vec3| Sight {
            ahead: band.ahead(middle + beside),
            pixel: band.pixel(middle + beside),
        };
        let least = LEAST_WIDTH / 2.0 * band.pixel(middle);
        let wider = Wider::of(half_sides, ball, least, sight);
        if !self.add_ball(middle, wider.radius, band) {
            return;
        }
        self.write(object, &wider);
        let row = object.row as usize;
        if object.kind == SurfaceKind::Transparent {
            return;
        }
        if wider.is_any() {
            self.small
                .push(band.small(row, middle, ball, wider.is_long(ball)));
        } else {
            self.large.push(row);
        }
    }

    /// Notes something that glows in a ball, as it is drawn. Returns whether it reaches into the
    /// band.
    pub fn add_ball(&mut self, middle: Vec3, radius: f32, band: &Band) -> bool {
        let is_in = band.has(middle, radius);
        if is_in {
            self.farthest = self.farthest.max(middle.distance(band.eye) + radius);
            self.sides |= band.sides(middle, radius);
        }
        is_in
    }

    /// Notes the sprites that can be brighter than white at the highest `exposure` of the frame.
    pub fn add_sprites(&mut self, sprites: &SpriteFrame, exposure: f32, band: &Band) {
        for ball in sprites.bright_balls(exposure) {
            let least = LEAST_WIDTH / 2.0 * band.pixel(ball.middle);
            self.add_ball(ball.middle, ball.radius.max(least), band);
        }
    }

    fn write(&mut self, object: &DrawObject, wider: &Wider) {
        let row = object.row as usize;
        if self.enlarged.len() <= row {
            self.enlarged.resize(row + 1, Enlarged::default());
        }
        self.enlarged[row] = Enlarged::new(&object.bounds, wider);
        self.rows = if self.rows.is_empty() {
            row..row + 1
        } else {
            self.rows.start.min(row)..self.rows.end.max(row + 1)
        };
        self.is_seen_through |= object.kind == SurfaceKind::Transparent;
    }

    /// Whether a small one may hide the one in a row, which is drawn as wide as it is.
    fn hides_large(&self, row: usize, band: &Band) -> bool {
        let mut small = self.small.iter().map(|small| &self.enlarged[small.row]);
        small.any(|small| band.hides(small, &self.enlarged[row]))
    }

    fn has(&self, object: &DrawObject) -> bool {
        let row = self.enlarged.get(object.row as usize);
        row.is_some_and(|row| row.wider > 0.0)
    }

    /// Whether a body is one of the solid ones.
    pub fn is_solid(&self, object: &DrawObject) -> bool {
        object.kind != SurfaceKind::Transparent && self.has(object)
    }

    /// Whether a body is a transparent one in the band.
    pub fn is_over(&self, object: &DrawObject) -> bool {
        object.kind == SurfaceKind::Transparent && self.has(object)
    }

    /// Whether a small one hides any.
    pub fn some_behind(&self) -> bool {
        !self.behind.is_empty()
    }

    /// Whether a body is a solid one that a small one may hide.
    pub fn is_behind(&self, object: &DrawObject) -> bool {
        self.behind.get(object.row as usize) == Some(&true)
    }

    /// Whether a body is a solid one that is drawn wider than it is.
    pub fn widens(&self, object: &DrawObject) -> bool {
        let row = self.enlarged.get(object.row as usize);
        object.kind != SurfaceKind::Transparent
            && row.is_some_and(|row| row.wider.max(row.wider_narrow) > 1.0)
    }

    /// Whether a body may hide one of these from the camera, in the band. One that glows hides
    /// others too, where it is drawn as wide as it is.
    pub fn may_be_hidden_by(&self, object: &DrawObject, band: &Band) -> bool {
        let bounds = &object.bounds;
        object.kind != SurfaceKind::Transparent
            && !self.widens(object)
            && bounds.center.distance(band.eye) - bounds.radius < self.farthest
            && band.has(bounds.center, bounds.radius)
    }
}
