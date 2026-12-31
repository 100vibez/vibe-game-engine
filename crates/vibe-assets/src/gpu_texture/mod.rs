//! Textures in the form in which a GPU keeps them.
//!
//! A source image, such as a PNG file, becomes a [`GpuTexture`]: with all its
//! mipmaps, with only the channels that its [content](TextureContent) needs, and
//! compressed. The steps are
//!
//! 1. [`MipChain`] makes the smaller versions of the image,
//! 2. a [`TextureEncoder`] compresses them,
//! 3. [`TextureImporter`] does both, and keeps the result in a file, so that it
//!    happens once for each image.
//!
//! The encoder can be chosen. The engine brings two, and a game can have its own.
//! See ADR-0008 for the formats and their comparison.

mod coverage;
mod encoders;
mod fine_normals;
mod importer;
mod ktx2_file;
mod mask_shares;
mod mipmaps;
mod quality;
mod spread;

pub use coverage::cutoff_byte;
#[cfg(feature = "encoder-block-compression")]
pub use encoders::block_compression_encoder::{
    self, blocks_of_level, is_close_enough, variant, BlockCompressionEncoder,
};
#[cfg(feature = "encoder-texture-compressor")]
pub use encoders::texture_compressor_encoder::TextureCompressorEncoder;
pub use encoders::{EncodeError, TextureEncoder};
pub use importer::TextureImporter;
pub use mask_shares::MaskShares;
pub use mipmaps::{Level, MipChain};
pub use quality::normal_angle;
pub use spread::{widen, Mismatch};

/// What the channels of a texture mean. It decides how the texture is made smaller,
/// and in which format the GPU keeps it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum TextureContent {
    /// Colours in sRGB, and transparency. All four channels are kept.
    Color,
    /// Colours in sRGB that are multiplied by their transparency, for a picture that is
    /// blended over others. Mixed with a transparent neighbour, a colour only gets more
    /// transparent: what is stored below transparent pixels never shows at an edge.
    PremultipliedColor,
    /// Directions of a surface. Red and green are kept, and the shader calculates the
    /// third part from them.
    Normal,
    /// Roughness (green) and metalness (blue), as in glTF. They are kept as red and
    /// green.
    MetallicRoughness,
    /// How much light from the surroundings arrives. Red is kept.
    Occlusion,
    /// A layer of ground (REQ-RND-167): X and Y of the direction of its surface in red and
    /// green, its roughness in blue and its occlusion in alpha. What the smaller sizes lose of
    /// the directions goes into their roughness, as for [`Self::MetallicRoughness`].
    GroundDetail,
    /// Numbers that are no colours, such as the depth of water (REQ-RND-163). All four channels
    /// are kept as they are, in one size and never in blocks, whatever the settings of the
    /// picture say: blocks would make steps of what changes slowly.
    Numbers,
}

impl TextureContent {
    /// Number of channels that are kept.
    #[must_use]
    pub fn channels(self) -> usize {
        match self {
            Self::Color | Self::PremultipliedColor | Self::GroundDetail | Self::Numbers => 4,
            Self::Normal | Self::MetallicRoughness => 2,
            Self::Occlusion => 1,
        }
    }

    /// Size of a compressed block of 4x4 pixels in bytes: BC7 for colours, BC5 for
    /// two channels, and BC4 for one.
    #[must_use]
    pub fn block_bytes(self) -> usize {
        match self {
            Self::Occlusion => 8,
            _ => 16,
        }
    }

    /// A short name, for files and messages.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Color => "colour",
            Self::PremultipliedColor => "premultiplied",
            Self::Normal => "normal",
            Self::MetallicRoughness => "roughness",
            Self::Occlusion => "occlusion",
            Self::GroundDetail => "ground",
            Self::Numbers => "numbers",
        }
    }
}

/// A texture that can be copied to the GPU as it is.
#[derive(Debug, Clone, PartialEq)]
pub struct GpuTexture {
    /// What the texture holds.
    pub content: TextureContent,
    /// Whether the levels are blocks of BC7, BC5 or BC4. If not, they are pixels with
    /// [`Self::channel_bytes`] bytes for each channel.
    pub is_compressed: bool,
    /// Bytes of each channel of a pixel that is not compressed. 1, but for a normal map that
    /// keeps the 16 bits of its file (REQ-ASSET-031): 2, a number from 0 to 65,535 with its
    /// low byte first.
    pub channel_bytes: usize,
    /// Width of the largest level in pixels.
    pub width: u32,
    /// Height of the largest level in pixels.
    pub height: u32,
    /// The data of each level, from the largest one to a single pixel. Only the largest one
    /// for a picture whose settings ask for no smaller versions.
    pub levels: Vec<Vec<u8>>,
    /// The average of a colour texture, in linear light.
    pub average_color: [f32; 3],
    /// How much of a colour texture a mask keeps: how much of a card of leaves is leaf
    /// (REQ-RND-156). `None` if all of it is solid.
    pub mask_shares: Option<MaskShares>,
}

impl GpuTexture {
    /// Memory that the texture needs, in bytes.
    #[must_use]
    pub fn bytes(&self) -> usize {
        self.levels.iter().map(Vec::len).sum()
    }

    /// Bytes of a pixel that is not compressed.
    #[must_use]
    pub fn pixel_bytes(&self) -> usize {
        self.content.channels() * self.channel_bytes
    }

    /// Width and height of a level in pixels.
    #[must_use]
    pub fn level_size(&self, level: usize) -> (u32, u32) {
        ((self.width >> level).max(1), (self.height >> level).max(1))
    }

    /// Number of bytes of a level.
    #[must_use]
    pub fn level_bytes(&self, level: usize) -> usize {
        let (width, height) = self.level_size(level);
        if self.is_compressed {
            compressed_bytes(self.content, width, height)
        } else {
            width as usize * height as usize * self.pixel_bytes()
        }
    }

    /// Bytes from one row of the level to the next: a row of blocks if the texture is
    /// compressed, and a row of pixels if not.
    #[must_use]
    pub fn bytes_per_row(&self, level: usize) -> u32 {
        let (width, _) = self.level_size(level);
        if self.is_compressed {
            width.div_ceil(4) * self.content.block_bytes() as u32
        } else {
            width * self.pixel_bytes() as u32
        }
    }
}

/// Number of bytes that a compressed level needs.
#[must_use]
pub fn compressed_bytes(content: TextureContent, width: u32, height: u32) -> usize {
    (width.div_ceil(4) * height.div_ceil(4)) as usize * content.block_bytes()
}
