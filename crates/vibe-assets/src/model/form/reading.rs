//! Reading a model from the form of the engine.

use std::path::Path;

use super::{MAGIC, MODEL_FORM_VERSION};
use crate::model::{
    AlphaMode, ClipTrack, GroundLayer, GroundLayers, MeshInModel, MeshPart, Model, ModelClip,
    ModelError, ModelMaterial, ModelNode, ModelTexture, NodeShadow, TexturePlacement,
    LAYERS_OF_A_SET, MIXED_LAYERS,
};
use crate::PictureSettings;

/// Reads a model from the form of the engine. `folder` is the folder of the model file, which
/// the names of picture files are relative to.
///
/// # Errors
///
/// [`ModelError::OtherForm`] for a form of another version, and [`ModelError::NotTheForm`] for
/// bytes that are not the form or are cut short.
pub(crate) fn decode(bytes: &[u8], folder: Option<&Path>) -> Result<Model, ModelError> {
    let mut input = Reader(bytes);
    if input.take(MAGIC.len())? != MAGIC {
        return Err(ModelError::NotTheForm(
            "it does not start as the form".into(),
        ));
    }
    let found = input.u32()?;
    if found != MODEL_FORM_VERSION {
        let expected = MODEL_FORM_VERSION;
        return Err(ModelError::OtherForm { found, expected });
    }
    let emissive_luminance = input.f32()?;
    let nodes = input.list(node)?;
    if (nodes.iter().enumerate()).any(|(at, node)| node.parent.is_some_and(|p| p >= at)) {
        return Err(ModelError::NotTheForm(
            "a node stands before the one that it hangs on".into(),
        ));
    }
    let clips = input.list(|input| clip(input, nodes.len()))?;
    let meshes = input.list(|input| {
        let name = input.text()?;
        let primitives = input.list(part)?;
        Ok(MeshInModel {
            name,
            parts: primitives,
        })
    })?;
    let materials = input.list(material)?;
    let textures = input.list(|input| texture(input, folder))?;
    if !input.0.is_empty() {
        return Err(ModelError::NotTheForm(
            "bytes are left after the model".into(),
        ));
    }
    Ok(Model {
        nodes,
        clips,
        meshes,
        materials,
        textures,
        picture_settings: PictureSettings::default(),
        level_sizes: Vec::new(),
        emissive_luminance,
    })
}

fn node(input: &mut Reader) -> Result<ModelNode, ModelError> {
    let name = input.text()?;
    let parent = input.maybe(Reader::len)?;
    let mesh = input.maybe(Reader::len)?;
    let mut transform = [[0.0; 4]; 4];
    for value in transform.iter_mut().flatten() {
        *value = input.f32()?;
    }
    Ok(ModelNode {
        name,
        parent,
        mesh,
        transform,
        shadow: match input.u8()? {
            0 => NodeShadow::Casts,
            1 => NodeShadow::None,
            2 => NodeShadow::Only,
            _ => return Err(ModelError::NotTheForm("a shadow is not 0, 1 or 2".into())),
        },
    })
}

/// A clip for a model with so many `nodes`.
fn clip(input: &mut Reader, nodes: usize) -> Result<ModelClip, ModelError> {
    let name = input.text()?;
    let seconds = input.f32()?;
    let poses = input.len()?;
    let tracks = input.list(|input| {
        let track = ClipTrack {
            node: input.len()?,
            positions: input.vectors()?,
            rotations: input.vectors()?,
            scales: input.vectors()?,
        };
        let counts = [
            track.positions.len(),
            track.rotations.len(),
            track.scales.len(),
        ];
        if track.node >= nodes || counts.iter().any(|count| ![0, poses].contains(count)) {
            return Err(ModelError::NotTheForm("a clip does not fit it".into()));
        }
        Ok(track)
    })?;
    Ok(ModelClip {
        name,
        seconds,
        poses,
        tracks,
    })
}

