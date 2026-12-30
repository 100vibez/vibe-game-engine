//! Where the textures of a material lie on its mesh (REQ-ASSET-044).

use super::ModelMaterial;

/// The textures that a material of a model can have.
///
/// The order is that in which they are given coordinates: see
/// [`ModelMaterial::coordinate_streams`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TextureSlot {
    /// The base colour, with the opacity.
    BaseColor,
    /// Metalness and roughness.
    MetallicRoughness,
    /// The normal map.
    Normal,
    /// The occlusion map.
    Occlusion,
    /// What the surface gives off.
    Emissive,
    /// How much light passes through.
    Transmission,
    /// How much of a clear coat there is, and its roughness.
    ClearCoat,
    /// How much light a thin surface passes to its far side, and its colour: one picture
    /// for both (REQ-RND-154).
    DiffuseTransmission,
}

impl TextureSlot {
    /// Every slot, in its order.
    pub const ALL: [Self; 8] = [
        Self::BaseColor,
        Self::MetallicRoughness,
        Self::Normal,
        Self::Occlusion,
        Self::Emissive,
        Self::Transmission,
        Self::ClearCoat,
        Self::DiffuseTransmission,
    ];

    /// The slot whose picture this one is put into, as the renderer has no room for one more:
    /// transmission lies in that of the emission (ADR-0154), and the clear coat in that of the
    /// occlusion (ADR-0223).
    #[must_use]
    pub fn shares(self) -> Option<Self> {
        match self {
            Self::Transmission => Some(Self::Emissive),
            Self::ClearCoat => Some(Self::Occlusion),
            _ => None,
        }
    }

    /// The slot as a message names it.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::BaseColor => "base colour",
            Self::MetallicRoughness => "metallic-roughness",
            Self::Normal => "normal",
            Self::Occlusion => "occlusion",
            Self::Emissive => "emissive",
            Self::Transmission => "transmission",
            Self::ClearCoat => "clear coat",
            Self::DiffuseTransmission => "diffuse transmission",
        }
    }
}

/// Where a texture lies on a mesh: the set of texture coordinates that it reads, and how
/// they are scaled, turned and moved first, as `KHR_texture_transform` of glTF has it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TexturePlacement {
    /// The set of texture coordinates of the mesh: 0 or 1.
    pub coordinates: u32,
    /// Added to the coordinate, after the scale and the turn.
    pub offset: [f32; 2],
    /// The turn of the coordinate around its origin, in radians: counter-clockwise in a
    /// picture of the coordinates with `v` downwards, as glTF has them.
    pub rotation: f32,
    /// Multiplies the coordinate: 30 repeats the texture 30 times.
    pub scale: [f32; 2],
}

impl Default for TexturePlacement {
    /// The first set of coordinates, as the mesh has them.
    fn default() -> Self {
        Self {
            coordinates: 0,
            offset: [0.0, 0.0],
            rotation: 0.0,
            scale: [1.0, 1.0],
        }
    }
}

impl TexturePlacement {
    /// The matrix, by columns, and the offset that give the coordinate of the mesh back from the
    /// one at which the texture is read. `None` for a scale of zero, which has no way back.
    #[must_use]
    pub fn undone(&self) -> Option<([f32; 4], [f32; 2])> {
        let [across, down] = self.scale;
        if !(across * down).is_normal() {
            return None;
        }
        let (sin, cos) = self.rotation.sin_cos();
        let matrix = [cos / across, sin / down, -sin / across, cos / down];
        let [u, v] = self.offset;
        let start = [0, 1].map(|row| -(matrix[row] * u + matrix[row + 2] * v));
        Some((matrix, start))
    }

    /// The coordinate at which the texture is read for a coordinate of the mesh: scaled,
    /// then turned, then moved.
    #[must_use]
    pub fn applied(&self, coordinate: [f32; 2]) -> [f32; 2] {
        let [u, v] = [coordinate[0] * self.scale[0], coordinate[1] * self.scale[1]];
        if self.rotation == 0.0 {
            return [u + self.offset[0], v + self.offset[1]];
        }
        let (sin, cos) = self.rotation.sin_cos();
        [
            cos * u + sin * v + self.offset[0],
            cos * v - sin * u + self.offset[1],
        ]
    }
}

/// The coordinates that the mesh of a material carries for its textures.
///
/// A mesh has two: the first for the base colour, and a second for the textures that lie
/// otherwise, such as an occlusion map on the second set of the file, or a normal map that
/// repeats while the colour does not.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CoordinateStreams {
    /// How the first coordinate of a vertex comes from the file.
    pub first: TexturePlacement,
    /// How the second coordinate comes from the file, when a texture needs one.
    pub second: Option<TexturePlacement>,
    /// The slots that read the second coordinate.
    pub on_second: Vec<TextureSlot>,
    /// The slots whose placement neither coordinate has: a third one. Their textures are
    /// not applied.
    pub left_out: Vec<TextureSlot>,
}

impl CoordinateStreams {
    /// Whether the texture of `slot` reads the second coordinate.
    #[must_use]
    pub fn reads_second(&self, slot: TextureSlot) -> bool {
        self.on_second.contains(&slot)
    }

