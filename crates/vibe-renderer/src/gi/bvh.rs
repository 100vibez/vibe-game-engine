//! A tree of boxes around triangles, for finding what a ray hits.

use bytemuck::{Pod, Zeroable};
use glam::Vec3;

/// Triangles of a leaf, if splitting it does not pay.
const LEAF_TRIANGLES: usize = 4;
/// Places at which a split is tried, along each axis.
const BINS: usize = 12;
/// Levels of the tree. The shader has a stack of this size.
const MAX_DEPTH: usize = 30;

/// A triangle as the shader reads it.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct TraceTriangle {
    /// One corner.
    pub corner: [f32; 3],
    /// Colour of the surface, with 8 bits for each channel.
    pub albedo: u32,
    /// From the corner to the second one.
    pub edge1: [f32; 3],
    /// Instance in the exact ray scene (zero for probe proxies).
    pub instance: u32,
    /// From the corner to the third one.
    pub edge2: [f32; 3],
    /// Original triangle within that instance (zero for probe proxies).
    pub primitive: u32,
    /// Light that the surface sends out.
    pub emissive: [f32; 3],
    pub _padding3: u32,
}

impl TraceTriangle {
    #[must_use]
    pub fn new([a, b, c]: [Vec3; 3], albedo: Vec3, emissive: Vec3) -> Self {
        let colour = albedo.clamp(Vec3::ZERO, Vec3::ONE) * 255.0;
        let [r, g, b8] = colour.round().to_array().map(|v| v as u32);
        Self {
            corner: a.to_array(),
            albedo: r | g << 8 | b8 << 16,
            edge1: (b - a).to_array(),
            instance: 0,
            edge2: (c - a).to_array(),
            primitive: 0,
            emissive: emissive.to_array(),
            _padding3: 0,
        }
    }

    fn bounds(&self) -> Aabb {
        let a = Vec3::from(self.corner);
        let (b, c) = (a + Vec3::from(self.edge1), a + Vec3::from(self.edge2));
        Aabb {
            min: a.min(b).min(c),
            max: a.max(b).max(c),
        }
    }
}

/// A box of the tree as the shader reads it.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Pod, Zeroable)]
pub struct BvhNode {
    pub min: [f32; 3],
    /// The first of two boxes inside, or the first triangle of a leaf.
    pub first: u32,
    pub max: [f32; 3],
    /// Number of triangles, or 0 if there are boxes inside.
    pub count: u32,
}

#[derive(Debug, Clone, Copy)]
struct Aabb {
    min: Vec3,
    max: Vec3,
}

impl Aabb {
    const EMPTY: Self = Self {
        min: Vec3::MAX,
        max: Vec3::MIN,
    };

    fn join(self, other: Self) -> Self {
        Self {
            min: self.min.min(other.min),
            max: self.max.max(other.max),
        }
    }

    /// Half of the surface. Rays hit a box as often as it is large.
    fn area(&self) -> f32 {
        let size = (self.max - self.min).max(Vec3::ZERO);
        size.x * size.y + size.y * size.z + size.z * size.x
    }
}

/// The tree and the triangles in its order.
#[derive(Debug, Clone, Default)]
pub struct Bvh {
    pub nodes: Vec<BvhNode>,
    pub triangles: Vec<TraceTriangle>,
}

/// Triangles that still have to be put into the tree.
struct Work {
    node: usize,
    first: usize,
    end: usize,
    depth: usize,
}

