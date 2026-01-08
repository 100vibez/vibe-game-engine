//! Pack file writer for generating asset pack files.
//!
//! This module provides the [`PackWriter`] struct for creating pack files
//! containing compressed asset data.

use bytemuck::bytes_of;
use std::io::{Seek, SeekFrom, Write};
use xxhash_rust::xxh64::xxh64;

use super::{ChunkHeader, CompressionCodec, PackError, PackHeader, DEFAULT_ALIGNMENT};

/// Writer for creating pack files containing compressed asset data.
///
/// The `PackWriter` handles writing the pack header, aligning chunks to
/// the specified alignment boundary, compressing data, and computing
/// content hashes.
///
/// # Example
///
/// ```
/// use std::io::Cursor;
/// use vibe_assets::pack::{PackWriter, CompressionCodec};
///
/// let build_id = [1u8; 16];
/// let mut buffer = Cursor::new(Vec::new());
/// let mut writer = PackWriter::new(&mut buffer, build_id).unwrap();
///
/// // Write an uncompressed chunk
/// let offset1 = writer.write_chunk(1, b"hello", CompressionCodec::None).unwrap();
///
/// // Write a compressed chunk
/// let offset2 = writer.write_chunk(2, b"world world world", CompressionCodec::Zstd).unwrap();
///
/// assert_eq!(writer.chunks_written(), 2);
///
/// // Finalize with an index hash (computed from index file)
/// writer.finalize(0x12345678).unwrap();
/// ```
pub struct PackWriter<W: Write + Seek> {
    writer: W,
    build_id: [u8; 16],
    default_alignment: u32,
    current_offset: u64,
    chunks_written: u32,
}

impl<W: Write + Seek> PackWriter<W> {
    /// Create a new pack writer with a unique build ID.
    ///
    /// This writes the pack header at offset 0 and prepares the writer
    /// for receiving chunks.
    ///
    /// # Arguments
    ///
    /// * `writer` - The underlying writer to write to.
    /// * `build_id` - A unique 16-byte build identifier.
    ///
    /// # Errors
    ///
    /// Returns an error if writing the header fails.
    pub fn new(mut writer: W, build_id: [u8; 16]) -> Result<Self, PackError> {
        // Start at beginning
        writer.seek(SeekFrom::Start(0))?;

        let mut pack_writer = Self {
            writer,
            build_id,
            default_alignment: DEFAULT_ALIGNMENT,
            current_offset: 0,
            chunks_written: 0,
        };

        pack_writer.write_header()?;

        Ok(pack_writer)
    }

    /// Write the pack header at the current position.
    fn write_header(&mut self) -> Result<(), PackError> {
        let header = PackHeader::new(self.build_id);
        let header_bytes = bytes_of(&header);

        self.writer.write_all(header_bytes)?;
        self.current_offset = PackHeader::SIZE as u64;

        Ok(())
    }

    /// Write a chunk with the given type and data.
    ///
    /// The chunk is aligned to the default alignment boundary before writing.
    /// Data is compressed using the specified codec.
    ///
    /// # Arguments
    ///
    /// * `chunk_type` - Type identifier for the chunk contents.
    /// * `data` - The raw (uncompressed) data to write.
    /// * `codec` - The compression codec to use.
    ///
    /// # Returns
    ///
    /// The offset where the chunk was written (start of chunk header).
    ///
    /// # Errors
    ///
    /// Returns an error if compression or writing fails.
    pub fn write_chunk(
        &mut self,
        chunk_type: u16,
        data: &[u8],
        codec: CompressionCodec,
    ) -> Result<u64, PackError> {
        // Compress the data
        let payload = codec.compress(data)?;

        // Compute content hash of the uncompressed data
        let content_hash = xxh64(data, 0);

        // Create chunk header
        #[allow(clippy::cast_possible_truncation)]
        let mut header = ChunkHeader::new(chunk_type, payload.len() as u32, data.len() as u32);
        header.codec = codec.as_u8();
        header.content_hash = content_hash;

        self.write_raw_chunk(header, &payload)
    }

    /// Write raw chunk header + data (for pre-compressed data).
    ///
    /// This method is useful when you have pre-compressed data or want
    /// full control over the chunk header fields.
    ///
    /// # Arguments
    ///
    /// * `header` - The chunk header to write.
    /// * `payload` - The payload data (already compressed if applicable).
    ///
    /// # Returns
    ///
    /// The offset where the chunk was written (start of chunk header).
    ///
    /// # Errors
    ///
    /// Returns an error if writing fails.
    pub fn write_raw_chunk(
        &mut self,
        header: ChunkHeader,
        payload: &[u8],
    ) -> Result<u64, PackError> {
        // Align to boundary
        let alignment = u64::from(self.default_alignment);
        let remainder = self.current_offset % alignment;
        if remainder != 0 {
            let padding = alignment - remainder;
            #[allow(clippy::cast_possible_truncation)]
            let zeros = vec![0u8; padding as usize];
            self.writer.write_all(&zeros)?;
            self.current_offset += padding;
        }

        // Record the offset where the chunk starts
        let chunk_offset = self.current_offset;

        // Write chunk header
        let header_bytes = bytes_of(&header);
        self.writer.write_all(header_bytes)?;
        self.current_offset += ChunkHeader::SIZE as u64;

        // Write payload
        self.writer.write_all(payload)?;
        self.current_offset += payload.len() as u64;

        self.chunks_written += 1;

        Ok(chunk_offset)
    }