    /// Whether the texture of `slot` is not applied.
    #[must_use]
    pub fn leaves_out(&self, slot: TextureSlot) -> bool {
        self.left_out.contains(&slot)
    }
}

impl ModelMaterial {
    /// The index of the texture of a slot, if it has one.
    #[must_use]
    pub fn texture_index(&self, slot: TextureSlot) -> Option<usize> {
        // The picture of the light that passes has the place of these two (REQ-RND-154).
        let replaced = matches!(slot, TextureSlot::Emissive | TextureSlot::Transmission);
        if replaced && self.passes_light() {
            return None;
        }
        match slot {
            TextureSlot::BaseColor => self.base_color_texture_index,
            TextureSlot::MetallicRoughness => self.metallic_roughness_texture_index,
            TextureSlot::Normal => self.normal_texture_index,
            TextureSlot::Occlusion => self.occlusion_texture_index,
            TextureSlot::Emissive => self.emissive_texture_index,
            TextureSlot::Transmission => self.transmission_texture_index,
            TextureSlot::ClearCoat => self.clearcoat_texture_index,
            TextureSlot::DiffuseTransmission => self
                .diffuse_transmission_color_texture_index
                .or(self.diffuse_transmission_texture_index),
        }
    }

    /// Whether the material is a thin one that passes light to its far side (REQ-RND-154).
    /// One with an emission or of clear glass is not: a renderer keeps the share that passes
    /// where it keeps those (ADR-0225). The reader of model files gives a material only one
    /// of them; a model made in code can name more.
    #[must_use]
    pub fn passes_light(&self) -> bool {
        let glows = self.emissive_strength > 0.0 && self.emissive.iter().any(|v| *v > 0.0);
        self.diffuse_transmission > 0.0 && self.transmission == 0.0 && !glows
    }

    /// Where the texture of a slot lies on the mesh.
    #[must_use]
    pub fn placement(&self, slot: TextureSlot) -> TexturePlacement {
        self.placements[slot as usize]
    }

    /// The two coordinates that the mesh of this material carries, and which texture reads
    /// which (REQ-ASSET-044).
    ///
    /// Only slots with a texture count. The first coordinate is that of the base colour, or
    /// of the first slot with a texture when the base colour has none. The second is the
    /// first placement after it that differs. A slot that needs a third is left out. The
    /// emissive and the transmission texture are read as one picture, and so are the occlusion
    /// and the clear coat texture: the second of a pair is left out if it lies otherwise, and
    /// takes no coordinate. The texture of the light that a thin surface passes takes the
    /// place of the emissive one (REQ-RND-154): a material that passes light shows neither
    /// an emissive nor a transmission texture.
    #[must_use]
    pub fn coordinate_streams(&self) -> CoordinateStreams {
        let (apart, mut textured): (Vec<_>, Vec<_>) = TextureSlot::ALL
            .into_iter()
            .filter(|slot| self.texture_index(*slot).is_some())
            .partition(|slot| self.lies_apart(*slot));
        let mut streams = CoordinateStreams {
            left_out: apart,
            ..Default::default()
        };
        if textured.is_empty() {
            return streams;
        }
        streams.first = self.placement(textured.remove(0));
        if self.layers.is_some() {
            self.keep_metres(&textured, &mut streams);
        }
        for slot in textured {
            let placement = self.placement(slot);
            if placement == streams.first {
                continue;
            }
            if *streams.second.get_or_insert(placement) == placement {
                streams.on_second.push(slot);
            } else {
                streams.left_out.push(slot);
            }
        }
        streams
    }

    /// Lets the second coordinate come from the second set of the file, on which the layers of
    /// ground lie in metres (REQ-RND-167): as the first map on that set has it, or as it is.
    fn keep_metres(&self, textured: &[TextureSlot], streams: &mut CoordinateStreams) {
        let metres = TexturePlacement {
            coordinates: 1,
            ..Default::default()
        };
        let mut on_set = textured.iter().map(|slot| self.placement(*slot));
        streams.second = Some(on_set.find(|at| at.coordinates == 1).unwrap_or(metres));
    }

    /// Whether the texture of `slot` lies otherwise than the one that it is one picture with
    /// ([`TextureSlot::shares`]).
    #[must_use]
    pub fn lies_apart(&self, slot: TextureSlot) -> bool {
        slot.shares().is_some_and(|other| {
            let both = self.texture_index(slot).and(self.texture_index(other));
            both.is_some() && self.placement(slot) != self.placement(other)
        })
    }

    /// Whether a texture of the material that is applied lies on the second set of texture
    /// coordinates.
    #[must_use]
    pub fn reads_second_set(&self) -> bool {
        let streams = self.coordinate_streams();
        streams.first.coordinates == 1
            || streams.second.is_some_and(|second| second.coordinates == 1)
    }

    /// The index of the texture of a slot that is applied: none for a slot without a texture,
    /// and none for one that [`Self::coordinate_streams`] leaves out.
    #[must_use]
    pub fn applied_texture(&self, slot: TextureSlot) -> Option<usize> {
        let index = self.texture_index(slot)?;
        (!self.coordinate_streams().leaves_out(slot)).then_some(index)
    }
}
