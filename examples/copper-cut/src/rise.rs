//! The view from before the car rises over its nose when there is no room for it: the nose at
//! a wall leaves none before it, but there is some over it.
//!
//! The boom of that view keeps its side and turns up about its start over the road, as far as
//! it must to be free. From there the car is long in the height of the picture, so the lens
//! widens with the rise, and more when the boom is shortened all the same: the whole car stays
//! in the picture.

use vibe_engine::ecs::Entity;
use vibe_engine::physics::PhysicsWorld;
use vibe_engine::prelude::*;

use crate::boom::{free, Going, Way};

/// How steep the boom is when it has risen whole, in degrees over the road, and how long, in
/// metres.
const TOP: (f32, f32) = (75.0, 7.4);
/// The angle of view of the risen camera, in degrees, and the part of the rise at which it is
/// reached.
const WIDE: (f32, f32) = (62.0, 0.4);
/// The widest that the lens becomes for a boom that is shortened, in degrees.
const WIDEST: f32 = 80.0;
/// The rises that are tried, from none to the whole.
const STEPS: u8 = 8;
/// When the way is looked at besides now, in seconds from now.
const LOOKS: [f32; 3] = [0.2, 0.4, 0.6];
/// How far the nose of the car is before its middle, in metres: it comes no nearer to a wall.
const NOSE: f32 = 2.4;
/// How fast the camera rises and how fast it sinks again, in parts of the rise a second. Risen
/// in one second it moves by 0.14 m in a frame of a sixtieth.
const PACES: (f32, f32) = (1.0, 0.4);

/// How far the camera has risen.
#[derive(Debug, Clone, Copy, Default)]
pub struct Rise {
    /// From 0 to 1. Nothing before the first frame.
    part: Option<f32>,
}

impl Rise {
    /// The part of the rise that it is at, from 0 to 1.
    #[must_use]
    pub fn part(&self) -> f32 {
        self.part.unwrap_or(0.0)
    }

    /// The way of the boom in this frame: `way`, risen as far as it must be. In the first
    /// frame it is there at once.
    pub fn way(
        &mut self,
        (world, car): (&PhysicsWorld, Entity),
        way: Way,
        going: &Going,
        seconds: f32,
    ) -> Way {
        let wanted = wanted((world, car), &way, going);
        let part = self.part.map_or(wanted, |part| {
            part + (wanted - part).clamp(-PACES.1 * seconds, PACES.0 * seconds)
        });
        self.part = Some(part);
        risen(&way, part)
    }

    /// The angle of view for one of `view` on the road, with a boom that has `left` of its
    /// length, both angles in degrees.
    #[must_use]
    pub fn lens(&self, view: f32, left: f32) -> f32 {
        let risen = (self.part() / WIDE.1).min(1.0);
        let view = view + (WIDE.0 - view).max(0.0) * risen;
        let half = (view / 2.0).to_radians().tan() / left.clamp(0.1, 1.0).powf(1.5);
        (2.0 * half.atan().to_degrees()).min(WIDEST.max(view))
    }
}

/// The least rise with which the boom is free now and at each of [`LOOKS`], or the whole one.
fn wanted((world, car): (&PhysicsWorld, Entity), way: &Way, going: &Going) -> f32 {
    let mut ways = vec![*way];
    ways.extend(LOOKS.map(|after| {
        let half = Quat::from_rotation_y(going.turn * after / 2.0);
        let step = half * going.velocity * after;
        let open = free(world, car, way.hub, way.hub + step).0;
        let far = step.length();
        let goes = if open < 1.0 {
            (open * far - NOSE).max(0.0)
        } else {
            far
        };
        way.moved(step.normalize_or_zero() * goes, going.turn * after)
    }));
    let is_open = |way: Way| {
        let way = way.over_ground(world, car);
        way.is_free(world, car) > way.long() - 0.01
    };
    let parts = (0..STEPS).map(|step| f32::from(step) / f32::from(STEPS));
    let mut free = parts.filter(|&part| ways.iter().all(|way| is_open(risen(way, part))));
    free.next().unwrap_or(1.0)
}

/// A way whose end is turned up about its start by a part of the whole rise.
fn risen(way: &Way, part: f32) -> Way {
    let out = way.end - way.hub;
    let level = out.with_y(0.0);
    let (steep, long) = (out.y.atan2(level.length()), out.length());
    let steep = steep + (TOP.0.to_radians() - steep) * part;
    let long = long + (TOP.1 - long) * part;
    let along = level.normalize_or(Vec3::NEG_Z) * steep.cos() + Vec3::Y * steep.sin();
    Way {
        end: way.hub + along * long,
        ..*way
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_way_rises_from_where_it_is_to_steep_over_the_nose() {
        let way = Way {
            hub: Vec3::Y * 0.88,
            corner: None,
            end: Vec3::new(2.4, 1.1, -5.2),
        };
        assert!(risen(&way, 0.0).end.distance(way.end) < 1.0e-4);
        let top = risen(&way, 1.0).end - way.hub;
        assert!((top.length() - TOP.1).abs() < 1.0e-4, "{top}");
        assert!(top.y > 7.0 && top.with_y(0.0).length() < 2.0, "{top}");
        // On its side of the car still.
        assert!(top.x > 0.0 && top.z < 0.0, "{top}");
    }

    #[test]
    fn the_lens_widens_with_the_rise_and_with_a_short_boom() {
        let on_the_road = Rise::default();
        assert!((on_the_road.lens(40.0, 1.0) - 40.0).abs() < 1.0e-3);
        assert!(on_the_road.lens(40.0, 0.7) > 50.0);
        let up = Rise { part: Some(1.0) };
        assert!((up.lens(40.0, 1.0) - WIDE.0).abs() < 1.0e-3);
        assert!(up.lens(40.0, 0.2) <= WIDEST);
    }
}
