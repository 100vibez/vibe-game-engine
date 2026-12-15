//! The parts of a model that its thumbnail shows: every primitive of every mesh that the
//! scene of the file places, where the file places it.

use std::collections::HashMap;

use glam::{Mat3, Mat4, Vec3};
use vibe_assets::gltf_loader::GltfScene;
use vibe_renderer::mesh::MeshData;

use super::MeshThumbnailRenderer;

/// One primitive, in the space of the file, with its material.
pub(super) struct Part<'a> {
    pub mesh: MeshData,
    pub base_color: [f32; 4],
    pub texture: Option<&'a wgpu::BindGroup>,
    /// The alpha below which the surface has a hole; 0 for none.
    pub alpha_cutoff: f32,
}

impl MeshThumbnailRenderer {
    /// The textures of the materials of `scene` that its primitives use, made ready once each.
    pub(super) fn scene_textures(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        scene: &GltfScene,
    ) -> HashMap<usize, wgpu::BindGroup> {
        let mut textures = HashMap::new();
        let used = scene
            .meshes
            .iter()
            .flat_map(|mesh| &mesh.primitives)
            .filter_map(|primitive| Self::material_of(scene, primitive.material_index).texture);
        for index in used {
            if textures.contains_key(&index) {
                continue;
            }
            let group = scene
                .textures
                .get(index)
                .and_then(|texture| self.create_texture_bind_group(device, queue, texture));
            if let Some(group) = group {
                textures.insert(index, group);
            }
        }
        textures
    }

    /// The parts of `scene`: the primitives of the meshes its nodes place, moved by the nodes'
    /// transforms; every mesh where it is when the file places none.
    pub(super) fn scene_parts<'a>(
        scene: &GltfScene,
        textures: &'a HashMap<usize, wgpu::BindGroup>,
    ) -> Vec<Part<'a>> {
        let placements: Vec<(usize, Mat4)> = if scene.nodes.is_empty() {
            (0..scene.meshes.len())
                .map(|index| (index, Mat4::IDENTITY))
                .collect()
        } else {
            scene
                .nodes
                .iter()
                .map(|node| (node.mesh_index, Mat4::from_cols_array_2d(&node.transform)))
                .collect()
        };
        let mut parts = Vec::new();
        for (mesh_index, transform) in placements {
            let Some(mesh) = scene.meshes.get(mesh_index) else {
                continue;
            };
            for primitive in &mesh.primitives {
                let mut data = Self::primitive_to_mesh_data(primitive);
                transform_mesh(&mut data, transform);
                let look = Self::material_of(scene, primitive.material_index);
                parts.push(Part {
                    mesh: data,
                    base_color: look.base_color,
                    texture: look.texture.and_then(|index| textures.get(&index)),
                    alpha_cutoff: look.alpha_cutoff,
                });
            }
        }
        parts
    }
}

/// Moves the positions of `mesh` by `transform` and turns its normals with it.
fn transform_mesh(mesh: &mut MeshData, transform: Mat4) {
    if transform == Mat4::IDENTITY {
        return;
    }
    let normals = Mat3::from_mat4(transform).inverse().transpose();
    for vertex in &mut mesh.vertices {
        let position = transform.transform_point3(Vec3::from(vertex.position));
        vertex.position = position.to_array();
        let normal = (normals * Vec3::from(vertex.normal)).normalize_or_zero();
        vertex.normal = normal.to_array();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vibe_renderer::vertex::Vertex;

    #[test]
    fn req_editor_064_a_part_is_moved_where_the_file_places_it() {
        let vertex = Vertex {
            position: [1.0, 0.0, 0.0],
            normal: [1.0, 0.0, 0.0],
            uv: [0.0, 0.0],
            tangent: [1.0, 0.0, 0.0, 1.0],
        };
        let mut mesh = MeshData {
            vertices: vec![vertex],
            indices: vec![0],
        };
        let transform = Mat4::from_translation(Vec3::new(0.0, 2.0, 0.0))
            * Mat4::from_rotation_z(std::f32::consts::FRAC_PI_2);
        transform_mesh(&mut mesh, transform);
        let moved = Vec3::from(mesh.vertices[0].position);
        let turned = Vec3::from(mesh.vertices[0].normal);
        assert!(moved.distance(Vec3::new(0.0, 3.0, 0.0)) < 1e-5);
        assert!(turned.distance(Vec3::Y) < 1e-5);
    }
}
