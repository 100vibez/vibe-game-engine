//! The glowing triangles of the scene of the rays, in a tree from which a probe chooses one
//! by chance (ADR-0181).
//!
//! At each level the choice falls on one of two halves, by the light that they send to the
//! probe. So a choice takes as many steps as the tree has levels, however many there are.

use glam::Vec3;

use super::TraceTriangle;

/// A row of the table as the shader reads it.
type Row = [f32; 4];

/// Slices of a node among which the best place to split it is looked for.
const SLICES: usize = 16;
/// Below this depth a node is split into halves of one size, so that no choice takes long.
const FREE_DEPTH: u32 = 24;

/// A glowing triangle that still has to be put into the tree.
struct Glow {
    middle: Vec3,
    /// The mean distance squared of its corners from its middle.
    spread: f32,
    /// Its area times what it sends out.
    power: f32,
    /// Its place in the list of triangles.
    triangle: u32,
}

impl Glow {
    fn new(triangle: &TraceTriangle, index: u32) -> Self {
        let [a, u, v] = [triangle.corner, triangle.edge1, triangle.edge2].map(Vec3::from);
        let middle = a + (u + v) / 3.0;
        let corners = [a, a + u, a + v].map(|corner| corner.distance_squared(middle));
        Self {
            middle,
            spread: corners.iter().sum::<f32>() / 3.0,
            power: 0.5 * u.cross(v).length() * triangle.emissive.iter().sum::<f32>(),
            triangle: index,
        }
    }
}

/// The power of some glows, where it is and how far it is spread. Places are counted from
/// the middle of the node, which keeps the numbers small.
#[derive(Clone, Copy, Default)]
struct Sum {
    power: f32,
    place: Vec3,
    squares: f32,
}

impl Sum {
    fn of(glow: &Glow, from: Vec3) -> Self {
        let place = glow.middle - from;
        Self {
            power: glow.power,
            place: place * glow.power,
            squares: (place.length_squared() + glow.spread) * glow.power,
        }
    }

    fn and(self, other: Self) -> Self {
        Self {
            power: self.power + other.power,
            place: self.place + other.place,
            squares: self.squares + other.squares,
        }
    }

    /// The sum of the distances squared from the middle of the power, each times its power.
    fn spread(self) -> f32 {
        if self.power > 0.0 {
            (self.squares - self.place.length_squared() / self.power).max(0.0)
        } else {
            0.0
        }
    }
}

/// The table of the glowing triangles: two empty rows, or two rows for each node of a tree.
/// Node 1 is the root and node 0 is none. The first row has the middle of a node and its
/// power, the second its mean spread squared, the first of its two halves, its triangle and
/// the node above it. The halves of a node are `n` and `n + 1`, and `n` is even. A leaf has 0
/// for its halves. The first number of the table is 0 when nothing glows.
///
/// Writes the node of its leaf into each glowing triangle, and 0 into the others.
pub(super) fn glow_table(triangles: &mut [TraceTriangle]) -> Vec<Row> {
    let glows = (0..).zip(triangles.iter()).map(|(i, t)| Glow::new(t, i));
    let mut glows: Vec<Glow> = glows.filter(|glow| glow.power > 0.0).collect();
    let mut rows = vec![[0.0; 4]; 2];
    if glows.is_empty() {
        return rows;
    }
    rows[0][0] = 1.0;
    rows.reserve(4 * glows.len());
    rows.extend([[0.0; 4]; 2]);
    let mut tree = Tree { rows, triangles };
    tree.put(&mut glows, 1, 0);
    tree.rows
}

struct Tree<'a> {
    rows: Vec<Row>,
    triangles: &'a mut [TraceTriangle],
}

