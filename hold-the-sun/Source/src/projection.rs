//! Central projection of a transformed convex part onto a bounded receiver.
use glam::{Mat4, Vec2, Vec3};

mod finite;

/// Receiver origin and orthonormal in-plane axes. Their cross product points toward the light.
#[derive(Clone, Copy, Debug)]
pub struct Receiver {
    pub origin: Vec3,
    pub across: Vec3,
    pub along: Vec3,
    pub min: Vec2,
    pub max: Vec2,
}

impl Receiver {
    /// Coordinates on this plane.
    pub fn local(self, world: Vec3) -> Vec2 {
        let v = world - self.origin;
        Vec2::new(v.dot(self.across), v.dot(self.along))
    }
    /// World position of a point on the receiver.
    pub fn world(self, point: Vec2) -> Vec3 {
        self.origin + self.across * point.x + self.along * point.y
    }
}

/// A convex body is the hull of its local vertices. Only marked bodies cast walkable shadows.
pub struct Part<'a> {
    pub marked: bool,
    pub transform: Mat4,
    pub vertices: &'a [Vec3],
}

/// Vertices of a unit box centred at the origin.
pub fn box_vertices() -> [Vec3; 8] {
    std::array::from_fn(|i| {
        let side = |bit| if i & bit == 0 { -0.5 } else { 0.5 };
        Vec3::new(side(1), side(2), side(4))
    })
}

/// A convex footprint, in counterclockwise receiver coordinates.
#[derive(Clone, Debug, PartialEq)]
pub struct Path(pub Vec<Vec2>);

impl Path {
    /// Keep a stationary, approximately circular part of the footprint beneath the feet.
    pub fn underfoot(&self, centre: Vec2, radius: f32) -> Self {
        let mut points = self.0.clone();
        let sides = 24;
        let apothem = radius * (std::f32::consts::PI / sides as f32).cos();
        for index in 0..sides {
            let normal = Vec2::from_angle(std::f32::consts::TAU * index as f32 / sides as f32);
            points = cut(&points, normal, normal.dot(centre) + apothem);
        }
        Self(points)
    }

    /// The point is inside all oriented polygon edges.
    pub fn contains(&self, p: Vec2) -> bool {
        self.0
            .iter()
            .zip(self.0.iter().cycle().skip(1))
            .all(|(&a, &b)| (b - a).perp_dot(p - a) >= -1e-6)
    }
}

fn cut(points: &[Vec2], n: Vec2, limit: f32) -> Vec<Vec2> {
    let mut result = Vec::new();
    for (&a, &b) in points.iter().zip(points.iter().cycle().skip(1)) {
        let (da, db) = (a.dot(n) - limit, b.dot(n) - limit);
        if da <= 0.0 {
            result.push(a);
        }
        if da * db < 0.0 {
            result.push(a.lerp(b, da / (da - db)));
        }
    }
    result
}

/// Include intersections with both slab boundaries. Chords through the interior add only
/// interior points; all actual edges are included without requiring an indexed mesh.
fn in_slab(vertices: &[Vec3], height: f32) -> Vec<Vec3> {
    let mut points: Vec<_> = vertices
        .iter()
        .copied()
        .filter(|v| (0.0..=height).contains(&v.z))
        .collect();
    for (a, b) in pairs(vertices) {
        for z in [0.0, height] {
            if (a.z - z) * (b.z - z) < 0.0 {
                points.push(a.lerp(b, (z - a.z) / (b.z - a.z)).with_z(z));
            }
        }
    }
    points
}

/// Project every vertex in homogeneous coordinates. Points level with the light have zero
/// weight: their rays bound an unbounded footprint, clipped by the finite receiver below.
pub fn project(part: &Part<'_>, light: Vec3, plane: Receiver) -> Option<Path> {
    let normal = plane.across.cross(plane.along);
    let height = (light - plane.origin).dot(normal);
    if !part.marked || height <= 0.0 {
        return None;
    }
    let vertices: Vec<_> = part
        .vertices
        .iter()
        .map(|&v| {
            let p = part.transform.transform_point3(v);
            plane.local(p).extend((p - plane.origin).dot(normal))
        })
        .collect();
    if vertices.iter().all(|v| v.z >= 0.0 && height - v.z > 1e-5) {
        let points = vertices
            .iter()
            .map(|v| (height * v.truncate() - v.z * plane.local(light)) / (height - v.z))
            .collect();
        return finite::footprint(points, plane);
    }
    let rays: Vec<_> = in_slab(&vertices, height)
        .into_iter()
        .map(|v| (height * v.truncate() - v.z * plane.local(light)).extend(height - v.z))
        .collect();
    if !rays.iter().any(|r| r.z > 0.0) {
        return None;
    }
    let (a, b) = (plane.min, plane.max);
    let mut points = vec![a, Vec2::new(b.x, a.y), b, Vec2::new(a.x, b.y)];
    // The lines through pairs supporting the hull bound the projected silhouette.
    for (a, b) in pairs(&rays) {
        let Some((n, limit)) = support(a.cross(b), &rays) else {
            continue;
        };
        points = cut(&points, n, limit);
        if points.len() < 3 {
            return None;
        }
    }
    let area: f32 = points
        .iter()
        .zip(points.iter().cycle().skip(1))
        .map(|(&a, &b)| a.perp_dot(b))
        .sum();
    (area > 1e-6).then_some(Path(points))
}

fn support(line: Vec3, rays: &[Vec3]) -> Option<(Vec2, f32)> {
    let length = line.truncate().length();
    if length < 1e-7 {
        return None;
    }
    let line = line / length;
    let (low, high) = rays
        .iter()
        .map(|r| line.dot(*r))
        .fold((f32::MAX, f32::MIN), |(lo, hi), v| (lo.min(v), hi.max(v)));
    if low >= -1e-5 && high > 1e-5 {
        Some((-line.truncate(), line.z))
    } else if high <= 1e-5 && low < -1e-5 {
        Some((line.truncate(), -line.z))
    } else {
        None
    }
}

fn pairs(vertices: &[Vec3]) -> impl Iterator<Item = (Vec3, Vec3)> + '_ {
    vertices
        .iter()
        .enumerate()
        .flat_map(|(i, &a)| vertices[..i].iter().map(move |&b| (a, b)))
}
