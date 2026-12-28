//! Transmission takes the unused linear alpha channel of the emission picture.
//! This keeps forward rendering within sixteen sampled textures (ADR-0154).
use super::combined::{png, sized};
use super::{PictureSource, TextureId, Textures};
use crate::render::copies::Makers;
use image::{Rgba, RgbaImage};

impl Textures {
    pub(in crate::render) fn request_glass(
        &mut self,
        makers: &mut Makers,
        named: (TextureId, &str),
        map: PictureSource,
        glow: Option<PictureSource>,
    ) {
        self.request_combined(makers, named, (map, glow), combined);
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
    let red = sized(red, (w, h));
    for (out, sample) in pixels.pixels_mut().zip(red.pixels()) {
        out[3] = sample[0];
    }
    png(&pixels)
}
