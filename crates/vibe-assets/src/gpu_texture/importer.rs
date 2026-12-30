//! Turning source images into textures for the GPU, once for each image.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;

use xxhash_rust::xxh3::{xxh3_128, xxh3_64};

use super::mipmaps::full_size;
use super::{coverage, fine_normals, ktx2_file, normal_angle, widen};
use super::{GpuTexture, MipChain, TextureContent, TextureEncoder};
use crate::texture::{decode, has_wide_channels, Decoded, Texture, TextureError, TextureLoader};
use crate::{NormalBits, NormalGreen, PictureCompression, PictureSettings};

/// Changes when the same image and encoder give another result than before, for
/// example because mipmaps are made in another way. Older files are then not used.
const VERSION: u32 = 3;

/// A normal map whose compressed directions are further away than this on average, in
/// degrees, stays uncompressed. A few very noisy ones are, and with them compressed the
/// picture of Intel Sponza misses the limit of REQ-RND-025. See ADR-0008.
const WORST_NORMALS: f32 = 2.5;

/// Images with fewer pixels are not kept in a file. Compressing them again is faster
/// than looking for it.
const SMALLEST_KEPT: usize = 256 * 256;

/// Decodes source images, makes their mipmaps and compresses them.
///
/// The result is kept in a folder, so that it happens once for each image. The name of a
/// file comes from the content of the source, and from the encoder. A changed image gets
/// a new file, and the folder can be deleted at any time.
pub struct TextureImporter {
    encoder: Option<Arc<dyn TextureEncoder>>,
    folder: Option<PathBuf>,
    /// Whether it was reported that files cannot be written.
    reported: AtomicBool,
}

impl TextureImporter {
    /// Creates an importer. Without an encoder, textures stay uncompressed. Without a
    /// folder, they are compressed again each time.
    #[must_use]
    pub fn new(encoder: Option<Arc<dyn TextureEncoder>>, folder: Option<PathBuf>) -> Self {
        Self {
            encoder,
            folder,
            reported: AtomicBool::new(false),
        }
    }

    /// Prepares an image, such as the content of a PNG file, for each thing that it is
    /// used for.
    ///
    /// `name` is for messages. Several threads can call this at the same time.
    ///
    /// # Errors
    ///
    /// Returns an error if the image cannot be decoded.
    pub fn import(
        &self,
        name: &str,
        source: &[u8],
        contents: &[TextureContent],
    ) -> Result<Vec<GpuTexture>, TextureError> {
        self.import_with(name, source, contents, PictureSettings::default())
    }

    /// Prepares an image as [`Self::import`] does, with the settings of the picture: where
    /// green points when it is used as a normal map, whether it has smaller versions, and
    /// whether it is compressed. In the texture, green always points up.
    ///
    /// # Errors
    ///
    /// Returns an error if the image cannot be decoded.
    pub fn import_with(
        &self,
        name: &str,
        source: &[u8],
        contents: &[TextureContent],
        settings: PictureSettings,
    ) -> Result<Vec<GpuTexture>, TextureError> {
        let files = self.files(source, contents, settings);
        let read = |(file, content): (&Option<PathBuf>, &TextureContent)| {
            read_kept(file.as_ref()?, *content, settings_for(*content, settings))
        };
        let kept: Vec<_> = files.iter().zip(contents).map(read).collect();
        if !kept.is_empty() && kept.iter().all(Option::is_some) {
            return Ok(kept.into_iter().flatten().collect());
        }

        let image = decode(source, keeps_bits(contents, settings))?;
        let textures = kept.into_iter().zip(&files).zip(contents);
        Ok(textures
            .map(|((kept, file), &content)| {
                kept.unwrap_or_else(|| {
                    let settings = settings_for(content, settings);
                    let (texture, is_final) = self.make(name, &image, content, settings);
                    if let Some(file) = file.as_ref().filter(|_| is_final) {
                        self.keep(file, &texture);
                    }
                    texture
                })
            })
            .collect())
    }

