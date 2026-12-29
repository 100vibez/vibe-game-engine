//! GPU meshes for primitives, and the mesh data of imported models.

use std::collections::BTreeMap;

use glam::{Mat3, Mat4, Vec2, Vec3};
use vibe_assets::{
    CoordinateStreams, MeshPart, Model, ModelMaterial, TexturePlacement, TextureSlot,
};
use vibe_renderer::material::TextureFlags;
use vibe_renderer::vertex::Vertex;
use vibe_renderer::{GpuMesh, MeshData, PrimitiveType};

use super::mesh_parts::{divided, Edges};

/// Creates the GPU meshes of primitive shapes on first use and keeps them.
#[derive(Default)]
pub struct MeshCache {
    primitives: Vec<Shape>,
}

/// A primitive shape, and its GPU meshes by the parts into which each edge is divided.
struct Shape {
    primitive: PrimitiveType,
    edges: Edges,
    meshes: Vec<(u32, GpuMesh)>,
}

impl MeshCache {
    /// Returns the GPU mesh of a primitive shape. Its triangles are divided when the scale
    /// in `transform` makes them long (REQ-RND-120).
    pub fn primitive(
        &mut self,
        device: &wgpu::Device,
        primitive: &PrimitiveType,
        transform: Mat4,
    ) -> GpuMesh {
        let known = self
            .primitives
            .iter()
            .position(|shape| shape.primitive == *primitive);
        let index = known.unwrap_or_else(|| {
            self.primitives.push(Shape {
                primitive: primitive.clone(),
                edges: Edges::of(&MeshData::from_primitive(primitive)),
                meshes: Vec::new(),
            });
            self.primitives.len() - 1
        });
        let shape = &mut self.primitives[index];
        let parts = shape.edges.parts(transform);
        if let Some((_, mesh)) = shape.meshes.iter().find(|(key, _)| *key == parts) {
            return mesh.clone();
        }
        let data = divided(&MeshData::from_primitive(primitive), parts);
        let mesh = GpuMesh::from_mesh_data(device, &data);
        shape.meshes.push((parts, mesh.clone()));
        mesh
    }

    /// Of a primitive shape whose mesh was asked for: what decides into how many parts its
    /// triangles are divided, and into how many `transform` divides them.
    pub fn parts(&self, primitive: &PrimitiveType, transform: Mat4) -> Option<(Edges, u32)> {
        let shape = self
            .primitives
            .iter()
            .find(|shape| shape.primitive == *primitive)?;
        Some((shape.edges, shape.edges.parts(transform)))
    }
}

/// The mesh of one material of a model.
pub(super) struct MergedMesh {
    pub data: MeshData,
    /// The second texture coordinate of each vertex, when a map of the material reads one
    /// (REQ-ASSET-044).
    pub second: Option<Vec<[f32; 2]>>,
    /// How the two coordinates come from the file, and which map reads which.
    streams: CoordinateStreams,
    /// Whether the nodes that show it let it be seen, and cast a shadow (REQ-RND-157).
    shown: (bool, bool),
}

impl MergedMesh {
    fn new(streams: CoordinateStreams, shown: (bool, bool)) -> Self {
        Self {
            data: MeshData {
                vertices: Vec::new(),
                indices: Vec::new(),
            },
            second: streams.second.map(|_| Vec::new()),
            streams,
            shown,
        }
    }

    /// The mesh on the GPU, with its second coordinates and the maps that read them.
    pub fn on_gpu(&self, device: &wgpu::Device) -> GpuMesh {
        let mut mesh = GpuMesh::from_mesh_data(device, &self.data);
        (mesh.seen, mesh.cast_shadows) = self.shown;
        match &self.second {
            Some(second) => mesh.with_second_coordinates(device, second, self.second_maps()),
            None => mesh,
        }
    }

