//! Index file format for fast asset lookup.
//!
//! This module provides types for reading and writing index files, which map
//! asset GUIDs to their locations within pack files. Index files enable O(1)
//! asset lookup without scanning pack contents.
//!
//! # File Format
//!
//! An index file consists of:
//! - A 64-byte [`IndexHeader`] at offset 0
//! - An array of 56-byte [`IndexEntry`] structures, sorted by GUID
//!
//! # Relationship to Pack Files
//!
//! Index files work in conjunction with pack files:
//! - Both share a `build_id` UUID to ensure they match
//! - The pack header stores an `index_hash` for validation
//! - Index entries point to chunk offsets within the pack file
//!
//! # Example
//!
//! ```
//! use std::io::Cursor;
//! use vibe_assets::index::{IndexWriter, IndexReader};
//! use vibe_assets::pack::CompressionCodec;
//! use vibe_assets::AssetTypeId;
//! use vibe_assets::AssetGuid;
//!
//! let build_id = [1u8; 16];
//!
//! // Write an index
//! let mut writer = IndexWriter::new(build_id);
//! let guid = AssetGuid::from_bytes([2u8; 16]);
//! writer.add(guid, AssetTypeId::Texture2D, 64, 1000, 2000, CompressionCodec::Zstd);
//!
//! let mut buffer = Cursor::new(Vec::new());
//! let hash = writer.write(&mut buffer).unwrap();
//!
//! // Read it back
//! let data = buffer.into_inner();
//! let reader = IndexReader::load(&data[..]).unwrap();
//!
//! assert!(reader.contains(&guid));
//! let entry = reader.get(&guid).unwrap();
//! assert_eq!(entry.offset, 64);
//! ```

mod header;
mod reader;
mod writer;

pub use header::*;
pub use reader::*;
pub use writer::*;
