//! Compression codecs for asset pack files.
//!
//! This module provides compression and decompression functionality using
//! multiple codecs: None (passthrough), Zstd, and LZ4.

use std::io::Read;
use thiserror::Error;

/// Errors that can occur during compression or decompression.
#[derive(Debug, Error)]
pub enum CodecError {
    /// Compression operation failed.
    #[error("Compression failed: {0}")]
    CompressionFailed(String),

    /// Decompression operation failed.
    #[error("Decompression failed: {0}")]
    DecompressionFailed(String),

    /// Decompressed size doesn't match expected size.
    #[error("Invalid decompressed size: expected {expected}, got {actual}")]
    SizeMismatch {
        /// Expected size in bytes.
        expected: usize,
        /// Actual size in bytes.
        actual: usize,
    },
}

/// Compression codec for chunk payloads.
///
/// Each codec has different trade-offs:
/// - `None`: No compression, fastest but no size reduction
/// - `Zstd`: Good compression ratio, moderate speed (best for assets)
/// - `Lz4`: Fast compression/decompression, moderate compression ratio
///
/// # Example
///
/// ```
/// use vibe_assets::pack::CompressionCodec;
///
/// let data = b"hello world hello world hello world";
///
/// // Compress with Zstd
/// let compressed = CompressionCodec::Zstd.compress(data).unwrap();
/// assert!(compressed.len() < data.len());
///
/// // Decompress
/// let decompressed = CompressionCodec::Zstd.decompress(&compressed, data.len()).unwrap();
/// assert_eq!(decompressed, data);
/// ```
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum CompressionCodec {
    /// No compression (passthrough).
    #[default]
    None = 0,
    /// Zstandard compression.
    Zstd = 1,
    /// LZ4 compression.
    Lz4 = 2,
}

impl CompressionCodec {
    /// Compress data using this codec with default compression level.
    ///
    /// # Arguments
    ///
    /// * `data` - The data to compress.
    ///
    /// # Errors
    ///
    /// Returns [`CodecError::CompressionFailed`] if the underlying codec fails.
    pub fn compress(&self, data: &[u8]) -> Result<Vec<u8>, CodecError> {
        match self {
            CompressionCodec::None => Ok(data.to_vec()),
            CompressionCodec::Zstd => self.compress_with_level(data, 3), // Default level
            CompressionCodec::Lz4 => Ok(lz4_flex::compress_prepend_size(data)),
        }
    }

    /// Compress data with a specific compression level.
    ///
    /// The level interpretation depends on the codec:
    /// - `None`: Level is ignored
    /// - `Zstd`: Level 1-22 (default 3, higher = better compression but slower)
    /// - `Lz4`: Level is ignored (LZ4 doesn't support compression levels in `lz4_flex`)
    ///
    /// # Arguments
    ///
    /// * `data` - The data to compress.
    /// * `level` - The compression level (codec-dependent).
    ///
    /// # Errors
    ///
    /// Returns [`CodecError::CompressionFailed`] if the underlying codec fails.
    pub fn compress_with_level(&self, data: &[u8], level: i32) -> Result<Vec<u8>, CodecError> {
        match self {
            CompressionCodec::None => Ok(data.to_vec()),
            CompressionCodec::Zstd => zstd::encode_all(data, level).map_err(|e| {
                CodecError::CompressionFailed(format!("Zstd compression failed: {e}"))
            }),
            CompressionCodec::Lz4 => {
                // LZ4 doesn't support compression levels in lz4_flex
                Ok(lz4_flex::compress_prepend_size(data))
            }
        }
    }

