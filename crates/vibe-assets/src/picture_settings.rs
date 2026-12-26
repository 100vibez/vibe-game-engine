//! What the import settings say about a picture.

use serde::{Deserialize, Serialize};

use crate::ImportSettings;

/// Where the green channel of a normal map points in the picture.
///
/// glTF says up, and the engine reads a map so when nothing else is said. Some tools write
/// maps with green pointing down. A file does not say which way it is made.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NormalGreen {
    /// Green above its middle value tilts the surface towards the top of the picture.
    #[default]
    Up,
    /// Green above its middle value tilts the surface towards the bottom of the picture.
    Down,
}

/// What is drawn between the pixels of a picture.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TextureFilter {
    /// A mix of the pixels around the place. A picture that is enlarged is soft.
    #[default]
    Linear,
    /// The pixel that is nearest to the place. A picture that is enlarged shows its pixels as
    /// squares with hard edges.
    Nearest,
}

/// What a texture shows where its coordinates are below 0 or above 1.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TextureEdges {
    /// The picture again, as often as there is room.
    #[default]
    Repeat,
    /// The pixel at the edge.
    Clamp,
}

/// Whether the textures made from a picture are compressed in the memory of the GPU.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PictureCompression {
    /// In blocks of 4x4 pixels, in the format that fits what the texture holds, when the GPU
    /// can read it and the game does not turn compression off. Colours change a little.
    #[default]
    Blocks,
    /// Never. Every pixel keeps its exact colour, and the texture needs up to four times the
    /// memory.
    None,
}

/// How many bits each channel of a normal map keeps (REQ-ASSET-031).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NormalBits {
    /// As many as the file has. A map from a file with 16 bits for each channel keeps them,
    /// which a gentle surface needs: 8 bits give its slopes only a few steps, and a highlight
    /// on it shows them as lines. Such a map is not compressed, and needs four bytes for each
    /// pixel where a compressed one needs one.
    #[default]
    File,
    /// 8 bits, also from a file that has 16. The map is compressed like every other one.
    Eight,
}

/// How the engine makes and reads the textures of a picture, with a value for everything.
///
/// [`ImportSettings::picture`] gives what a `.vmeta` file says, and the default is what holds
/// without one.
///
/// ```
/// use vibe_assets::{ImportSettings, PictureSettings, TextureFilter};
///
/// assert_eq!(ImportSettings::default().picture(), PictureSettings::default());
/// let settings = ImportSettings {
///     filter: Some(TextureFilter::Nearest),
///     ..Default::default()
/// };
/// assert_eq!(settings.picture().filter, TextureFilter::Nearest);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PictureSettings {
    /// Where green points if the picture is used as a normal map.
    pub normal_green: NormalGreen,
    /// What is drawn between its pixels.
    pub filter: TextureFilter,
    /// What is outside its edges.
    pub edges: TextureEdges,
    /// Whether its textures have smaller versions (mipmaps), which are drawn in the distance.
    pub generate_mips: bool,
    /// Whether its textures are compressed.
    pub compression: PictureCompression,
    /// How many bits each channel keeps if the picture is used as a normal map.
    pub normal_bits: NormalBits,
}

impl Default for PictureSettings {
    fn default() -> Self {
        Self {
            normal_green: NormalGreen::default(),
            filter: TextureFilter::default(),
            edges: TextureEdges::default(),
            generate_mips: true,
            compression: PictureCompression::default(),
            normal_bits: NormalBits::default(),
        }
    }
}

impl ImportSettings {
    /// What these settings say about a picture. What they leave out has its default.
    #[must_use]
    pub fn picture(&self) -> PictureSettings {
        let default = PictureSettings::default();
        PictureSettings {
            normal_green: self.normal_green.unwrap_or(default.normal_green),
            filter: self.filter.unwrap_or(default.filter),
            edges: self.edges.unwrap_or(default.edges),
            generate_mips: self.generate_mips.unwrap_or(default.generate_mips),
            compression: self.compression.unwrap_or(default.compression),
            normal_bits: self.normal_bits.unwrap_or(default.normal_bits),
        }
    }
}
