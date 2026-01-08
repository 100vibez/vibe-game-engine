//! Pack file reader for loading assets from pack files.
//!
//! This module provides the [`PackReader`] struct for reading pack files
//! containing compressed asset data.

use bytemuck::from_bytes;
use std::io::{Read, Seek, SeekFrom};

use super::{ChunkHeader, CompressionCodec, PackError, PackHeader, PACK_VERSION};

/// Reader for pack files containing compressed asset data.
///
/// The `PackReader` handles reading the pack header, reading chunk headers,
/// and decompressing chunk payloads.
///
/// # Example
///
/// ```
/// use std::io::Cursor;
/// use vibe_assets::pack::{PackWriter, PackReader, CompressionCodec};
///
/// // First create a pack file
/// let build_id = [1u8; 16];
/// let mut buffer = Cursor::new(Vec::new());
/// let mut writer = PackWriter::new(&mut buffer, build_id).unwrap();
/// let offset = writer.write_chunk(1, b"hello world", CompressionCodec::None).unwrap();
/// writer.finalize(0).unwrap();
///
/// // Now read it back
/// buffer.set_position(0);
/// let mut reader = PackReader::open(buffer).unwrap();
///
/// // Verify the build ID
/// assert_eq!(reader.build_id(), &build_id);
///
/// // Read the chunk
/// let data = reader.read_chunk(offset).unwrap();
/// assert_eq!(data, b"hello world");
/// ```
pub struct PackReader<R: Read + Seek> {
    reader: R,
    header: PackHeader,
}

impl<R: Read + Seek> PackReader<R> {
    /// Open a pack file and validate header.
    ///
    /// This reads and validates the pack header at offset 0.
    ///
    /// # Arguments
    ///
    /// * `reader` - The underlying reader to read from.
    ///
    /// # Errors
    ///
    /// Returns an error if reading fails or the header is invalid.
    pub fn open(mut reader: R) -> Result<Self, PackError> {
        // Seek to beginning
        reader.seek(SeekFrom::Start(0))?;

        // Read header bytes
        let mut header_bytes = [0u8; PackHeader::SIZE];
        reader.read_exact(&mut header_bytes)?;

        let header: PackHeader = *from_bytes(&header_bytes);

        // Validate magic
        if !header.has_valid_magic() {
            return Err(PackError::InvalidMagic);
        }

        // Validate version
        if header.version != PACK_VERSION {
            return Err(PackError::UnsupportedVersion(header.version));
        }

        Ok(Self { reader, header })
    }

    /// Get the pack header.
    #[must_use]
    pub fn header(&self) -> &PackHeader {
        &self.header
    }

    /// Get the build ID.
    #[must_use]
    pub fn build_id(&self) -> &[u8; 16] {
        &self.header.build_id
    }

    /// Read a chunk header at the given offset.
    ///
    /// # Arguments
    ///
    /// * `offset` - Byte offset where the chunk header starts.
    ///
    /// # Errors
    ///
    /// Returns an error if reading fails or the chunk header is invalid.
    pub fn read_chunk_header(&mut self, offset: u64) -> Result<ChunkHeader, PackError> {
        self.reader.seek(SeekFrom::Start(offset))?;

        let mut header_bytes = [0u8; ChunkHeader::SIZE];
        self.reader.read_exact(&mut header_bytes)?;

        let header: ChunkHeader = *from_bytes(&header_bytes);

        // Validate magic
        if !header.has_valid_magic() {
            return Err(PackError::InvalidChunk {
                offset,
                message: "invalid chunk magic".to_string(),
            });
        }

        // Validate chunk header
        if !header.validate() {
            return Err(PackError::InvalidChunk {
                offset,
                message: "invalid chunk version".to_string(),
            });
        }

        Ok(header)
    }

    /// Read chunk payload (decompresses if needed).
    ///
    /// This reads the chunk header at the given offset, reads the payload,
    /// and decompresses it if necessary.
    ///
    /// # Arguments
    ///
    /// * `offset` - Byte offset where the chunk header starts.
    ///
    /// # Returns
    ///
    /// The decompressed chunk data.
    ///
    /// # Errors
    ///
    /// Returns an error if reading or decompression fails.
    pub fn read_chunk(&mut self, offset: u64) -> Result<Vec<u8>, PackError> {
        let header = self.read_chunk_header(offset)?;

        // Read payload
        let mut payload = vec![0u8; header.payload_size as usize];
        self.reader.read_exact(&mut payload)?;

        // Decompress if needed
        let codec =
            CompressionCodec::from_u8(header.codec).ok_or(PackError::UnknownCodec(header.codec))?;

        let data = codec.decompress(&payload, header.uncompressed_size as usize)?;

        Ok(data)
    }

