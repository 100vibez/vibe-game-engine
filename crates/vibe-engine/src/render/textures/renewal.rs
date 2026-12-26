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
