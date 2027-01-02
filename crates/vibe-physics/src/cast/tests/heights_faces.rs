//! Casts of a ball onto ground that is not a plane (REQ-PHYS-046): a face almost upright
//! between two levels, and the rim of a cell without ground.
//!
//! A wheel takes the normal of its cast for the ground under it. A normal that rises more
//! than the face that the ball touches makes a wall into ground, and the wheel is loaded
//! by it (issue #1709). So the normal of every cast here is compared with the direction
//! from the nearest point of the triangles to the centre of the ball where the cast ends,
//! found by going through all triangles of the grid in numbers of 64 bits.
//!
//! Whether a cast has to end on ground at all, and when, is found without the cast too: the
//! ball goes on by the distance that is left to the nearest triangle, which never passes a
//! touch, until it touches or has left the grid. A cast that finds nothing where that way
//! ends on ground is counted, for each direction of its own, and none is allowed.

use super::*;
use crate::rapier::parry::shape::{HeightField, HeightFieldCellStatus, HeightFieldFlags};
use crate::rapier::parry::utils::Array2;

const CELLS: usize = 16;
const SPACING: f32 = 0.25;
const RADIUS: f32 = 0.3;

/// A grid around the origin with the height `height(x, z)` at each post.
fn field(height: impl Fn(f32, f32) -> f32) -> HeightField {
    let posts = CELLS + 1;
    let size = CELLS as f32 * SPACING;
    let mut heights = Vec::with_capacity(posts * posts);
    for column in 0..posts {
        for row in 0..posts {
            let x = column as f32 * SPACING - size / 2.0;
            let z = row as f32 * SPACING - size / 2.0;
            heights.push(height(x, z));
        }
    }
    HeightField::with_flags(
        Array2::new(posts, posts, heights),
        Vec3::new(size, 1.0, size),
        HeightFieldFlags::FIX_INTERNAL_EDGES,
    )
}

/// Level ground at 0 m for x up to 0, a face of 3 m over one cell (85 degrees), and level
/// ground above it.
pub(super) fn cliff() -> HeightField {
    field(|x, _| if x > SPACING / 2.0 { 3.0 } else { 0.0 })
}

