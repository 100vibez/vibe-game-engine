//! The search of a cast between two convex shapes, in `f64` (issue #1489).
//!
//! The shapes give their furthest point along a direction in `f32`. For a shape of 50 m such a
//! point is good to some micrometres. The search multiplies these numbers with each other, and
//! in `f32` that loses millimetres. Here it is done in `f64`.
//!
//! It is a ray cast by the algorithm of Gilbert, Johnson and Keerthi (G. van den Bergen, "Ray
//! casting against general convex objects with application to continuous collision detection",
//! 2004). The set is the difference of the collider and the shape, and the ray is the way of
//! the shape. Each step either moves the shape up to a plane that separates the two, or makes
//! the known part of the set larger.
//!
//! Against a box, a triangle or a segment the shape first goes to the plane of the flat side it
//! is outside of ([`flat`]). Where its lowest point is then over the side, the two touch and
//! there is nothing to search: that is most of the casts of a character.
//!
//! A ball is searched as a point and a capsule as a segment, with the radius added to the
//! distance. So the direction between them has a length, and the normal is exact.

mod flat;

use glam::{DQuat, DVec3};

use crate::rapier::math::{Pose, Real, Vector};
use crate::rapier::parry::shape::{Shape, SupportMap};

use flat::Flat;

/// How near the shapes are at a hit, in metres.
const NEAR: f64 = 1.0e-6;

/// The same for each metre of a cylinder or a cone: a point of their round sides in `f32` is no
/// better. The corners of the other shapes are exact.
const NEAR_BY_SIZE: f64 = 4.0 * f32::EPSILON as f64;

/// How near is near enough, in metres, when a step has not brought the known points nearer:
/// then the rounding is reached. At an edge of more than a kilometre that is 0.2 mm.
const NEAR_AT_THE_END: f64 = 5.0e-4;

/// The most steps of a search.
const STEPS: usize = 100;

/// How a search ends.
pub(super) enum Found {
    /// The shapes do not meet.
    Nothing,
    /// The shapes are as near as they may be, or nearer, at the start already. `None` when
    /// their cores touch or overlap.
    AtStart(Option<Contact>),
    Hit(Contact),
    /// The search did not end.
    Unknown,
}

pub(super) struct Contact {
    /// In the time of the cast.
    pub(super) time: f64,
    /// How far the shapes are apart. Less than zero when they overlap.
    pub(super) distance: f64,
    /// Of the collider, towards the shape.
    pub(super) normal: Vector,
    /// The place on the collider, in its frame.
    pub(super) on_collider: Vector,
    /// The place on the shape, in the frame of the shape.
    pub(super) on_shape: Vector,
}

/// A shape without its rounding.
#[derive(Clone, Copy)]
struct Core<'a> {
    /// `None` for a point at the origin.
    map: Option<&'a dyn SupportMap>,
    radius: f64,
    /// How far off its furthest points may be.
    rounding: f64,
}

impl<'a> Core<'a> {
    /// `None` for a shape that is not convex.
    fn of(shape: &'a dyn Shape) -> Option<Self> {
        let round = |map: &'a dyn SupportMap, radius: Real| Self {
            map: Some(map),
            radius: radius.into(),
            rounding: 0.0,
        };
        if let Some(ball) = shape.as_ball() {
            let radius = ball.radius.into();
            return Some(Self {
                map: None,
                radius,
                rounding: 0.0,
            });
        }
        if let Some(capsule) = shape.as_capsule() {
            return Some(round(&capsule.segment, capsule.radius));
        }
        let mut core = round(shape.as_support_map()?, 0.0);
        core.rounding = NEAR_BY_SIZE * round_size(shape);
        Some(core)
    }

    fn furthest(&self, towards: DVec3) -> DVec3 {
        let point = |map: &dyn SupportMap| exact(map.local_support_point(rounded(towards)));
        self.map.map_or(DVec3::ZERO, point)
    }
}

/// The two shapes, and the frame of one in that of the other.
pub(super) struct Pair<'a> {
    collider: Core<'a>,
    shape: Core<'a>,
    /// The collider again, when it has flat sides.
    flat: Option<Flat<'a>>,
    turn: DQuat,
    at: DVec3,
}

/// A furthest point of the difference of the cores, and the point of the collider in it.
#[derive(Clone, Copy, Default)]
struct Point {
    difference: DVec3,
    on_collider: DVec3,
}

