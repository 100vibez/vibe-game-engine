//! What stands between a place and the sky.

use glam::Vec3;

use crate::gi::{Bvh, TraceTriangle};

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

    /// Follows a ray as far as `reach`.
    pub(super) fn follow(&self, origin: Vec3, direction: Vec3, reach: f32) -> Way {
        let mut way = Way {
            open: 1.0,
            from_inside: false,
            wall: None,
        };
        if self.tree.nodes.is_empty() {
            return way;
        }
        let inverse = direction.recip();
        let mut nearest: Option<(Hit, &TraceTriangle)> = None;
        let mut wall = reach;
        // One box waits for each level of the tree at the most.
        let mut waiting = [0_u32; 64];
        let mut count = 1;
        while count > 0 {
            count -= 1;
            let node = &self.tree.nodes[waiting[count] as usize];
            let a = (Vec3::from(node.min) - origin) * inverse;
            let b = (Vec3::from(node.max) - origin) * inverse;
            let near = a.min(b).max_element().max(0.0);
            if near > a.max(b).min_element() || near > wall {
                continue;
            }
            if node.count == 0 {
                waiting[count] = node.first;
                waiting[count + 1] = node.first + 1;
                count += 2;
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
        }
        if let Some((hit, triangle)) = nearest {
            way.from_inside = hit.is_back;
            let through = std::mem::replace(&mut way.open, 0.0);
            way.wall = Some(Wall::of(triangle, direction, (hit.distance, through)));
        }
        way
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