    /// Finalize the pack file by patching the `index_hash` in the header.
    ///
    /// This seeks back to the header and updates the `index_hash` field
    /// to match the index file that references this pack.
    ///
    /// # Arguments
    ///
    /// * `index_hash` - The hash of the associated index file.
    ///
    /// # Errors
    ///
    /// Returns an error if seeking or writing fails.
    pub fn finalize(mut self, index_hash: u64) -> Result<(), PackError> {
        // Calculate offset of index_hash field in PackHeader
        // PackHeader layout:
        //   magic: [u8; 8]        offset 0
        //   version: u32          offset 8
        //   header_size: u32      offset 12
        //   flags: u32            offset 16
        //   default_alignment: u32 offset 20
        //   build_id: [u8; 16]    offset 24
        //   index_hash: u64       offset 40
        //   reserved: [u8; 16]    offset 48
        const INDEX_HASH_OFFSET: u64 = 40;

        self.writer.seek(SeekFrom::Start(INDEX_HASH_OFFSET))?;
        self.writer.write_all(&index_hash.to_le_bytes())?;

        // Seek back to end for any further operations
        self.writer.seek(SeekFrom::End(0))?;

        Ok(())
    }

    /// Get current write position.
    #[must_use]
    pub fn current_offset(&self) -> u64 {
        self.current_offset
    }

    /// Get the number of chunks written so far.
    #[must_use]
    pub fn chunks_written(&self) -> u32 {
        self.chunks_written
    }

    /// Get the build ID.
    #[must_use]
    pub fn build_id(&self) -> &[u8; 16] {
        &self.build_id
    }
}

#[cfg(test)]
#[allow(
    clippy::drop_non_drop,
    clippy::cast_possible_truncation,
    clippy::cast_lossless
)]
mod tests {
    use super::*;
    use bytemuck::from_bytes;
    use std::io::Cursor;

    #[test]
    fn test_pack_writer_header_writing() {
        let build_id = [1u8; 16];
        let mut buffer = Cursor::new(Vec::new());

        let writer = PackWriter::new(&mut buffer, build_id).expect("should create writer");

        // Verify current offset is after header
        assert_eq!(writer.current_offset(), PackHeader::SIZE as u64);

        // Drop writer and verify header
        drop(writer);

        let data = buffer.into_inner();
        assert!(data.len() >= PackHeader::SIZE);

        let header: &PackHeader = from_bytes(&data[..PackHeader::SIZE]);
        assert!(header.validate());
        assert_eq!(header.build_id, build_id);
    }

    #[test]
    fn test_pack_writer_single_chunk() {
        let build_id = [2u8; 16];
        let mut buffer = Cursor::new(Vec::new());

        let mut writer = PackWriter::new(&mut buffer, build_id).expect("should create writer");

        let data = b"hello world";
        let offset = writer
            .write_chunk(1, data, CompressionCodec::None)
            .expect("should write chunk");

        // Chunk should be aligned
        assert_eq!(offset % DEFAULT_ALIGNMENT as u64, 0);

        drop(writer);

        let buffer_data = buffer.into_inner();

        // Read chunk header from offset
        let chunk_header: &ChunkHeader =
            from_bytes(&buffer_data[offset as usize..offset as usize + ChunkHeader::SIZE]);

        assert!(chunk_header.validate());
        assert_eq!(chunk_header.chunk_type, 1);
        assert_eq!(chunk_header.payload_size, data.len() as u32);
        assert_eq!(chunk_header.uncompressed_size, data.len() as u32);
        assert_eq!(chunk_header.codec, 0);
    }

    #[test]
    fn test_pack_writer_multiple_chunks_alignment() {
        let build_id = [3u8; 16];
        let mut buffer = Cursor::new(Vec::new());

        let mut writer = PackWriter::new(&mut buffer, build_id).expect("should create writer");

        let data1 = b"chunk one";
        let data2 = b"chunk two";
        let data3 = b"chunk three with more data";

        let offset1 = writer
            .write_chunk(1, data1, CompressionCodec::None)
            .expect("should write chunk 1");
        let offset2 = writer
            .write_chunk(2, data2, CompressionCodec::None)
            .expect("should write chunk 2");
        let offset3 = writer
            .write_chunk(3, data3, CompressionCodec::None)
            .expect("should write chunk 3");

        // All offsets should be aligned
        assert_eq!(offset1 % DEFAULT_ALIGNMENT as u64, 0);
        assert_eq!(offset2 % DEFAULT_ALIGNMENT as u64, 0);
        assert_eq!(offset3 % DEFAULT_ALIGNMENT as u64, 0);

        assert_eq!(writer.chunks_written(), 3);
    }