impl<'a> Pair<'a> {
    /// `None` when one of the shapes is not convex.
    pub(super) fn new(collider: &'a dyn Shape, shape: &'a dyn Shape, pose: &Pose) -> Option<Self> {
        Some(Self {
            collider: Core::of(collider)?,
            shape: Core::of(shape)?,
            flat: Flat::of(collider),
            turn: exact_turn(pose),
            at: exact(pose.translation),
        })
    }

    /// The point of the core of the shape that is furthest against a normal.
    fn lowest(&self, normal: DVec3) -> DVec3 {
        let back = self.turn.inverse() * -normal;
        self.turn * self.shape.furthest(back) + self.at
    }

    fn furthest(&self, towards: DVec3) -> Point {
        let on_collider = self.collider.furthest(towards);
        Point {
            difference: on_collider - self.lowest(towards),
            on_collider,
        }
    }

    fn radii(&self) -> f64 {
        self.collider.radius + self.shape.radius
    }

    /// The contact at a time, where the core of the shape, which has moved by `moved`, is
    /// `distance` along `normal` from that of the collider.
    fn contact(
        &self,
        (time, moved): (f64, DVec3),
        (normal, distance): (DVec3, f64),
        known: &Known,
    ) -> Contact {
        let on_collider = known.on_collider();
        let on_shape = on_collider + normal * (distance - self.shape.radius) - (self.at + moved);
        Contact {
            time,
            distance: distance - self.radii(),
            normal: rounded_normal(normal),
            on_collider: rounded(on_collider + normal * self.collider.radius),
            on_shape: rounded(self.turn.inverse() * on_shape),
        }
    }

    /// The contact where the shapes are now. `None` when their cores touch or overlap.
    fn now(&self) -> Option<Contact> {
        let mut known = Known::default();
        let first = self.furthest(self.at.normalize_or(DVec3::X));
        known.push(first);
        let mut gap = -first.difference;
        for _ in 0..STEPS {
            let distance = gap.length();
            if distance <= NEAR {
                return None;
            }
            let point = self.furthest(gap / distance);
            let least = -(gap / distance).dot(point.difference);
            if distance - least <= NEAR || !known.push(point) {
                break;
            }
            gap = known.reduce(DVec3::ZERO, false);
        }
        // Over zero whenever a step ended the loop. Only a loop that used all its steps could get
        // here with less, and no pair of shapes is known that does.
        let distance = gap.length();
        if distance <= NEAR {
            return None;
        }
        let gap = (gap / distance, distance);
        Some(self.contact((0.0, DVec3::ZERO), gap, &known))
    }

    /// How far the shapes are apart after a time of the way. `None` when they overlap.
    #[cfg(all(test, dim3))]
    pub(super) fn distance_after(&self, speed: Vector, time: f64) -> Option<f64> {
        let at = self.at + exact(speed) * time;
        Self { at, ..*self }.now().map(|contact| contact.distance)
    }

    /// The first time at which the shape, moved with `speed`, is `keep` from the collider.
    pub(super) fn cast(&self, speed: Vector, (keep, longest): (Real, Real)) -> Found {
        let mut way = Way {
            speed: exact(speed),
            keep: f64::from(keep) + self.radii(),
            longest: longest.into(),
            time: 0.0,
            normal: None,
            known: Known::default(),
        };
        if let Some(found) = self.begin(&mut way) {
            return found;
        }
        let mut near = NEAR + self.collider.rounding + self.shape.rounding;
        let mut gap = way.moved() - way.known.points[0].difference;
        for _ in 0..STEPS {
            let distance = gap.length();
            if distance <= way.keep + near {
                return self.arrived(&way, gap);
            }
            let towards = gap / distance;
            let point = self.furthest(towards);
            let beyond = towards.dot(way.moved() - point.difference) - way.keep;
            let has_moved = beyond > 0.0;
            if has_moved && !way.go_on(beyond, towards) {
                return Found::Nothing;
            }
            let is_new = way.known.push(point);
            if !is_new && !has_moved && distance > way.keep + NEAR_AT_THE_END {
                // Each step from here on would be this one again.
                return Found::Unknown;
            }
            if is_new || has_moved {
                gap = way.known.reduce(way.moved(), has_moved);
            }
            if !has_moved && (!is_new || gap.length() >= distance) {
                near = NEAR_AT_THE_END;
            }
        }
        Found::Unknown
    }

