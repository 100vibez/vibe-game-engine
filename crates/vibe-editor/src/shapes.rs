//! The shapes of the meshes that the engine draws, for the hit test and for Focus, and the
//! rectangles of its sprites ([`sprite`]).
//!
//! The renderer keeps its meshes on the GPU. The editor keeps the triangles of those that
//! the user clicked at or focused on in memory of its own, so that neither needs a GPU.

mod sprite;

pub(crate) use sprite::SpriteRect;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use glam::{Mat4, Vec3};
use vibe_assets::AssetPath;
use vibe_assets::{AlphaMode, AssetRoot, GltfLoader, MeshPart, Model};
use vibe_renderer::{MeshData, MeshSource, Ray};

use crate::picking::{ray_aabb_intersection, Aabb};

/// Triangles that are drawn with one material.
struct Part {
    corners: Vec<[Vec3; 3]>,
    /// Whether the material of the file shows the back of the triangles too.
    both_sides: bool,
    /// Whether a game draws them: not those of a node that only casts a shadow (REQ-RND-157).
    seen: bool,
}

/// The triangles of a mesh, as it is before the transform of its entity.
pub(crate) struct Shape {
    parts: Vec<Part>,
    bounds: Aabb,
}

impl Shape {
    /// `None` when there is no triangle.
    fn new(parts: Vec<Part>) -> Option<Self> {
        let points = || parts.iter().flat_map(|part| part.corners.iter().flatten());
        let bounds = Aabb {
            min: points().copied().reduce(Vec3::min)?,
            max: points().copied().reduce(Vec3::max)?,
        };
        Some(Self { parts, bounds })
    }

    fn of_mesh(mesh: &MeshData) -> Option<Self> {
        let point = |index: &u32| Some(Vec3::from(mesh.vertices.get(*index as usize)?.position));
        let corners = triangles(&mesh.indices, point);
        Self::new(vec![Part {
            corners,
            both_sides: false,
            seen: true,
        }])
    }

    fn of_model(model: &Model) -> Option<Self> {
        let parts = model.placed_meshes().into_iter().flat_map(|node| {
            let place = Mat4::from_cols_array_2d(&node.transform);
            let mesh = model.meshes.get(node.mesh_index);
            let primitives = mesh.map_or(&[][..], |mesh| &mesh.parts[..]);
            primitives
                .iter()
                .map(move |primitive| part_of(model, primitive, place, node.seen))
        });
        Self::new(parts.collect())
    }

    /// The smallest box with the axes of the mesh that holds it.
    pub(crate) fn bounds(&self) -> Aabb {
        self.bounds
    }

    /// The corners of its triangles: a point of several triangles comes once for each.
    pub(crate) fn points(&self) -> impl Iterator<Item = Vec3> + '_ {
        let parts = self.parts.iter();
        parts.flat_map(|part| part.corners.iter().flatten().copied())
    }

    /// How far along `ray` it meets the shape, placed by the world matrix `place`, or `None`.
    ///
    /// The back of a triangle is met only where it is drawn: `both_sides` says whether the
    /// material of the entity shows it, and without one the materials of the file do.
    ///
    /// What only casts a shadow (REQ-RND-157) is met if `shadow_only` says that it is shown.
    pub(crate) fn hit(
        &self,
        ray: &Ray,
        place: Mat4,
        both_sides: Option<bool>,
        shadow_only: bool,
    ) -> Option<f32> {
        self.contact(ray, place, both_sides, shadow_only)
            .map(|(distance, _)| distance)
    }

    /// The geometric normal, transformed by the inverse transpose and facing the ray origin.
    pub(crate) fn surface(
        &self,
        ray: &Ray,
        place: Mat4,
        both_sides: Option<bool>,
        shadow_only: bool,
    ) -> Option<(f32, Vec3)> {
        let (distance, [a, b, c]) = self.contact(ray, place, both_sides, shadow_only)?;
        let local = (*b - *a).cross(*c - *a);
        let normal =
            (glam::Mat3::from_mat4(place.inverse()).transpose() * local).try_normalize()?;
        Some((
            distance,
            if normal.dot(ray.direction) > 0. {
                -normal
            } else {
                normal
            },
        ))
    }

    fn contact(
        &self,
        ray: &Ray,
        place: Mat4,
        both_sides: Option<bool>,
        shadow_only: bool,
    ) -> Option<(f32, &[Vec3; 3])> {
        let turns = place.determinant();
        if turns.abs() <= f32::MIN_POSITIVE || !turns.is_finite() {
            return None;
        }
        let to_local = place.inverse();
        // Not normalised, so that a distance along it is the same as along `ray`.
        let local = Ray {
            origin: to_local.transform_point3(ray.origin),
            direction: to_local.transform_vector3(ray.direction),
        };
        ray_aabb_intersection(&local, &self.bounds)?;
        let met = self.parts.iter().filter(|part| part.seen || shadow_only);
        let hits = met.flat_map(|part| {
            // A mirrored entity shows the other side of its triangles.
            let front_only = !both_sides.unwrap_or(part.both_sides);
            let side = front_only.then_some(turns.signum());
            let corners = part.corners.iter();
            corners.filter_map(move |corners| {
                triangle_hit(&local, corners, side).map(|t| (t, corners))
            })
        });
        hits.min_by(|a, b| a.0.total_cmp(&b.0))
    }
}