    /// The maps that read the second coordinate, as the row of an object says it.
    fn second_maps(&self) -> u32 {
        let maps = [
            (
                TextureSlot::MetallicRoughness,
                TextureFlags::SECOND_METALLIC_ROUGHNESS,
            ),
            (TextureSlot::Normal, TextureFlags::SECOND_NORMAL),
            (TextureSlot::Occlusion, TextureFlags::SECOND_OCCLUSION),
            (TextureSlot::Emissive, TextureFlags::SECOND_EMISSIVE),
            // Read as one picture with the emissive map (ADR-0154).
            (TextureSlot::Transmission, TextureFlags::SECOND_EMISSIVE),
            // Read as one picture with the occlusion map (ADR-0223).
            (TextureSlot::ClearCoat, TextureFlags::SECOND_OCCLUSION),
            // In the place of the emissive map (REQ-RND-154).
            (
                TextureSlot::DiffuseTransmission,
                TextureFlags::SECOND_EMISSIVE,
            ),
        ];
        let read = maps
            .iter()
            .filter(|(slot, _)| self.streams.reads_second(*slot));
        read.fold(0, |maps, (_, bit)| maps | bit)
    }
}

/// What a merged mesh is made of: a material, by its index in the file, in the levels of detail
/// from the first number to before the second, and whether it casts a shadow.
pub(super) type MergedOf = (Option<usize>, usize, usize, (bool, bool));

/// Merges everything that uses the same material in the same levels of detail, apart for what
/// casts a shadow and what does not.
pub(super) fn merge_by_material(scene: &Model) -> BTreeMap<MergedOf, MergedMesh> {
    let streams = |material: Option<usize>| {
        let material = material.and_then(|index| scene.materials.get(index));
        material.map_or_else(Default::default, ModelMaterial::coordinate_streams)
    };
    let mut merged = BTreeMap::new();
    for (node, levels) in scene.meshes_in_levels() {
        let transform = Mat4::from_cols_array_2d(&node.transform);
        for primitive in &scene.meshes[node.mesh_index].parts {
            let of = (primitive.material_index, levels.start, levels.end);
            let shown = (node.seen, node.cast_shadows);
            let mesh = merged
                .entry((of.0, of.1, of.2, shown))
                .or_insert_with(|| MergedMesh::new(streams(of.0), shown));
            append_primitive(mesh, primitive, transform);
        }
    }
    merged
}

/// The coordinates at which a texture with this placement is read, one for each vertex of a
/// part. A vertex without one in the set that the placement names has zero.
fn placed(part: &MeshPart, placement: &TexturePlacement) -> Vec<Vec2> {
    let set = match placement.coordinates {
        0 => &part.uvs,
        _ => &part.second_uvs,
    };
    let placed = set.iter().flatten().map(|uv| placement.applied(*uv).into());
    let missing = std::iter::repeat(Vec2::ZERO);
    placed.chain(missing).take(part.positions.len()).collect()
}

/// The triangles of a part under a transform, or `None` if an index names no vertex.
fn triangles(primitive: &MeshPart, transform: Mat4) -> Option<Vec<u32>> {
    let count = primitive.positions.len();
    let mut indices = primitive
        .indices
        .clone()
        .unwrap_or_else(|| (0..count as u32).collect());
    indices.truncate(indices.len() / 3 * 3);
    if indices.iter().any(|i| *i as usize >= count) {
        log::warn!("Skipping a glTF primitive with invalid indices");
        return None;
    }
    // Mirrored nodes turn triangles inside out.
    if transform.determinant() < 0.0 {
        indices
            .as_chunks_mut::<3>()
            .0
            .iter_mut()
            .for_each(|t| t.swap(1, 2));
    }
    Some(indices)
}