    /// Finds the first point, at the flat side that the shape comes to when there is one. Gives
    /// the end of the cast where that is enough.
    fn begin(&self, way: &mut Way) -> Option<Found> {
        let Some(side) = self.flat_side(way.speed, way.keep) else {
            let first = self.furthest(-way.speed.normalize_or_zero());
            way.known.push(first);
            return None;
        };
        if side.time > way.longest {
            return Some(Found::Nothing);
        }
        way.known.push(side.point);
        way.time = side.time;
        way.normal = (side.time > 0.0).then_some(side.normal);
        if !side.is_over {
            return None;
        }
        let gap = (side.normal, side.height);
        let contact = self.contact((way.time, way.moved()), gap, &way.known);
        Some(match way.normal {
            Some(_) => Found::Hit(contact),
            None => Found::AtStart(Some(contact)),
        })
    }

    /// The end of a cast where the shape is as near as it may be, with `gap` between the cores.
    fn arrived(&self, way: &Way, gap: DVec3) -> Found {
        let Some(normal) = way.normal else {
            return Found::AtStart(self.now());
        };
        // Without a radius the way between the shapes is too short to be a normal.
        let distance = gap.length();
        let gap = if way.keep > 0.0 {
            (gap / distance, distance)
        } else {
            (normal, 0.0)
        };
        Found::Hit(self.contact((way.time, way.moved()), gap, &way.known))
    }
}

/// How far a cast has come.
struct Way {
    speed: DVec3,
    /// How far the cores are to stay apart.
    keep: f64,
    longest: f64,
    time: f64,
    /// Of the plane that the shape was moved to last. `None` at the start.
    normal: Option<DVec3>,
    known: Known,
}

impl Way {
    fn moved(&self) -> DVec3 {
        self.speed * self.time
    }

    /// Moves the shape by `beyond` against a normal, to a plane that separates it from the
    /// collider. `false` when it goes away from the plane, or gets there too late.
    fn go_on(&mut self, beyond: f64, normal: DVec3) -> bool {
        let closing = -normal.dot(self.speed);
        if closing <= 0.0 {
            return false;
        }
        self.time += beyond / closing;
        self.normal = Some(normal);
        self.time <= self.longest
    }
}

/// Up to four points of the difference, and how much each counts in the point of them that is
/// nearest to the place of the ray.
#[derive(Clone, Copy, Default)]
struct Known {
    points: [Point; 4],
    parts: [f64; 4],
    count: usize,
}

impl Known {
    /// Adds a point. Says whether it is a new one.
    fn push(&mut self, point: Point) -> bool {
        let is_known = |known: &Point| known.difference == point.difference;
        if self.count == self.points.len() || self.points[..self.count].iter().any(is_known) {
            return false;
        }
        self.points[self.count] = point;
        self.parts[self.count] = if self.count == 0 { 1.0 } else { 0.0 };
        self.count += 1;
        true
    }

    fn on_collider(&self) -> DVec3 {
        let points = self.points[..self.count].iter().zip(self.parts);
        points.map(|(point, part)| point.on_collider * part).sum()
    }

    /// Keeps the points that span what is nearest to `place`, and gives the way from there to
    /// `place`. When the place has not moved since the last call, the last point is new.
    fn reduce(&mut self, place: DVec3, has_moved: bool) -> DVec3 {
        let ways = self.points.map(|point| place - point.difference);
        let mut best = Nearest::default();
        // Each part of the points: a point, a line, a triangle, a body. From the same place
        // those without the last point were looked at before.
        let first = if has_moved { 1 } else { 1 << (self.count - 1) };
        for chosen in first..1_usize << self.count {
            let mut which = [0; 4];
            let mut count = 0;
            for index in (0..self.count).filter(|index| chosen & (1 << index) != 0) {
                which[count] = index;
                count += 1;
            }
            let Some((parts, gap)) = nearest(&which[..count], &ways) else {
                continue;
            };
            let distance = gap.length_squared();
            if distance < best.distance {
                best = Nearest {
                    distance,
                    which,
                    count,
                    parts,
                    gap,
                };
            }
        }
        self.points = best.which.map(|index| self.points[index]);
        self.parts = best.parts;
        self.count = best.count;
        best.gap
    }
}

/// The part of the known points that is nearest to a place.
struct Nearest {
    /// Squared.
    distance: f64,
    which: [usize; 4],
    count: usize,
    parts: [f64; 4],
    /// The way from there to the place.
    gap: DVec3,
}