/// The corners of each triangle of a list of indices. A triangle with an index that names
/// no point is left out.
fn triangles(indices: &[u32], point: impl Fn(&u32) -> Option<Vec3>) -> Vec<[Vec3; 3]> {
    let corners = |[a, b, c]: &[u32; 3]| Some([point(a)?, point(b)?, point(c)?]);
    let triangles = indices.as_chunks::<3>().0;
    triangles.iter().filter_map(corners).collect()
}

/// The triangles of a primitive of a model, at the place of its node, which is `seen` or not.
fn part_of(model: &Model, primitive: &MeshPart, place: Mat4, seen: bool) -> Part {
    let positions = &primitive.positions;
    let point = |index: &u32| {
        let position = positions.get(*index as usize)?;
        Some(place.transform_point3(Vec3::from(*position)))
    };
    let mut corners = match &primitive.indices {
        Some(indices) => triangles(indices, point),
        None => triangles(&Vec::from_iter(0..positions.len() as u32), point),
    };
    // A mirrored node turns its triangles inside out, and the engine turns them back.
    if place.determinant() < 0.0 {
        for corners in &mut corners {
            corners.swap(1, 2);
        }
    }
    let material = primitive.material_index;
    let material = material.and_then(|index| model.materials.get(index));
    let both_sides = material.is_some_and(|material| {
        material.double_sided || matches!(material.alpha_mode, AlphaMode::Blend)
    });
    Part {
        corners,
        both_sides,
        seen,
    }
}

/// How far along `ray` it meets a triangle. With a `side`, only a triangle whose corners turn
/// counter-clockwise as the ray sees them is met (1), or clockwise (-1).
fn triangle_hit(ray: &Ray, [a, b, c]: &[Vec3; 3], side: Option<f32>) -> Option<f32> {
    let (ab, ac) = (*b - *a, *c - *a);
    let across = ray.direction.cross(ac);
    // Positive when the ray comes from the front.
    let facing = ab.dot(across);
    if facing == 0.0 || side.is_some_and(|side| facing * side < 0.0) {
        return None;
    }
    let from = ray.origin - *a;
    let u = from.dot(across) / facing;
    let along = from.cross(ab);
    let v = ray.direction.dot(along) / facing;
    if !(u >= 0.0 && v >= 0.0 && u + v <= 1.0) {
        return None;
    }
    Some(ac.dot(along) / facing).filter(|distance| *distance >= 0.0)
}

/// The shapes that were asked for, by the mesh. A model file is read once, as by the engine.
#[derive(Default)]
pub(crate) struct Shapes {
    /// The root that the model files are read against.
    root: AssetRoot,
    models: HashMap<AssetPath, Option<Arc<Shape>>>,
    /// The sizes of the pictures of sprites, by their files.
    pictures: HashMap<PathBuf, sprite::KnownSize>,
}

impl Shapes {
    /// The shape of a mesh, or `None` when there is nothing to see of it. A model file is read
    /// from `root`, which also finds the file of a name with an identity.
    pub(crate) fn of(&mut self, source: &MeshSource, root: &AssetRoot) -> Option<Arc<Shape>> {
        let path = match source {
            MeshSource::Primitive(primitive) => {
                return Shape::of_mesh(&MeshData::from_primitive(primitive)).map(Arc::new);
            }
            MeshSource::Asset(name) => root.path_of(name).ok()?,
        };
        if self.root != *root {
            self.root = root.clone();
            self.models.clear();
        }
        let file = path.to_path_buf(root.folder());
        let read = || match GltfLoader::load_from_file(&file) {
            Ok(model) => Shape::of_model(&model).map(Arc::new),
            Err(error) => {
                log::debug!("No shape of {}: {error}", file.display());
                None
            }
        };
        self.models.entry(path).or_insert_with(read).clone()
    }
}

#[cfg(test)]
mod tests {
    use vibe_renderer::PrimitiveType;

    use super::*;

    fn shape(primitive: PrimitiveType) -> Shape {
        Shape::of_mesh(&MeshData::from_primitive(&primitive)).expect("triangles")
    }

    /// A ray down the Z axis through (x, y).
    fn down_z(x: f32, y: f32) -> Ray {
        Ray::new(Vec3::new(x, y, 10.0), Vec3::NEG_Z)
    }

    fn assert_at(hit: Option<f32>, expected: f32) {
        let hit = hit.expect("a hit");
        assert!((hit - expected).abs() < 1e-4, "{hit} is not {expected}");
    }