fn append_primitive(merged: &mut MergedMesh, primitive: &MeshPart, transform: Mat4) {
    let Some(indices) = triangles(primitive, transform) else {
        return;
    };
    let positions: Vec<Vec3> = primitive
        .positions
        .iter()
        .map(|p| transform.transform_point3(Vec3::from(*p)))
        .collect();

    let normals = match &primitive.normals {
        Some(normals) => {
            let matrix = Mat3::from_mat4(transform).inverse().transpose();
            normals
                .iter()
                .map(|n| (matrix * Vec3::from(*n)).normalize_or_zero())
                .collect()
        }
        None => smooth_normals(&positions, &indices),
    };
    let uvs = placed(primitive, &merged.streams.first);
    let second = merged
        .streams
        .second
        .map(|second| placed(primitive, &second));
    // Tangents follow the coordinates at which the normal map is read.
    let of_normals = second
        .as_ref()
        .filter(|_| merged.streams.reads_second(TextureSlot::Normal));
    let tangents = tangents(&positions, &normals, of_normals.unwrap_or(&uvs), &indices);

    let base = merged.data.vertices.len() as u32;
    for (i, position) in positions.iter().enumerate() {
        merged.data.vertices.push(Vertex {
            position: position.to_array(),
            normal: normals[i].to_array(),
            uv: uvs[i].to_array(),
            tangent: tangents[i],
        });
    }
    if let (Some(all), Some(second)) = (&mut merged.second, second) {
        all.extend(second.iter().map(Vec2::to_array));
    }
    merged.data.indices.extend(indices.iter().map(|i| base + i));
}

/// Averages triangle normals per vertex, weighted by triangle area.
fn smooth_normals(positions: &[Vec3], indices: &[u32]) -> Vec<Vec3> {
    let mut normals = vec![Vec3::ZERO; positions.len()];
    for triangle in indices.as_chunks::<3>().0 {
        let [a, b, c] = [0, 1, 2].map(|i| triangle[i] as usize);
        let normal = (positions[b] - positions[a]).cross(positions[c] - positions[a]);
        for vertex in [a, b, c] {
            normals[vertex] += normal;
        }
    }
    normals.iter().map(|n| n.normalize_or(Vec3::Y)).collect()
}

