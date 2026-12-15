//! The geometry of a thumbnail: the mesh that is drawn, its bounds and the camera.

use glam::camera::rh::proj::directx;
use glam::camera::rh::view::look_at_mat4;
use glam::{Mat4, Vec2, Vec3};
use vibe_assets::gltf_loader::{GltfAlphaMode, GltfPrimitive, GltfScene};
use vibe_renderer::mesh::MeshData;
use vibe_renderer::vertex::Vertex;

use super::MeshThumbnailRenderer;

/// The half size of the picture, as a share of the half size of the model's bounds seen from
/// the camera: a margin around the model.
/// How much room the picture leaves around the model: 1/1.06 of it is the model.
const MARGIN: f32 = 1.06;

/// The direction from the model to the camera: from the front, the right and above.
pub(super) const CAMERA_DIRECTION: Vec3 = Vec3::new(0.7, 0.5, 0.7);

/// The lamps of the studio light, each the direction towards it and its strength, given
/// against the camera: the key light above, at the left of the camera; the fill light low at
/// its right, weaker so that the shade keeps its shape; and a light from behind and above,
/// which draws the outline.
pub(super) fn studio_lamps() -> [[f32; 4]; 3] {
    let back = CAMERA_DIRECTION.normalize();
    let right = Vec3::Y.cross(back).normalize();
    let lamp = |(r, b, up): (f32, f32, f32), strength: f32| {
        let towards = (right * r + back * b + Vec3::Y * up).normalize();
        towards.extend(strength).to_array()
    };
    [
        lamp((-0.6, 0.6, 0.8), 0.85),
        lamp((0.8, 0.6, 0.1), 0.30),
        lamp((0.3, -0.9, 0.5), 0.35),
    ]
}

/// The vertices of a mesh that can be drawn, and where each old vertex went.
struct FilteredVertices {
    /// The valid vertices, in their old order.
    vertices: Vec<Vertex>,
    /// The new index of each old vertex, or `None` for a bad vertex.
    old_to_new: Vec<Option<u32>>,
    /// The smallest coordinates of the valid vertices.
    min: Vec3,
    /// The largest coordinates of the valid vertices.
    max: Vec3,
}

impl MeshThumbnailRenderer {
    /// Filters bad vertices from a mesh, reindexes, and computes bounds.
    ///
    /// Returns a new mesh with only valid vertices and updated indices,
    /// along with the bounding box (min, max).
    pub(super) fn filter_and_compute_bounds(mesh_data: &MeshData) -> (MeshData, Vec3, Vec3) {
        // First pass: identify valid vertices and create mapping
        let FilteredVertices {
            vertices: new_vertices,
            old_to_new,
            mut min,
            mut max,
        } = Self::filter_vertices(mesh_data);

        // Second pass: remap indices, skipping triangles that reference bad vertices
        let new_indices = Self::remap_indices(&mesh_data.indices, &old_to_new);

        // Handle empty mesh or all-bad vertices
        if min.x > max.x {
            log::debug!("All vertices were bad, using default bounds");
            min = Vec3::splat(-0.5);
            max = Vec3::splat(0.5);
        }

        let filtered_mesh = MeshData {
            vertices: new_vertices,
            indices: new_indices,
        };

        (filtered_mesh, min, max)
    }

    /// Keeps the valid vertices of a mesh and computes their bounds.
    fn filter_vertices(mesh_data: &MeshData) -> FilteredVertices {
        let mut min = Vec3::splat(f32::MAX);
        let mut max = Vec3::splat(f32::MIN);

        // Maximum reasonable coordinate value (most models are within -100 to +100)
        const MAX_COORD: f32 = 100.0;

        let mut old_to_new: Vec<Option<u32>> = vec![None; mesh_data.vertices.len()];
        let mut new_vertices = Vec::new();
        let mut bad_vertex_count = 0;

        for (i, vertex) in mesh_data.vertices.iter().enumerate() {
            let pos = vertex.position;

            // Check for invalid values (NaN, Inf, or unreasonably large)
            let is_bad = !pos[0].is_finite()
                || !pos[1].is_finite()
                || !pos[2].is_finite()
                || pos[0].abs() > MAX_COORD
                || pos[1].abs() > MAX_COORD
                || pos[2].abs() > MAX_COORD;

            if is_bad {
                bad_vertex_count += 1;
                continue;
            }

            // Valid vertex - add to new list
            old_to_new[i] = Some(new_vertices.len() as u32);
            new_vertices.push(*vertex);

            let pos_vec = Vec3::from(pos);
            min = min.min(pos_vec);
            max = max.max(pos_vec);
        }

        if bad_vertex_count > 0 {
            log::debug!(
                "Filtered {} bad vertices out of {}",
                bad_vertex_count,
                mesh_data.vertices.len()
            );
        }

        FilteredVertices {
            vertices: new_vertices,
            old_to_new,
            min,
            max,
        }
    }