    /// Read raw chunk payload without decompression.
    ///
    /// This reads the chunk header at the given offset and returns the
    /// raw payload without decompression.
    ///
    /// # Arguments
    ///
    /// * `offset` - Byte offset where the chunk header starts.
    ///
    /// # Returns
    ///
    /// The raw (possibly compressed) chunk payload.
    ///
    /// # Errors
    ///
    /// Returns an error if reading fails.
    pub fn read_raw_chunk(&mut self, offset: u64) -> Result<Vec<u8>, PackError> {
        let header = self.read_chunk_header(offset)?;

        // Read payload
        let mut payload = vec![0u8; header.payload_size as usize];
        self.reader.read_exact(&mut payload)?;

        Ok(payload)
    }

    /// Validate that `index_hash` matches.
    ///
    /// # Arguments
    ///
    /// * `index_hash` - The expected index hash.
    ///
    /// # Returns
    ///
    /// `true` if the hash matches, `false` otherwise.
    #[must_use]
    pub fn validate_index_hash(&self, index_hash: u64) -> bool {
        self.header.index_hash == index_hash
    }
}

#[cfg(test)]
#[allow(clippy::drop_non_drop, clippy::cast_possible_truncation)]
mod tests {
    use super::*;
    use crate::pack::PackWriter;
    use std::io::Cursor;

    #[test]
    fn test_pack_reader_open_valid() {
        let build_id = [1u8; 16];
        let mut buffer = Cursor::new(Vec::new());

        // Create a pack file
        let writer = PackWriter::new(&mut buffer, build_id).expect("should create writer");
        drop(writer);

        // Open it with the reader
        buffer.seek(SeekFrom::Start(0)).unwrap();
        let reader = PackReader::open(buffer).expect("should open pack");

        assert_eq!(reader.build_id(), &build_id);
        assert!(reader.header().validate());
    }

    #[test]
    fn test_pack_reader_invalid_magic() {
        let buffer = Cursor::new(vec![0u8; 64]);

        let result = PackReader::open(buffer);
        assert!(matches!(result, Err(PackError::InvalidMagic)));
    }

    #[test]
    fn test_pack_reader_invalid_version() {
        let build_id = [1u8; 16];
        let mut buffer = Cursor::new(Vec::new());

        // Create a valid pack file
        let writer = PackWriter::new(&mut buffer, build_id).expect("should create writer");
        drop(writer);

        // Corrupt the version field
        let data = buffer.get_mut();
        data[8] = 99; // version is at offset 8
        data[9] = 0;
        data[10] = 0;
        data[11] = 0;

        buffer.seek(SeekFrom::Start(0)).unwrap();
        let result = PackReader::open(buffer);
        assert!(matches!(result, Err(PackError::UnsupportedVersion(99))));
    }

    #[test]
    fn test_pack_reader_read_chunk_uncompressed() {
        let build_id = [2u8; 16];
        let mut buffer = Cursor::new(Vec::new());

        let mut writer = PackWriter::new(&mut buffer, build_id).expect("should create writer");

        let data = b"hello world";
        let offset = writer
            .write_chunk(1, data, CompressionCodec::None)
            .expect("should write chunk");

        drop(writer);

        buffer.seek(SeekFrom::Start(0)).unwrap();
        let mut reader = PackReader::open(buffer).expect("should open pack");

        let read_data = reader.read_chunk(offset).expect("should read chunk");
        assert_eq!(read_data.as_slice(), data.as_slice());
    }

    #[test]
    fn test_pack_reader_read_chunk_zstd() {
        let build_id = [3u8; 16];
        let mut buffer = Cursor::new(Vec::new());

        let mut writer = PackWriter::new(&mut buffer, build_id).expect("should create writer");

        let data = vec![b'a'; 10000];
        let offset = writer
            .write_chunk(1, &data, CompressionCodec::Zstd)
            .expect("should write chunk");

        drop(writer);

        buffer.seek(SeekFrom::Start(0)).unwrap();
        let mut reader = PackReader::open(buffer).expect("should open pack");

        let read_data = reader.read_chunk(offset).expect("should read chunk");
        assert_eq!(read_data, data);
    }

    #[test]
    fn test_pack_reader_read_chunk_lz4() {
        let build_id = [4u8; 16];
        let mut buffer = Cursor::new(Vec::new());

        let mut writer = PackWriter::new(&mut buffer, build_id).expect("should create writer");

        let data = vec![b'x'; 5000];
        let offset = writer
            .write_chunk(2, &data, CompressionCodec::Lz4)
            .expect("should write chunk");

        drop(writer);

        buffer.seek(SeekFrom::Start(0)).unwrap();
        let mut reader = PackReader::open(buffer).expect("should open pack");

        let read_data = reader.read_chunk(offset).expect("should read chunk");
        assert_eq!(read_data, data);
    }

