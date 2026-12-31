//! Textures for the GPU as KTX2 files, the open format of Khronos for GPU textures.
//!
//! Each level is compressed once more with `zstd`, which only matters for the size of
//! the file.

use ktx2::dfd::{Basic, Block};
use ktx2::{Format, Header, Index, LevelIndex, Reader, SupercompressionScheme};

use super::{GpuTexture, MaskShares, TextureContent};

/// Effort of `zstd`. Higher ones take longer than compressing the texture itself.
const EFFORT: i32 = 3;

/// Our entry in the file for the average colour: three numbers with 32 bits.
const AVERAGE: &str = "vibe.averageColor";

/// Our entry for how much of the texture a mask keeps. A solid texture has none.
const SHARES: &str = "vibe.alphaShares";

/// The format of a texture in a file. `None` for one that the engine does not make: only a
/// normal map has two bytes for a channel, and only without compression.
fn format(content: TextureContent, is_compressed: bool, channel_bytes: usize) -> Option<Format> {
    use TextureContent::{
        Color, GroundDetail, MetallicRoughness, Normal, Numbers, Occlusion, PremultipliedColor,
    };
    Some(match (content, is_compressed, channel_bytes) {
        (Color | PremultipliedColor, true, 1) => Format::BC7_SRGB_BLOCK,
        (Color | PremultipliedColor, false, 1) => Format::R8G8B8A8_SRGB,
        (Normal | MetallicRoughness, true, 1) => Format::BC5_UNORM_BLOCK,
        (Normal | MetallicRoughness, false, 1) => Format::R8G8_UNORM,
        (Normal, false, 2) => Format::R16G16_UNORM,
        (Occlusion, true, 1) => Format::BC4_UNORM_BLOCK,
        (Occlusion, false, 1) => Format::R8_UNORM,
        (GroundDetail, true, 1) => Format::BC7_UNORM_BLOCK,
        (GroundDetail | Numbers, false, 1) => Format::R8G8B8A8_UNORM,
        _ => return None,
    })
}

/// Writes a texture.
pub fn write(texture: &GpuTexture) -> Result<Vec<u8>, String> {
    let (content, bytes) = (texture.content, texture.channel_bytes);
    let unknown = "the engine makes no texture of this kind";
    let format = format(content, texture.is_compressed, bytes).ok_or(unknown)?;
    let (description, type_size) = Basic::from_format(format).map_err(|err| err.to_string())?;
    let description = Block::Basic(description).to_vec();
    let entries = entries(texture);
    let levels = texture
        .levels
        .iter()
        .map(|level| zstd::bulk::compress(level, EFFORT))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|err| err.to_string())?;

    let description_start = Header::LENGTH + levels.len() * LevelIndex::LENGTH;
    let entries_start = description_start + 4 + description.len();
    let header = Header {
        format: Some(format),
        type_size,
        pixel_width: texture.width,
        pixel_height: texture.height,
        pixel_depth: 0,
        layer_count: 0,
        face_count: 1,
        level_count: levels.len() as u32,
        supercompression_scheme: Some(SupercompressionScheme::Zstandard),
        index: Index {
            dfd_byte_offset: description_start as u32,
            dfd_byte_length: 4 + description.len() as u32,
            kvd_byte_offset: entries_start as u32,
            kvd_byte_length: entries.len() as u32,
            sgd_byte_offset: 0,
            sgd_byte_length: 0,
        },
    };

    let mut file = header.as_bytes().to_vec();
    // The list begins with the largest level, and the data with the smallest one.
    let mut end = entries_start + entries.len() + levels.iter().map(Vec::len).sum::<usize>();
    for (level, blocks) in levels.iter().zip(&texture.levels) {
        end -= level.len();
        let index = LevelIndex {
            byte_offset: end as u64,
            byte_length: level.len() as u64,
            uncompressed_byte_length: blocks.len() as u64,
        };
        file.extend(index.as_bytes());
    }
    file.extend((4 + description.len() as u32).to_le_bytes());
    file.extend(description);
    file.extend(entries);
    levels.iter().rev().for_each(|level| file.extend(level));
    Ok(file)
}

/// Text and numbers that belong to the file, in the order of their names.
fn entries(texture: &GpuTexture) -> Vec<u8> {
    let average = texture.average_color.map(f32::to_le_bytes).concat();
    let shares = texture.mask_shares.as_ref().map(MaskShares::to_bytes);
    let writer = concat!("vibe-assets ", env!("CARGO_PKG_VERSION"), "\0").as_bytes();
    let mut bytes = Vec::new();
    let all = [
        ("KTXwriter", Some(writer)),
        (SHARES, shares.as_deref()),
        (AVERAGE, Some(average.as_slice())),
    ];
    for (name, value) in all {
        let Some(value) = value else {
            continue;
        };
        bytes.extend((name.len() as u32 + 1 + value.len() as u32).to_le_bytes());
        bytes.extend(name.as_bytes());
        bytes.push(0);
        bytes.extend(value);
        bytes.resize(bytes.len().next_multiple_of(4), 0);
    }
    bytes
}

