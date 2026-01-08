//! Error types for pack file operations.
//!
//! This module defines [`PackError`], which encompasses all errors that can occur
//! when reading or writing pack and index files.

use crate::AssetGuid;
use thiserror::Error;

/// Errors that can occur during pack file operations.
#[derive(Debug, Error)]
pub enum PackError {
    /// Invalid pack magic bytes (expected "VIBEPACK").
    #[error("Invalid pack magic: expected VIBEPACK")]
    InvalidMagic,

    /// Invalid chunk magic bytes (expected "CHNK").
    #[error("Invalid chunk magic: expected CHNK")]
    InvalidChunkMagic,

    /// Unsupported pack format version.
    #[error("Unsupported pack version: {0}")]
    UnsupportedVersion(u32),

    /// Index hash doesn't match expected value.
    #[error("Index hash mismatch: expected {expected:016x}, got {actual:016x}")]
    IndexHashMismatch {
        /// Expected hash value.
        expected: u64,
        /// Actual hash value.
        actual: u64,
    },

    /// Build ID mismatch between pack file and index.
    #[error("Build ID mismatch between pack and index")]
    BuildIdMismatch,

    /// Referenced asset was not found.
    #[error("Asset not found: {0}")]
    AssetNotFound(AssetGuid),

    /// Invalid chunk at the specified offset.
    #[error("Invalid chunk at offset {offset}: {message}")]
    InvalidChunk {
        /// Byte offset where the invalid chunk was found.
        offset: u64,
        /// Description of what's wrong with the chunk.
        message: String,
    },

    /// Decompression operation failed.
    #[error("Decompression failed: {0}")]
    DecompressionFailed(String),

    /// Compression operation failed.
    #[error("Compression failed: {0}")]
    CompressionFailed(String),

    /// Content hash doesn't match expected value.
    #[error("Content hash mismatch for asset")]
    ContentHashMismatch,

    /// Unknown compression codec identifier.
    #[error("Unknown codec: {0}")]
    UnknownCodec(u8),

    /// I/O operation failed.
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),

    /// Codec operation failed.
    #[error("Codec error: {0}")]
    Codec(#[from] super::CodecError),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_pack_error_display_invalid_magic() {
        let err = PackError::InvalidMagic;
        assert_eq!(err.to_string(), "Invalid pack magic: expected VIBEPACK");
    }

    #[test]
    fn test_pack_error_display_invalid_chunk_magic() {
        let err = PackError::InvalidChunkMagic;
        assert_eq!(err.to_string(), "Invalid chunk magic: expected CHNK");
    }

    #[test]
    fn test_pack_error_display_unsupported_version() {
        let err = PackError::UnsupportedVersion(42);
        assert_eq!(err.to_string(), "Unsupported pack version: 42");
    }

    #[test]
    fn test_pack_error_display_index_hash_mismatch() {
        let err = PackError::IndexHashMismatch {
            expected: 0x1234_5678_90ab_cdef,
            actual: 0xfedc_ba09_8765_4321,
        };
        let msg = err.to_string();
        assert!(msg.contains("1234567890abcdef"));
        assert!(msg.contains("fedcba0987654321"));
    }

    #[test]
    fn test_pack_error_display_build_id_mismatch() {
        let err = PackError::BuildIdMismatch;
        assert_eq!(err.to_string(), "Build ID mismatch between pack and index");
    }

    #[test]
    fn test_pack_error_display_asset_not_found() {
        let guid = AssetGuid::from_bytes([1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16]);
        let err = PackError::AssetNotFound(guid);
        let msg = err.to_string();
        assert!(msg.contains("Asset not found"));
    }

    #[test]
    fn test_pack_error_display_invalid_chunk() {
        let err = PackError::InvalidChunk {
            offset: 1024,
            message: "corrupted header".to_string(),
        };
        let msg = err.to_string();
        assert!(msg.contains("1024"));
        assert!(msg.contains("corrupted header"));
    }

    #[test]
    fn test_pack_error_display_decompression_failed() {
        let err = PackError::DecompressionFailed("invalid data".to_string());
        assert_eq!(err.to_string(), "Decompression failed: invalid data");
    }

    #[test]
    fn test_pack_error_display_compression_failed() {
        let err = PackError::CompressionFailed("out of memory".to_string());
        assert_eq!(err.to_string(), "Compression failed: out of memory");
    }

    #[test]
    fn test_pack_error_display_content_hash_mismatch() {
        let err = PackError::ContentHashMismatch;
        assert_eq!(err.to_string(), "Content hash mismatch for asset");
    }

    #[test]
    fn test_pack_error_display_unknown_codec() {
        let err = PackError::UnknownCodec(99);
        assert_eq!(err.to_string(), "Unknown codec: 99");
    }

    #[test]
    fn test_pack_error_from_io() {
        let io_err = std::io::Error::new(std::io::ErrorKind::NotFound, "file not found");
        let pack_err: PackError = io_err.into();
        match pack_err {
            PackError::Io(e) => assert!(e.to_string().contains("not found")),
            _ => panic!("expected Io variant"),
        }
    }

    #[test]
    fn test_pack_error_from_codec_error() {
        use super::super::CodecError;
        let codec_err = CodecError::CompressionFailed("test error".to_string());
        let pack_err: PackError = codec_err.into();
        match pack_err {
            PackError::Codec(e) => assert!(e.to_string().contains("test error")),
            _ => panic!("expected Codec variant"),
        }
    }
}