impl Tree<'_> {
    /// Puts the glows, at least one, into a node that has its rows already.
    fn put(&mut self, glows: &mut [Glow], node: usize, depth: u32) {
        let power: f32 = glows.iter().map(|glow| glow.power).sum();
        let weighted = glows.iter().map(|glow| glow.middle * glow.power);
        let middle = weighted.sum::<Vec3>() / power;
        // The mean, not the largest: a far piece with little power must not hide a near one.
        let all = glows.iter().map(|glow| Sum::of(glow, middle));
        let spread = all.fold(Sum::default(), Sum::and).spread() / power;
        self.rows[2 * node] = middle.extend(power).into();
        // Never 0, since the shader divides by it at the middle of the node.
        self.rows[2 * node + 1][0] = spread.max(1e-9);
        if let [glow] = glows {
            self.rows[2 * node + 1][2] = f32::from_bits(glow.triangle);
            self.triangles[glow.triangle as usize].glow = node as u32;
            return;
        }
        let first = self.rows.len() / 2;
        self.rows[2 * node + 1][1] = f32::from_bits(first as u32);
        let above = [0.0, 0.0, 0.0, f32::from_bits(node as u32)];
        self.rows.extend([[0.0; 4], above, [0.0; 4], above]);
        let count = split(glows, middle, depth);
        let (left, right) = glows.split_at_mut(count);
        self.put(left, first, depth + 1);
        self.put(right, first + 1, depth + 1);
    }
}

/// Sorts the glows of a node into two halves and returns how many are in the first. The
/// halves are as compact as they can be, so that a lamp is not cut in two.
fn split(glows: &mut [Glow], middle: Vec3, depth: u32) -> usize {
    let places = glows.iter().map(|glow| glow.middle);
    let (low, high) = places.fold((Vec3::MAX, Vec3::MIN), |(low, high), place| {
        (low.min(place), high.max(place))
    });
    let best = (0..3)
        .filter(|&axis| depth < FREE_DEPTH && high[axis] > low[axis])
        .map(|axis| best_slice(glows, middle, (axis, low[axis], high[axis])))
        .min_by(|a, b| a.0.total_cmp(&b.0));
    if let Some((_, axis, border)) = best {
        glows.sort_unstable_by_key(|glow| glow.middle[axis] >= border);
        let count = glows.partition_point(|glow| glow.middle[axis] < border);
        if count > 0 && count < glows.len() {
            return count;
        }
    }
    let (axis, half) = ((high - low).max_position(), glows.len() / 2);
    glows.select_nth_unstable_by(half, |a, b| a.middle[axis].total_cmp(&b.middle[axis]));
    half
}

/// The border between the slices along an axis that leaves the least spread, after what it
/// leaves.
fn best_slice(
    glows: &[Glow],
    middle: Vec3,
    (axis, low, high): (usize, f32, f32),
) -> (f32, usize, f32) {
    let mut slices = [Sum::default(); SLICES];
    let width = (high - low) / SLICES as f32;
    for glow in glows {
        let slice = ((glow.middle[axis] - low) / width) as usize;
        let slice = &mut slices[slice.min(SLICES - 1)];
        *slice = slice.and(Sum::of(glow, middle));
    }
    let of = |slices: &[Sum]| slices.iter().copied().fold(Sum::default(), Sum::and);
    let borders = (1..SLICES).map(|at| {
        let left = of(&slices[..at]).spread() + of(&slices[at..]).spread();
        (left, axis, low + width * at as f32)
    });
    borders
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .expect("there are several slices")
}

#[cfg(test)]
mod tests {
    use glam::Quat;

    use super::*;

    fn triangle(x: f32, light: f32) -> TraceTriangle {
        let corners = [Vec3::ZERO, Vec3::X, Vec3::Y].map(|corner| corner + Vec3::X * x);
        TraceTriangle::new(corners, Vec3::ZERO, Vec3::new(light, 0.0, 0.0))
    }

    fn half(rows: &[Row], node: usize) -> usize {
        rows[2 * node + 1][1].to_bits() as usize
    }

    #[test]
    fn every_glowing_triangle_has_a_leaf_and_the_others_have_none() {
        let light = |i: u32| if i.is_multiple_of(3) { 2.0 } else { 0.0 };
        let mut triangles: Vec<_> = (0..40).map(|i| triangle(i as f32, light(i))).collect();
        let rows = glow_table(&mut triangles);
        // 14 of them glow: 27 nodes, and none.
        assert_eq!(rows.len(), 2 * 28);
        for (index, triangle) in (0..).zip(&triangles) {
            let node = triangle.glow as usize;
            assert_eq!(node > 0, light(index) > 0.0, "{index}");
            if node > 0 {
                assert_eq!(half(&rows, node), 0);
                assert_eq!(rows[2 * node + 1][2].to_bits(), index);
            }
        }
    }

