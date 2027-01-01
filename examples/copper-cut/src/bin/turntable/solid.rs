//! The surfaces of the car, to find what is under the pointer and to keep the eye out.

use vibe_engine::assets::Model;
use vibe_engine::prelude::*;

/// Triangles in one box.
#[derive(Debug, Clone)]
struct Part {
    low: Vec3,
    high: Vec3,
    triangles: Vec<[Vec3; 3]>,
}

/// The triangles of everything that is shown.
#[derive(Debug, Clone, Default)]
pub struct Solid(Vec<Part>);

impl Solid {
    /// Adds the meshes of a model that are seen, at the place `at`.
    pub fn add(&mut self, model: &Model, at: Mat4) {
        for placed in model.placed_meshes() {
            let Some(mesh) = model.meshes.get(placed.mesh_index).filter(|_| placed.seen) else {
                continue;
            };
            let to = at * Mat4::from_cols_array_2d(&placed.transform);
            for part in &mesh.parts {
                let places = part.positions.iter();
                let places: Vec<Vec3> = places
                    .map(|p| to.transform_point3(Vec3::from(*p)))
                    .collect();
                let count = places.len() as u32;
                let order = part.indices.clone().unwrap_or_else(|| (0..count).collect());
                let corner = |at: u32| places.get(at as usize).copied();
                let triangle =
                    |of: &[u32; 3]| Some([corner(of[0])?, corner(of[1])?, corner(of[2])?]);
                self.push(
                    order
                        .as_chunks::<3>()
                        .0
                        .iter()
                        .filter_map(triangle)
                        .collect(),
                );
            }
        }
    }

    fn push(&mut self, triangles: Vec<[Vec3; 3]>) {
        let corners = || triangles.iter().flatten().copied();
        let (Some(low), Some(high)) = (corners().reduce(Vec3::min), corners().reduce(Vec3::max))
        else {
            return;
        };
        self.0.push(Part {
            low,
            high,
            triangles,
        });
    }

    /// Adds the surfaces of another one, moved.
    pub fn add_moved(&mut self, other: &Self, by: Vec3) {
        self.0.extend(other.0.iter().map(|part| {
            let triangles = part.triangles.iter();
            Part {
                low: part.low + by,
                high: part.high + by,
                triangles: triangles.map(|corners| corners.map(|at| at + by)).collect(),
            }
        }));
    }

    /// How far a ray goes until it meets a surface from either side. The direction has a
    /// length of 1.
    pub fn hit(&self, from: Vec3, along: Vec3) -> Option<f32> {
        let parts = self.0.iter().filter(|part| part.is_met(from, along));
        let hits = parts
            .flat_map(|part| &part.triangles)
            .filter_map(|triangle| meets(triangle, from, along));
        hits.min_by(f32::total_cmp)
    }

    /// The number of triangles.
    pub fn triangles(&self) -> usize {
        self.0.iter().map(|part| part.triangles.len()).sum()
    }

    /// A box, for the tests.
    #[cfg(test)]
    pub fn cuboid(low: Vec3, high: Vec3) -> Self {
        let corner = |n: usize| {
            let pick = |bit: usize, a: f32, b: f32| if n >> bit & 1 == 0 { a } else { b };
            Vec3::new(
                pick(0, low.x, high.x),
                pick(1, low.y, high.y),
                pick(2, low.z, high.z),
            )
        };
        let sides = [
            [0, 1, 3, 2],
            [4, 5, 7, 6],
            [0, 1, 5, 4],
            [2, 3, 7, 6],
            [0, 2, 6, 4],
            [1, 3, 7, 5],
        ];
        let halves = sides.iter().flat_map(|[a, b, c, d]| {
            [[*a, *b, *c], [*a, *c, *d]].map(|corners| corners.map(corner))
        });
        let mut solid = Self::default();
        solid.push(halves.collect());
        solid
    }
}

impl Part {
    /// Whether a ray goes through the box.
    fn is_met(&self, from: Vec3, along: Vec3) -> bool {
        let inverse = along.recip();
        let (a, b) = ((self.low - from) * inverse, (self.high - from) * inverse);
        let enters = a.min(b).max_element();
        let leaves = a.max(b).min_element();
        leaves >= enters.max(0.0)
    }
}

/// How far along a ray a triangle is, if the ray meets it.
fn meets([a, b, c]: &[Vec3; 3], from: Vec3, along: Vec3) -> Option<f32> {
    let (up, side) = (*b - *a, *c - *a);
    let across = along.cross(side);
    let size = up.dot(across);
    if size.abs() < 1e-12 {
        return None;
    }
    let out = from - *a;
    let first = out.dot(across) / size;
    let turned = out.cross(up);
    let second = along.dot(turned) / size;
    let far = side.dot(turned) / size;
    let is_in = first >= 0.0 && second >= 0.0 && first + second <= 1.0;
    (is_in && far > 0.0).then_some(far)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ray_meets_the_nearest_surface_and_none_beside_the_car() {
        let solid = Solid::cuboid(Vec3::new(-1.0, 0.0, -2.0), Vec3::new(1.0, 1.0, 2.0));
        assert_eq!(solid.triangles(), 12);
        let from_left = solid.hit(Vec3::new(5.0, 0.5, 0.3), Vec3::NEG_X);
        assert!((from_left.expect("a hit") - 4.0).abs() < 1e-5);
        // From inside it is the wall ahead.
        let inside = solid.hit(Vec3::new(0.0, 0.5, 0.3), Vec3::X);
        assert!((inside.expect("a hit") - 1.0).abs() < 1e-5);
        assert_eq!(solid.hit(Vec3::new(5.0, 1.5, 0.3), Vec3::NEG_X), None);
        assert_eq!(solid.hit(Vec3::new(5.0, 0.5, 0.3), Vec3::X), None);
    }
}
