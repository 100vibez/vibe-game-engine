//! Textures that are made again because the data of their pictures changed (REQ-ASSET-030).

use vibe_assets::gpu_texture::TextureContent;

use super::{Key, TextureId, Textures};

impl Textures {
    /// Notes that the pictures for which `has_changed` says yes hold other data than their
    /// textures were made from, or are being made from. Such a texture stays, and is drawn
    /// until the one of the new data is taken: the next request for it asks the threads
    /// again. A picture that could not be made into textures is tried again. Returns whether
    /// anything was noted.
    pub fn renew(&mut self, has_changed: impl Fn(TextureId) -> bool) -> bool {
        let known = self.loaded.keys().chain(&self.making);
        let stale: Vec<Key> = known.filter(|(id, _)| has_changed(*id)).copied().collect();
        let failed = self.failed.len();
        self.failed.retain(|(id, _)| !has_changed(*id));
        let any = !stale.is_empty() || self.failed.len() != failed;
        self.stale.extend(stale);
        any
    }

    /// The textures that threads made of a picture arrive, or the word that they could not
    /// be made: no thread makes them any more, and the textures of before go. What does not
    /// arrive is then missing, as on a first load, and is not drawn from the data of before
    /// for good.
    pub(super) fn arrive(&mut self, id: TextureId, contents: &[TextureContent]) {
        for content in contents {
            let key = (id, *content);
            self.making.remove(&key);
            self.forget_grounds_with(id);
            if let Some(before) = self.loaded.remove(&key) {
                self.bytes -= before.bytes;
            }
            if *content == TextureContent::Color {
                self.averages.remove(&id);
            }
        }
    }

    /// Whether a texture is to be made again: its picture changed, and no thread was asked
    /// since.
    pub fn is_stale(&self, id: TextureId, content: TextureContent) -> bool {
        self.stale.contains(&(id, content))
    }

    /// Whether a thread shall make a texture now: no thread makes it, and it is not there,
    /// or it is there from data of before. Notes that it is being made, from the data of now.
    pub(super) fn starts(&mut self, key: Key) -> bool {
        let is_wanted = !self.knows(key.0, key.1) || self.stale.contains(&key);
        if !is_wanted || !self.making.insert(key) {
            return false;
        }
        self.stale.remove(&key);
        self.failed.remove(&key);
        true
    }
}

#[cfg(test)]
mod tests {
    use vibe_assets::gpu_texture::GpuTexture;
    use vibe_assets::{AssetId, PictureSettings};

    use super::*;
    use crate::render::texture_settings::TextureSettings;

    fn colours(size: u32) -> GpuTexture {
        GpuTexture {
            content: TextureContent::Color,
            is_compressed: false,
            channel_bytes: 1,
            width: size,
            height: size,
            levels: vec![vec![255; (size * size * 4) as usize]],
            average_color: [1.0; 3],
            mask_shares: None,
        }
    }

    /// A texture is there. The picture changes, and what the thread brings is either the
    /// word that the new data cannot be decoded, or a texture that does not fit into the
    /// memory of the GPU. The texture of before is not drawn on: there is none, as when the
    /// picture had been so from the start, and it is asked for again when the picture changes.
    // REQ-ASSET-030, criterion 3
    #[test]
    fn req_asset_030_a_texture_of_before_does_not_stay_when_the_new_one_cannot_be_made() {
        let Some(gpu) = crate::render::test_gpu::headless(4, 4) else {
            return;
        };
        let settings = TextureSettings::default();
        let mut textures = Textures::new(&gpu.device, &gpu.queue, &settings);
        let content = TextureContent::Color;
        let asked = ([content], PictureSettings::default());
        let take = |textures: &mut Textures, id, made| {
            textures.take((id, "art.png"), (&asked.0, asked.1), made)
        };
        let [damaged, large] = [1, 2].map(|id| TextureId::File(AssetId::new(id)));
        for id in [damaged, large] {
            assert_eq!(take(&mut textures, id, Ok(vec![colours(1)])), Ok(()));
            assert!(textures.view(id, content).is_some());
            assert!(textures.renew(|changed| changed == id));
            assert!(textures.starts((id, content)));
        }
        assert_eq!(textures.bytes(), 8);

        let taken = take(&mut textures, damaged, Err("damaged".to_owned()));
        assert_eq!(taken, Err("damaged".to_owned()));
        textures.fill_memory();
        assert_eq!(take(&mut textures, large, Ok(vec![colours(2)])), Ok(()));

        for id in [damaged, large] {
            assert!(textures.view(id, content).is_none(), "{id:?}");
            assert!(textures.average_color(id).is_none(), "{id:?}");
            // It is known as failed, so no frame asks for it again until the picture changes.
            assert!(textures.knows(id, content) && !textures.starts((id, content)));
            assert!(textures.renew(|changed| changed == id));
            assert!(textures.starts((id, content)));
        }
        assert_eq!(textures.bytes(), 0);
    }
}
