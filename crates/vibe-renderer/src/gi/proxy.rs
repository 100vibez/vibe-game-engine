//! Simplified meshes for rays.

use glam::{Mat4, Vec3};

use crate::mesh::MeshChunk;
use crate::objects::Bounds;
use crate::vertex::Vertex;

use super::TraceTriangle;

mod pieces;
use pieces::Joined;
pub use pieces::ProxyPieces;

/// Triangles that each level of a simplified mesh has at most. Light changes slowly over a
/// surface, so that much less detail is needed than in the picture.
const LEVEL_TRIANGLES: [usize; 3] = [8_000, 600, 48];
/// Triangles of a whole scene. Where they are not enough, small objects get less detail.
const SCENE_TRIANGLES: usize = 400_000;
/// Cells along the longest side of a mesh at first.
const FIRST_CELLS: f32 = 512.0;

/// Coarse copies of a mesh, from more to less detail.
///
/// Vertices in the same cell of a grid become one (vertex clustering, Rossignac and
/// Borrel 1993). Parts of the mesh that share a vertex stay connected, so that walls do
/// not get gaps.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ProxyMesh {
    levels: Vec<Vec<[Vec3; 3]>>,
    bounds: Bounds,
}

impl ProxyMesh {
    /// Simplifies a mesh. Small meshes are kept as they are.
    #[must_use]
    pub fn new(vertices: &[Vertex], indices: &[u32]) -> Self {
        let position = |index: &u32| Vec3::from(vertices[*index as usize].position);
        Self::with_cells(indices.as_chunks::<3>().0, position).0
    }

    /// The same, and what a copy of some of its pieces is made from, if it has several. The
    /// triangles of `sorted` are in the order of `chunks`.
    pub(crate) fn with_pieces(
        vertices: &[Vertex],
        indices: &[u32],
        (sorted, chunks): (&[u32], &[MeshChunk]),
    ) -> (Self, Option<ProxyPieces>) {
        let position = |index: &u32| Vec3::from(vertices[*index as usize].position);
        let (proxy, cells) = Self::with_cells(indices.as_chunks::<3>().0, position);
        let pieces = (chunks.len() > 1).then(|| {
            // More than one chunk has more triangles than any level.
            debug_assert_eq!(cells.len(), LEVEL_TRIANGLES.len());
            ProxyPieces::new(sorted.as_chunks::<3>().0, position, chunks, &cells)
        });
        (proxy, pieces)
    }

    /// The copy, and the size of the cells of each level whose vertices were joined.
    fn with_cells(
        triangles: &[[u32; 3]],
        position: impl Fn(&u32) -> Vec3 + Copy,
    ) -> (Self, Vec<f32>) {
        let bounds = Bounds::around(triangles.iter().flatten().map(position));
        let whole = || {
            let corners = triangles.iter().map(|t| t.each_ref().map(position));
            corners.collect::<Vec<_>>()
        };
        let mut cells = Vec::new();
        if triangles.len() <= LEVEL_TRIANGLES[LEVEL_TRIANGLES.len() - 1] {
            let levels = vec![whole()];
            return (Self { levels, bounds }, cells);
        }
        let mut cell = 2.0 * bounds.radius / FIRST_CELLS;
        let mut levels = Vec::new();
        for limit in LEVEL_TRIANGLES {
            if triangles.len() <= limit {
                levels.push(whole());
                continue;
            }
            loop {
                let joined = Joined::new(triangles, position, cell);
                if joined.len() <= limit {
                    levels.push(Joined::together(std::iter::once(&joined)));
                    cells.push(cell);
                    break;
                }
                // A surface has four times fewer cells when they are twice as large.
                let too_many = joined.len() as f32 / limit as f32;
                cell *= too_many.sqrt().clamp(1.05, 4.0);
            }
        }
        (Self { levels, bounds }, cells)
    }

    /// The place of the mesh, before any transform.
    #[must_use]
    pub fn bounds(&self) -> &Bounds {
        &self.bounds
    }

    /// The triangles with the most detail.
    #[must_use]
    pub fn triangles(&self) -> &[[Vec3; 3]] {
        self.level(0)
    }

    /// The triangles of a level. Behind the last one, there is no less detail.
    fn level(&self, level: usize) -> &[[Vec3; 3]] {
        let last = self.levels.len().saturating_sub(1);
        self.levels.get(level.min(last)).map_or(&[], Vec::as_slice)
    }
}

/// The triangles of all objects, each with the number of its object in the order of `objects`.
/// Large objects get as much detail as there is room for.
#[must_use]
pub fn scene_triangles<'a>(
    objects: impl Iterator<Item = (&'a TraceObject, Mat4)>,
) -> Vec<TraceTriangle> {
    detailed_triangles(objects).0
}

/// The same, and how many triangles each object has. The detail of an object depends on all others,
/// so it can change when something far away comes or goes.
pub(crate) fn detailed_triangles<'a>(
    objects: impl Iterator<Item = (&'a TraceObject, Mat4)>,
) -> (Vec<TraceTriangle>, Vec<usize>) {
    let coarsest = LEVEL_TRIANGLES.len() - 1;
    let mut objects: Vec<_> = (0..)
        .zip(objects)
        .map(|(number, (object, transform))| {
            let scale = transform.x_axis.length().max(transform.y_axis.length());
            let size = object.size * scale.max(transform.z_axis.length());
            (object, transform, size, coarsest, number)
        })
        .collect();
    let mut counts = vec![0; objects.len()];
    objects.sort_by(|a, b| b.2.total_cmp(&a.2));
    let count = |object: &TraceObject, level| object.mesh.level(level).len();

    let mut total = 0;
    objects.retain(|(object, ..)| {
        total += count(object, coarsest);
        total <= SCENE_TRIANGLES
    });
    let mut total: usize = objects.iter().map(|o| count(o.0, coarsest)).sum();
    for (object, _, _, chosen, _) in &mut objects {
        let rest = total - count(object, coarsest);
        let fits = |level: &usize| rest + count(object, *level) <= SCENE_TRIANGLES;
        *chosen = (0..coarsest).find(fits).unwrap_or(coarsest);
        total = rest + count(object, *chosen);
    }
    for (object, _, _, level, number) in &objects {
        counts[*number as usize] = count(object, *level);
    }
    let triangles = objects.iter();
    let triangles = triangles
        .flat_map(|(object, transform, _, level, number)| {
            let triangles = object.triangles(*transform, *level);
            triangles.map(|triangle| TraceTriangle {
                instance: *number,
                ..triangle
            })
        })
        .collect();
    (triangles, counts)
}