    #[test]
    fn test_pack_reader_read_raw_chunk() {
        let build_id = [5u8; 16];
        let mut buffer = Cursor::new(Vec::new());

        let mut writer = PackWriter::new(&mut buffer, build_id).expect("should create writer");

        let data = b"test data";
        let offset = writer
            .write_chunk(1, data, CompressionCodec::None)
            .expect("should write chunk");

        drop(writer);

        buffer.seek(SeekFrom::Start(0)).unwrap();
        let mut reader = PackReader::open(buffer).expect("should open pack");

        let raw_data = reader
            .read_raw_chunk(offset)
            .expect("should read raw chunk");
        assert_eq!(raw_data.as_slice(), data.as_slice());
    }

    #[test]
    fn test_pack_reader_read_chunk_header() {
        let build_id = [6u8; 16];
        let mut buffer = Cursor::new(Vec::new());

        let mut writer = PackWriter::new(&mut buffer, build_id).expect("should create writer");

        let data = b"chunk data";
        let offset = writer
            .write_chunk(42, data, CompressionCodec::None)
            .expect("should write chunk");

        drop(writer);

        buffer.seek(SeekFrom::Start(0)).unwrap();
        let mut reader = PackReader::open(buffer).expect("should open pack");

        let header = reader
            .read_chunk_header(offset)
            .expect("should read header");
        assert!(header.validate());
        assert_eq!(header.chunk_type, 42);
        assert_eq!(header.payload_size, data.len() as u32);
        assert_eq!(header.uncompressed_size, data.len() as u32);
    }

    #[test]
    fn test_pack_reader_validate_index_hash() {
        let build_id = [7u8; 16];
        let mut buffer = Cursor::new(Vec::new());

        let mut writer = PackWriter::new(&mut buffer, build_id).expect("should create writer");

        writer
            .write_chunk(1, b"test", CompressionCodec::None)
            .expect("should write chunk");

        let index_hash = 0x1234_5678_9abc_def0_u64;
        writer.finalize(index_hash).expect("should finalize");

        buffer.seek(SeekFrom::Start(0)).unwrap();
        let reader = PackReader::open(buffer).expect("should open pack");

        assert!(reader.validate_index_hash(index_hash));
        assert!(!reader.validate_index_hash(0));
    }

    #[test]
    fn test_pack_reader_multiple_chunks() {
        let build_id = [8u8; 16];
        let mut buffer = Cursor::new(Vec::new());

        let mut writer = PackWriter::new(&mut buffer, build_id).expect("should create writer");

        let data1 = b"first chunk";
        let data2 = b"second chunk with more data";
        let data3 = vec![b'z'; 1000];

        let offset1 = writer
            .write_chunk(1, data1, CompressionCodec::None)
            .expect("should write chunk 1");
        let offset2 = writer
            .write_chunk(2, data2, CompressionCodec::Zstd)
            .expect("should write chunk 2");
        let offset3 = writer
            .write_chunk(3, &data3, CompressionCodec::Lz4)
            .expect("should write chunk 3");

        drop(writer);

        buffer.seek(SeekFrom::Start(0)).unwrap();
        let mut reader = PackReader::open(buffer).expect("should open pack");

        // Read chunks in different order
        let read_data2 = reader.read_chunk(offset2).expect("should read chunk 2");
        assert_eq!(read_data2.as_slice(), data2.as_slice());

        let read_data1 = reader.read_chunk(offset1).expect("should read chunk 1");
        assert_eq!(read_data1.as_slice(), data1.as_slice());

        let read_data3 = reader.read_chunk(offset3).expect("should read chunk 3");
        assert_eq!(read_data3, data3);
    }

    #[test]
    fn test_pack_reader_invalid_chunk_offset() {
        let build_id = [9u8; 16];
        let mut buffer = Cursor::new(Vec::new());

        let writer = PackWriter::new(&mut buffer, build_id).expect("should create writer");
        drop(writer);

        buffer.seek(SeekFrom::Start(0)).unwrap();
        let mut reader = PackReader::open(buffer).expect("should open pack");

        // Try to read at an invalid offset (within header area)
        let result = reader.read_chunk_header(0);
        assert!(matches!(result, Err(PackError::InvalidChunk { .. })));
    }

    #[test]
    fn test_pack_reader_empty_chunk() {
        let build_id = [10u8; 16];
        let mut buffer = Cursor::new(Vec::new());

        let mut writer = PackWriter::new(&mut buffer, build_id).expect("should create writer");

        let offset = writer
            .write_chunk(1, &[], CompressionCodec::None)
            .expect("should write empty chunk");

        drop(writer);

        buffer.seek(SeekFrom::Start(0)).unwrap();
        let mut reader = PackReader::open(buffer).expect("should open pack");

        let read_data = reader.read_chunk(offset).expect("should read empty chunk");
        assert!(read_data.is_empty());
    }
}
