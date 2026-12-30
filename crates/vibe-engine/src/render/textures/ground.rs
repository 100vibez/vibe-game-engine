//! The sets of layers of ground, each once on the GPU (REQ-RND-167).

use std::collections::HashMap;
use std::sync::{Arc, Weak};

use vibe_assets::gpu_texture::TextureContent;
use vibe_renderer::{GroundSet, SetLayer};

use super::{TextureId, Textures};

/// A layer of a set: the pictures of its colour and its detail, and the bits of its metres.
pub(in crate::render) type LayerIds = (TextureId, TextureId, u32);

/// The sets in use, by their layers. A set leaves the GPU with the last material that shows it.
pub(super) type Sets = HashMap<Vec<LayerIds>, Weak<GroundSet>>;

impl Textures {
    /// The set with these layers, or why there is none. It is made at the first call.
    pub fn ground_set(&mut self, layers: Vec<LayerIds>) -> Result<Arc<GroundSet>, String> {
        if let Some(set) = self.ground_sets.get(&layers).and_then(Weak::upgrade) {
            return Ok(set);
        }
        let texture = |id: TextureId, content| {
            let on_gpu = self.loaded.get(&(id, content));
            on_gpu.map(|on_gpu| &on_gpu.texture).ok_or_else(|| {
                let what = TextureContent::name(content);
                format!("a texture with the {what} of a layer could not be made")
            })
        };
        let of_layer = |&(colour, detail, metres): &LayerIds| {
            Ok(SetLayer {
                colour: texture(colour, TextureContent::Color)?,
                detail: texture(detail, TextureContent::GroundDetail)?,
                metres: f32::from_bits(metres),
                mean: self.average_color(colour).unwrap_or(glam::Vec3::ONE),
            })
        };
        let pictures = layers
            .iter()
            .map(of_layer)
            .collect::<Result<Vec<_>, String>>()?;
        let set = Arc::new(GroundSet::new(&self.device, &self.queue, &pictures)?);
        self.ground_sets.retain(|_, set| set.strong_count() > 0);
        self.ground_sets.insert(layers, Arc::downgrade(&set));
        Ok(set)
    }
}