    /// Remaps the indices to the filtered vertices, skipping triangles that reference
    /// bad vertices.
    fn remap_indices(indices: &[u32], old_to_new: &[Option<u32>]) -> Vec<u32> {
        let mut new_indices = Vec::new();
        let mut skipped_triangles = 0;

        for chunk in indices.chunks(3) {
            if chunk.len() < 3 {
                break;
            }

            let i0 = chunk[0] as usize;
            let i1 = chunk[1] as usize;
            let i2 = chunk[2] as usize;

            // Check if all three vertices are valid
            let new_i0 = old_to_new.get(i0).and_then(|&v| v);
            let new_i1 = old_to_new.get(i1).and_then(|&v| v);
            let new_i2 = old_to_new.get(i2).and_then(|&v| v);

            match (new_i0, new_i1, new_i2) {
                (Some(a), Some(b), Some(c)) => {
                    new_indices.push(a);
                    new_indices.push(b);
                    new_indices.push(c);
                }
                _ => {
                    skipped_triangles += 1;
                }
            }
        }

        if skipped_triangles > 0 {
            log::debug!(
                "Skipped {} triangles referencing bad vertices",
                skipped_triangles
            );
        }

        new_indices
    }

    /// The view and projection that show the box from `min` to `max` from the front right and
    /// a little from above, filling the picture with a margin.
    /// The view and projection that frame `points`: seen from [`CAMERA_DIRECTION`], the
    /// smallest square around them, with a margin, centred on them. None without a point.
    pub(super) fn camera_for_points(points: &[Vec3]) -> Option<Mat4> {
        let (min, max) = points.iter().fold(
            (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN)),
            |(min, max), point| (min.min(*point), max.max(*point)),
        );
        if min.x > max.x {
            return None;
        }
        let center = (min + max) * 0.5;
        let radius = ((max - min).length() * 0.5).max(0.05);
        let distance = radius * 2.5;
        let eye = center + CAMERA_DIRECTION.normalize() * distance;
        let view = look_at_mat4(eye, center, Vec3::Y);
        let (low, high) = points.iter().fold(
            (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN)),
            |(low, high), point| {
                let seen = view.transform_point3(*point).truncate();
                (low.min(seen), high.max(seen))
            },
        );
        let middle = (low + high) * 0.5;
        let half = ((high - low).max_element() * 0.5).max(0.01) * MARGIN;
        let (left, right) = (middle.x - half, middle.x + half);
        let (bottom, top) = (middle.y - half, middle.y + half);
        let proj = directx::orthographic(left, right, bottom, top, 0.01, distance * 3.0);
        Some(proj * view)
    }

    pub(super) fn primitive_to_mesh_data(primitive: &GltfPrimitive) -> MeshData {
        let num_vertices = primitive.positions.len();

        log::debug!(
            "Converting primitive: {} positions, {} normals, {} uvs, {} indices",
            num_vertices,
            primitive.normals.as_ref().map_or(0, Vec::len),
            primitive.uvs.as_ref().map_or(0, Vec::len),
            primitive.indices.as_ref().map_or(0, Vec::len)
        );

        let vertices: Vec<Vertex> = (0..num_vertices)
            .map(|i| {
                let position = primitive.positions[i];
                let normal = primitive.normals.as_ref().map_or([0.0, 1.0, 0.0], |n| n[i]);
                let uv = primitive.uvs.as_ref().map_or([0.0, 0.0], |u| u[i]);

                Vertex {
                    position,
                    normal,
                    uv,
                    tangent: [1.0, 0.0, 0.0, 1.0], // Default tangent
                }
            })
            .collect();

        let indices = primitive.indices.clone().unwrap_or_else(|| {
            // Generate indices if not present
            (0..num_vertices as u32).collect()
        });

        MeshData { vertices, indices }
    }

    /// Gets the material color and texture index for a primitive.
    pub(super) fn material_of(scene: &GltfScene, material_index: Option<usize>) -> Look {
        let material = material_index.and_then(|index| scene.materials.get(index));
        let Some(material) = material else {
            return Look {
                base_color: [1.0; 4],
                texture: None,
                alpha_cutoff: 0.0,
            };
        };
        let alpha_cutoff = match material.alpha_mode {
            GltfAlphaMode::Mask { cutoff } => cutoff,
            GltfAlphaMode::Opaque | GltfAlphaMode::Blend => 0.0,
        };
        Look {
            base_color: material.base_color,
            texture: material.base_color_texture_index,
            alpha_cutoff,
        }
    }
}

/// What the material of a primitive gives its picture.
pub(super) struct Look {
    /// The base colour factor, linear RGBA.
    pub base_color: [f32; 4],
    /// The index of the base colour texture in the file.
    pub texture: Option<usize>,
    /// The alpha below which the surface has a hole; 0 for none.
    pub alpha_cutoff: f32,
}
