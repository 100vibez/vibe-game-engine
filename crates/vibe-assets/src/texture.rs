//! Texture loading and management.
//!
//! This module provides functionality for loading and representing textures
//! from various image formats (PNG, JPG, WebP) using the `image` crate.

use std::path::Path;
use thiserror::Error;

/// Texture pixel format.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextureFormat {
    /// 8-bit RGBA, linear color space
    Rgba8,
    /// 8-bit RGBA, sRGB color space
    Rgba8Srgb,
    /// 8-bit BGRA, linear color space
    Bgra8,
    /// 8-bit BGRA, sRGB color space
    Bgra8Srgb,
    /// 8-bit single channel (red)
    R8,
    /// 8-bit dual channel (red, green)
    Rg8,
}

/// A texture containing pixel data.
#[derive(Debug, Clone)]
pub struct Texture {
    width: u32,
    height: u32,
    format: TextureFormat,
    data: Vec<u8>,
}

impl Texture {
    /// Creates a new texture with the given dimensions, format, and pixel data.
    ///
    /// # Arguments
    ///
    /// * `width` - Width of the texture in pixels
    /// * `height` - Height of the texture in pixels
    /// * `format` - Pixel format of the texture data
    /// * `data` - Raw pixel data
    ///
    /// # Panics
    ///
    /// Panics if the data length doesn't match the expected size for the given
    /// dimensions and format.
    pub fn new(width: u32, height: u32, format: TextureFormat, data: Vec<u8>) -> Self {
        let expected_size = Self::calculate_data_size(width, height, format);
        assert_eq!(
            data.len(),
            expected_size,
            "Data size mismatch: expected {} bytes for {}x{} {:?} texture, got {} bytes",
            expected_size,
            width,
            height,
            format,
            data.len()
        );

        Self {
            width,
            height,
            format,
            data,
        }
    }

    /// Returns the width of the texture in pixels.
    pub fn width(&self) -> u32 {
        self.width
    }

    /// Returns the height of the texture in pixels.
    pub fn height(&self) -> u32 {
        self.height
    }

    /// Returns the pixel format of the texture.
    pub fn format(&self) -> TextureFormat {
        self.format
    }

    /// Returns a reference to the raw pixel data.
    pub fn data(&self) -> &[u8] {
        &self.data
    }

    /// Returns the size of the texture as a (width, height) tuple.
    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// Calculates the expected data size in bytes for a texture with the given
    /// dimensions and format.
    fn calculate_data_size(width: u32, height: u32, format: TextureFormat) -> usize {
        let bytes_per_pixel = match format {
            TextureFormat::Rgba8
            | TextureFormat::Rgba8Srgb
            | TextureFormat::Bgra8
            | TextureFormat::Bgra8Srgb => 4,
            TextureFormat::R8 => 1,
            TextureFormat::Rg8 => 2,
        };

        (width * height) as usize * bytes_per_pixel
    }
}

/// Errors that can occur during texture loading.
#[derive(Debug, Error)]
pub enum TextureError {
    /// I/O error while reading the texture file.
    #[error("I/O error: {0}")]
    IoError(#[from] std::io::Error),

    /// Image decoding failed.
    #[error("Image decoding failed: {0}")]
    DecodeError(String),

    /// Unsupported image format.
    #[error("Unsupported format: {0}")]
    UnsupportedFormat(String),
}

/// A decoded picture.
pub(crate) struct Decoded {
    /// The pixels with 8 bits for each channel.
    pub texture: Texture,
    /// Red, green, blue and alpha of each pixel with 16 bits each, when they were asked for
    /// and the file has more than 8 bits for a channel that hold more than 8 bits.
    pub wide: Option<Vec<u16>>,
    /// Whether the 16 bits were asked for and the file has them, but every value in it is one
    /// of 8 bits written with 16, as some programs write them.
    pub is_widened: bool,
}

/// Decodes a picture, such as the content of a PNG file. With `with_wide`, a picture whose
/// file has more than 8 bits for a channel also comes with 16 bits.
pub(crate) fn decode(bytes: &[u8], with_wide: bool) -> Result<Decoded, TextureError> {
    let image =
        image::load_from_memory(bytes).map_err(|e| TextureError::DecodeError(e.to_string()))?;
    let wide = (with_wide && is_wide(image.color())).then(|| image.to_rgba16().into_raw());
    // A value of 8 bits that is written with 16 is that value times 257.
    let is_of_8 = |wide: &Vec<u16>| wide.iter().all(|value| value % 257 == 0);
    let is_widened = wide.as_ref().is_some_and(is_of_8);
    let wide = wide.filter(|_| !is_widened);
    let rgba = image.into_rgba8();
    let (width, height) = rgba.dimensions();
    let texture = Texture::new(width, height, TextureFormat::Rgba8, rgba.into_raw());
    Ok(Decoded {
        texture,
        wide,
        is_widened,
    })
}

/// Whether the file of a picture has more than 8 bits for a channel. Only the start of the
/// file is read. A file that cannot be read has not.
pub(crate) fn has_wide_channels(bytes: &[u8]) -> bool {
    use image::ImageDecoder;
    let reader = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format();
    let decoder = reader.ok().and_then(|reader| reader.into_decoder().ok());
    decoder.is_some_and(|decoder| is_wide(decoder.color_type()))
}

fn is_wide(color: image::ColorType) -> bool {
    color.bytes_per_pixel() > color.channel_count()
}

/// Texture loader for loading textures from files and byte arrays.
pub struct TextureLoader;

impl TextureLoader {
    /// Loads a texture from raw image bytes.
    ///
    /// Supports PNG, JPG, and WebP formats. The loaded image is converted to RGBA8 format.
    ///
    /// # Arguments
    ///
    /// * `bytes` - Raw image file bytes
    ///
    /// # Errors
    ///
    /// Returns `TextureError::DecodeError` if the image cannot be decoded.
    pub fn load_from_bytes(bytes: &[u8]) -> Result<Texture, TextureError> {
        Ok(decode(bytes, false)?.texture)
    }