    #[test]
    fn req_editor_071_a_shape_is_met_where_its_triangles_are() {
        let cube = shape(PrimitiveType::Cube);
        assert_at(
            cube.hit(&down_z(0.4, 0.4), Mat4::IDENTITY, Some(false), true),
            9.5,
        );
        assert_eq!(
            cube.hit(&down_z(0.6, 0.0), Mat4::IDENTITY, Some(false), true),
            None
        );

        // The corner of the box around a ball is empty.
        let ball = shape(PrimitiveType::Sphere { subdivisions: 32 });
        assert!(ball
            .hit(&down_z(0.1, 0.1), Mat4::IDENTITY, Some(false), true)
            .is_some());
        assert_eq!(
            ball.hit(&down_z(0.45, 0.45), Mat4::IDENTITY, Some(false), true),
            None
        );

        // The distance is that in the world, whatever the scale.
        let place = Mat4::from_scale(Vec3::new(4.0, 1.0, 6.0));
        assert_at(cube.hit(&down_z(1.9, 0.0), place, Some(false), true), 7.0);
        let flat = Mat4::from_scale(Vec3::new(1.0, 0.0, 1.0));
        assert_eq!(cube.hit(&down_z(0.0, 0.0), flat, Some(false), true), None);
    }

    #[test]
    fn req_editor_071_the_back_of_a_surface_is_met_only_where_it_is_drawn() {
        let plane = shape(PrimitiveType::Plane);
        let above = Ray::new(Vec3::new(0.1, 5.0, 0.1), Vec3::NEG_Y);
        let below = Ray::new(Vec3::new(0.1, -5.0, 0.1), Vec3::Y);
        assert_at(plane.hit(&above, Mat4::IDENTITY, Some(false), true), 5.0);
        assert_eq!(plane.hit(&below, Mat4::IDENTITY, Some(false), true), None);
        assert_at(plane.hit(&below, Mat4::IDENTITY, Some(true), true), 5.0);

        // A mirror turns the triangles to the other side.
        let mirrored = Mat4::from_scale(Vec3::new(-1.0, 1.0, 1.0));
        assert_eq!(plane.hit(&above, mirrored, Some(false), true), None);
        assert_at(plane.hit(&below, mirrored, Some(false), true), 5.0);
    }

    #[test]
    fn req_editor_279_a_drawn_back_faces_the_eye() {
        let plane = shape(PrimitiveType::Plane);
        let ray = Ray::new(Vec3::new(0.1, -5., 0.1), Vec3::Y);
        assert!(plane
            .surface(&ray, Mat4::IDENTITY, Some(false), true)
            .is_none());
        assert_eq!(
            plane.surface(&ray, Mat4::IDENTITY, Some(true), true),
            Some((5., Vec3::NEG_Y))
        );
    }

    /// A model of two nodes with the same triangle, at z = 1 and at z = 0; the node in front
    /// only casts a shadow.
    fn two_triangles(folder: &std::path::Path) -> Shape {
        let corners = [0_f32, 0., 0., 1., 0., 0., 0., 1., 0.];
        let bytes: Vec<u8> = corners.into_iter().flat_map(f32::to_le_bytes).collect();
        std::fs::write(folder.join("pair.bin"), bytes).expect("a buffer");
        let file = serde_json::json!({
            "asset": {"version": "2.0"},
            "buffers": [{"uri": "pair.bin", "byteLength": 36}],
            "bufferViews": [{"buffer": 0, "byteLength": 36}],
            "accessors": [{
                "bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3",
                "min": [0, 0, 0], "max": [1, 1, 0]
            }],
            "meshes": [{"primitives": [{"attributes": {"POSITION": 0}}]}],
            "nodes": [
                {"mesh": 0, "translation": [0., 0., 1.], "extras": {"shadow": "only"}},
                {"mesh": 0}
            ],
            "scenes": [{"nodes": [0, 1]}],
            "scene": 0
        });
        let path = folder.join("pair.gltf");
        std::fs::write(&path, file.to_string()).expect("a model");
        let model = GltfLoader::load_from_file(&path).expect("read");
        Shape::of_model(&model).expect("triangles")
    }

    // REQ-RND-157, criterion 7
    #[test]
    fn req_rnd_157_a_node_that_only_casts_is_met_only_where_it_is_shown() {
        let folder = tempfile::tempdir().expect("a folder");
        let pair = two_triangles(folder.path());
        let ray = down_z(0.2, 0.2);
        // While a scene is edited the node in front is shown, and is met.
        assert_at(pair.hit(&ray, Mat4::IDENTITY, None, true), 9.0);
        // In play the ray goes through it to the node that is drawn.
        assert_at(pair.hit(&ray, Mat4::IDENTITY, None, false), 10.0);
        let met = pair.surface(&ray, Mat4::IDENTITY, None, false);
        assert_at(met.map(|(distance, _)| distance), 10.0);
        // Its box and its points are those of the whole model in both.
        assert_eq!(pair.bounds().max.z, 1.0);
    }
}