fn part(input: &mut Reader) -> Result<MeshPart, ModelError> {
    let positions = input.vectors::<3>()?;
    let normals = input.maybe(Reader::vectors::<3>)?;
    let uvs = input.maybe(Reader::vectors::<2>)?;
    let second_uvs = input.maybe(Reader::vectors::<2>)?;
    let indices = input.maybe(Reader::words)?;
    let material_index = input.maybe(Reader::len)?;
    Ok(MeshPart {
        positions,
        normals,
        uvs,
        second_uvs,
        indices,
        material_index,
    })
}

fn material(input: &mut Reader) -> Result<ModelMaterial, ModelError> {
    let name = input.text()?;
    let base_color = input.floats::<4>()?;
    let (metallic, roughness) = (input.f32()?, input.f32()?);
    let emissive = input.floats::<3>()?;
    let emissive_strength = input.f32()?;
    let transmission = input.f32()?;
    let (clearcoat, clearcoat_roughness) = (input.f32()?, input.f32()?);
    let (normal_scale, occlusion_strength) = (input.f32()?, input.f32()?);
    let (double_sided, skip_screen_reflections) = (input.flag()?, input.flag()?);
    let alpha_mode = alpha_mode(input)?;
    let mut indices = [None; 7];
    for index in &mut indices {
        *index = input.maybe(Reader::len)?;
    }
    let [base, metal, normal, occlusion, emissive_texture, glass, coat] = indices;
    Ok(ModelMaterial {
        name,
        base_color,
        metallic,
        roughness,
        emissive,
        emissive_strength,
        transmission,
        transmission_texture_index: glass,
        clearcoat,
        clearcoat_roughness,
        clearcoat_texture_index: coat,
        normal_scale,
        occlusion_strength,
        double_sided,
        skip_screen_reflections,
        alpha_mode,
        base_color_texture_index: base,
        metallic_roughness_texture_index: metal,
        normal_texture_index: normal,
        occlusion_texture_index: occlusion,
        emissive_texture_index: emissive_texture,
        placements: placements(input)?,
        diffuse_transmission: input.f32()?,
        diffuse_transmission_color: input.floats::<3>()?,
        diffuse_transmission_texture_index: input.maybe(Reader::len)?,
        diffuse_transmission_color_texture_index: input.maybe(Reader::len)?,
        layers: input.maybe(layers)?,
    })
}

fn alpha_mode(input: &mut Reader) -> Result<AlphaMode, ModelError> {
    match input.u8()? {
        0 => Ok(AlphaMode::Opaque),
        1 => Ok(AlphaMode::Mask {
            cutoff: input.f32()?,
        }),
        2 => Ok(AlphaMode::Blend),
        _ => Err(ModelError::NotTheForm("an alpha mode is unknown".into())),
    }
}

/// The layers of ground of a material (REQ-RND-167).
fn layers(input: &mut Reader) -> Result<GroundLayers, ModelError> {
    let mask = input.len()?;
    let mut channels = [0; MIXED_LAYERS];
    for channel in &mut channels {
        *channel = input.len()?;
    }
    let tone = input.f32()?;
    let count = input.len()?;
    if count > LAYERS_OF_A_SET || channels.iter().any(|&channel| channel >= count) {
        return Err(ModelError::NotTheForm(
            "a layer of ground is unknown".into(),
        ));
    }
    let mut set = Vec::with_capacity(count);
    for _ in 0..count {
        set.push(GroundLayer {
            colour: input.len()?,
            detail: input.len()?,
            metres: input.f32()?,
        });
    }
    Ok(GroundLayers {
        mask,
        channels,
        tone,
        set,
    })
}

/// Where the textures of a material lie, in the order of its slots.
fn placements(input: &mut Reader) -> Result<[TexturePlacement; 8], ModelError> {
    let mut placements = [TexturePlacement::default(); 8];
    for placement in &mut placements {
        *placement = TexturePlacement {
            coordinates: input.u32()?,
            offset: input.floats::<2>()?,
            rotation: input.f32()?,
            scale: input.floats::<2>()?,
        };
    }
    Ok(placements)
}