/// Reads a texture that [`write`] has written, with all its smaller versions or with none.
pub fn read(file: &[u8], content: TextureContent, has_smaller: bool) -> Result<GpuTexture, String> {
    let reader = Reader::new(file).map_err(|err| err.to_string())?;
    let header = reader.header();
    let kinds = [(true, 1), (false, 1), (false, 2)];
    let kind = kinds.into_iter().find(|&(is_compressed, channel_bytes)| {
        header.format.is_some() && header.format == format(content, is_compressed, channel_bytes)
    });
    let is_ours = header.supercompression_scheme == Some(SupercompressionScheme::Zstandard);
    let Some((is_compressed, channel_bytes)) = kind.filter(|_| is_ours) else {
        return Err("the file has another format".to_string());
    };
    let mut texture = GpuTexture {
        content,
        is_compressed,
        channel_bytes,
        width: header.pixel_width,
        height: header.pixel_height,
        levels: Vec::new(),
        average_color: read_average(&reader).ok_or("the average colour is missing")?,
        mask_shares: read_shares(&reader)?,
    };
    let smaller = texture.width.max(texture.height).max(1).ilog2() as usize;
    if reader.levels().len() != 1 + if has_smaller { smaller } else { 0 } {
        return Err("the file has another number of levels".to_string());
    }
    for (i, level) in reader.levels().enumerate() {
        let size = texture.level_bytes(i);
        let blocks = zstd::bulk::decompress(level.data, size).map_err(|err| err.to_string())?;
        if blocks.len() != size {
            return Err(format!("level {i} has the wrong size"));
        }
        texture.levels.push(blocks);
    }
    Ok(texture)
}

fn read_average(reader: &Reader<&[u8]>) -> Option<[f32; 3]> {
    let (_, value) = reader.key_value_data().find(|(key, _)| *key == AVERAGE)?;
    let numbers: [[u8; 4]; 3] = value.as_chunks().0.try_into().ok()?;
    Some(numbers.map(f32::from_le_bytes))
}

/// The shares of a mask, if the file has any.
fn read_shares(reader: &Reader<&[u8]>) -> Result<Option<MaskShares>, String> {
    let mut entries = reader.key_value_data();
    let Some((_, value)) = entries.find(|(key, _)| *key == SHARES) else {
        return Ok(None);
    };
    let shares = MaskShares::from_bytes(value);
    shares
        .map(Some)
        .ok_or("the shares of the mask are damaged".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texture(content: TextureContent, is_compressed: bool) -> GpuTexture {
        texture_with(content, is_compressed, 1)
    }

    fn texture_with(content: TextureContent, is_compressed: bool, bytes: usize) -> GpuTexture {
        let mut texture = GpuTexture {
            content,
            is_compressed,
            channel_bytes: bytes,
            width: 16,
            height: 8,
            levels: Vec::new(),
            average_color: [0.25, 0.5, 1.0],
            mask_shares: (content == TextureContent::Color)
                .then(|| MaskShares::of(&[0, 0, 0, 40, 0, 0, 0, 200])),
        };
        for level in 0..5 {
            let bytes = vec![level as u8 + 1; texture.level_bytes(level)];
            texture.levels.push(bytes);
        }
        texture
    }

    // REQ-RND-025
    #[test]
    fn a_file_gives_back_what_was_written() {
        for content in [
            TextureContent::Color,
            TextureContent::PremultipliedColor,
            TextureContent::Normal,
            TextureContent::MetallicRoughness,
            TextureContent::Occlusion,
            TextureContent::GroundDetail,
        ] {
            for is_compressed in [true, false] {
                let mut texture = texture(content, is_compressed);
                let file = write(&texture).expect("it can be written");
                assert!(read(&file, content, false).is_err());
                assert_eq!(read(&file, content, true), Ok(texture.clone()));

                texture.levels.truncate(1);
                let file = write(&texture).expect("it can be written");
                assert!(read(&file, content, true).is_err());
                assert_eq!(read(&file, content, false), Ok(texture));
            }
        }
    }

    // REQ-ASSET-031, criterion 5
    #[test]
    fn req_asset_031_a_normal_map_with_16_bits_is_read_back_with_them() {
        let fine = texture_with(TextureContent::Normal, false, 2);
        assert_eq!(fine.levels[0].len(), 16 * 8 * 4);
        let file = write(&fine).expect("it can be written");
        assert_eq!(read(&file, TextureContent::Normal, true), Ok(fine));
        // Roughness has the same two channels, and never 16 bits.
        assert!(read(&file, TextureContent::MetallicRoughness, true).is_err());
        let roughness = texture_with(TextureContent::MetallicRoughness, false, 2);
        assert!(write(&roughness).is_err());
    }

    #[test]
    fn a_damaged_file_is_an_error() {
        let file = write(&texture(TextureContent::Color, true)).expect("it can be written");
        for length in [0, 50, 100, file.len() - 1] {
            assert!(read(&file[..length], TextureContent::Color, true).is_err());
        }
        assert!(read(&file, TextureContent::Normal, true).is_err());
    }
}
