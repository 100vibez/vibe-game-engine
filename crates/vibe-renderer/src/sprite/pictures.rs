//! The pictures of a draw call of sprites, bound together (ADR-0102).

use std::collections::HashMap;

use wgpu::{BindGroup, BindGroupLayout, Device, Sampler, TextureView};

use crate::work::prelude::*;

/// The most pictures that one draw call of sprites shows. Sprites that follow each other in
/// the order of drawing are one draw call while they show no more pictures than this together.
pub const PICTURES_PER_DRAW: usize = 8;

/// A picture that sprites show: a texture whose colours are multiplied by their transparency,
/// and its sampler.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SpritePicture {
    view: TextureView,
    sampler: Sampler,
    /// Whether it is read pixel by pixel. Otherwise colours between pixels are mixed.
    nearest: bool,
}

impl SpritePicture {
    /// A picture from its texture and sampler. `nearest` for one that is read pixel by pixel.
    #[must_use]
    pub fn new(view: &TextureView, sampler: &Sampler, nearest: bool) -> Self {
        Self {
            view: view.clone(),
            sampler: sampler.clone(),
            nearest,
        }
    }
}

/// Pictures that one draw call shows, bound for the pass. A [`SpriteRow::picture`] names one
/// of them by its place.
///
/// [`SpriteRow::picture`]: super::SpriteRow::picture
#[derive(Clone, Debug)]
pub struct SpritePictures {
    pub(crate) group: BindGroup,
    /// One bit for each picture that is read pixel by pixel, from the lowest for the first.
    pub(crate) nearest: u32,
    /// The width and the height of each, in pixels.
    pub(crate) sizes: [[u32; 2]; PICTURES_PER_DRAW],
}

/// How many frames a group of pictures is kept after it was last used. A sprite that is hidden
/// for a moment then finds it again, and a picture that is gone is let go of soon.
const KEPT_FRAMES: u64 = 60;

/// The groups of pictures, kept from frame to frame while they are used.
pub(super) struct PictureGroups {
    layout: BindGroupLayout,
    /// Each with the last frame that used it.
    kept: HashMap<Vec<SpritePicture>, (SpritePictures, u64)>,
    /// Counted by [`Self::forget_unused`].
    frame: u64,
}

impl PictureGroups {
    pub(super) fn new(device: &Device) -> Self {
        Self {
            layout: picture_layout(device),
            kept: HashMap::new(),
            frame: 0,
        }
    }

    /// The group of up to [`PICTURES_PER_DRAW`] pictures, in this order: the one of a frame
    /// before, or a new one.
    ///
    /// # Panics
    ///
    /// Without a picture, or with more than [`PICTURES_PER_DRAW`].
    pub(super) fn get(&mut self, device: &Device, pictures: &[SpritePicture]) -> SpritePictures {
        assert!(
            (1..=PICTURES_PER_DRAW).contains(&pictures.len()),
            "a draw call of sprites shows 1 to {PICTURES_PER_DRAW} pictures"
        );
        if let Some((group, used)) = self.kept.get_mut(pictures) {
            *used = self.frame;
            return group.clone();
        }
        let group = self.make(device, pictures);
        self.kept
            .insert(pictures.to_vec(), (group.clone(), self.frame));
        group
    }

    /// Ends a frame: drops the groups that no frame used for a while.
    pub(super) fn forget_unused(&mut self) {
        let frame = self.frame;
        self.kept.retain(|_, (_, used)| frame - *used < KEPT_FRAMES);
        self.frame += 1;
    }

    fn make(&self, device: &Device, pictures: &[SpritePicture]) -> SpritePictures {
        // A place without a picture holds the first one. No sprite names it.
        let at = |slot: usize| pictures.get(slot).unwrap_or(&pictures[0]);
        let views =
            (0..PICTURES_PER_DRAW).map(|slot| wgpu::BindingResource::TextureView(&at(slot).view));
        let samplers =
            (0..PICTURES_PER_DRAW).map(|slot| wgpu::BindingResource::Sampler(&at(slot).sampler));
        let entries: Vec<_> = (0..)
            .zip(views.chain(samplers))
            .map(|(binding, resource)| wgpu::BindGroupEntry { binding, resource })
            .collect();
        let group = device.make_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Sprite Pictures"),
            layout: &self.layout,
            entries: &entries,
        });
        let nearest = (0..).zip(pictures).filter(|(_, picture)| picture.nearest);
        let nearest = nearest.fold(0, |bits, (slot, _)| bits | 1 << slot);
        let sizes = std::array::from_fn(|slot| {
            let texture = at(slot).view.texture();
            [texture.width(), texture.height()]
        });
        SpritePictures {
            group,
            nearest,
            sizes,
        }
    }
}

/// The layout of the group of pictures: [`PICTURES_PER_DRAW`] textures, and then their
/// samplers.
pub(crate) fn picture_layout(device: &Device) -> BindGroupLayout {
    let entry = |binding, visibility, ty| wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty,
        count: None,
    };
    let texture = wgpu::BindingType::Texture {
        sample_type: wgpu::TextureSampleType::Float { filterable: true },
        view_dimension: wgpu::TextureViewDimension::D2,
        multisampled: false,
    };
    let sampler = wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering);
    let count = PICTURES_PER_DRAW as u32;
    // The size of a sprite follows from that of its picture.
    let textures =
        (0..count).map(|binding| entry(binding, wgpu::ShaderStages::VERTEX_FRAGMENT, texture));
    let samplers =
        (count..2 * count).map(|binding| entry(binding, wgpu::ShaderStages::FRAGMENT, sampler));
    let entries: Vec<_> = textures.chain(samplers).collect();
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Sprite Pictures"),
        entries: &entries,
    })
}