    /// Makes the texture of one content, and says whether it will be the same next time.
    fn make(
        &self,
        name: &str,
        image: &Decoded,
        content: TextureContent,
        settings: PictureSettings,
    ) -> (GpuTexture, bool) {
        let wide = image
            .wide
            .as_ref()
            .filter(|_| keeps_bits(&[content], settings));
        let Some(wide) = wide else {
            if image.is_widened && keeps_bits(&[content], settings) {
                log::info!(
                    "Normal map '{name}' has a file of 16 bits in which every value is one \
                     of 8 bits, so it is made as a map of 8 bits."
                );
            }
            let chain = chain(&image.texture, content, settings.normal_green);
            return self.compress(name, chain, settings);
        };
        let (width, height) = image.texture.size();
        let is_turned = is_turned(content, settings.normal_green);
        let texture = GpuTexture {
            content,
            is_compressed: false,
            channel_bytes: 2,
            width,
            height,
            average_color: [1.0; 3],
            mask_shares: None,
            levels: fine_normals::levels((width, height), wide, is_turned, settings.generate_mips),
        };
        // With 8 bits it is compressed where an encoder is set and its sides are whole blocks.
        let in_blocks = self.encoder(settings).is_some() && width % 4 == 0 && height % 4 == 0;
        report_bits(name, texture.bytes(), if in_blocks { 4 } else { 2 });
        (texture, true)
    }

    /// Prepares a roughness texture whose smaller sizes get the spread of the directions of
    /// the normal map of the same material (ADR-0098). Each source comes with the settings of
    /// its picture. When the sizes do not fit, the texture is that of [`Self::import`], and
    /// the log says why.
    ///
    /// # Errors
    ///
    /// Returns an error if an image cannot be decoded.
    pub fn import_roughness(
        &self,
        name: &str,
        (roughness, settings): (&[u8], PictureSettings),
        normals: &[u8],
    ) -> Result<GpuTexture, TextureError> {
        let content = TextureContent::MetallicRoughness;
        let file = self.roughness_file(roughness, normals, settings);
        if let Some(kept) = file
            .as_ref()
            .and_then(|file| read_kept(file, content, settings))
        {
            return Ok(kept);
        }
        let image = TextureLoader::load_from_bytes(roughness)?;
        let mut chain = MipChain::new(image.size(), image.data(), content);
        if settings.generate_mips {
            let normals = TextureLoader::load_from_bytes(normals)?;
            let full = full_size(normals.size(), normals.data(), TextureContent::Normal);
            if let Err(mismatch) = widen(&mut chain, &full) {
                log::info!("Roughness '{name}' gets no spread of its normal map: {mismatch}");
            }
        }
        let (texture, is_final) = self.compress(name, chain, settings);
        if let Some(file) = file.filter(|_| is_final) {
            self.keep(&file, &texture);
        }
        Ok(texture)
    }

    /// Prepares the colour texture of a material that cuts holes where the alpha is below
    /// `cutoff`: its smaller sizes cover what the full size covers, so that fine shapes such
    /// as leaf tips stay in the distance (REQ-RND-154). Without smaller sizes, and for a
    /// picture that covers all or nothing, the texture is that of [`Self::import`].
    ///
    /// # Errors
    ///
    /// Returns an error if the image cannot be decoded.
    pub fn import_cutout(
        &self,
        name: &str,
        source: &[u8],
        cutoff: f32,
        settings: PictureSettings,
    ) -> Result<GpuTexture, TextureError> {
        let content = TextureContent::Color;
        let cutoff = coverage::cutoff_byte(cutoff);
        let file = self.files(source, &[content], settings).pop().flatten();
        let file = file.and_then(|plain| {
            let stem = plain.file_stem()?.to_string_lossy().into_owned();
            Some(plain.with_file_name(format!("{stem}-cut-at-{cutoff}.ktx2")))
        });
        if let Some(kept) = file
            .as_ref()
            .and_then(|file| read_kept(file, content, settings))
        {
            return Ok(kept);
        }
        let image = TextureLoader::load_from_bytes(source)?;
        let mut chain = MipChain::new(image.size(), image.data(), content);
        coverage::keep_coverage(&mut chain, cutoff);
        let (texture, is_final) = self.compress(name, chain, settings);
        if let Some(file) = file.filter(|_| is_final) {
            self.keep(&file, &texture);
        }
        Ok(texture)
    }

