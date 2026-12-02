//! GLTF model loading functionality.
//!
//! Provides structures and loaders for parsing GLTF and GLB files,
//! extracting mesh data, materials, and embedded textures.

use std::path::Path;
use thiserror::Error;

/// Error type for GLTF loading operations.
#[derive(Debug, Error)]
pub enum GltfError {
    /// IO error while reading file.
    #[error("IO error: {0}")]
    IoError(#[from] std::io::Error),

    /// GLTF parsing failed.
    #[error("Parse error: {0}")]
    ParseError(String),

    /// Required data is missing from the GLTF file.
    #[error("Missing data: {0}")]
    MissingData(String),

    /// Unsupported GLTF feature encountered.
    #[error("Unsupported feature: {0}")]
    UnsupportedFeature(String),
}

/// A texture embedded in or referenced by a GLTF file.
#[derive(Debug, Clone)]
pub struct GltfTexture {
    /// Optional name of the texture.
    pub name: Option<String>,

    /// Raw image data.
    pub data: Vec<u8>,

    /// MIME type of the image (e.g., "image/png", "image/jpeg").
    pub mime_type: Option<String>,
}

/// Material properties from a GLTF file.
#[derive(Debug, Clone)]
pub struct GltfMaterial {
    /// Optional name of the material.
    pub name: Option<String>,

    /// Base color factor (RGBA).
    pub base_color: [f32; 4],

    /// Metallic factor (0.0 = dielectric, 1.0 = metallic).
    pub metallic: f32,

    /// Roughness factor (0.0 = smooth, 1.0 = rough).
    pub roughness: f32,

    /// Index of the base color texture, if any.
    pub base_color_texture_index: Option<usize>,
}

impl Default for GltfMaterial {
    fn default() -> Self {
        Self {
            name: None,
            base_color: [1.0, 1.0, 1.0, 1.0],
            metallic: 1.0,
            roughness: 1.0,
            base_color_texture_index: None,
        }
    }
}

/// A single primitive within a GLTF mesh.
#[derive(Debug, Clone)]
pub struct GltfPrimitive {
    /// Vertex positions.
    pub positions: Vec<[f32; 3]>,

    /// Vertex normals (optional).
    pub normals: Option<Vec<[f32; 3]>>,

    /// Texture coordinates (UV mapping, optional).
    pub uvs: Option<Vec<[f32; 2]>>,

    /// Index buffer for indexed rendering (optional).
    pub indices: Option<Vec<u32>>,

    /// Index of the material to use for this primitive.
    pub material_index: Option<usize>,
}

/// A mesh loaded from a GLTF file.
#[derive(Debug, Clone)]
pub struct GltfMesh {
    /// Optional name of the mesh.
    pub name: Option<String>,

    /// Primitives that make up this mesh.
    pub primitives: Vec<GltfPrimitive>,
}

/// A mesh placed in the scene of a GLTF file.
#[derive(Debug, Clone, PartialEq)]
pub struct GltfNode {
    /// Index into [`GltfScene::meshes`].
    pub mesh_index: usize,

    /// Column-major transform relative to the file's origin.
    pub transform: [[f32; 4]; 4],
}

/// The complete scene loaded from a GLTF file.
#[derive(Debug, Clone)]
pub struct GltfScene {
    /// Placed meshes of the default scene, with parent transforms applied.
    pub nodes: Vec<GltfNode>,

    /// All meshes in the scene.
    pub meshes: Vec<GltfMesh>,

    /// All materials in the scene.
    pub materials: Vec<GltfMaterial>,

    /// All textures in the scene.
    pub textures: Vec<GltfTexture>,
}

/// GLTF file loader.
pub struct GltfLoader;

impl GltfLoader {
    /// Load a GLTF file from bytes.
    ///
    /// # Arguments
    ///
    /// * `bytes` - The raw bytes of the GLTF or GLB file
    ///
    /// # Returns
    ///
    /// A `GltfScene` containing all loaded meshes, materials, and textures.
    pub fn load_from_bytes(bytes: &[u8]) -> Result<GltfScene, GltfError> {
        // Detect if this is GLB (binary) or GLTF (JSON)
        if bytes.len() >= 4 && &bytes[0..4] == b"glTF" {
            Self::load_glb_from_bytes(bytes)
        } else {
            Self::load_gltf_json_from_bytes(bytes)
        }
    }

