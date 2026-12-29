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
    let all: Vec<_> = table.trace_objects().collect();
    of_objects(&all)
}

/// The same for objects and their places.
fn of_objects(all: &[(&TraceObject, Mat4)]) -> impl FnOnce() -> Prepared + Send + 'static {
    // The rays have room for so many triangles. What holds nothing back must not take it from a
    // wall. The light probes meet all of an object, so their list keeps it.
    let all: Vec<_> = all
        .iter()
        .filter(|(object, _)| object.cover > 0.0)
        .collect();
    let (triangles, counts) = detailed_triangles(all.iter().map(|object| **object));
    let objects = || all.iter().map(|object| **object).zip(&counts);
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
    use glam::{IVec3, Quat};

    use super::*;
    use crate::sky_openness::{BlockPlace, Detail, OpenBlock};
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

    /// An upright square of 2 m across the x axis, of 6 by 4 squares, whose front looks along -x.
    fn panel() -> TraceObject {
        let corner = |number: u32| Vertex {
            position: [
                0.0,
                (number / 5) as f32 / 3.0 - 1.0,
                (number % 5) as f32 / 2.0 - 1.0,
            ],
            normal: [-1.0, 0.0, 0.0],
            uv: [0.0; 2],
            tangent: [0.0, 0.0, 1.0, 1.0],
        };
        let vertices: Vec<_> = (0..35).map(corner).collect();
        let first = (0..30).filter(|number| number % 5 < 4);
        let indices = first.flat_map(|a| [a, a + 1, a + 6, a, a + 6, a + 5]);
        let indices: Vec<u32> = indices.collect();
        TraceObject {
            mesh: Arc::new(ProxyMesh::new(&vertices, &indices)),
            cover: 1.0,
            ..card()
        }
    }

    // REQ-RND-156, criterion 7. The rays have room for 400,000 triangles, and large objects get
    // theirs first.
    #[test]
    fn req_rnd_156_a_card_that_holds_nothing_back_takes_no_room_from_a_wall() {
        let wall = panel();
        let unseen = TraceObject {
            cover: 0.0,
            ..wall.clone()
        };
        let place = |scale: f32, at: Vec3| {
            Mat4::from_scale_rotation_translation(Vec3::splat(scale), Quat::IDENTITY, at)
        };
        let far = |number: u16| {
            let (row, column) = (f32::from(number / 100), f32::from(number % 100));
            let scale = 1.25 + 0.00001 * f32::from(number);
            place(scale, Vec3::new(700.0, 4.0 * row, 4.0 * column))
        };
        let near = place(1.0, Vec3::new(6.0, 2.0, 2.0));
        let mut objects = vec![(&wall, near)];
        objects.extend((0..8332).map(|number| (&wall, far(number))));
        let without = of_objects(&objects)();
        objects.push((&unseen, place(2.0, Vec3::new(800.0, 2.0, 2.0))));
        let with = of_objects(&objects)();

        let block = |prepared: &Prepared| {
            let place = BlockPlace {
                number: IVec3::ZERO,
                doubled: 2,
            };
            let sun = Some(Vec3::NEG_X);
            OpenBlock::new(place, &prepared.occluders, sun, Detail::Coarse)
        };
        let (with_it, without_it) = (block(&with), block(&without));
        assert!(without_it.lit.iter().any(|lit| lit[3] > 0), "no wall there");
        let pairs = with_it.cells.iter().zip(&without_it.cells);
        let others = pairs.filter(|(a, b)| a != b).count();
        assert!(with_it == without_it, "{others} cells with another sky");
        assert_eq!(with.known.changes_since(&without.known).len(), 0);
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