    /// Decompress data using this codec.
    ///
    /// # Arguments
    ///
    /// * `data` - The compressed data.
    /// * `expected_size` - The expected size of the decompressed data.
    ///
    /// # Errors
    ///
    /// Returns an error if:
    /// - [`CodecError::DecompressionFailed`]: The underlying codec fails
    /// - [`CodecError::SizeMismatch`]: Decompressed size doesn't match `expected_size`
    pub fn decompress(&self, data: &[u8], expected_size: usize) -> Result<Vec<u8>, CodecError> {
        let decompressed = match self {
            CompressionCodec::None => data.to_vec(),
            CompressionCodec::Zstd => {
                let mut decoder = zstd::Decoder::new(data).map_err(|e| {
                    CodecError::DecompressionFailed(format!("Failed to create Zstd decoder: {e}"))
                })?;
                let mut decompressed = Vec::with_capacity(expected_size);
                decoder.read_to_end(&mut decompressed).map_err(|e| {
                    CodecError::DecompressionFailed(format!("Zstd decompression failed: {e}"))
                })?;
                decompressed
            }
            CompressionCodec::Lz4 => lz4_flex::decompress_size_prepended(data).map_err(|e| {
                CodecError::DecompressionFailed(format!("LZ4 decompression failed: {e}"))
            })?,
        };

        if decompressed.len() != expected_size {
            return Err(CodecError::SizeMismatch {
                expected: expected_size,
                actual: decompressed.len(),
            });
        }

        Ok(decompressed)
    }

    /// Convert from a u8 value to a `CompressionCodec`.
    ///
    /// # Arguments
    ///
    /// * `value` - The u8 value to convert.
    ///
    /// # Returns
    ///
    /// The corresponding codec, or `None` if the value is invalid.
    #[must_use]
    pub fn from_u8(value: u8) -> Option<Self> {
        match value {
            0 => Some(CompressionCodec::None),
            1 => Some(CompressionCodec::Zstd),
            2 => Some(CompressionCodec::Lz4),
            _ => None,
        }
    }

    /// Get the raw identifier for this codec.
    #[must_use]
    pub fn as_u8(self) -> u8 {
        self as u8
    }

    /// Check if this codec represents compressed data.
    #[must_use]
    pub fn is_compressed(self) -> bool {
        !matches!(self, Self::None)
    }
}

impl TryFrom<u8> for CompressionCodec {
    type Error = u8;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        Self::from_u8(value).ok_or(value)
    }
}