    /// Load a GLTF file from a file path.
    ///
    /// # Arguments
    ///
    /// * `path` - Path to the GLTF or GLB file
    ///
    /// # Returns
    ///
    /// A `GltfScene` containing all loaded meshes, materials, and textures.
    pub fn load_from_file(path: impl AsRef<Path>) -> Result<GltfScene, GltfError> {
        let path = path.as_ref();
        let bytes = std::fs::read(path)?;
        let gltf =
            gltf::Gltf::from_slice(&bytes).map_err(|e| GltfError::ParseError(e.to_string()))?;
        // Buffers can be separate files next to the GLTF file.
        let buffers = gltf::import_buffers(&gltf.document, path.parent(), gltf.blob)
            .map_err(|e| GltfError::ParseError(e.to_string()))?;
        Self::parse_gltf_document(gltf.document, buffers)
    }

    /// Load a binary GLB file from bytes.
    ///
    /// # Arguments
    ///
    /// * `bytes` - The raw bytes of the GLB file
    ///
    /// # Returns
    ///
    /// A `GltfScene` containing all loaded meshes, materials, and textures.
    pub fn load_glb_from_bytes(bytes: &[u8]) -> Result<GltfScene, GltfError> {
        // Use import_slice which correctly handles GLB format and extracts
        // the BIN chunk properly (passing full GLB bytes as blob is wrong)
        let (document, buffer_data, _images) =
            gltf::import_slice(bytes).map_err(|e| GltfError::ParseError(e.to_string()))?;

        Self::parse_gltf_document(document, buffer_data)
    }

    /// Load a JSON GLTF file from bytes (without external resources).
    fn load_gltf_json_from_bytes(bytes: &[u8]) -> Result<GltfScene, GltfError> {
        let gltf =
            gltf::Gltf::from_slice(bytes).map_err(|e| GltfError::ParseError(e.to_string()))?;

        // For JSON GLTF, we can't easily load external buffers without a base path
        // This will only work for GLTF files with embedded data URIs
        let buffer_data = vec![];

        Self::parse_gltf(gltf, buffer_data)
    }

    /// Parse a GLTF Document with buffer data into a `GltfScene`.
    ///
    /// This is used by `import_slice` which returns a `Document` directly.
    #[allow(clippy::needless_pass_by_value)]
    fn parse_gltf_document(
        document: gltf::Document,
        buffer_data: Vec<gltf::buffer::Data>,
    ) -> Result<GltfScene, GltfError> {
        let mut meshes = Vec::new();
        let mut materials = Vec::new();
        let mut textures = Vec::new();

        // Load materials
        for material in document.materials() {
            materials.push(Self::parse_material(&material));
        }

        // Load textures
        for texture in document.textures() {
            if let Some(gltf_texture) = Self::parse_texture(&texture, &buffer_data) {
                textures.push(gltf_texture);
            }
        }

        // Load meshes
        for mesh in document.meshes() {
            let mut primitives = Vec::new();

            for primitive in mesh.primitives() {
                let reader =
                    primitive.reader(|buffer| buffer_data.get(buffer.index()).map(|d| &d.0[..]));

                // Read positions (required)
                let positions = reader
                    .read_positions()
                    .ok_or_else(|| {
                        GltfError::MissingData("Mesh positions are required".to_string())
                    })?
                    .collect::<Vec<[f32; 3]>>();

                // Read normals (optional)
                let normals = reader
                    .read_normals()
                    .map(Iterator::collect::<Vec<[f32; 3]>>);

                // Read UVs (optional)
                let uvs = reader
                    .read_tex_coords(0)
                    .map(|uvs| uvs.into_f32().collect::<Vec<[f32; 2]>>());

                // Read indices (optional)
                let indices = reader
                    .read_indices()
                    .map(|i| i.into_u32().collect::<Vec<u32>>());

                // Get material index
                let material_index = primitive.material().index();

                primitives.push(GltfPrimitive {
                    positions,
                    normals,
                    uvs,
                    indices,
                    material_index,
                });
            }

            meshes.push(GltfMesh {
                name: mesh.name().map(String::from),
                primitives,
            });
        }

        let mut nodes = Vec::new();
        let scene = document
            .default_scene()
            .or_else(|| document.scenes().next());
        for node in scene.iter().flat_map(gltf::Scene::nodes) {
            Self::collect_nodes(&node, glam::Mat4::IDENTITY, &mut nodes);
        }

        Ok(GltfScene {
            nodes,
            meshes,
            materials,
            textures,
        })
    }

    /// Collects a node and its children, with transforms relative to the file.
    fn collect_nodes(node: &gltf::Node, parent: glam::Mat4, nodes: &mut Vec<GltfNode>) {
        let transform = parent * glam::Mat4::from_cols_array_2d(&node.transform().matrix());
        if let Some(mesh) = node.mesh() {
            nodes.push(GltfNode {
                mesh_index: mesh.index(),
                transform: transform.to_cols_array_2d(),
            });
        }
        for child in node.children() {
            Self::collect_nodes(&child, transform, nodes);
        }
    }