    /// The file of a roughness texture with the spread of a normal map, if files are used.
    fn roughness_file(
        &self,
        roughness: &[u8],
        normals: &[u8],
        settings: PictureSettings,
    ) -> Option<PathBuf> {
        let content = [TextureContent::MetallicRoughness];
        let plain = self.files(roughness, &content, settings).pop().flatten()?;
        let stem = plain.file_stem()?.to_string_lossy().into_owned();
        let with = format!("{stem}-spread-of-{:032x}.ktx2", xxh3_128(normals));
        Some(plain.with_file_name(with))
    }

    /// What compresses a picture with these settings.
    fn encoder(&self, settings: PictureSettings) -> Option<&Arc<dyn TextureEncoder>> {
        let encoder = self.encoder.as_ref();
        encoder.filter(|_| settings.compression == PictureCompression::Blocks)
    }

    /// The file for each content, if files are used. Settings that give other textures give
    /// other names. The filter and the edges change nothing in a texture. Numbers are never
    /// compressed, so they have no file.
    fn files(
        &self,
        source: &[u8],
        contents: &[TextureContent],
        settings: PictureSettings,
    ) -> Vec<Option<PathBuf>> {
        let (Some(encoder), Some(folder)) = (self.encoder(settings), &self.folder) else {
            return vec![None; contents.len()];
        };
        let (bytes, source) = (source, xxh3_128(source));
        let process = xxh3_64(format!("{VERSION} {}", encoder.id()).as_bytes());
        let is_wide = keeps_bits(contents, settings) && has_wide_channels(bytes);
        let name = |content: &TextureContent| {
            let turned = is_turned(*content, settings.normal_green).then_some("-green-down");
            let one_size = (!settings.generate_mips).then_some("-one-size");
            let wide = (is_wide && keeps_bits(&[*content], settings)).then_some("-16-bits");
            let (turned, one_size) = (turned.unwrap_or_default(), one_size.unwrap_or_default());
            let (content, wide) = (content.name(), wide.unwrap_or_default());
            format!("{source:032x}-{content}{turned}{one_size}{wide}-{process:016x}.ktx2")
        };
        contents
            .iter()
            .map(|content| {
                (*content != TextureContent::Numbers).then(|| folder.join(name(content)))
            })
            .collect()
    }

    /// Returns the texture, and whether an encoder has made or refused it, so that it will
    /// be the same next time.
    fn compress(
        &self,
        name: &str,
        mut chain: MipChain,
        settings: PictureSettings,
    ) -> (GpuTexture, bool) {
        // The smallest version has the average, so it is read before the versions are dropped.
        let average_color = chain.average_color();
        let mask_shares = chain.mask_shares();
        if !settings.generate_mips {
            chain.levels.truncate(1);
        }
        let (width, height) = (chain.levels[0].width, chain.levels[0].height);
        let whole_blocks = width % 4 == 0 && height % 4 == 0;
        let encoder = self.encoder(settings);
        if encoder.is_some() && !whole_blocks {
            log::info!(
                "Texture '{name}' is not compressed, because its size of {width}x{height} \
                 is not a multiple of 4"
            );
        }
        let encoder = encoder.filter(|_| whole_blocks);
        let blocks = encoder.and_then(|encoder| {
            let failed = |err| log::warn!("Texture '{name}' is not compressed: {err}");
            encoder.encode(&chain).map_err(failed).ok()
        });
        let is_final = blocks.is_some();
        let blocks = blocks.filter(|blocks| is_close_enough(name, &chain, blocks));
        let texture = GpuTexture {
            content: chain.content,
            is_compressed: blocks.is_some(),
            channel_bytes: 1,
            width,
            height,
            average_color,
            mask_shares,
            levels: blocks
                .unwrap_or_else(|| chain.levels.into_iter().map(|level| level.pixels).collect()),
        };
        (texture, is_final)
    }

    /// Keeps a texture in a file. It is drawn in any case, so a full disk is no error.
    fn keep(&self, file: &Path, texture: &GpuTexture) {
        if (texture.width as usize * texture.height as usize) < SMALLEST_KEPT {
            return;
        }
        let result = ktx2_file::write(texture)
            .and_then(|bytes| write_at_once(file, &bytes).map_err(|err| err.to_string()));
        if let Err(err) = result {
            if !self.reported.swap(true, Ordering::Relaxed) {
                log::warn!(
                    "Compressed textures cannot be kept in '{}', so they are made again at \
                     the next start: {err}",
                    file.parent().unwrap_or(file).display()
                );
            }
        }
    }
}

