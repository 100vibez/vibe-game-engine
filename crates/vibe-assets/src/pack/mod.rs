//! Pack file format for bundling compressed assets.
//!
//! This module provides types for reading and writing pack files, which are binary
//! archives containing compressed asset data. Pack files use a chunk-based format
//! for efficient streaming and random access.
//!
//! # File Format
//!
//! A pack file consists of:
//! - A 64-byte [`PackHeader`] at offset 0
//! - Zero or more chunks, each with a 32-byte [`ChunkHeader`] followed by payload data
//! - Chunks are aligned to 64-byte boundaries for cache efficiency
//!
//! # Compression
//!
//! Chunks can be compressed using different codecs via [`CompressionCodec`]:
//! - `None`: No compression (fastest, no size reduction)
//! - `Zstd`: Good compression ratio, moderate speed
//! - `Lz4`: Fast compression/decompression, moderate ratio
//!
//! # Example
//!
//! ```
//! use std::io::Cursor;
//! use vibe_assets::pack::{PackWriter, PackReader, CompressionCodec};
//!
//! // Create a pack file in memory
//! let build_id = [1u8; 16];
//! let mut buffer = Cursor::new(Vec::new());
//! let mut writer = PackWriter::new(&mut buffer, build_id).unwrap();
//!
//! // Write some data
//! let offset = writer.write_chunk(1, b"hello world", CompressionCodec::None).unwrap();
//! writer.finalize(0).unwrap();
//!
//! // Read it back
//! buffer.set_position(0);
//! let mut reader = PackReader::open(buffer).unwrap();
//! let data = reader.read_chunk(offset).unwrap();
//! assert_eq!(data, b"hello world");
//! ```

mod codec;
mod error;
mod header;
mod reader;
mod writer;

pub use codec::*;
pub use error::*;
pub use header::*;
pub use reader::*;
pub use writer::*;
