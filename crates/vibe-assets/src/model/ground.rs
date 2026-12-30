//! Layers of scanned ground that repeat over a surface, beside its baked maps (REQ-RND-167).

/// The most layers that the mask of a material mixes: one for each channel.
pub const MIXED_LAYERS: usize = 4;

/// The most layers of a set.
pub const LAYERS_OF_A_SET: usize = 16;

/// One kind of ground, such as litter or gravel. Both pictures repeat.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GroundLayer {
    /// Texture with the colour, and with the height in alpha: 0 for the lowest place of the
    /// layer and 1 for the highest.
    pub colour: usize,
    /// Texture with X and Y of the normal in red and green, the roughness in blue and the
    /// occlusion in alpha.
    pub detail: usize,
    /// How many metres of ground the pictures show, across and down.
    pub metres: f32,
}

/// The layers of a material. The second texture coordinates of its mesh are metres on the ground.
#[derive(Debug, Clone, PartialEq)]
pub struct GroundLayers {
    /// Texture on the first texture coordinates, with the share of a layer in each channel.
    pub mask: usize,
    /// Which layer of the set each channel of the mask is.
    pub channels: [usize; MIXED_LAYERS],
    /// How much of the broad tone of the baked colour the layers take, from 0 to 1. At 1 the
    /// layers give the detail alone, and at 0 they have the colours of their pictures.
    pub tone: f32,
    /// The set. Materials that name the same pictures share one set on the GPU.
    pub set: Vec<GroundLayer>,
}

impl GroundLayers {
    /// All textures that the layers name.
    pub fn textures(&self) -> impl Iterator<Item = usize> + '_ {
        let of_set = self
            .set
            .iter()
            .flat_map(|layer| [layer.colour, layer.detail]);
        std::iter::once(self.mask).chain(of_set)
    }
}