impl From<CompressionCodec> for u8 {
    fn from(codec: CompressionCodec) -> Self {
        codec.as_u8()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_zstd_roundtrip() {
        let data = b"hello world hello world hello world hello world";
        let compressed = CompressionCodec::Zstd.compress(data).unwrap();
        let decompressed = CompressionCodec::Zstd
            .decompress(&compressed, data.len())
            .unwrap();
        assert_eq!(data.as_slice(), decompressed.as_slice());
    }

    #[test]
    fn test_lz4_roundtrip() {
        let data = b"hello world hello world hello world hello world";
        let compressed = CompressionCodec::Lz4.compress(data).unwrap();
        let decompressed = CompressionCodec::Lz4
            .decompress(&compressed, data.len())
            .unwrap();
        assert_eq!(data.as_slice(), decompressed.as_slice());
    }

    #[test]
    fn test_none_roundtrip() {
        let data = b"test data";
        let compressed = CompressionCodec::None.compress(data).unwrap();
        assert_eq!(data.as_slice(), compressed.as_slice());
    }

    #[test]
    fn test_zstd_compression_ratio() {
        let data = vec![b'a'; 10000];
        let compressed = CompressionCodec::Zstd.compress(&data).unwrap();
        assert!(
            compressed.len() < data.len() / 10,
            "Expected compression ratio > 10x, got {} -> {}",
            data.len(),
            compressed.len()
        );
    }

    #[test]
    fn test_lz4_compression_ratio() {
        let data = vec![b'a'; 10000];
        let compressed = CompressionCodec::Lz4.compress(&data).unwrap();
        // LZ4 should also compress well on repetitive data
        assert!(
            compressed.len() < data.len() / 5,
            "Expected compression ratio > 5x, got {} -> {}",
            data.len(),
            compressed.len()
        );
    }

    #[test]
    fn test_codec_from_u8() {
        assert_eq!(CompressionCodec::from_u8(0), Some(CompressionCodec::None));
        assert_eq!(CompressionCodec::from_u8(1), Some(CompressionCodec::Zstd));
        assert_eq!(CompressionCodec::from_u8(2), Some(CompressionCodec::Lz4));
        assert_eq!(CompressionCodec::from_u8(255), None);
    }

    #[test]
    fn test_codec_try_from() {
        assert_eq!(CompressionCodec::try_from(0u8), Ok(CompressionCodec::None));
        assert_eq!(CompressionCodec::try_from(1u8), Ok(CompressionCodec::Zstd));
        assert_eq!(CompressionCodec::try_from(2u8), Ok(CompressionCodec::Lz4));
        assert_eq!(CompressionCodec::try_from(255u8), Err(255u8));
    }

    #[test]
    fn test_empty_data() {
        let data: &[u8] = b"";

        // None codec
        let compressed = CompressionCodec::None.compress(data).unwrap();
        assert!(compressed.is_empty());
        let decompressed = CompressionCodec::None.decompress(&compressed, 0).unwrap();
        assert!(decompressed.is_empty());

        // Zstd codec
        let compressed = CompressionCodec::Zstd.compress(data).unwrap();
        let decompressed = CompressionCodec::Zstd.decompress(&compressed, 0).unwrap();
        assert!(decompressed.is_empty());

        // LZ4 codec
        let compressed = CompressionCodec::Lz4.compress(data).unwrap();
        let decompressed = CompressionCodec::Lz4.decompress(&compressed, 0).unwrap();
        assert!(decompressed.is_empty());
    }

    #[test]
    fn test_large_data() {
        // Test with 1MB of random-ish data
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let data: Vec<u8> = (0..1_000_000).map(|i| (i % 256) as u8).collect();

        // Zstd
        let compressed = CompressionCodec::Zstd.compress(&data).unwrap();
        let decompressed = CompressionCodec::Zstd
            .decompress(&compressed, data.len())
            .unwrap();
        assert_eq!(data, decompressed);

        // LZ4
        let compressed = CompressionCodec::Lz4.compress(&data).unwrap();
        let decompressed = CompressionCodec::Lz4
            .decompress(&compressed, data.len())
            .unwrap();
        assert_eq!(data, decompressed);
    }

    #[test]
    fn test_compression_levels() {
        let data = vec![b'x'; 10000];

        // Test different Zstd compression levels
        let level1 = CompressionCodec::Zstd
            .compress_with_level(&data, 1)
            .unwrap();
        let level19 = CompressionCodec::Zstd
            .compress_with_level(&data, 19)
            .unwrap();

        // Higher levels should produce equal or smaller output
        assert!(level19.len() <= level1.len());

        // Both should decompress correctly
        let decompressed1 = CompressionCodec::Zstd
            .decompress(&level1, data.len())
            .unwrap();
        let decompressed19 = CompressionCodec::Zstd
            .decompress(&level19, data.len())
            .unwrap();

        assert_eq!(data, decompressed1);
        assert_eq!(data, decompressed19);
    }

    #[test]
    fn test_size_mismatch_error() {
        let data = b"hello world";
        let compressed = CompressionCodec::Zstd.compress(data).unwrap();

        // Request wrong expected size
        let result = CompressionCodec::Zstd.decompress(&compressed, data.len() + 1);
        assert!(matches!(result, Err(CodecError::SizeMismatch { .. })));
    }

    #[test]
    fn test_default_codec() {
        let codec = CompressionCodec::default();
        assert_eq!(codec, CompressionCodec::None);
    }

    #[test]
    fn test_codec_repr() {
        // Verify the repr(u8) values
        assert_eq!(CompressionCodec::None as u8, 0);
        assert_eq!(CompressionCodec::Zstd as u8, 1);
        assert_eq!(CompressionCodec::Lz4 as u8, 2);
    }

    #[test]
    fn test_codec_is_compressed() {
        assert!(!CompressionCodec::None.is_compressed());
        assert!(CompressionCodec::Zstd.is_compressed());
        assert!(CompressionCodec::Lz4.is_compressed());
    }

    #[test]
    fn test_codec_into_u8() {
        let value: u8 = CompressionCodec::Zstd.into();
        assert_eq!(value, 1);
    }
}
