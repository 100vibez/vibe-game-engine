//! What stands between a place and the sky.

use glam::Vec3;

use crate::gi::{Bvh, BvhNode, TraceTriangle};

/// A triangle that hides the sky.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Occluder {
    pub corners: [Vec3; 3],
    /// The part of the light that it holds back: 1 for a wall, and for a card of leaves the part
    /// of its picture that the mask keeps.
    pub cover: f32,
}

/// Triangles in a tree, for rays on the processor.
#[derive(Debug, Clone, Default)]
pub struct Occluders {
    tree: Bvh,
    /// By the place of the triangle in the tree.
    covers: Vec<f32>,
}

/// What a ray finds on its way to the sky.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Way {
    /// The part of the light that comes through.
    pub open: f32,
    /// Whether the nearest wall was hit from behind: the ray began inside of something.
    pub from_inside: bool,
    /// The nearest wall.
    pub wall: Option<Wall>,
}

/// Where a ray ends, and what is there.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Wall {
    pub distance: f32,
    /// The part of the light that comes through what is in front of the wall. What is behind it is
    /// not told apart, so it can be too small.
    pub through: f32,
    /// Its normal, towards the side that the ray comes from.
    pub normal: Vec3,
    /// Its colour.
    pub albedo: Vec3,
}

impl Occluders {
    /// The tree of these triangles, which are white. The same triangles in the same order make the same tree.
    #[must_use]
    pub fn new(occluders: impl IntoIterator<Item = Occluder>) -> Self {
        let mut covers = Vec::new();
        let triangles = (0..).zip(occluders).map(|(number, occluder)| {
            covers.push(occluder.cover.clamp(0.0, 1.0));
            TraceTriangle {
                instance: number,
                ..TraceTriangle::new(occluder.corners, Vec3::ONE, Vec3::ZERO)
            }
        });
        let tree = Bvh::new(triangles.collect());
        let of_triangle = |triangle: &TraceTriangle| covers[triangle.instance as usize];
        let covers = tree.triangles.iter().map(of_triangle).collect();
        Self { tree, covers }
    }

    /// The tree of the objects of a scene, whose triangles have the number of their object. `covers`
    /// is the part of the light that each object holds back.
    pub(crate) fn of_objects(triangles: Vec<TraceTriangle>, covers: &[f32]) -> Self {
        let tree = Bvh::new(triangles);
        let cover = |triangle: &TraceTriangle| covers[triangle.instance as usize];
        let covers = tree.triangles.iter().map(cover).collect();
        Self { tree, covers }
    }

    /// Whether a triangle is in a box, or so close that its plane goes through it.
    pub(super) fn is_near(&self, from: Vec3, to: Vec3) -> bool {
        let is_apart = |min: Vec3, max: Vec3| min.cmpgt(to).any() || max.cmplt(from).any();
        let mut waiting = vec![0_u32];
        while let Some(index) = waiting.pop() {
            let Some(node) = self.tree.nodes.get(index as usize) else {
                return false;
            };
            if is_apart(node.min.into(), node.max.into()) {
                continue;
            }
            if node.count == 0 {
                waiting.extend([node.first, node.first + 1]);
                continue;
            }
            let triangles = node.first as usize..(node.first + node.count) as usize;
            let is_in = |triangle: &TraceTriangle| {
                let a = Vec3::from(triangle.corner);
                let (e1, e2) = (Vec3::from(triangle.edge1), Vec3::from(triangle.edge2));
                let (b, c) = (a + e1, a + e2);
                let normal = e1.cross(e2);
                let far = normal.dot((from + to) / 2.0 - a).abs();
                let is_cut = far <= normal.abs().dot((to - from) / 2.0);
                is_cut && !is_apart(a.min(b).min(c), a.max(b).max(c))
            };
            if self.tree.triangles[triangles].iter().any(is_in) {
                return true;
            }
        }
        false
    }

    /// The part of the light that comes along a ray, which ends at the first wall that is found.
    pub(super) fn light_along(&self, origin: Vec3, direction: Vec3, reach: f32) -> f32 {
        self.search(origin, direction, reach, true).open
    }

    /// Follows a ray to its nearest wall, or as far as `reach`.
    pub(super) fn follow(&self, origin: Vec3, direction: Vec3, reach: f32) -> Way {
        self.search(origin, direction, reach, false)
    }

