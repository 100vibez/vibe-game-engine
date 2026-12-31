//! The form of the engine in which a pack holds a model (REQ-ASSET-018).
//!
//! The form is little-endian. It starts with the four bytes `VMDL` and the version, then the
//! luminance of an emissive value of 1, the nodes, the clips, the meshes, the materials and the
//! textures, in the order of the model. Vertex data is written as it is in memory, so reading it is a copy.
//! The same model gives the same bytes.
//!
//! A texture that names a picture file keeps the name, relative to the folder of the model, and
//! the picture stays an asset of its own. A picture inside the model is inside the form.

mod reading;

use std::path::Path;

use super::{
    AlphaMode, GroundLayers, MeshPart, Model, ModelClip, ModelMaterial, ModelTexture, NodeShadow,
};

pub(crate) use reading::decode;

/// The four bytes that a model in the form of the engine starts with.
const MAGIC: [u8; 4] = *b"VMDL";

/// The version of the form of a model in a pack. It is raised when the form changes; a game
/// refuses a model of another version and says to build the pack again.
pub const MODEL_FORM_VERSION: u32 = 7;

/// The model in the form of the engine. `folder` is the folder of the model file: the names of
/// picture files are kept relative to it.
pub(crate) fn encode(model: &Model, folder: Option<&Path>) -> Vec<u8> {
    let mut out = Writer::default();
    out.bytes(&MAGIC);
    out.u32(MODEL_FORM_VERSION);
    out.f32(model.emissive_luminance);
    out.len(model.nodes.len());
    for node in &model.nodes {
        out.text(node.name.as_deref());
        out.index(node.parent);
        out.index(node.mesh);
        node.transform.iter().flatten().for_each(|&v| out.f32(v));
        out.u8(match node.shadow {
            NodeShadow::Casts => 0,
            NodeShadow::None => 1,
            NodeShadow::Only => 2,
        });
    }
    out.len(model.clips.len());
    model
        .clips
        .iter()
        .for_each(|clip| clip_into(&mut out, clip));
    out.len(model.meshes.len());
    for mesh in &model.meshes {
        out.text(mesh.name.as_deref());
        out.len(mesh.parts.len());
        mesh.parts.iter().for_each(|part| part_into(&mut out, part));
    }
    out.len(model.materials.len());
    model
        .materials
        .iter()
        .for_each(|m| material_into(&mut out, m));
    out.len(model.textures.len());
    for texture in &model.textures {
        texture_into(&mut out, texture, folder);
    }
    out.0
}

fn clip_into(out: &mut Writer, clip: &ModelClip) {
    out.text(clip.name.as_deref());
    out.f32(clip.seconds);
    out.len(clip.poses);
    out.len(clip.tracks.len());
    for track in &clip.tracks {
        out.len(track.node);
        out.floats(track.positions.as_flattened());
        out.floats(track.rotations.as_flattened());
        out.floats(track.scales.as_flattened());
    }
}

fn part_into(out: &mut Writer, part: &MeshPart) {
    out.floats(part.positions.as_flattened());
    out.flag(part.normals.is_some());
    if let Some(normals) = &part.normals {
        out.floats(normals.as_flattened());
    }
    out.flag(part.uvs.is_some());
    if let Some(uvs) = &part.uvs {
        out.floats(uvs.as_flattened());
    }
    out.flag(part.second_uvs.is_some());
    if let Some(uvs) = &part.second_uvs {
        out.floats(uvs.as_flattened());
    }
    out.flag(part.indices.is_some());
    if let Some(indices) = &part.indices {
        out.len(indices.len());
        for &index in indices {
            out.u32(index);
        }
    }
    out.index(part.material_index);
}