/// The point of a triangle nearest to `point`.
pub(super) fn nearest_on([a, b, c]: [DVec3; 3], point: DVec3) -> DVec3 {
    let (ab, ac, ap) = (b - a, c - a, point - a);
    let (d1, d2) = (ab.dot(ap), ac.dot(ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        return a;
    }
    let bp = point - b;
    let (d3, d4) = (ab.dot(bp), ac.dot(bp));
    if d3 >= 0.0 && d4 <= d3 {
        return b;
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        return a + ab * (d1 / (d1 - d3));
    }
    let cp = point - c;
    let (d5, d6) = (ab.dot(cp), ac.dot(cp));
    if d6 >= 0.0 && d5 <= d6 {
        return c;
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        return a + ac * (d2 / (d2 - d6));
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && d4 - d3 >= 0.0 && d5 - d6 >= 0.0 {
        return b + (c - b) * ((d4 - d3) / ((d4 - d3) + (d5 - d6)));
    }
    let denominator = 1.0 / (va + vb + vc);
    a + ab * (vb * denominator) + ac * (vc * denominator)
}

/// How far a cast of these tests goes at most, in m.
const LONGEST: f32 = 20.0;

/// The time at which a ball from `start` along `to`, a direction of the length one, first
/// touches one of `triangles`: it goes on by what is left between it and the nearest of
/// them, which never passes a touch. `None` when it has touched none after [`LONGEST`].
fn first_touch(triangles: &[[DVec3; 3]], (start, to): (DVec3, DVec3)) -> Option<f64> {
    let radius = f64::from(RADIUS);
    // Only the triangles that reach into the box around the whole way of the ball.
    let end = start + to * f64::from(LONGEST);
    let (low, high) = (start.min(end) - radius, start.max(end) + radius);
    let on_the_way = |triangle: &&[DVec3; 3]| {
        let [a, b, c] = **triangle;
        let (least, most) = (a.min(b).min(c), a.max(b).max(c));
        least.cmple(high).all() && most.cmpge(low).all()
    };
    let near: Vec<[DVec3; 3]> = triangles.iter().filter(on_the_way).copied().collect();
    let mut time = 0.0;
    // Where the ball only comes near, the steps get short: after this many it has passed.
    for _ in 0..100_000 {
        let centre = start + to * time;
        let apart = near
            .iter()
            .map(|triangle| nearest_on(*triangle, centre).distance(centre))
            .fold(f64::MAX, f64::min);
        if apart - radius < 1e-7 {
            return Some(time);
        }
        time += apart - radius;
        if time > f64::from(LONGEST) {
            return None;
        }
    }
    None
}

/// What a set of casts showed.
#[derive(Debug)]
struct Shown {
    /// Casts that ended on ground.
    hits: u32,
    /// Casts that found nothing where the ball touches ground on its way.
    missed: u32,
    /// The first of them: where it began and its way.
    first_missed: Option<(Vec3, Vec3)>,
    /// The largest difference between the time of a cast and the time at which the ball
    /// first touches ground on its way.
    late: f64,
    /// Of these, those that touch where the ground rises more steeply than a wheel takes
    /// for ground: the normal is lower than 0.5.
    steep: u32,
    /// The largest distance between the ball and the triangles where a cast ended, in m.
    apart: f64,
    /// The smallest cosine between the normal of a cast and the true one.
    cosine: f64,
    /// The largest height of a normal over that of the true one.
    raised: f64,
    /// The cast with the normal furthest from the true one: where it began, its way, its
    /// normal and the true one.
    worst: Option<(Vec3, Vec3, DVec3, DVec3)>,
}

impl Default for Shown {
    fn default() -> Self {
        Self {
            hits: 0,
            missed: 0,
            first_missed: None,
            late: 0.0,
            steep: 0,
            apart: 0.0,
            cosine: 1.0,
            raised: 0.0,
            worst: None,
        }
    }
}

impl Shown {
    /// Compares the end of a cast from `start` along `to` with the triangles of the grid.
    fn end(&mut self, triangles: &[[DVec3; 3]], (start, to): (Vec3, Vec3), end: &ShapeCastHit) {
        let centre = DVec3::from(start) + DVec3::from(to) * f64::from(end.time_of_impact);
        let nearest = triangles.iter().map(|triangle| {
            let point = nearest_on(*triangle, centre);
            (point.distance(centre), point)
        });
        let nearest: Vec<(f64, DVec3)> = nearest.collect();
        let least = nearest.iter().map(|(distance, _)| *distance);
        let least = least.fold(f64::MAX, f64::min);
        // Where the ball touches two faces at once, in a corner, either normal is true.
        let touched = nearest
            .iter()
            .filter(|(distance, _)| *distance < least + 1e-5);
        let normal = DVec3::from(end.normal1);
        let best = touched
            .map(|(_, point)| (centre - *point).normalize())
            .max_by(|a, b| a.dot(normal).total_cmp(&b.dot(normal)))
            .expect("a grid with triangles");
        self.hits += 1;
        self.steep += u32::from(best.y < 0.5);
        self.apart = self.apart.max((least - f64::from(RADIUS)).abs());
        if best.dot(normal) < self.cosine {
            self.worst = Some((start, to, normal, best));
        }
        self.cosine = self.cosine.min(best.dot(normal));
        self.raised = self.raised.max(normal.y - best.y);
    }
}

/// Casts the ball from each of `starts` along `to` and compares each end with the
/// triangles of the grid.
fn compare(field: &HeightField, starts: impl Iterator<Item = Vec3>, to: Vec3, shown: &mut Shown) {
    let triangles: Vec<[DVec3; 3]> = field
        .triangles()
        .map(|triangle| [triangle.a, triangle.b, triangle.c].map(DVec3::from))
        .collect();
    let ball = Ball::new(RADIUS);
    let to = to.normalize();
    let apart = |centre: DVec3| {
        let all = triangles
            .iter()
            .map(|triangle| nearest_on(*triangle, centre).distance(centre));
        all.fold(f64::MAX, f64::min)
    };
    for start in starts {
        // Only a ball that begins in the open, clear of the ground.
        if apart(DVec3::from(start)) < f64::from(RADIUS) + 0.02 {
            continue;
        }
        let pose = Pose::from_parts(start, Quat::IDENTITY);
        let options = ShapeCastOptions::with_max_time_of_impact(LONGEST);
        let touch = first_touch(&triangles, (DVec3::from(start), DVec3::from(to)));
        let Some(end) = hit((&pose, to), field, &ball, options) else {
            if touch.is_some() {
                shown.missed += 1;
                shown.first_missed.get_or_insert((start, to));
            }
            continue;
        };
        if let Some(touch) = touch {
            shown.late = shown
                .late
                .max((f64::from(end.time_of_impact) - touch).abs());
        }
        shown.end(&triangles, (start, to), &end);
    }
}

/// Starts in a line across x at the height `y`, at three places in a cell along z: inside
/// it, on its diagonal and on its border.
fn across(y: f32) -> impl Iterator<Item = Vec3> {
    let along = [0.03_f32, 0.125, 0.25];
    (0..=240).flat_map(move |step| {
        let x = -1.2 + step as f32 * 0.01;
        along.map(|z| Vec3::new(x, y, z))
    })
}

/// The same below the upper level of the cliff, as far as the open air before its face
/// reaches: a ball does not begin under the ground.
fn before_the_face(y: f32) -> impl Iterator<Item = Vec3> {
    across(y).filter(|start| start.x < -RADIUS - 0.02)
}

fn assert_true_normals(shown: &Shown, (hits, steep): (u32, u32)) {
    assert!(shown.hits >= hits && shown.steep >= steep, "{shown:?}");
    assert_eq!(
        shown.missed, 0,
        "casts that found no ground where the ball touches it: {shown:?}"
    );
    assert!(
        shown.late < 1e-4,
        "the cast ends where the ball first touches: {shown:?}"
    );
    assert!(
        shown.apart < 5e-5,
        "the ball ends where it touches: {shown:?}"
    );
    assert!(
        shown.cosine > 0.9999,
        "the normal is the true one: {shown:?}"
    );
    assert!(
        shown.raised < 0.01,
        "no normal rises over the true one: {shown:?}"
    );
}

#[test]
fn req_phys_046_a_ball_cast_onto_a_steep_face_gives_the_normal_of_what_it_touches() {
    let cliff = cliff();
    let mut shown = Shown::default();
    // Straight down, leaning into the face and away from it, and along the face into it at
    // a small angle, as a wheel meets a wall that the car glances off.
    let ways = [
        Vec3::NEG_Y,
        Vec3::new(0.36, -1.0, 0.0),
        Vec3::new(-0.36, -1.0, 0.0),
        Vec3::new(0.14, -0.2, 0.97),
        Vec3::new(0.14, -0.02, 0.97),
    ];
    for to in ways {
        let length = if to.z > 0.5 { 1.5 } else { 0.0 };
        let starts = across(4.0)
            .chain(before_the_face(1.0))
            .chain(before_the_face(0.4));
        let starts = starts.map(|start| start - Vec3::Z * length);
        let before = shown.hits;
        compare(&cliff, starts, to, &mut shown);
        // Each direction of its own: none may find nothing where the others find ground.
        assert_eq!(shown.missed, 0, "along {to}: {shown:?}");
        assert!(shown.hits > before + 200, "along {to}: {shown:?}");
    }
    assert_true_normals(&shown, (4000, 300));
}

#[test]
fn req_phys_046_a_ball_cast_onto_the_rim_of_a_cell_without_ground_gives_the_normal_of_the_rim() {
    // A hole of two cells in level ground, and one in the face of the cliff and at its foot.
    let mut level = field(|_, _| 0.0);
    let mut cliff = cliff();
    let (row, column) = (CELLS / 2, CELLS / 2);
    for (field, cells) in [(&mut level, [-1, 0]), (&mut cliff, [0, -1])] {
        for beside in cells {
            let column = (column as i32 + beside) as usize;
            field.set_cell_status(row, column, HeightFieldCellStatus::CELL_REMOVED);
        }
    }
    let mut shown = Shown::default();
    for to in [
        Vec3::NEG_Y,
        Vec3::new(0.36, -1.0, 0.2),
        Vec3::new(-0.36, -1.0, -0.2),
    ] {
        let before = shown.hits;
        compare(&level, across(1.0), to, &mut shown);
        compare(
            &cliff,
            across(4.0).chain(before_the_face(1.0)),
            to,
            &mut shown,
        );
        assert_eq!(shown.missed, 0, "along {to}: {shown:?}");
        assert!(shown.hits > before + 200, "along {to}: {shown:?}");
    }
    assert_true_normals(&shown, (2000, 50));
}