impl Bvh {
    /// Builds the tree. Splits are chosen so that rays have little to do (surface area
    /// heuristic with bins, Wald 2007).
    #[must_use]
    pub fn new(triangles: Vec<TraceTriangle>) -> Self {
        if triangles.is_empty() {
            return Self::default();
        }
        let mut items: Vec<(Aabb, u32)> = (0..)
            .zip(&triangles)
            .map(|(index, triangle)| (triangle.bounds(), index))
            .collect();
        let mut nodes = vec![BvhNode::zeroed()];
        let mut open = vec![Work {
            node: 0,
            first: 0,
            end: items.len(),
            depth: 1,
        }];
        while let Some(work) = open.pop() {
            let part = &mut items[work.first..work.end];
            let bounds = part.iter().fold(Aabb::EMPTY, |all, item| all.join(item.0));
            let split = if work.depth < MAX_DEPTH {
                split(part, &bounds)
            } else {
                None
            };
            let (first, count) = match split {
                None => (work.first, part.len()),
                Some(middle) => {
                    let children = nodes.len();
                    nodes.extend([BvhNode::zeroed(); 2]);
                    let middle = work.first + middle;
                    let depth = work.depth + 1;
                    open.push(Work {
                        node: children,
                        first: work.first,
                        end: middle,
                        depth,
                    });
                    open.push(Work {
                        node: children + 1,
                        first: middle,
                        end: work.end,
                        depth,
                    });
                    (children, 0)
                }
            };
            nodes[work.node] = BvhNode {
                min: bounds.min.to_array(),
                first: first as u32,
                max: bounds.max.to_array(),
                count: count as u32,
            };
        }
        let triangles = items.iter().map(|(_, i)| triangles[*i as usize]).collect();
        Self { nodes, triangles }
    }

    /// The corners of a box around all triangles.
    #[must_use]
    pub fn corners(&self) -> Option<(Vec3, Vec3)> {
        let all = self.nodes.first()?;
        Some((Vec3::from(all.min), Vec3::from(all.max)))
    }
}

fn middle(item: &(Aabb, u32)) -> Vec3 {
    (item.0.min + item.0.max) * 0.5
}

/// Sorts the items into two groups, and returns the size of the first. Returns nothing
/// if it is better to leave them together.
fn split(items: &mut [(Aabb, u32)], bounds: &Aabb) -> Option<usize> {
    if items.len() <= 1 {
        return None;
    }
    let min = items.iter().map(middle).fold(Vec3::MAX, Vec3::min);
    let max = items.iter().map(middle).fold(Vec3::MIN, Vec3::max);
    let size = max - min;
    let bin_of = |item: &(Aabb, u32), axis: usize| {
        let place = (middle(item)[axis] - min[axis]) / size[axis];
        ((place * BINS as f32) as usize).min(BINS - 1)
    };

    let mut best = (f32::MAX, 0, 0);
    for axis in (0..3).filter(|axis| size[*axis] > 1e-6) {
        let mut bins = [(Aabb::EMPTY, 0_usize); BINS];
        for item in items.iter() {
            let bin = &mut bins[bin_of(item, axis)];
            bin.0 = bin.0.join(item.0);
            bin.1 += 1;
        }
        // Cost of everything behind each border, and then of what is before it.
        let mut behind = [0.0; BINS];
        let mut side = (Aabb::EMPTY, 0);
        for i in (1..BINS).rev() {
            side = (side.0.join(bins[i].0), side.1 + bins[i].1);
            behind[i] = cost(&side);
        }
        side = (Aabb::EMPTY, 0);
        for i in 1..BINS {
            side = (side.0.join(bins[i - 1].0), side.1 + bins[i - 1].1);
            let total = cost(&side) + behind[i];
            if side.1 > 0 && side.1 < items.len() && total < best.0 {
                best = (total, axis, i);
            }
        }
    }
    let (best_cost, axis, border) = best;
    let leaf_cost = bounds.area() * items.len() as f32;
    if best_cost == f32::MAX {
        // All are at the same place.
        return (items.len() > LEAF_TRIANGLES).then_some(items.len() / 2);
    }
    if items.len() <= LEAF_TRIANGLES && best_cost + bounds.area() >= leaf_cost {
        return None;
    }
    let mut first = 0;
    for i in 0..items.len() {
        if bin_of(&items[i], axis) < border {
            items.swap(first, i);
            first += 1;
        }
    }
    Some(first)
}

