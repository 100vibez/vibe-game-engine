//! The noise that a picture gets before it is rounded to the steps of its target
//! (REQ-RND-108, ADR-0188).

use serde::{Deserialize, Serialize};
use wgpu::{Device, Queue, TextureFormat, TextureView};

use crate::work::{CountedDevice, CountedQueue};

mod last;
mod mask;

pub(crate) use last::{layout as to_display_layout, LastRounding};

/// Dithering: whether the picture gets noise before it is rounded to the steps of the
/// display, and whether that noise changes from frame to frame.
///
/// A target of 8 bits has 255 steps from black to white. A colour that changes slowly, as on a
/// dark wall or in a sky, crosses few of them, and without noise each crossing is the edge of a
/// band. Noise of one step to each side, added before the rounding, makes the mean of a few
/// pixels the colour itself: the bands are gone, and the picture has a fine pattern in their
/// place that is one step high.
///
/// A project chooses it ([`RenderChoices::dithering`](crate::RenderChoices)), and a scene
/// can choose another for itself ([`SceneFilm::dithering`](crate::SceneFilm)). The frame
/// of a 2D game ([`RenderConfig::for_2d`](crate::RenderConfig::for_2d)) has none.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum Dithering {
    /// No noise: each colour is rounded to the nearest step.
    Off,
    /// The same pattern in every frame. A picture that stands still is the same from frame to
    /// frame. A project that says nothing has this one: to change that, move the mark below.
    #[default]
    Still,
    /// Another pattern in every frame. The eye takes the mean of the frames too, and a picture
    /// that stands still changes by a step in most pixels from frame to frame.
    NewEachFrame,
}

/// The dithering that a scene has: that of its project, unless the scene chooses one of its
/// own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum SceneDithering {
    /// What the project has chosen.
    #[default]
    AsProject,
    /// [`Dithering::Off`], whatever the project has.
    Off,
    /// [`Dithering::Still`], whatever the project has.
    Still,
    /// [`Dithering::NewEachFrame`], whatever the project has.
    NewEachFrame,
}

impl SceneDithering {
    /// Every choice of a scene, in the order in which an editor offers them.
    pub const ALL: [Self; 4] = [Self::AsProject, Self::Off, Self::Still, Self::NewEachFrame];

    /// The noise of a scene with this choice in a project with the noise `project`.
    #[must_use]
    pub fn in_project(self, project: Dithering) -> Dithering {
        match self {
            Self::AsProject => project,
            Self::Off => Dithering::Off,
            Self::Still => Dithering::Still,
            Self::NewEachFrame => Dithering::NewEachFrame,
        }
    }
}

/// The steps from black to white of a target that holds whole numbers: 255 for 8 bits, 1023
/// for 10. A target of floats has none: what it holds is not rounded to steps that an eye
/// can see, so it gets no noise.
pub(crate) fn steps_of(format: TextureFormat) -> Option<f32> {
    match format {
        TextureFormat::Rgba8Unorm
        | TextureFormat::Rgba8UnormSrgb
        | TextureFormat::Bgra8Unorm
        | TextureFormat::Bgra8UnormSrgb => Some(255.0),
        TextureFormat::Rgb10a2Unorm => Some(1023.0),
        _ => None,
    }
}

/// The tile in a bind group of the pass that rounds, at `binding`.
pub(crate) fn tile_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: false },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}

/// What the tone mapping pass keeps for the noise: the tile of its numbers, the steps of the
/// target and the choice.
pub(crate) struct Rounding {
    tile: TextureView,
    steps: Option<f32>,
    noise: Dithering,
}

/// The tile of the numbers of the noise, as a texture.
fn tile_view(device: &Device, queue: &Queue) -> TextureView {
    let side = mask::SIDE as u32;
    let size = wgpu::Extent3d {
        width: side,
        height: side,
        depth_or_array_layers: 1,
    };
    let tile = device.make_texture(&wgpu::TextureDescriptor {
        label: Some("Dithering"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: TextureFormat::R8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let layout = wgpu::TexelCopyBufferLayout {
        offset: 0,
        bytes_per_row: Some(side),
        rows_per_image: Some(side),
    };
    queue.upload_texture(tile.as_image_copy(), mask::texels(), layout, size);
    tile.create_view(&wgpu::TextureViewDescriptor::default())
}

impl Rounding {
    /// For a pass that draws into `format`, with the noise that a project has by default.
    pub fn new(device: &Device, queue: &Queue, format: TextureFormat) -> Self {
        Self {
            tile: tile_view(device, queue),
            steps: steps_of(format),
            noise: Dithering::default(),
        }
    }

    /// Chooses the noise.
    pub fn set(&mut self, noise: Dithering) {
        self.noise = noise;
    }

    /// The tile that the shader reads.
    pub fn tile(&self) -> &TextureView {
        &self.tile
    }

    /// What the shader reads in the frame with the number `frame`: the steps of the target, or
    /// 0 for no noise, and the texel of the tile that the first pixel of the picture has, as
    /// its number in the tile row after row.
    pub fn of_frame(&self, frame: u64) -> [f32; 2] {
        numbers(self.steps, self.noise, frame)
    }
}

/// What a shader reads of `noise` for a target with `steps` in the frame with the number
/// `frame`: the steps, or 0 for no noise, and the first texel of the tile.
fn numbers(steps: Option<f32>, noise: Dithering, frame: u64) -> [f32; 2] {
    let Some(steps) = steps else {
        return [0.0; 2];
    };
    let first = match noise {
        Dithering::Off => return [0.0; 2],
        Dithering::Still => 0,
        Dithering::NewEachFrame => place_of(frame),
    };
    [steps, first as f32]
}

/// A texel of the tile for a frame, by chance.
fn place_of(frame: u64) -> u64 {
    // The last step of the generator of Steele, Lea and Flood, "Fast splittable pseudorandom
    // number generators" (2014), which mixes all bits of a number.
    let mut bits = frame.wrapping_add(1).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    bits = (bits ^ (bits >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    bits = (bits ^ (bits >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    (bits >> 40) % (mask::SIDE * mask::SIDE) as u64
}

#[cfg(test)]
mod tests;
