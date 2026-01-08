//! HDR image loading functionality.
//!
//! This module provides support for loading Radiance RGBE (.hdr) format images,
//! commonly used for high dynamic range environment maps. The loaded data is
//! converted to linear RGB f32 values suitable for GPU upload.

use std::path::Path;
use thiserror::Error;

/// Error type for HDR loading operations.
#[derive(Debug, Error)]
pub enum HdrError {
    /// IO error while reading file.
    #[error("IO error: {0}")]
    IoError(#[from] std::io::Error),

    /// HDR decoding failed.
    #[error("Decode error: {0}")]
    DecodeError(String),

    /// Invalid HDR image data.
    #[error("Invalid HDR data: {0}")]
    InvalidData(String),
}

/// An HDR image containing floating-point RGB pixel data.
///
/// The data is stored in linear RGB color space with f32 precision,
/// suitable for high dynamic range rendering and environment mapping.
#[derive(Debug, Clone)]
pub struct HdrImage {
    /// RGB float data in row-major order (R, G, B, R, G, B, ...).
    /// Each pixel consists of 3 consecutive f32 values.
    pub data: Vec<f32>,

    /// Width of the image in pixels.
    pub width: u32,

    /// Height of the image in pixels.
    pub height: u32,
}

impl HdrImage {
    /// Creates a new HDR image with the given dimensions and data.
    ///
    /// # Arguments
    ///
    /// * `width` - Width of the image in pixels
    /// * `height` - Height of the image in pixels
    /// * `data` - RGB float data (must have exactly width * height * 3 elements)
    ///
    /// # Panics
    ///
    /// Panics if the data length doesn't match the expected size.
    #[must_use]
    pub fn new(width: u32, height: u32, data: Vec<f32>) -> Self {
        let expected_size = (width * height * 3) as usize;
        assert_eq!(
            data.len(),
            expected_size,
            "Data size mismatch: expected {expected_size} floats for {width}x{height} RGB image, got {}",
            data.len()
        );

        Self {
            data,
            width,
            height,
        }
    }

    /// Returns the size of the image as a (width, height) tuple.
    #[must_use]
    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// Returns the number of pixels in the image.
    #[must_use]
    pub fn pixel_count(&self) -> usize {
        (self.width * self.height) as usize
    }

    /// Gets the RGB values at the specified pixel coordinates.
    ///
    /// # Arguments
    ///
    /// * `x` - X coordinate (column)
    /// * `y` - Y coordinate (row)
    ///
    /// # Returns
    ///
    /// A tuple of (R, G, B) float values, or None if coordinates are out of bounds.
    #[must_use]
    pub fn get_pixel(&self, x: u32, y: u32) -> Option<(f32, f32, f32)> {
        if x >= self.width || y >= self.height {
            return None;
        }

        let idx = ((y * self.width + x) * 3) as usize;
        Some((self.data[idx], self.data[idx + 1], self.data[idx + 2]))
    }

    /// Samples the image using normalized UV coordinates with bilinear filtering.
    ///
    /// UV coordinates are clamped to [0, 1] range.
    ///
    /// # Arguments
    ///
    /// * `u` - Horizontal coordinate (0.0 = left, 1.0 = right)
    /// * `v` - Vertical coordinate (0.0 = top, 1.0 = bottom)
    ///
    /// # Returns
    ///
    /// Interpolated (R, G, B) float values.
    #[must_use]
    #[allow(clippy::many_single_char_names)]
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss
    )]
    pub fn sample(&self, u: f32, v: f32) -> (f32, f32, f32) {
        // Clamp UV to valid range
        let u = u.clamp(0.0, 1.0);
        let v = v.clamp(0.0, 1.0);

        // Convert to pixel coordinates
        let px = u * (self.width - 1) as f32;
        let py = v * (self.height - 1) as f32;

        // Get integer and fractional parts
        let x0 = px.floor() as u32;
        let y0 = py.floor() as u32;
        let x1 = (x0 + 1).min(self.width - 1);
        let y1 = (y0 + 1).min(self.height - 1);

        let fx = px.fract();
        let fy = py.fract();

        // Sample four nearest pixels
        let p00 = self.get_pixel(x0, y0).unwrap_or((0.0, 0.0, 0.0));
        let p10 = self.get_pixel(x1, y0).unwrap_or((0.0, 0.0, 0.0));
        let p01 = self.get_pixel(x0, y1).unwrap_or((0.0, 0.0, 0.0));
        let p11 = self.get_pixel(x1, y1).unwrap_or((0.0, 0.0, 0.0));

        // Bilinear interpolation
        let lerp = |a: f32, b: f32, t: f32| a + (b - a) * t;

        let red = lerp(lerp(p00.0, p10.0, fx), lerp(p01.0, p11.0, fx), fy);
        let green = lerp(lerp(p00.1, p10.1, fx), lerp(p01.1, p11.1, fx), fy);
        let blue = lerp(lerp(p00.2, p10.2, fx), lerp(p01.2, p11.2, fx), fy);

        (red, green, blue)
    }
}

/// HDR file loader for Radiance RGBE (.hdr) format.
pub struct HdrLoader;

