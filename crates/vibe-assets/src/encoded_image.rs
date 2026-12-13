//! A picture as its file holds it.

use std::io::Cursor;
use std::sync::Arc;

use crate::texture::TextureError;
use crate::NormalGreen;

/// The content of a picture file, such as a PNG or a JPEG, as it was read.
///
/// This is what the store of assets keeps for a texture of a material. The bytes are those
/// of the file, so they are small, and what draws the picture makes its own form from them.
/// The size comes from the head of the file. The pixels are not decoded here.
///
/// ```
/// use vibe_assets::EncodedImage;
///
/// assert!(EncodedImage::new(b"not a picture".to_vec()).is_err());
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EncodedImage {
    bytes: Arc<[u8]>,
    width: u32,
    height: u32,
    normal_green: NormalGreen,
}

impl EncodedImage {
    /// Takes the content of a picture file.
    ///
    /// # Errors
    ///
    /// Returns an error if the bytes do not begin as a picture of a format that the engine
    /// reads.
    pub fn new(bytes: Vec<u8>) -> Result<Self, TextureError> {
        let reader = image::ImageReader::new(Cursor::new(&bytes))
            .with_guessed_format()
            .map_err(|err| TextureError::DecodeError(err.to_string()))?;
        if reader.format().is_none() {
            let unknown = "the file is not a picture of a known format".to_string();
            return Err(TextureError::UnsupportedFormat(unknown));
        }
        let (width, height) = reader
            .into_dimensions()
            .map_err(|err| TextureError::DecodeError(err.to_string()))?;
        Ok(Self {
            bytes: bytes.into(),
            width,
            height,
            normal_green: NormalGreen::default(),
        })
    }

    /// Says where green points if the picture is used as a normal map. A new picture has
    /// [`NormalGreen::Up`].
    #[must_use]
    pub fn with_normal_green(mut self, green: NormalGreen) -> Self {
        self.normal_green = green;
        self
    }

    /// Where green points if the picture is used as a normal map.
    #[must_use]
    pub fn normal_green(&self) -> NormalGreen {
        self.normal_green
    }

    /// The bytes of the file.
    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// Width in pixels.
    #[must_use]
    pub fn width(&self) -> u32 {
        self.width
    }

    /// Height in pixels.
    #[must_use]
    pub fn height(&self) -> u32 {
        self.height
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(width: u32, height: u32) -> Vec<u8> {
        let mut bytes = Vec::new();
        image::RgbaImage::new(width, height)
            .write_to(&mut Cursor::new(&mut bytes), image::ImageFormat::Png)
            .expect("a PNG in memory");
        bytes
    }

    #[test]
    fn the_size_is_read_from_the_head_of_the_file() {
        let bytes = png(8, 4);
        let picture = EncodedImage::new(bytes.clone()).expect("a picture");
        assert_eq!((picture.width(), picture.height()), (8, 4));
        assert_eq!(picture.bytes(), bytes);
    }

    // REQ-ASSET-008, criterion 1
    #[test]
    fn req_asset_008_bytes_that_are_no_picture_are_refused() {
        assert!(EncodedImage::new(b"not a picture".to_vec()).is_err());
        assert!(EncodedImage::new(Vec::new()).is_err());
        // The head of a PNG, and nothing after it.
        assert!(EncodedImage::new(png(8, 4)[..12].to_vec()).is_err());
    }
}