fn material_into(out: &mut Writer, material: &ModelMaterial) {
    out.text(material.name.as_deref());
    material.base_color.iter().for_each(|&v| out.f32(v));
    out.f32(material.metallic);
    out.f32(material.roughness);
    material.emissive.iter().for_each(|&v| out.f32(v));
    out.f32(material.emissive_strength);
    out.f32(material.transmission);
    out.f32(material.clearcoat);
    out.f32(material.clearcoat_roughness);
    out.f32(material.normal_scale);
    out.f32(material.occlusion_strength);
    out.flag(material.double_sided);
    out.flag(material.skip_screen_reflections);
    match material.alpha_mode {
        AlphaMode::Opaque => out.u8(0),
        AlphaMode::Mask { cutoff } => {
            out.u8(1);
            out.f32(cutoff);
        }
        AlphaMode::Blend => out.u8(2),
    }
    for index in [
        material.base_color_texture_index,
        material.metallic_roughness_texture_index,
        material.normal_texture_index,
        material.occlusion_texture_index,
        material.emissive_texture_index,
        material.transmission_texture_index,
        material.clearcoat_texture_index,
    ] {
        out.index(index);
    }
    for placement in &material.placements {
        out.u32(placement.coordinates);
        out.f32(placement.offset[0]);
        out.f32(placement.offset[1]);
        out.f32(placement.rotation);
        out.f32(placement.scale[0]);
        out.f32(placement.scale[1]);
    }
    out.f32(material.diffuse_transmission);
    (material.diffuse_transmission_color.iter()).for_each(|&v| out.f32(v));
    out.index(material.diffuse_transmission_texture_index);
    out.index(material.diffuse_transmission_color_texture_index);
    layers_into(out, material.layers.as_ref());
}

fn layers_into(out: &mut Writer, layers: Option<&GroundLayers>) {
    out.flag(layers.is_some());
    let Some(layers) = layers else {
        return;
    };
    out.len(layers.mask);
    layers.channels.iter().for_each(|&layer| out.len(layer));
    out.f32(layers.tone);
    out.len(layers.set.len());
    for layer in &layers.set {
        out.len(layer.colour);
        out.len(layer.detail);
        out.f32(layer.metres);
    }
}

fn texture_into(out: &mut Writer, texture: &ModelTexture, folder: Option<&Path>) {
    out.text(texture.name.as_deref());
    out.len(texture.data.len());
    out.bytes(&texture.data);
    out.text(texture.mime_type.as_deref());
    let name = texture.path.as_deref().map(|path| {
        let path = folder
            .and_then(|f| path.strip_prefix(f).ok())
            .unwrap_or(path);
        let parts: Vec<_> = path.iter().map(|part| part.to_string_lossy()).collect();
        parts.join("/")
    });
    out.text(name.as_deref());
    out.len(texture.image_index);
}

/// The bytes of a form, as they are written.
#[derive(Default)]
struct Writer(Vec<u8>);

impl Writer {
    fn bytes(&mut self, bytes: &[u8]) {
        self.0.extend_from_slice(bytes);
    }

    fn u8(&mut self, value: u8) {
        self.0.push(value);
    }

    fn u32(&mut self, value: u32) {
        self.bytes(&value.to_le_bytes());
    }

    fn f32(&mut self, value: f32) {
        self.bytes(&value.to_le_bytes());
    }

    fn flag(&mut self, value: bool) {
        self.u8(u8::from(value));
    }

    /// A count or an index. A model with more than 2³² of anything does not fit in a pack,
    /// whose assets are smaller than 4 GiB.
    #[allow(clippy::cast_possible_truncation)]
    fn len(&mut self, value: usize) {
        self.u32(value as u32);
    }

    fn index(&mut self, value: Option<usize>) {
        self.flag(value.is_some());
        if let Some(value) = value {
            self.len(value);
        }
    }

    fn text(&mut self, value: Option<&str>) {
        self.flag(value.is_some());
        if let Some(value) = value {
            self.len(value.len());
            self.bytes(value.as_bytes());
        }
    }

    /// A count of floats, then the floats.
    fn floats(&mut self, values: &[f32]) {
        self.len(values.len());
        for &value in values {
            self.f32(value);
        }
    }
}
