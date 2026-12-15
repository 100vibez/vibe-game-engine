//! Roughness textures with the spread of a normal map (ADR-0098).

use vibe_assets::gpu_texture::TextureContent;
use vibe_renderer::work::WorkCounter;

use super::{PictureSource, TextureId, Textures};
use crate::render::copies::{Made, Makers};

impl Textures {
    /// Asks the threads to make the roughness texture of a material from its picture and from
    /// the picture of its normal map. `id` is the [`TextureId::Spread`] of both. Nothing is
    /// asked twice. `name` is for messages.
    pub fn request_spread(
        &mut self,
        makers: &mut Makers,
        (id, name): (TextureId, &str),
        roughness: PictureSource,
        normals: PictureSource,
    ) {
        let content = TextureContent::MetallicRoughness;
        if self.knows(id, content) || self.making.contains(&(id, content)) {
            return;
        }
        self.making.insert((id, content));
        let settings = roughness.settings();
        self.set_sampling(id, settings);
        let (importer, counter) = (self.importer(), WorkCounter::current());
        let made = move |textures, name: &str| Made::Textures {
            id,
            name: name.to_owned(),
            contents: vec![content],
            textures,
        };
        let lost = made(Err("the image could not be prepared".to_string()), name);
        let name = name.to_owned();
        let work = move || {
            let _work = counter.as_ref().map(WorkCounter::enter);
            let source = (roughness.bytes(), settings);
            let texture = importer.import_roughness(&name, source, normals.bytes());
            made(
                texture
                    .map(|texture| vec![texture])
                    .map_err(|err| err.to_string()),
                &name,
            )
        };
        makers.make(work, lost);
    }
}
