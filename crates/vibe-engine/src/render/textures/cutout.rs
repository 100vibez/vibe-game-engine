//! Colour textures of materials with a cutoff, whose smaller sizes cover what the full size
//! covers (REQ-RND-154).

use vibe_assets::gpu_texture::TextureContent;
use vibe_renderer::work::WorkCounter;

use super::{PictureSource, TextureId, Textures};
use crate::render::copies::{Made, Makers};

impl Textures {
    /// Asks the threads to make the colour texture of a material that cuts holes at
    /// `cutoff`. `id` is the [`TextureId::Cutout`] of the picture. Nothing is asked twice.
    /// `name` is for messages.
    pub fn request_cutout(
        &mut self,
        makers: &mut Makers,
        (id, name): (TextureId, &str),
        picture: PictureSource,
        cutoff: f32,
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
        let lost = made(Err("the image could not be prepared".to_string()), name);
        let name = name.to_owned();
        let work = move || {
            let _work = counter.as_ref().map(WorkCounter::enter);
            let texture = importer.import_cutout(&name, picture.bytes(), cutoff, settings);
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
