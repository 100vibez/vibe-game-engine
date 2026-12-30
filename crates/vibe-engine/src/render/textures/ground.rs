//! The sets of layers of ground, each once on the GPU (REQ-RND-167).

use std::collections::HashMap;
use std::sync::{Arc, Weak};

use glam::{Vec3, Vec4};
use vibe_assets::gpu_texture::{MaskShares, TextureContent};
use vibe_renderer::{GroundSet, SetLayer};

use super::{TextureId, Textures};

/// A layer of a set: the pictures of its colour and its detail, and the bits of its metres.
pub(in crate::render) type LayerIds = (TextureId, TextureId, u32);

/// The sets in use, by their layers. A set leaves the GPU with the last material that shows it.
pub(super) type Sets = HashMap<Vec<LayerIds>, Weak<GroundSet>>;

impl Textures {
    pub fn device(&self) -> &wgpu::Device {
        &self.device
    }

    /// The average of a colour texture, in linear light.
    pub fn average_color(&self, id: TextureId) -> Option<Vec3> {
        self.averages.get(&id).map(|average| average.0)
    }

    /// The average of the colour of a layer, and of the height in its alpha.
    fn average_of_layer(&self, id: TextureId) -> Vec4 {
        let colour = self.average_color(id).unwrap_or(Vec3::ONE);
        // A picture that is solid everywhere has one height.
        colour.extend(self.mask_shares(id).map_or(1.0, MaskShares::mean))
    }

    /// The sets with this picture are not found any more, because its texture is another one now.
    /// What draws with them keeps them until it is made again.
    pub(super) fn forget_grounds_with(&mut self, id: TextureId) {
        let shows = |layers: &[LayerIds]| layers.iter().any(|(a, b, _)| *a == id || *b == id);
        self.ground_sets.retain(|layers, _| !shows(layers));
    }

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
                mean: self.average_of_layer(colour),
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

#[cfg(test)]
mod tests {
    use vibe_assets::gpu_texture::GpuTexture;
    use vibe_assets::AssetId;

    use super::*;
    use crate::render::texture_settings::TextureSettings;

    fn picture(content: TextureContent) -> GpuTexture {
        GpuTexture {
            content,
            is_compressed: false,
            channel_bytes: 1,
            width: 1,
            height: 1,
            levels: vec![vec![128; 4]],
            average_color: [0.5; 3],
            mask_shares: None,
        }
    }

    /// Two materials with the same layers share a set, and other metres are another one. When a
    /// picture arrives again, the set of before is not found any more, also while it is drawn.
    // REQ-RND-167, criterion 8
    #[test]
    fn req_rnd_167_a_set_is_on_the_gpu_once_and_is_made_again_with_its_pictures() {
        let Some(gpu) = crate::render::test_gpu::headless(4, 4) else {
            return;
        };
        let mut textures = Textures::new(&gpu.device, &gpu.queue, &TextureSettings::default());
        let [colour, detail] = [1, 2].map(|id| TextureId::File(AssetId::new(id)));
        let all = [
            (colour, TextureContent::Color),
            (detail, TextureContent::GroundDetail),
        ];
        for (id, content) in all {
            textures.add(id, "ground", &picture(content));
        }
        let layers = |metres: f32| vec![(colour, detail, metres.to_bits())];
        let first = textures.ground_set(layers(2.0)).expect("a set");
        let second = textures.ground_set(layers(2.0)).expect("a set");
        assert!(Arc::ptr_eq(&first, &second));
        let wider = textures.ground_set(layers(3.0)).expect("a set");
        assert!(!Arc::ptr_eq(&first, &wider));

        textures.arrive(detail, &[TextureContent::GroundDetail]);
        assert!(textures.ground_set(layers(2.0)).is_err(), "it is missing");
        textures.add(detail, "ground", &picture(TextureContent::GroundDetail));
        let renewed = textures.ground_set(layers(2.0)).expect("a set");
        assert!(!Arc::ptr_eq(&first, &renewed));
    }
}
