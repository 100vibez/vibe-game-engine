//! Edges and profiles of the actual scaled 3D collision shape, for editor inspection.
use glam::Vec3;
use std::collections::BTreeSet;

use crate::components::{Collider, ColliderShape};
use crate::rapier::geometry::SharedShape;

impl Collider {
    /// Lines of the collision shape in its own axes after applying the entity's scale.
    /// The caller applies the collider's placed rotation and translation. A model must
    /// already have been cooked. Returns no wire for invalid or unavailable geometry.
    #[must_use]
    pub fn wire_edges(&self, scale: Vec3) -> Option<Vec<[Vec3; 2]>> {
        if !scale.is_finite() || scale.abs().min_element() <= 0. || !valid(&self.shape) {
            return None;
        }
        let shape = crate::shape::build_plain(&self.shape, scale)?;
        edges(&shape)
    }
}

fn valid(shape: &ColliderShape) -> bool {
    let positive = |v: f32| v.is_finite() && v > 0.;
    let points_valid = |points: &[Vec3]| points.iter().all(|p| p.is_finite());
    match shape {
        ColliderShape::Box { half_extents } => {
            half_extents.is_finite() && half_extents.min_element() > 0.
        }
        ColliderShape::Sphere { radius } => positive(*radius),
        ColliderShape::Capsule {
            half_height,
            radius,
        } => half_height.is_finite() && *half_height >= 0. && positive(*radius),
        ColliderShape::Cylinder {
            half_height,
            radius,
        }
        | ColliderShape::Cone {
            half_height,
            radius,
        } => positive(*half_height) && positive(*radius),
        ColliderShape::ConvexHull { points } => points.len() >= 4 && points_valid(points),
        ColliderShape::TriMesh { vertices, indices }
        | ColliderShape::TriMeshAsGiven { vertices, indices } => {
            !indices.is_empty() && points_valid(vertices)
        }
        ColliderShape::ModelTriMesh(_) | ColliderShape::ModelConvexHull(_) => true,
    }
}

fn edges(shape: &SharedShape) -> Option<Vec<[Vec3; 2]>> {
    if let Some(cube) = shape.as_cuboid() {
        return Some(box_edges(cube.half_extents));
    }
    if let Some(ball) = shape.as_ball() {
        return Some(round_edges(ball.radius, 0.));
    }
    if let Some(capsule) = shape.as_capsule() {
        return Some(round_edges(
            capsule.radius,
            capsule.segment.a.distance(capsule.segment.b) * 0.5,
        ));
    }
    if let Some(cylinder) = shape.as_cylinder() {
        return Some(tube_edges(cylinder.radius, cylinder.half_height, false));
    }
    if let Some(cone) = shape.as_cone() {
        return Some(tube_edges(cone.radius, cone.half_height, true));
    }
    if let Some(hull) = shape.as_convex_polyhedron() {
        let points = hull.points();
        return Some(
            hull.edges()
                .iter()
                .map(|edge| edge.vertices.map(|i| points[i as usize]))
                .collect(),
        );
    }
    let mesh = shape.as_trimesh()?;
    let edges: BTreeSet<_> = mesh
        .indices()
        .iter()
        .flat_map(|&[a, b, c]| [[a, b], [b, c], [c, a]].map(|[a, b]| [a.min(b), a.max(b)]))
        .collect();
    Some(
        edges
            .into_iter()
            .map(|edge| edge.map(|i| mesh.vertices()[i as usize]))
            .collect(),
    )
}

fn box_edges(half: Vec3) -> Vec<[Vec3; 2]> {
    let point = |i| {
        Vec3::new(
            if i & 1 == 0 { -half.x } else { half.x },
            if i & 2 == 0 { -half.y } else { half.y },
            if i & 4 == 0 { -half.z } else { half.z },
        )
    };
    let mut edges = Vec::new();
    for i in 0..8 {
        for bit in [1, 2, 4] {
            if i & bit == 0 {
                edges.push([point(i), point(i | bit)]);
            }
        }
    }
    edges
}

const SIDES: usize = 32;

fn circle(edges: &mut Vec<[Vec3; 2]>, position: Vec3, x: Vec3, y: Vec3) {
    let point = |i: usize| {
        let angle = std::f32::consts::TAU * i as f32 / SIDES as f32;
        position + x * angle.cos() + y * angle.sin()
    };
    edges.extend((0..SIDES).map(|i| [point(i), point(i + 1)]));
}

// Two vertical profiles, with the cylindrical side between the caps, and horizontal rims.
fn round_edges(radius: f32, height: f32) -> Vec<[Vec3; 2]> {
    let mut edges = Vec::new();
    circle(
        &mut edges,
        Vec3::Y * height,
        Vec3::X * radius,
        Vec3::Z * radius,
    );
    if height > 0. {
        circle(
            &mut edges,
            Vec3::NEG_Y * height,
            Vec3::X * radius,
            Vec3::Z * radius,
        );
    }
    for across in [Vec3::X, Vec3::Z] {
        for sign in [-1., 1.] {
            let at = |i: usize| {
                let angle = std::f32::consts::PI * i as f32 / (SIDES / 2) as f32;
                across * (radius * angle.cos()) + Vec3::Y * (sign * (height + radius * angle.sin()))
            };
            edges.extend((0..SIDES / 2).map(|i| [at(i), at(i + 1)]));
        }
        for sign in [-1., 1.] {
            let edge = across * (radius * sign);
            edges.push([edge + Vec3::Y * height, edge - Vec3::Y * height]);
        }
    }
    edges
}

fn tube_edges(radius: f32, height: f32, cone: bool) -> Vec<[Vec3; 2]> {
    let mut edges = Vec::new();
    let bottom = Vec3::NEG_Y * height;
    let top = Vec3::Y * height;
    circle(&mut edges, bottom, Vec3::X * radius, Vec3::Z * radius);
    if !cone {
        circle(&mut edges, top, Vec3::X * radius, Vec3::Z * radius);
    }
    for axis in [Vec3::X, Vec3::Z, Vec3::NEG_X, Vec3::NEG_Z] {
        let side = axis * radius;
        edges.push([bottom + side, if cone { top } else { top + side }]);
    }
    edges
}