impl HdrLoader {
    /// Loads an HDR image from a file path.
    ///
    /// Supports Radiance RGBE (.hdr) format files. The image data is converted
    /// to linear RGB f32 values.
    ///
    /// # Arguments
    ///
    /// * `path` - Path to the HDR file
    ///
    /// # Returns
    ///
    /// An `HdrImage` containing the loaded floating-point RGB data.
    ///
    /// # Errors
    ///
    /// Returns `HdrError::IoError` if the file cannot be read, or
    /// `HdrError::DecodeError` if the HDR format is invalid.
    ///
    /// # Example
    ///
    /// ```no_run
    /// use vibe_assets::hdr::HdrLoader;
    ///
    /// let hdr = HdrLoader::load("environment.hdr").expect("Failed to load HDR");
    /// println!("Loaded {}x{} HDR image", hdr.width, hdr.height);
    /// ```
    pub fn load(path: impl AsRef<Path>) -> Result<HdrImage, HdrError> {
        use image::ImageReader;

        // Load the image using image crate
        let img = ImageReader::open(path.as_ref())
            .map_err(HdrError::IoError)?
            .decode()
            .map_err(|e| HdrError::DecodeError(e.to_string()))?;

        // Convert to RGB f32 format
        let rgb32f = img.to_rgb32f();
        let (width, height) = (rgb32f.width(), rgb32f.height());

        // Extract the raw f32 data
        let data = rgb32f.into_raw();

        Ok(HdrImage::new(width, height, data))
    }

    /// Loads an HDR image from raw bytes.
    ///
    /// # Arguments
    ///
    /// * `bytes` - Raw HDR file bytes
    ///
    /// # Returns
    ///
    /// An `HdrImage` containing the loaded floating-point RGB data.
    ///
    /// # Errors
    ///
    /// Returns `HdrError::DecodeError` if the HDR format is invalid.
    pub fn load_from_bytes(bytes: &[u8]) -> Result<HdrImage, HdrError> {
        use image::ImageReader;
        use std::io::Cursor;

        // Load the image from memory
        let cursor = Cursor::new(bytes);
        let img = ImageReader::new(cursor)
            .with_guessed_format()?
            .decode()
            .map_err(|e| HdrError::DecodeError(e.to_string()))?;

        // Convert to RGB f32 format
        let rgb32f = img.to_rgb32f();
        let (width, height) = (rgb32f.width(), rgb32f.height());

        // Extract the raw f32 data
        let data = rgb32f.into_raw();

        Ok(HdrImage::new(width, height, data))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_hdr_image_creation() {
        let width = 2;
        let height = 2;
        let data = vec![
            1.0, 0.0, 0.0, // Red
            0.0, 1.0, 0.0, // Green
            0.0, 0.0, 1.0, // Blue
            1.0, 1.0, 1.0, // White
        ];

        let hdr = HdrImage::new(width, height, data);

        assert_eq!(hdr.width, width);
        assert_eq!(hdr.height, height);
        assert_eq!(hdr.data.len(), 12);
        assert_eq!(hdr.size(), (width, height));
        assert_eq!(hdr.pixel_count(), 4);
    }

    #[test]
    #[allow(clippy::float_cmp)]
    fn test_hdr_image_get_pixel() {
        let data = vec![
            1.0, 0.0, 0.0, // (0,0) Red
            0.0, 1.0, 0.0, // (1,0) Green
            0.0, 0.0, 1.0, // (0,1) Blue
            1.0, 1.0, 1.0, // (1,1) White
        ];

        let hdr = HdrImage::new(2, 2, data);

        assert_eq!(hdr.get_pixel(0, 0), Some((1.0, 0.0, 0.0)));
        assert_eq!(hdr.get_pixel(1, 0), Some((0.0, 1.0, 0.0)));
        assert_eq!(hdr.get_pixel(0, 1), Some((0.0, 0.0, 1.0)));
        assert_eq!(hdr.get_pixel(1, 1), Some((1.0, 1.0, 1.0)));

        // Out of bounds
        assert_eq!(hdr.get_pixel(2, 0), None);
        assert_eq!(hdr.get_pixel(0, 2), None);
    }

    #[test]
    #[allow(clippy::many_single_char_names)]
    fn test_hdr_image_sample() {
        // 2x2 solid color image
        let data = vec![
            1.0, 0.5, 0.25, // All pixels same color
            1.0, 0.5, 0.25, 1.0, 0.5, 0.25, 1.0, 0.5, 0.25,
        ];

        let hdr = HdrImage::new(2, 2, data);

        // Sample at corners and center
        let (r, g, b) = hdr.sample(0.0, 0.0);
        assert!((r - 1.0).abs() < 0.001);
        assert!((g - 0.5).abs() < 0.001);
        assert!((b - 0.25).abs() < 0.001);

        let (r, g, b) = hdr.sample(0.5, 0.5);
        assert!((r - 1.0).abs() < 0.001);
        assert!((g - 0.5).abs() < 0.001);
        assert!((b - 0.25).abs() < 0.001);
    }

    #[test]
    #[should_panic(expected = "Data size mismatch")]
    fn test_hdr_image_invalid_size() {
        let _hdr = HdrImage::new(2, 2, vec![0.0; 6]); // Should be 12
    }

    #[test]
    fn test_hdr_loader_invalid_bytes() {
        let invalid_data = vec![0, 1, 2, 3, 4, 5];
        let result = HdrLoader::load_from_bytes(&invalid_data);

        assert!(result.is_err());
        match result {
            Err(HdrError::DecodeError(_)) => {}
            _ => panic!("Expected DecodeError"),
        }
    }

    #[test]
    fn test_hdr_loader_file_not_found() {
        let result = HdrLoader::load("/path/that/does/not/exist.hdr");

        assert!(result.is_err());
        match result {
            Err(HdrError::IoError(_)) => {}
            _ => panic!("Expected IoError"),
        }
    }

    #[test]
    fn test_hdr_error_display() {
        let error = HdrError::DecodeError("test error".to_string());
        assert_eq!(error.to_string(), "Decode error: test error");

        let error = HdrError::InvalidData("bad data".to_string());
        assert_eq!(error.to_string(), "Invalid HDR data: bad data");
    }
}
