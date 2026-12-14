//! The geometry of a thumbnail: the mesh that is drawn, its bounds and the camera.

use glam::camera::rh::proj::directx;
use glam::camera::rh::view::look_at_mat4;
use glam::{Mat4, Vec3};
use vibe_assets::gltf_loader::{GltfPrimitive, GltfScene};
use vibe_renderer::mesh::MeshData;
use vibe_renderer::vertex::Vertex;

use super::MeshThumbnailRenderer;

/// The half size of the picture, as a share of the half size of the model's bounds seen from
/// the camera: a margin around the model.
const MARGIN: f32 = 1.06;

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
    pub(super) fn camera_for_bounds(min: Vec3, max: Vec3) -> Mat4 {
        let center = (min + max) * 0.5;
        let radius = ((max - min).length() * 0.5).max(0.05);

        // A glTF file is Y-up, with the front of the model towards +Z: the model is seen
        // from the front right, a little from above.
        let distance = radius * 2.5;
        let camera_dir = Vec3::new(0.7, 0.5, 0.7).normalize();
        let eye = center + camera_dir * distance;
        let view = look_at_mat4(eye, center, Vec3::Y);

        // The box's corners as the camera sees them: the picture is as large as they need.
        let corners = (0..8).map(|i| {
            let pick = |bit: usize, lo: f32, hi: f32| if i & bit == 0 { lo } else { hi };
            Vec3::new(
                pick(1, min.x, max.x),
                pick(2, min.y, max.y),
                pick(4, min.z, max.z),
            )
        });
        let extent = corners
            .map(|corner| view.transform_point3(corner))
            .fold(0.0_f32, |extent, p| extent.max(p.x.abs()).max(p.y.abs()));
        let half = extent.max(0.01) * MARGIN;

        // Orthographic projection for clean look
        let proj = directx::orthographic(-half, half, -half, half, 0.01, distance * 3.0);

        proj * view
    }

    /// Converts a GLTF primitive to `MeshData`.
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
    pub(super) fn get_material_color_and_texture(
        scene: &GltfScene,
        material_index: Option<usize>,
    ) -> ([f32; 4], Option<usize>) {
        if let Some(idx) = material_index {
            if let Some(material) = scene.materials.get(idx) {
                return (material.base_color, material.base_color_texture_index);
            }
        }
        // Default white color (so texture shows through properly), no texture
        ([1.0, 1.0, 1.0, 1.0], None)
    }
}