    #[test]
    fn test_pack_writer_compression() {
        let build_id = [4u8; 16];
        let mut buffer = Cursor::new(Vec::new());

        let mut writer = PackWriter::new(&mut buffer, build_id).expect("should create writer");

        // Highly compressible data
        let data = vec![b'a'; 10000];

        let offset = writer
            .write_chunk(1, &data, CompressionCodec::Zstd)
            .expect("should write compressed chunk");

        drop(writer);

        let buffer_data = buffer.into_inner();

        // Read chunk header
        let chunk_header: &ChunkHeader =
            from_bytes(&buffer_data[offset as usize..offset as usize + ChunkHeader::SIZE]);

        assert!(chunk_header.validate());
        assert_eq!(chunk_header.uncompressed_size, data.len() as u32);
        assert!(chunk_header.payload_size < chunk_header.uncompressed_size);
        assert_eq!(chunk_header.codec, CompressionCodec::Zstd.as_u8());

        // Verify content hash is non-zero
        assert_ne!(chunk_header.content_hash, 0);
    }

    #[test]
    fn test_pack_writer_lz4_compression() {
        let build_id = [5u8; 16];
        let mut buffer = Cursor::new(Vec::new());

        let mut writer = PackWriter::new(&mut buffer, build_id).expect("should create writer");

        let data = vec![b'x'; 5000];

        let offset = writer
            .write_chunk(2, &data, CompressionCodec::Lz4)
            .expect("should write LZ4 compressed chunk");

        drop(writer);

        let buffer_data = buffer.into_inner();

        let chunk_header: &ChunkHeader =
            from_bytes(&buffer_data[offset as usize..offset as usize + ChunkHeader::SIZE]);

        assert!(chunk_header.validate());
        assert_eq!(chunk_header.codec, CompressionCodec::Lz4.as_u8());
        assert!(chunk_header.payload_size < chunk_header.uncompressed_size);
    }

    #[test]
    fn test_pack_writer_finalize() {
        let build_id = [6u8; 16];
        let mut buffer = Cursor::new(Vec::new());

        let mut writer = PackWriter::new(&mut buffer, build_id).expect("should create writer");

        writer
            .write_chunk(1, b"test data", CompressionCodec::None)
            .expect("should write chunk");

        let index_hash = 0x1234_5678_9abc_def0_u64;
        writer.finalize(index_hash).expect("should finalize");

        let buffer_data = buffer.into_inner();

        // Read header and verify index_hash was patched
        let header: &PackHeader = from_bytes(&buffer_data[..PackHeader::SIZE]);
        assert!(header.validate());
        assert_eq!(header.index_hash, index_hash);
    }

    #[test]
    fn test_pack_writer_raw_chunk() {
        let build_id = [7u8; 16];
        let mut buffer = Cursor::new(Vec::new());

        let mut writer = PackWriter::new(&mut buffer, build_id).expect("should create writer");

        let payload = b"pre-compressed data";
        let mut header = ChunkHeader::new(5, payload.len() as u32, 100);
        header.codec = 1;
        header.content_hash = 0xdead_beef;

        let offset = writer
            .write_raw_chunk(header, payload)
            .expect("should write raw chunk");

        drop(writer);

        let buffer_data = buffer.into_inner();

        let read_header: &ChunkHeader =
            from_bytes(&buffer_data[offset as usize..offset as usize + ChunkHeader::SIZE]);

        assert_eq!(read_header.chunk_type, 5);
        assert_eq!(read_header.payload_size, payload.len() as u32);
        assert_eq!(read_header.uncompressed_size, 100);
        assert_eq!(read_header.codec, 1);
        assert_eq!(read_header.content_hash, 0xdead_beef);
    }

    #[test]
    fn test_pack_writer_content_hash() {
        let build_id = [8u8; 16];
        let mut buffer = Cursor::new(Vec::new());

        let mut writer = PackWriter::new(&mut buffer, build_id).expect("should create writer");

        let data = b"test data for hashing";
        let expected_hash = xxh64(data, 0);

        let offset = writer
            .write_chunk(1, data, CompressionCodec::None)
            .expect("should write chunk");

        drop(writer);

        let buffer_data = buffer.into_inner();

        let chunk_header: &ChunkHeader =
            from_bytes(&buffer_data[offset as usize..offset as usize + ChunkHeader::SIZE]);

        assert_eq!(chunk_header.content_hash, expected_hash);
    }

    #[test]
    fn test_pack_writer_empty_chunk() {
        let build_id = [9u8; 16];
        let mut buffer = Cursor::new(Vec::new());

        let mut writer = PackWriter::new(&mut buffer, build_id).expect("should create writer");

        let offset = writer
            .write_chunk(1, &[], CompressionCodec::None)
            .expect("should write empty chunk");

        drop(writer);

        let buffer_data = buffer.into_inner();

        let chunk_header: &ChunkHeader =
            from_bytes(&buffer_data[offset as usize..offset as usize + ChunkHeader::SIZE]);

        assert!(chunk_header.validate());
        assert_eq!(chunk_header.payload_size, 0);
        assert_eq!(chunk_header.uncompressed_size, 0);
    }
}