    /// Parse a GLTF structure with buffer data into a `GltfScene`.
    ///
    /// This is used for JSON GLTF files parsed with `Gltf::from_slice`.
    #[allow(clippy::needless_pass_by_value)]
    fn parse_gltf(
        gltf: gltf::Gltf,
        buffer_data: Vec<gltf::buffer::Data>,
    ) -> Result<GltfScene, GltfError> {
        // Delegate to the document parser (Gltf wraps Document)
        Self::parse_gltf_document(gltf.document, buffer_data)
    }

    /// Parse a GLTF material into our material structure.
    fn parse_material(material: &gltf::Material) -> GltfMaterial {
        let pbr = material.pbr_metallic_roughness();

        GltfMaterial {
            name: material.name().map(String::from),
            base_color: pbr.base_color_factor(),
            metallic: pbr.metallic_factor(),
            roughness: pbr.roughness_factor(),
            base_color_texture_index: pbr.base_color_texture().map(|info| info.texture().index()),
        }
    }

    /// Parse a GLTF texture and extract its image data.
    fn parse_texture(
        texture: &gltf::Texture,
        buffer_data: &[gltf::buffer::Data],
    ) -> Option<GltfTexture> {
        let source = texture.source();
        let name = source.name().map(String::from);

        match source.source() {
            gltf::image::Source::View { view, mime_type } => {
                let buffer = &buffer_data.get(view.buffer().index())?.0;
                let start = view.offset();
                let end = start + view.length();
                let data = buffer.get(start..end)?.to_vec();

                Some(GltfTexture {
                    name,
                    data,
                    mime_type: Some(mime_type.to_string()),
                })
            }
            gltf::image::Source::Uri { uri, mime_type } => {
                // Handle data URIs
                if uri.starts_with("data:") {
                    // Parse data URI: data:[<mime-type>][;base64],<data>
                    if let Some(comma_pos) = uri.find(',') {
                        let header = &uri[5..comma_pos];
                        let data_str = &uri[comma_pos + 1..];

                        let is_base64 = header.contains("base64");
                        let mime = if let Some(semicolon) = header.find(';') {
                            Some(header[..semicolon].to_string())
                        } else {
                            mime_type.map(String::from)
                        };

                        let data = if is_base64 {
                            // Decode base64
                            base64_decode(data_str).ok()?
                        } else {
                            // URL decode
                            urlencoding::decode(data_str)
                                .ok()?
                                .into_owned()
                                .into_bytes()
                        };

                        return Some(GltfTexture {
                            name,
                            data,
                            mime_type: mime,
                        });
                    }
                }

                // External URIs are not supported in this basic implementation
                None
            }
        }
    }
}

/// Simple base64 decoder (basic implementation).
#[allow(clippy::cast_possible_truncation)]
fn base64_decode(input: &str) -> Result<Vec<u8>, GltfError> {
    const BASE64_CHARS: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

    let input = input.trim();
    let mut result = Vec::new();
    let mut buffer = 0u32;
    let mut bits = 0;

    for ch in input.chars() {
        if ch == '=' {
            break;
        }

        let value = BASE64_CHARS
            .find(ch)
            .ok_or_else(|| GltfError::ParseError("Invalid base64 character".to_string()))?
            as u32;

        buffer = (buffer << 6) | value;
        bits += 6;

        if bits >= 8 {
            bits -= 8;
            result.push((buffer >> bits) as u8);
            buffer &= (1 << bits) - 1;
        }
    }

    Ok(result)
}

#[cfg(test)]
#[allow(clippy::float_cmp)]
mod tests {
    use super::*;

    #[test]
    fn test_gltf_texture_creation() {
        let texture = GltfTexture {
            name: Some("test_texture".to_string()),
            data: vec![0, 1, 2, 3],
            mime_type: Some("image/png".to_string()),
        };

        assert_eq!(texture.name, Some("test_texture".to_string()));
        assert_eq!(texture.data.len(), 4);
        assert_eq!(texture.mime_type, Some("image/png".to_string()));
    }

    #[test]
    fn test_gltf_material_default() {
        let material = GltfMaterial::default();

        assert_eq!(material.base_color, [1.0, 1.0, 1.0, 1.0]);
        assert_eq!(material.metallic, 1.0);
        assert_eq!(material.roughness, 1.0);
        assert_eq!(material.base_color_texture_index, None);
    }