/// Derives tangents from the UV layout, as normal mapping needs.
fn tangents(positions: &[Vec3], normals: &[Vec3], uvs: &[Vec2], indices: &[u32]) -> Vec<[f32; 4]> {
    let mut along_u = vec![Vec3::ZERO; positions.len()];
    let mut along_v = vec![Vec3::ZERO; positions.len()];
    for triangle in indices.as_chunks::<3>().0 {
        let [a, b, c] = [0, 1, 2].map(|i| triangle[i] as usize);
        let (edge1, edge2) = (positions[b] - positions[a], positions[c] - positions[a]);
        let (uv1, uv2) = (uvs[b] - uvs[a], uvs[c] - uvs[a]);
        let area = uv1.x * uv2.y - uv2.x * uv1.y;
        if area.abs() < 1e-12 {
            continue;
        }
        for vertex in [a, b, c] {
            along_u[vertex] += (edge1 * uv2.y - edge2 * uv1.y) / area;
            along_v[vertex] += (edge2 * uv1.x - edge1 * uv2.x) / area;
        }
    }
    (0..positions.len())
        .map(|i| {
            let normal = normals[i];
            let tangent = (along_u[i] - normal * normal.dot(along_u[i]))
                .try_normalize()
                .unwrap_or_else(|| normal.any_orthonormal_vector());
            // As in glTF, the bitangent points to the top of the image, against V.
            let handedness = if normal.cross(tangent).dot(along_v[i]) > 0.0 {
                -1.0
            } else {
                1.0
            };
            tangent.extend(handedness).to_array()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use vibe_assets::{ModelNode, NodeShadow};

    use super::*;

    // REQ-RND-004
    #[test]
    fn imported_tangents_follow_the_gltf_convention() {
        // A square facing +Z. V grows downwards, so the top of the image is +Y.
        let positions = [
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(1.0, 0.0, 0.0),
            Vec3::new(1.0, 1.0, 0.0),
            Vec3::new(0.0, 1.0, 0.0),
        ];
        let normals = [Vec3::Z; 4];
        let indices = [0, 1, 2, 0, 2, 3];
        let uvs = [Vec2::Y, Vec2::ONE, Vec2::X, Vec2::ZERO];
        // The second layout is mirrored, as models often are to save texture space.
        let mirrored = uvs.map(|uv| Vec2::new(1.0 - uv.x, uv.y));
        for (uvs, along_u) in [(uvs, Vec3::X), (mirrored, Vec3::NEG_X)] {
            for tangent in tangents(&positions, &normals, &uvs, &indices) {
                let direction = Vec3::new(tangent[0], tangent[1], tangent[2]);
                let bitangent = Vec3::Z.cross(direction) * tangent[3];
                assert!(direction.abs_diff_eq(along_u, 1e-5), "{direction}");
                assert!(bitangent.abs_diff_eq(Vec3::Y, 1e-5), "{bitangent}");
            }
        }
    }

    /// The square of the test above as a model, with a second set of coordinates.
    fn square(material: ModelMaterial) -> Model {
        let part = MeshPart {
            positions: vec![[0.0; 3], [1.0, 0.0, 0.0], [1.0, 1.0, 0.0], [0.0, 1.0, 0.0]],
            normals: Some(vec![[0.0, 0.0, 1.0]; 4]),
            uvs: Some(vec![[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]]),
            second_uvs: Some(SECOND.to_vec()),
            indices: Some(vec![0, 1, 2, 0, 2, 3]),
            material_index: Some(0),
        };
        Model {
            nodes: vec![vibe_assets::ModelNode::of_mesh(
                0,
                Mat4::IDENTITY.to_cols_array_2d(),
            )],
            clips: Vec::new(),
            meshes: vec![vibe_assets::MeshInModel {
                name: None,
                parts: vec![part],
            }],
            materials: vec![material],
            textures: Vec::new(),
            picture_settings: Default::default(),
            level_sizes: Vec::new(),
            emissive_luminance: 1.0,
        }
    }

    const SECOND: [[f32; 2]; 4] = [[0.5, 0.5], [0.75, 0.5], [0.75, 0.25], [0.5, 0.25]];

    fn first_coordinates(mesh: &MergedMesh) -> Vec<[f32; 2]> {
        mesh.data.vertices.iter().map(|vertex| vertex.uv).collect()
    }

    // REQ-ASSET-044, criteria 2 and 4
    #[test]
    fn req_asset_044_the_mesh_of_a_material_has_the_coordinates_of_its_textures() {
        let mut material = ModelMaterial {
            base_color_texture_index: Some(0),
            occlusion_texture_index: Some(0),
            ..Default::default()
        };
        material.placements[TextureSlot::BaseColor as usize] = TexturePlacement {
            offset: [0.5, 0.0],
            scale: [2.0, 4.0],
            ..Default::default()
        };
        material.placements[TextureSlot::Occlusion as usize].coordinates = 1;
        let merged = merge_by_material(&square(material));
        let mesh = &merged[&(Some(0), 0, 1, (true, true))];
        let transformed = [[0.5, 4.0], [2.5, 4.0], [2.5, 0.0], [0.5, 0.0]];
        assert_eq!(first_coordinates(mesh), transformed);
        assert_eq!(mesh.second.as_deref(), Some(&SECOND[..]));
        assert_eq!(mesh.second_maps(), TextureFlags::SECOND_OCCLUSION);

        // The textures of a material that all lie alike need no second coordinate, and a
        // base colour on the second set of the file is the first coordinate of the mesh.
        let mut material = ModelMaterial {
            base_color_texture_index: Some(0),
            emissive_texture_index: Some(0),
            ..Default::default()
        };
        for slot in [TextureSlot::BaseColor, TextureSlot::Emissive] {
            material.placements[slot as usize].coordinates = 1;
        }
        let merged = merge_by_material(&square(material));
        let mesh = &merged[&(Some(0), 0, 1, (true, true))];
        assert_eq!(first_coordinates(mesh), SECOND);
        assert!(mesh.second.is_none());
        assert_eq!(mesh.second_maps(), 0);
    }

    // REQ-ASSET-044, criterion 4
    #[test]
    fn req_asset_044_tangents_follow_the_coordinates_of_the_normal_map() {
        let mut material = ModelMaterial {
            base_color_texture_index: Some(0),
            normal_texture_index: Some(0),
            ..Default::default()
        };
        let direction = |material: &ModelMaterial| {
            let merged = merge_by_material(&square(material.clone()));
            let mesh = &merged[&(Some(0), 0, 1, (true, true))];
            let [x, y, z, _] = mesh.data.vertices[0].tangent;
            (Vec3::new(x, y, z), mesh.second_maps())
        };
        let (along_u, maps) = direction(&material);
        assert!(along_u.abs_diff_eq(Vec3::X, 1e-5), "{along_u}");
        assert_eq!(maps, 0);

        // A quarter turn takes (u, v) to (v, -u), and V grows downwards on the square.
        material.placements[TextureSlot::Normal as usize].rotation = std::f32::consts::FRAC_PI_2;
        let (along_u, maps) = direction(&material);
        assert!(along_u.abs_diff_eq(Vec3::NEG_Y, 1e-5), "{along_u}");
        assert_eq!(maps, TextureFlags::SECOND_NORMAL);
    }

    // REQ-ASSET-044, criterion 4: one coordinate for each vertex, whatever the file has.
    #[test]
    fn req_asset_044_every_vertex_has_its_coordinates_when_a_set_is_short_or_long() {
        let mut material = ModelMaterial {
            base_color_texture_index: Some(0),
            occlusion_texture_index: Some(0),
            ..Default::default()
        };
        material.placements[TextureSlot::Occlusion as usize].coordinates = 1;
        let mut model = square(material);
        let part = &mut model.meshes[0].parts[0];
        part.uvs = Some(vec![[0.5, 0.5]; 2]);
        part.second_uvs = Some(vec![[0.25, 0.75]; 9]);
        let other = part.clone();
        model.meshes[0].parts.push(other);
        let merged = merge_by_material(&model);
        let mesh = &merged[&(Some(0), 0, 1, (true, true))];
        assert_eq!(mesh.data.vertices.len(), 8);
        let short = [[0.5, 0.5], [0.5, 0.5], [0.0, 0.0], [0.0, 0.0]];
        assert_eq!(first_coordinates(mesh), [short, short].concat());
        assert_eq!(mesh.second.as_deref(), Some(&[[0.25, 0.75]; 8][..]));
    }

    // REQ-RND-157, criterion 2
    #[test]
    fn req_rnd_157_what_differs_in_being_seen_or_casting_is_meshes_apart() {
        let mut model = square(ModelMaterial::default());
        // A second node shows the same mesh and casts no shadow, as does what hangs on it.
        // A fourth only casts.
        let node = |shadow, parent| ModelNode {
            shadow,
            parent,
            ..model.nodes[0].clone()
        };
        let more = [
            node(NodeShadow::None, None),
            node(NodeShadow::Casts, Some(1)),
            node(NodeShadow::Only, None),
        ];
        model.nodes.extend(more);
        let merged = merge_by_material(&model);
        let sizes = |shown| merged[&(Some(0), 0, 1, shown)].data.vertices.len();
        let all = [(true, true), (true, false), (false, true)];
        assert_eq!((merged.len(), all.map(sizes)), (3, [4, 8, 4]));
        for shown in all {
            assert_eq!(merged[&(Some(0), 0, 1, shown)].shown, shown);
        }
    }
}