/// The settings with which a content is made. Numbers have one size and no blocks.
fn settings_for(content: TextureContent, settings: PictureSettings) -> PictureSettings {
    if content != TextureContent::Numbers {
        return settings;
    }
    PictureSettings {
        generate_mips: false,
        compression: PictureCompression::None,
        ..settings
    }
}

/// Says in the log that a normal map keeps its 16 bits, what memory it needs so, and what it
/// would need with 8 bits, which is its memory divided by `less`. The megabytes are those of
/// the message for a texture that does not fit: a million bytes.
fn report_bits(name: &str, bytes: usize, less: usize) {
    let megabytes = |bytes: usize| bytes as f64 / 1e6;
    log::info!(
        "Normal map '{name}' keeps the 16 bits of its file, so it is not compressed and needs \
         {:.1} MB. With \"normal_bits\": \"eight\" in the import settings of its .vmeta file \
         it needs {:.1} MB.",
        megabytes(bytes),
        megabytes(bytes / less)
    );
}

/// Whether one of the contents keeps the bits of a file that has 16 for each channel: a
/// normal map does, unless the settings of the picture say 8 bits (REQ-ASSET-031).
fn keeps_bits(contents: &[TextureContent], settings: PictureSettings) -> bool {
    settings.normal_bits == NormalBits::File && contents.contains(&TextureContent::Normal)
}

/// All sizes of an image, with green pointing up if it is a normal map.
fn chain(image: &Texture, content: TextureContent, green: NormalGreen) -> MipChain {
    if is_turned(content, green) {
        return MipChain::new(image.size(), &green_turned(image.data()), content);
    }
    MipChain::new(image.size(), image.data(), content)
}

/// Whether green has to be turned around: only in a normal map in which it points down.
fn is_turned(content: TextureContent, green: NormalGreen) -> bool {
    content == TextureContent::Normal && green == NormalGreen::Down
}

/// The pixels, with 8-bit red, green, blue and alpha, with green turned around.
fn green_turned(rgba: &[u8]) -> Vec<u8> {
    let pixels = rgba.as_chunks::<4>().0.iter();
    pixels
        .flat_map(|&[r, g, b, a]| [r, 255 - g, b, a])
        .collect()
}

/// Whether compressed normals are close enough to be used.
fn is_close_enough(name: &str, chain: &MipChain, blocks: &[Vec<u8>]) -> bool {
    if chain.content != TextureContent::Normal {
        return true;
    }
    let angle = normal_angle(&chain.levels[0], &blocks[0]);
    if angle > WORST_NORMALS {
        log::info!(
            "Normal map '{name}' is not compressed: it would be {angle:.1} degrees away on \
             average, and {WORST_NORMALS} are allowed"
        );
    }
    angle <= WORST_NORMALS
}

/// Reads a kept texture. A file that is missing or damaged is made again.
fn read_kept(
    file: &Path,
    content: TextureContent,
    settings: PictureSettings,
) -> Option<GpuTexture> {
    let bytes = std::fs::read(file).ok()?;
    let damaged = |err| log::warn!("'{}' is made again: {err}", file.display());
    ktx2_file::read(&bytes, content, settings.generate_mips)
        .map_err(damaged)
        .ok()
}

/// Writes a file so that nobody ever sees a part of it, also when the program is stopped
/// or when two programs write the same one.
fn write_at_once(file: &Path, bytes: &[u8]) -> std::io::Result<()> {
    static COUNT: AtomicU64 = AtomicU64::new(0);
    if let Some(folder) = file.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let count = COUNT.fetch_add(1, Ordering::Relaxed);
    let unfinished = file.with_extension(format!("{}-{count}.tmp", std::process::id()));
    std::fs::write(&unfinished, bytes)
        .and_then(|()| std::fs::rename(&unfinished, file))
        .inspect_err(|_| {
            let _ = std::fs::remove_file(&unfinished);
        })
}

#[cfg(test)]
mod tests;