    /// With `takes_any` it ends at any wall, else at the nearest.
    fn search(&self, origin: Vec3, direction: Vec3, reach: f32, takes_any: bool) -> Way {
        let mut way = Way {
            open: 1.0,
            from_inside: false,
            wall: None,
        };
        if self.tree.nodes.is_empty() {
            return way;
        }
        let ray = Ray {
            origin,
            inverse: direction.recip(),
        };
        let mut nearest: Option<(Hit, &TraceTriangle)> = None;
        let mut wall = reach;
        let mut waiting = Waiting::default();
        waiting.push(0, ray.entry(&self.tree.nodes[0]));
        while let Some((index, near)) = waiting.pop() {
            if near > wall {
                continue;
            }
            let node = &self.tree.nodes[index as usize];
            if node.count == 0 {
                let entry = |child: u32| ray.entry(&self.tree.nodes[child as usize]);
                waiting.push_both(node.first, [0, 1].map(|side| entry(node.first + side)));
                continue;
            }
            let triangles = node.first as usize..(node.first + node.count) as usize;
            let covers = &self.covers[triangles.clone()];
            for (triangle, cover) in self.tree.triangles[triangles].iter().zip(covers) {
                let hit = hit(triangle, origin, direction).filter(|hit| hit.distance < wall);
                let (is_wall, is_hit) = (*cover >= 1.0, hit.is_some());
                way.open *= 1.0 - cover * f32::from(is_hit && !is_wall);
                nearest = hit
                    .filter(|_| is_wall)
                    .map(|hit| (hit, triangle))
                    .or(nearest);
                wall = nearest.as_ref().map_or(reach, |(hit, _)| hit.distance);
            }
            if takes_any && nearest.is_some() {
                break;
            }
        }
        if let Some((hit, triangle)) = nearest {
            way.from_inside = hit.is_back;
            let through = std::mem::replace(&mut way.open, 0.0);
            way.wall = Some(Wall::of(triangle, direction, (hit.distance, through)));
        }
        way
    }
}

/// A ray, prepared for boxes.
struct Ray {
    origin: Vec3,
    inverse: Vec3,
}

impl Ray {
    /// How far away the ray enters the box of a node, or `None` if it does not.
    fn entry(&self, node: &BvhNode) -> Option<f32> {
        let a = (Vec3::from(node.min) - self.origin) * self.inverse;
        let b = (Vec3::from(node.max) - self.origin) * self.inverse;
        let near = a.min(b).max_element().max(0.0);
        (near <= a.max(b).min_element()).then_some(near)
    }
}

/// The nodes that a ray has still to visit, each with how far away it enters them. One waits for
/// each level of the tree at the most.
struct Waiting {
    nodes: [(u32, f32); 64],
    count: usize,
}

impl Default for Waiting {
    fn default() -> Self {
        Self {
            nodes: [(0, 0.0); 64],
            count: 0,
        }
    }
}

impl Waiting {
    fn push(&mut self, node: u32, entry: Option<f32>) {
        if let Some(near) = entry {
            self.nodes[self.count] = (node, near);
            self.count += 1;
        }
    }

    /// Two nodes beside one another. The nearer one is taken first, so that its wall hides what is
    /// in the other.
    fn push_both(&mut self, first: u32, [a, b]: [Option<f32>; 2]) {
        let far = |entry: Option<f32>| entry.unwrap_or(f32::INFINITY);
        if far(a) < far(b) {
            self.push(first + 1, b);
            self.push(first, a);
        } else {
            self.push(first, a);
            self.push(first + 1, b);
        }
    }

    fn pop(&mut self) -> Option<(u32, f32)> {
        self.count = self.count.checked_sub(1)?;
        Some(self.nodes[self.count])
    }
}

impl Wall {
    fn of(triangle: &TraceTriangle, ray: Vec3, (distance, through): (f32, f32)) -> Self {
        let across = Vec3::from(triangle.edge1).cross(triangle.edge2.into());
        let normal = across.normalize_or_zero();
        let side = if normal.dot(ray) > 0.0 { -1.0 } else { 1.0 };
        let [r, g, b, _] = triangle.albedo.to_le_bytes();
        Self {
            distance,
            through,
            normal: normal * side,
            albedo: Vec3::new(r.into(), g.into(), b.into()) / 255.0,
        }
    }
}

struct Hit {
    distance: f32,
    is_back: bool,
}

/// Where a ray meets a triangle (Möller and Trumbore 1997).
fn hit(triangle: &TraceTriangle, origin: Vec3, direction: Vec3) -> Option<Hit> {
    let (e1, e2) = (Vec3::from(triangle.edge1), Vec3::from(triangle.edge2));
    let p = direction.cross(e2);
    let det = e1.dot(p);
    if det.abs() < 1e-12 {
        return None;
    }
    let s = (origin - Vec3::from(triangle.corner)) / det;
    let u = s.dot(p);
    let q = s.cross(e1);
    let (v, distance) = (direction.dot(q), e2.dot(q));
    let is_met = u >= 0.0 && v >= 0.0 && u + v <= 1.0 && distance > 0.0;
    is_met.then_some(Hit {
        distance,
        is_back: det < 0.0,
    })
}
