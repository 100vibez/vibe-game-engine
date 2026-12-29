//! The things that the blocks are made for, and what changed among them.

use std::collections::HashMap;
use std::sync::Arc;

use glam::{Mat4, Vec3};

use crate::gi::{detailed_triangles, ProxyMesh, TraceObject};
use crate::objects::ObjectTable;
use crate::sky_openness::Occluders;

/// All of an object that a block can depend on. Its glow is not in a block.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct Look {
    /// Where its mesh is in memory. [`Alike::mesh`] keeps another one from getting this place.
    mesh: usize,
    /// How many triangles of the mesh the rays meet.
    triangles: usize,
    /// Its transform and its cover, by their bits.
    place: [u32; 16],
    cover: u32,
    colour: u32,
}

/// The objects that look the same and are at the same place.
#[derive(Debug, Clone)]
struct Alike {
    /// Two cards with holes let less light through than one.
    count: usize,
    /// The corners of their box in the world.
    corners: [Vec3; 2],
    /// Kept so that its place in memory stays its own.
    #[allow(dead_code, reason = "it is held, not read")]
    mesh: Arc<ProxyMesh>,
}

/// The objects of a scene.
#[derive(Debug, Default)]
pub(super) struct Known(HashMap<Look, Alike>);

/// The things of a scene, prepared for rays.
pub(super) struct Prepared {
    pub occluders: Arc<Occluders>,
    pub known: Known,
}

/// What is needed to prepare the scene of a table on a thread.
pub(super) fn to_prepare(table: &ObjectTable) -> impl FnOnce() -> Prepared + Send + 'static {
    let (triangles, counts) = detailed_triangles(table.trace_objects());
    let objects = || table.trace_objects().zip(&counts);
    let covers: Vec<f32> = objects().map(|((object, _), _)| object.cover).collect();
    let known = Known::new(objects().map(|((object, place), count)| (object, place, *count)));
    move || Prepared {
        occluders: Arc::new(Occluders::of_objects(triangles, &covers)),
        known,
    }
}

impl Known {
    /// Each object with its place and how many of its triangles the rays meet.
    fn new<'a>(objects: impl Iterator<Item = (&'a TraceObject, Mat4, usize)>) -> Self {
        let mut all = HashMap::new();
        for (object, transform, triangles) in objects {
            let look = Look {
                mesh: Arc::as_ptr(&object.mesh) as usize,
                triangles,
                place: transform.to_cols_array().map(f32::to_bits),
                cover: object.cover.to_bits(),
                colour: object.colour(),
            };
            let bounds = object.mesh.bounds().transformed(&transform);
            let alike = all.entry(look).or_insert_with(|| Alike {
                count: 0,
                corners: [
                    bounds.center - bounds.half_size,
                    bounds.center + bounds.half_size,
                ],
                mesh: Arc::clone(&object.mesh),
            });
            alike.count += 1;
        }
        Self(all)
    }

    /// The boxes of what came, went or changed.
    pub fn changes_since(&self, before: &Self) -> Vec<[Vec3; 2]> {
        let only_in = |a: &Self, b: &Self| {
            let count = |look: &Look| b.0.get(look).map(|alike| alike.count);
            let other =
                a.0.iter()
                    .filter(|(look, alike)| count(look) != Some(alike.count));
            other.map(|(_, alike)| alike.corners).collect::<Vec<_>>()
        };
        [only_in(before, self), only_in(self, before)].concat()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vertex::Vertex;

    /// A card of 2 m.
    fn card() -> TraceObject {
        let corner = |x: f32, z: f32| Vertex {
            position: [x, 0.0, z],
            normal: [0.0, 1.0, 0.0],
            uv: [0.0; 2],
            tangent: [1.0, 0.0, 0.0, 1.0],
        };
        let corners = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)];
        let vertices = corners.map(|(x, z)| corner(x, z));
        TraceObject {
            mesh: Arc::new(ProxyMesh::new(&vertices, &[0, 1, 2, 0, 2, 3])),
            row: 0,
            size: 1.5,
            albedo: Vec3::ONE,
            emissive: Vec3::ZERO,
            cover: 0.5,
        }
    }

    fn known(objects: &[(&TraceObject, usize)]) -> Known {
        let all = objects
            .iter()
            .map(|(object, count)| (*object, Mat4::IDENTITY, *count));
        Known::new(all)
    }

    // REQ-RND-156, criterion 8
    #[test]
    fn req_rnd_156_all_that_a_block_depends_on_is_a_change_of_the_scene() {
        let white = card();
        let red = TraceObject {
            albedo: Vec3::X,
            ..white.clone()
        };
        let denser = TraceObject {
            cover: 0.75,
            ..white.clone()
        };
        let glowing = TraceObject {
            emissive: Vec3::ONE,
            row: 7,
            ..white.clone()
        };
        let other_mesh = card();
        let one = known(&[(&white, 2)]);
        let changes = |after: &[(&TraceObject, usize)]| known(after).changes_since(&one).len();
        assert_eq!(changes(&[(&white, 2)]), 0);
        assert_eq!(changes(&[(&glowing, 2)]), 0, "a glow is not in a block");
        for (name, after) in [
            ("its colour", &red),
            ("its cover", &denser),
            ("its mesh", &other_mesh),
        ] {
            assert_eq!(changes(&[(after, 2)]), 2, "{name}");
        }
        assert_eq!(changes(&[(&white, 1)]), 2, "its detail");
        assert_eq!(
            changes(&[(&white, 2), (&white, 2)]),
            2,
            "a second one there"
        );
        assert_eq!(changes(&[]), 1, "it is gone");
    }
}
