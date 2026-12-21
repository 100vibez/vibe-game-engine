//! Transmission takes the unused linear alpha channel of the emission picture.
//! This keeps forward rendering within sixteen sampled textures (ADR-0154).
use super::{PictureSource, TextureId, Textures};
use crate::render::copies::{Made, Makers};
use image::{ImageEncoder, Rgba, RgbaImage};
use vibe_assets::gpu_texture::TextureContent;
use vibe_renderer::work::WorkCounter;

impl Textures {
    pub(in crate::render) fn request_glass(
        &mut self,
        makers: &mut Makers,
        (id, name): (TextureId, &str),
        map: PictureSource,
        glow: Option<PictureSource>,
    ) {
        let content = TextureContent::Color;
        if self.knows(id, content) || !self.making.insert((id, content)) {
            return;
        }
        let settings = map.settings();
        self.set_sampling(id, settings);
        let (importer, counter) = (self.importer(), WorkCounter::current());
        let made = move |textures, name: &str| Made::Textures {
            id,
            name: name.to_owned(),
            contents: vec![content],
            textures,
        };
        let lost = made(Err("could not prepare transmission".to_owned()), name);
        let name = name.to_owned();
        makers.make(
            move || {
                let _work = counter.as_ref().map(WorkCounter::enter);
                let result = combined(&name, map.bytes(), glow.as_ref().map(PictureSource::bytes))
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

fn combined(name: &str, map: &[u8], glow: Option<&[u8]>) -> image::ImageResult<Vec<u8>> {
    let light = glow
        .and_then(|data| image::load_from_memory(data).inspect_err(|error| {
            log::warn!("Combining textures for {name}: cannot decode emission picture, using the emission factor alone: {error}");
        }).ok())
        .map(image::DynamicImage::into_rgba8);
    let red = image::load_from_memory(map)?.into_rgba8();
    let (w, h) = light
        .as_ref()
        .map_or(red.dimensions(), RgbaImage::dimensions);
    let mut pixels = light.unwrap_or_else(|| RgbaImage::from_pixel(w, h, Rgba([255; 4])));
    let red = if (w, h) == red.dimensions() {
        red
    } else {
        image::imageops::resize(&red, w, h, image::imageops::FilterType::Triangle)
    };
    for (out, sample) in pixels.pixels_mut().zip(red.pixels()) {
        out[3] = sample[0];
    }
    let mut bytes = Vec::new();
    image::codecs::png::PngEncoder::new(&mut bytes).write_image(
        &pixels,
        w,
        h,
        image::ExtendedColorType::Rgba8,
    )?;
    Ok(bytes)
}