    /// The shader divides by the distance squared and the spread. Both may not be 0 at once,
    /// also for a probe in the middle of a node.
    #[test]
    fn a_node_has_the_power_of_its_halves_and_a_spread() {
        let mut triangles: Vec<_> = (0..11).map(|i| triangle(i as f32, i as f32)).collect();
        let rows = glow_table(&mut triangles);
        let power = |node: usize| rows[2 * node][3];
        // Half a square metre for each, and 0 + 1 + … + 10.
        assert!((power(1) - 27.5).abs() < 1e-4);
        for node in 1..rows.len() / 2 {
            assert!(rows[2 * node + 1][0] > 0.0, "{node}");
            let first = half(&rows, node);
            if first == 0 {
                continue;
            }
            assert_eq!(first % 2, 0);
            let halves = power(first) + power(first + 1);
            assert!((power(node) - halves).abs() < 1e-4, "{node}");
            for half in [first, first + 1] {
                assert_eq!(rows[2 * half + 1][3].to_bits() as usize, node);
            }
        }
    }

    /// Every triangle at one place, and places that halve with each step: the first cannot be
    /// split by place, the second gives the deepest tree.
    #[test]
    fn no_scene_makes_the_tree_too_deep() {
        let same: Vec<_> = (0..500).map(|_| triangle(3.0, 1.0)).collect();
        let halving = |i| triangle(1000.0 * 0.5_f32.powi(i), 4.0_f32.powi(i));
        for mut triangles in [same, (0..60).map(halving).collect()] {
            let rows = glow_table(&mut triangles);
            for triangle in &triangles {
                let above = |&node: &usize| Some(rows[2 * node + 1][3].to_bits() as usize);
                let way = std::iter::successors(Some(triangle.glow as usize), above);
                let depth = way.take(100).position(|node| node == 1);
                assert!(depth.is_some_and(|depth| depth <= 40), "{depth:?}");
            }
        }
    }

    /// The chance that the shader chooses each node from a place (`glow_chance`).
    fn chances(rows: &[Row], place: Vec3) -> Vec<f32> {
        let weight = |node: usize| {
            let [x, y, z, power] = rows[2 * node];
            power / (Vec3::new(x, y, z).distance_squared(place) + rows[2 * node + 1][0])
        };
        let mut chances = vec![1.0; rows.len() / 2];
        for node in 2..chances.len() {
            let above = rows[2 * node + 1][3].to_bits() as usize;
            chances[node] = chances[above] * weight(node) / (weight(node) + weight(node ^ 1));
        }
        chances
    }

    /// What is chosen too rarely counts too much when it is chosen, and the light jumps.
    #[test]
    fn a_small_lamp_is_chosen_about_as_often_as_its_light_asks_for() {
        // Fourteen small boxes along a street, at places without an order.
        let along = |i: usize, by: f32, length: f32| (i as f32 * by).fract() * length;
        let lamp = |i| {
            let across = along(i, 0.381_966, 14.0) - 7.0;
            Vec3::new(
                across,
                along(i, 0.754_878, 3.0) + 2.0,
                along(i, 0.569_84, 40.0),
            )
        };
        let lamps: Vec<Vec3> = (0..14).map(lamp).collect();
        let mut triangles = Vec::new();
        for lamp in &lamps {
            for part in 0..12 {
                let turn = Quat::from_rotation_y(part as f32) * Quat::from_rotation_x(part as f32);
                let corners = [Vec3::X, Vec3::Y, Vec3::Z].map(|c| *lamp + turn * c * 0.1);
                triangles.push(TraceTriangle::new(corners, Vec3::ZERO, Vec3::ONE));
            }
        }
        let rows = glow_table(&mut triangles);
        let mut most = 0.0_f32;
        for i in 0..200 {
            let place = Vec3::new(along(i, 0.618, 14.0) - 7.0, 1.5, along(i, 0.7549, 40.0));
            let chances = chances(&rows, place);
            let light = lamps
                .iter()
                .map(|l| 1.0 / (l.distance_squared(place) + 0.02));
            let all: f32 = light.clone().sum();
            for (light, body) in light.zip(triangles.chunks(12)) {
                let chance: f32 = body.iter().map(|t| chances[t.glow as usize]).sum();
                most = most.max(light / all / chance);
            }
        }
        assert!(most < 2.0, "{most}");
    }

    #[test]
    fn a_scene_without_glow_has_an_empty_table() {
        let mut triangles = vec![triangle(0.0, 0.0)];
        assert_eq!(glow_table(&mut triangles), [[0.0; 4]; 2]);
        assert_eq!(glow_table(&mut []), [[0.0; 4]; 2]);
    }
}