/// An object as rays see it.
#[derive(Debug, Clone)]
pub struct TraceObject {
    pub mesh: std::sync::Arc<ProxyMesh>,
    /// Row of the object in the table.
    pub row: u32,
    /// Radius of the mesh.
    pub size: f32,
    /// Average colour of the surface.
    pub albedo: Vec3,
    /// Light that the surface sends out.
    pub emissive: Vec3,
    /// The part of the light that it holds back: less than 1 with a mask.
    pub cover: f32,
}

impl TraceObject {
    /// Its colour as the rays know it, with 8 bits for each channel.
    pub(crate) fn colour(&self) -> u32 {
        TraceTriangle::new([Vec3::ZERO; 3], self.albedo, Vec3::ZERO).albedo
    }

    /// The triangles of a level in the world.
    fn triangles(&self, transform: Mat4, level: usize) -> impl Iterator<Item = TraceTriangle> + '_ {
        let mirrored = transform.determinant() < 0.0;
        self.mesh.level(level).iter().map(move |corners| {
            let [a, b, c] = corners.map(|corner| transform.transform_point3(corner));
            // Mirroring turns triangles inside out.
            let (b, c) = if mirrored { (c, b) } else { (b, c) };
            TraceTriangle::new([a, b, c], self.albedo, self.emissive)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A closed ball with many triangles.
    fn ball(rings: u32) -> (Vec<Vertex>, Vec<u32>) {
        let around = rings * 2;
        let vertices = (0..=rings)
            .flat_map(|ring| (0..around).map(move |step| (ring, step)))
            .map(|(ring, step)| {
                let polar = std::f32::consts::PI * ring as f32 / rings as f32;
                let turn = std::f32::consts::TAU * step as f32 / around as f32;
                let position = Vec3::new(
                    polar.sin() * turn.cos(),
                    polar.cos(),
                    polar.sin() * turn.sin(),
                );
                Vertex {
                    position: position.to_array(),
                    normal: position.to_array(),
                    uv: [0.0; 2],
                    tangent: [1.0, 0.0, 0.0, 1.0],
                }
            })
            .collect();
        let index = |ring: u32, step: u32| ring * around + step % around;
        let indices = (0..rings)
            .flat_map(|ring| (0..around).map(move |step| (ring, step)))
            .flat_map(|(r, s)| {
                let (a, b) = (index(r, s), index(r, s + 1));
                let (c, d) = (index(r + 1, s), index(r + 1, s + 1));
                [a, b, c, b, d, c]
            })
            .collect();
        (vertices, indices)
    }

    #[test]
    fn small_meshes_are_not_changed() {
        let (vertices, indices) = ball(8);
        let mesh = ProxyMesh::new(&vertices, &indices);
        assert_eq!(mesh.triangles().len(), indices.len() / 3);
    }

    #[test]
    fn large_meshes_keep_their_shape() {
        let (vertices, indices) = ball(160);
        let mesh = ProxyMesh::new(&vertices, &indices);
        let count = mesh.triangles().len();
        assert!(
            (LEVEL_TRIANGLES[0] / 8..=LEVEL_TRIANGLES[0]).contains(&count),
            "{count}"
        );
        // The volume of a closed mesh is the sum over its triangles. A hole or a
        // triangle that is inside out would change it.
        let volume: f32 = mesh
            .triangles()
            .iter()
            .map(|[a, b, c]| a.dot(b.cross(*c)) / 6.0)
            .sum();
        let expected = 4.0 / 3.0 * std::f32::consts::PI;
        assert!(
            (volume.abs() - expected).abs() < 0.05 * expected,
            "{volume}"
        );
    }

    #[test]
    fn small_objects_lose_detail_first_when_a_scene_is_large() {
        let (vertices, indices) = ball(160);
        let mesh = std::sync::Arc::new(ProxyMesh::new(&vertices, &indices));
        let object = TraceObject {
            mesh,
            row: 0,
            size: 1.0,
            albedo: Vec3::ONE,
            emissive: Vec3::ZERO,
            cover: 1.0,
        };
        let one = scene_triangles([(&object, Mat4::IDENTITY)].into_iter()).len();
        assert_eq!(one, object.mesh.triangles().len());

        // One large ball between many small ones.
        let scales = (0..5_000).map(|i| if i == 2_500 { 50.0 } else { 1.0 });
        let scene = scales.map(|scale| (&object, Mat4::from_scale(Vec3::splat(scale))));
        let triangles = scene_triangles(scene);
        assert!(triangles.len() <= SCENE_TRIANGLES);
        let is_large = |t: &&TraceTriangle| Vec3::from(t.corner).length() > 10.0;
        assert_eq!(triangles.iter().filter(is_large).count(), one);
        // Each knows its object, although the large one came first.
        assert!(triangles
            .iter()
            .filter(is_large)
            .all(|t| t.instance == 2_500));
    }
}