    /// Loads a texture from a file path.
    ///
    /// Supports PNG, JPG, and WebP formats. The loaded image is converted to RGBA8 format.
    ///
    /// # Arguments
    ///
    /// * `path` - Path to the image file
    ///
    /// # Errors
    ///
    /// Returns `TextureError::IoError` if the file cannot be read, or
    /// `TextureError::DecodeError` if the image cannot be decoded.
    pub fn load_from_file(path: impl AsRef<Path>) -> Result<Texture, TextureError> {
        let bytes = std::fs::read(path)?;
        Self::load_from_bytes(&bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_texture_creation() {
        let width = 2;
        let height = 2;
        let format = TextureFormat::Rgba8;
        let data = vec![
            255, 0, 0, 255, // Red pixel
            0, 255, 0, 255, // Green pixel
            0, 0, 255, 255, // Blue pixel
            255, 255, 255, 255, // White pixel
        ];

        let texture = Texture::new(width, height, format, data.clone());

        assert_eq!(texture.width(), width);
        assert_eq!(texture.height(), height);
        assert_eq!(texture.format(), format);
        assert_eq!(texture.data(), &data[..]);
        assert_eq!(texture.size(), (width, height));
    }

    #[test]
    fn test_texture_formats() {
        // Test RGBA8 (4 bytes per pixel)
        let rgba_data = vec![0; 4 * 2 * 2];
        let rgba_texture = Texture::new(2, 2, TextureFormat::Rgba8, rgba_data);
        assert_eq!(rgba_texture.format(), TextureFormat::Rgba8);

        // Test RGBA8Srgb (4 bytes per pixel)
        let rgba_srgb_data = vec![0; 4 * 2 * 2];
        let rgba_srgb_texture = Texture::new(2, 2, TextureFormat::Rgba8Srgb, rgba_srgb_data);
        assert_eq!(rgba_srgb_texture.format(), TextureFormat::Rgba8Srgb);

        // Test R8 (1 byte per pixel)
        let single_channel_data = vec![0; 2 * 2];
        let single_channel_texture = Texture::new(2, 2, TextureFormat::R8, single_channel_data);
        assert_eq!(single_channel_texture.format(), TextureFormat::R8);

        // Test Rg8 (2 bytes per pixel)
        let dual_channel_data = vec![0; 2 * 2 * 2];
        let dual_channel_texture = Texture::new(2, 2, TextureFormat::Rg8, dual_channel_data);
        assert_eq!(dual_channel_texture.format(), TextureFormat::Rg8);
    }

    #[test]
    #[should_panic(expected = "Data size mismatch")]
    fn test_texture_creation_invalid_size() {
        let width = 2;
        let height = 2;
        let format = TextureFormat::Rgba8;
        // Wrong size: should be 16 bytes (2 * 2 * 4), but providing only 8
        let data = vec![0; 8];

        let _texture = Texture::new(width, height, format, data);
    }

    #[test]
    fn test_texture_loader_invalid_data() {
        let invalid_data = vec![0, 1, 2, 3, 4, 5]; // Not valid image data
        let result = TextureLoader::load_from_bytes(&invalid_data);

        assert!(result.is_err());
        match result {
            Err(TextureError::DecodeError(_)) => {}
            _ => panic!("Expected DecodeError"),
        }
    }

    #[test]
    fn test_texture_loader_file_not_found() {
        let result = TextureLoader::load_from_file("/path/that/does/not/exist.png");

        assert!(result.is_err());
        match result {
            Err(TextureError::IoError(_)) => {}
            _ => panic!("Expected IoError"),
        }
    }

    #[test]
    fn test_texture_clone() {
        let width = 2;
        let height = 2;
        let format = TextureFormat::Rgba8;
        let data = vec![
            255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 255, 255,
        ];

        let texture = Texture::new(width, height, format, data);
        let cloned = texture.clone();

        assert_eq!(texture.width(), cloned.width());
        assert_eq!(texture.height(), cloned.height());
        assert_eq!(texture.format(), cloned.format());
        assert_eq!(texture.data(), cloned.data());
    }

    #[test]
    fn test_texture_format_equality() {
        assert_eq!(TextureFormat::Rgba8, TextureFormat::Rgba8);
        assert_ne!(TextureFormat::Rgba8, TextureFormat::Rgba8Srgb);
        assert_ne!(TextureFormat::Bgra8, TextureFormat::Rgba8);
    }
}