    #[test]
    fn test_gltf_material_creation() {
        let material = GltfMaterial {
            name: Some("metal".to_string()),
            base_color: [0.8, 0.8, 0.8, 1.0],
            metallic: 0.9,
            roughness: 0.1,
            base_color_texture_index: Some(0),
        };

        assert_eq!(material.name, Some("metal".to_string()));
        assert_eq!(material.base_color[0], 0.8);
        assert_eq!(material.metallic, 0.9);
        assert_eq!(material.roughness, 0.1);
        assert_eq!(material.base_color_texture_index, Some(0));
    }

    #[test]
    fn test_gltf_primitive_creation() {
        let primitive = GltfPrimitive {
            positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
            normals: Some(vec![[0.0, 0.0, 1.0], [0.0, 0.0, 1.0], [0.0, 0.0, 1.0]]),
            uvs: Some(vec![[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]]),
            indices: Some(vec![0, 1, 2]),
            material_index: Some(0),
        };

        assert_eq!(primitive.positions.len(), 3);
        assert_eq!(primitive.normals.as_ref().unwrap().len(), 3);
        assert_eq!(primitive.uvs.as_ref().unwrap().len(), 3);
        assert_eq!(primitive.indices.as_ref().unwrap().len(), 3);
        assert_eq!(primitive.material_index, Some(0));
    }

    #[test]
    fn test_gltf_mesh_creation() {
        let mesh = GltfMesh {
            name: Some("test_mesh".to_string()),
            primitives: vec![GltfPrimitive {
                positions: vec![[0.0, 0.0, 0.0]],
                normals: None,
                uvs: None,
                indices: None,
                material_index: None,
            }],
        };

        assert_eq!(mesh.name, Some("test_mesh".to_string()));
        assert_eq!(mesh.primitives.len(), 1);
    }

    #[test]
    fn test_gltf_scene_creation() {
        let scene = GltfScene {
            nodes: vec![],
            meshes: vec![],
            materials: vec![],
            textures: vec![],
        };

        assert_eq!(scene.meshes.len(), 0);
        assert_eq!(scene.materials.len(), 0);
        assert_eq!(scene.textures.len(), 0);
    }

    #[test]
    fn test_base64_decode() {
        // "Hello" in base64 is "SGVsbG8="
        let result = base64_decode("SGVsbG8=").unwrap();
        assert_eq!(result, b"Hello");

        // "ABC" in base64 is "QUJD"
        let result = base64_decode("QUJD").unwrap();
        assert_eq!(result, b"ABC");
    }

    #[test]
    fn test_gltf_error_display() {
        let error = GltfError::ParseError("test error".to_string());
        assert_eq!(error.to_string(), "Parse error: test error");

        let error = GltfError::MissingData("positions".to_string());
        assert_eq!(error.to_string(), "Missing data: positions");

        let error = GltfError::UnsupportedFeature("feature".to_string());
        assert_eq!(error.to_string(), "Unsupported feature: feature");
    }

    /// Tests that the GLTF loader produces valid vertex data (no garbage values).
    /// This test is skipped if the test file doesn't exist.
    #[test]
    fn test_gltf_loader_no_garbage_data() {
        let test_path = "/Users/gpan/Documents/Karts Project/Content/Models/fox_kart.glb";
        if !std::path::Path::new(test_path).exists() {
            println!("Test file not found, skipping");
            return;
        }

        let scene = GltfLoader::load_from_file(test_path).expect("Failed to load GLB file");

        assert!(!scene.meshes.is_empty(), "Should have at least one mesh");

        for mesh in &scene.meshes {
            for primitive in &mesh.primitives {
                assert!(
                    !primitive.positions.is_empty(),
                    "Primitive should have positions"
                );

                // Check that positions are valid (not garbage)
                let mut bad_count = 0;
                for (i, pos) in primitive.positions.iter().enumerate() {
                    let is_bad = !pos[0].is_finite()
                        || !pos[1].is_finite()
                        || !pos[2].is_finite()
                        || pos[0].abs() > 100.0
                        || pos[1].abs() > 100.0
                        || pos[2].abs() > 100.0;

                    if is_bad {
                        if bad_count < 5 {
                            println!("Bad vertex {i}: {pos:?}");
                        }
                        bad_count += 1;
                    }
                }

                assert_eq!(
                    bad_count,
                    0,
                    "Found {} bad vertices out of {}",
                    bad_count,
                    primitive.positions.len()
                );

                // Verify first few positions look reasonable
                println!("First 5 positions:");
                for i in 0..5.min(primitive.positions.len()) {
                    println!("  Position[{}]: {:?}", i, primitive.positions[i]);
                }
            }
        }
    }
}