impl Default for Nearest {
    fn default() -> Self {
        Self {
            distance: f64::INFINITY,
            which: [0; 4],
            count: 1,
            parts: [1.0, 0.0, 0.0, 0.0],
            gap: DVec3::ZERO,
        }
    }
}

/// How much each of the points `which` counts in the point of the flat through them that is
/// nearest to a place, and the way from there to the place. `ways` are the ways from the
/// points to the place. `None` when that point is not between them.
fn nearest(which: &[usize], ways: &[DVec3; 4]) -> Option<([f64; 4], DVec3)> {
    let way = ways[which[0]];
    let side = |index: usize| way - ways[which[index]];
    let parts = match which.len() {
        1 => [0.0; 3],
        2 => {
            let square = side(1).length_squared();
            [way.dot(side(1)) / square, 0.0, 0.0]
        }
        3 => {
            let up = side(1).cross(side(2));
            let square = up.length_squared();
            let one = way.cross(side(2)).dot(up) / square;
            [one, side(1).cross(way).dot(up) / square, 0.0]
        }
        _ => {
            let across = side(2).cross(side(3));
            let volume = side(1).dot(across);
            let around = way.cross(side(1));
            let one = way.dot(across) / volume;
            [
                one,
                around.dot(side(3)) / -volume,
                around.dot(side(2)) / volume,
            ]
        }
    };
    let first = 1.0 - parts.iter().sum::<f64>();
    // Points that span nothing give a part that is not a number.
    let is_between = first >= 0.0 && parts.iter().all(|part| *part >= 0.0);
    let to = |index: usize| match which.get(index) {
        Some(_) => side(index) * parts[index - 1],
        None => DVec3::ZERO,
    };
    let gap = way - to(1) - to(2) - to(3);
    is_between.then_some(([first, parts[0], parts[1], parts[2]], gap))
}

/// The size of a shape with round sides that has no exact points, and else zero.
#[cfg(dim3)]
fn round_size(shape: &dyn Shape) -> f64 {
    let cylinder = shape.as_cylinder().map(|it| it.radius.max(it.half_height));
    let cone = shape.as_cone().map(|it| it.radius.max(it.half_height));
    cylinder.or(cone).map_or(0.0, f64::from)
}

#[cfg(dim2)]
fn round_size(_: &dyn Shape) -> f64 {
    0.0
}

#[cfg(dim3)]
fn exact(point: Vector) -> DVec3 {
    point.into()
}

#[cfg(dim2)]
fn exact(point: Vector) -> DVec3 {
    DVec3::new(point.x.into(), point.y.into(), 0.0)
}

#[cfg(dim3)]
fn rounded(point: DVec3) -> Vector {
    point.as_vec3()
}

#[cfg(dim2)]
fn rounded(point: DVec3) -> Vector {
    point.truncate().as_vec2()
}

#[cfg(dim3)]
fn exact_turn(pose: &Pose) -> DQuat {
    pose.rotation.as_dquat().normalize()
}

#[cfg(dim2)]
fn exact_turn(pose: &Pose) -> DQuat {
    // The turn about Z by the angle whose cosine and sine the pose holds, from the half
    // angle by square roots alone: an arc tangent would come from the library of the
    // machine (REQ-PHYS-044).
    let (re, im) = (f64::from(pose.rotation.re), f64::from(pose.rotation.im));
    let length = (re * re + im * im).sqrt();
    let (cosine, sine) = (re / length, im / length);
    // Each half from the sum that loses no digits, the other half from it.
    let (half_sine, half_cosine) = if cosine >= 0.0 {
        let half_cosine = f64::midpoint(1.0, cosine).sqrt();
        (sine / (2.0 * half_cosine), half_cosine)
    } else {
        let half_sine = f64::midpoint(1.0, -cosine).sqrt();
        (half_sine.copysign(sine), sine.abs() / (2.0 * half_sine))
    };
    DQuat::from_xyzw(0.0, 0.0, half_sine, half_cosine).normalize()
}

/// A normal in the numbers of the library. What is less than the rounding of a part of the
/// length 1 is noise, and is left out: a level side has a level normal.
fn rounded_normal(normal: DVec3) -> Vector {
    const STEPS_OF_ONE: f64 = 16_777_216.0;
    rounded((normal * STEPS_OF_ONE).round() / STEPS_OF_ONE)
}

#[cfg(all(test, dim3))]
mod tests;