fn cost((bounds, count): &(Aabb, usize)) -> f32 {
    if *count == 0 {
        0.0
    } else {
        bounds.area() * *count as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Distance to a triangle, as the shader computes it (Möller and Trumbore 1997).
    fn hit(triangle: &TraceTriangle, origin: Vec3, direction: Vec3) -> Option<f32> {
        let (e1, e2) = (Vec3::from(triangle.edge1), Vec3::from(triangle.edge2));
        let p = direction.cross(e2);
        let det = e1.dot(p);
        if det.abs() < 1e-12 {
            return None;
        }
        let s = (origin - Vec3::from(triangle.corner)) / det;
        let u = s.dot(p);
        let q = s.cross(e1);
        let (v, t) = (direction.dot(q), e2.dot(q));
        (u >= 0.0 && v >= 0.0 && u + v <= 1.0 && t > 0.0).then_some(t)
    }

    /// The closest hit, through the tree.
    fn trace(bvh: &Bvh, origin: Vec3, direction: Vec3) -> Option<f32> {
        let mut closest = f32::MAX;
        let mut open = vec![0_usize];
        while let Some(index) = open.pop() {
            let node = &bvh.nodes[index];
            let a = (Vec3::from(node.min) - origin) / direction;
            let b = (Vec3::from(node.max) - origin) / direction;
            let near = a.min(b).max_element().max(0.0);
            if near > a.max(b).min_element() || near > closest {
                continue;
            }
            let first = node.first as usize;
            if node.count == 0 {
                open.extend([first, first + 1]);
                continue;
            }
            for triangle in &bvh.triangles[first..first + node.count as usize] {
                closest = closest.min(hit(triangle, origin, direction).unwrap_or(f32::MAX));
            }
        }
        (closest < f32::MAX).then_some(closest)
    }

    /// Numbers that look random, from -1 to 1.
    fn noise(i: usize) -> f32 {
        let x = (i as f32 * 12.9898).sin() * 43_758.547;
        (x - x.floor()) * 2.0 - 1.0
    }

    fn point(i: usize) -> Vec3 {
        Vec3::new(noise(i * 3), noise(i * 3 + 1), noise(i * 3 + 2))
    }

    #[test]
    fn the_tree_finds_the_same_hits_as_all_triangles() {
        let triangles: Vec<_> = (0..2_000)
            .map(|i| {
                let place = point(i) * 10.0;
                let corners = [0, 1, 2].map(|k| place + point(i * 7 + k + 5_000) * 0.8);
                TraceTriangle::new(corners, Vec3::ONE, Vec3::ZERO)
            })
            .collect();
        let bvh = Bvh::new(triangles.clone());
        assert_eq!(bvh.triangles.len(), triangles.len());
        let mut hits = 0;
        for i in 0..500 {
            let origin = point(i + 20_000) * 12.0;
            let direction = point(i + 30_000).normalize();
            let all = triangles.iter().filter_map(|t| hit(t, origin, direction));
            let expected = all.reduce(f32::min);
            let found = trace(&bvh, origin, direction);
            hits += usize::from(found.is_some());
            assert_eq!(found, expected, "ray {i}");
        }
        assert!(hits > 100, "only {hits} rays hit something");
    }

    #[test]
    fn the_tree_is_not_deeper_than_the_stack_of_the_shader() {
        // Triangles in a line whose distances grow fast are the worst case.
        let triangles: Vec<_> = (0..200)
            .map(|i| {
                let x = 1.3_f32.powi(i);
                let corners = [Vec3::X * x, Vec3::X * x + Vec3::Y, Vec3::X * x + Vec3::Z];
                TraceTriangle::new(corners, Vec3::ONE, Vec3::ZERO)
            })
            .collect();
        let bvh = Bvh::new(triangles);
        let mut open = vec![(0_usize, 1)];
        while let Some((index, depth)) = open.pop() {
            assert!(depth <= MAX_DEPTH);
            let node = &bvh.nodes[index];
            if node.count == 0 {
                let first = node.first as usize;
                open.extend([(first, depth + 1), (first + 1, depth + 1)]);
            }
        }
    }

    #[test]
    fn colours_keep_their_channels() {
        let corners = [Vec3::ZERO, Vec3::X, Vec3::Y];
        let triangle = TraceTriangle::new(corners, Vec3::new(1.0, 0.5, 0.0), Vec3::ZERO);
        assert_eq!(triangle.albedo, 255 | 128 << 8);
    }
}
