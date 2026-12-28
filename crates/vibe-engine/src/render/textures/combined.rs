//! Textures made from two pictures that share a slot of a material.
use super::{PictureSource, TextureId, Textures};
use crate::render::copies::{Made, Makers};
use image::{ImageEncoder, RgbaImage};
use vibe_assets::gpu_texture::TextureContent;
use vibe_renderer::work::WorkCounter;

/// Makes a PNG of four channels from the bytes of a picture and of the one that shares the slot
/// with it, if there is one. The name is for messages.
pub(super) type Combine = fn(&str, &[u8], Option<&[u8]>) -> image::ImageResult<Vec<u8>>;

impl Textures {
    /// Asks the threads for the texture of two pictures. Nothing is asked twice.
    pub(super) fn request_combined(
        &mut self,
        makers: &mut Makers,
        (id, name): (TextureId, &str),
        (picture, other): (PictureSource, Option<PictureSource>),
        combine: Combine,
    ) {
        let content = TextureContent::Color;
        if !self.starts((id, content)) {
            return;
        }
        let settings = picture.settings();
        let (importer, counter) = (self.importer(), WorkCounter::current());
        let made = move |textures, name: &str| Made::Textures {
            id,
            name: name.to_owned(),
            contents: vec![content],
            settings,
            textures,
        };
        let lost = made(Err("could not combine two pictures".to_owned()), name);
        let name = name.to_owned();
        makers.make(
            move || {
                let _work = counter.as_ref().map(WorkCounter::enter);
                let other = other.as_ref().map(PictureSource::bytes);
                let result = combine(&name, picture.bytes(), other)
                    .map_err(|e| e.to_string())
                    .and_then(|bytes| {
                        importer
                            .import_with(&name, &bytes, &[content], settings)
                            .map_err(|e| e.to_string())
                    });
                made(result, &name)
            },
            lost,
        );
    }
}

/// The picture in another size, if it has not that size already.
pub(super) fn sized(picture: RgbaImage, (width, height): (u32, u32)) -> RgbaImage {
    if (width, height) == picture.dimensions() {
        return picture;
    }
    let filter = image::imageops::FilterType::Triangle;
    // The library changes the height first, and a flat wide picture would grow to its old width
    // by the new height on the way to a tall narrow one.
    let picture = if width < picture.width() && height > picture.height() {
        image::imageops::resize(&picture, width, picture.height(), filter)
    } else {
        picture
    };
    image::imageops::resize(&picture, width, height, filter)
}

/// The bytes of a PNG with these pixels.
pub(super) fn png(pixels: &RgbaImage) -> image::ImageResult<Vec<u8>> {
    let mut bytes = Vec::new();
    image::codecs::png::PngEncoder::new(&mut bytes).write_image(
        pixels,
        pixels.width(),
        pixels.height(),
        image::ExtendedColorType::Rgba8,
    )?;
    Ok(bytes)
}