fn texture(input: &mut Reader, folder: Option<&Path>) -> Result<ModelTexture, ModelError> {
    let name = input.text()?;
    let size = input.len()?;
    let data = input.take(size)?.to_vec();
    let mime_type = input.text()?;
    let path = input.text()?.map(|name| match folder {
        Some(folder) => folder.join(name),
        None => name.into(),
    });
    let image_index = input.len()?;
    Ok(ModelTexture {
        name,
        data,
        mime_type,
        path,
        image_index,
    })
}

/// The bytes of a form that are not read yet.
struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, size: usize) -> Result<&'a [u8], ModelError> {
        if size > self.0.len() {
            return Err(ModelError::NotTheForm("it is cut short".into()));
        }
        let (taken, rest) = self.0.split_at(size);
        self.0 = rest;
        Ok(taken)
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N], ModelError> {
        let mut array = [0; N];
        array.copy_from_slice(self.take(N)?);
        Ok(array)
    }

    fn u8(&mut self) -> Result<u8, ModelError> {
        Ok(self.array::<1>()?[0])
    }

    fn u32(&mut self) -> Result<u32, ModelError> {
        self.array().map(u32::from_le_bytes)
    }

    fn f32(&mut self) -> Result<f32, ModelError> {
        self.array().map(f32::from_le_bytes)
    }

    fn len(&mut self) -> Result<usize, ModelError> {
        Ok(self.u32()? as usize)
    }

    fn flag(&mut self) -> Result<bool, ModelError> {
        match self.u8()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(ModelError::NotTheForm("a flag is neither 0 nor 1".into())),
        }
    }

    fn floats<const N: usize>(&mut self) -> Result<[f32; N], ModelError> {
        let mut values = [0.0; N];
        for value in &mut values {
            *value = self.f32()?;
        }
        Ok(values)
    }

    /// A value when its flag is set.
    fn maybe<T>(
        &mut self,
        read: impl FnOnce(&mut Self) -> Result<T, ModelError>,
    ) -> Result<Option<T>, ModelError> {
        if self.flag()? {
            read(self).map(Some)
        } else {
            Ok(None)
        }
    }

    fn text(&mut self) -> Result<Option<String>, ModelError> {
        self.maybe(|input| {
            let size = input.len()?;
            let text = std::str::from_utf8(input.take(size)?);
            let text = text.map_err(|_| ModelError::NotTheForm("a name is not UTF-8".into()));
            Ok(text?.to_owned())
        })
    }

    /// A count, then that many values. A count that the bytes left cannot hold is an error
    /// before anything is made for it: every value takes at least one byte.
    fn list<T>(
        &mut self,
        mut read: impl FnMut(&mut Self) -> Result<T, ModelError>,
    ) -> Result<Vec<T>, ModelError> {
        let count = self.len()?;
        if count > self.0.len() {
            return Err(ModelError::NotTheForm("it is cut short".into()));
        }
        (0..count).map(|_| read(self)).collect()
    }

    /// A count, then that many numbers of 32 bits.
    fn words(&mut self) -> Result<Vec<u32>, ModelError> {
        let count = self.len()?;
        let bytes = self.take(count.saturating_mul(4))?;
        let (words, _) = bytes.as_chunks::<4>();
        Ok(words.iter().copied().map(u32::from_le_bytes).collect())
    }

    /// A count of floats, then the floats, in vectors of `N`.
    fn vectors<const N: usize>(&mut self) -> Result<Vec<[f32; N]>, ModelError> {
        let count = self.len()?;
        if !count.is_multiple_of(N) {
            return Err(ModelError::NotTheForm("vectors are cut short".into()));
        }
        let bytes = self.take(count.saturating_mul(4))?;
        let (words, _) = bytes.as_chunks::<4>();
        let (vectors, _) = words.as_chunks::<N>();
        Ok(vectors
            .iter()
            .map(|vector| vector.map(f32::from_le_bytes))
            .collect())
    }
}
