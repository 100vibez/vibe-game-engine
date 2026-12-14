//! The sprites of a frame on the GPU.

use std::ops::Range;
use std::sync::Arc;

use wgpu::{BindGroup, BindGroupLayout, Device, Queue, VertexAttribute};

use super::{SpritePlace, SpriteRow};
use crate::kept_buffer::KeptBuffer;
use crate::work::prelude::*;

/// A picture that sprites show, bound for the pass.
#[derive(Clone, Debug)]
pub struct SpritePicture {
    pub(crate) group: BindGroup,
    /// Whether it is read pixel by pixel. Otherwise colours between pixels are mixed.
    pub(crate) nearest: bool,
}

/// Sprites that follow each other in the order and show the same picture. They are drawn with
/// one draw call.
#[derive(Clone, Debug)]
pub struct SpriteRun {
    /// What they show.
    pub picture: SpritePicture,
    /// Their rows.
    pub rows: Range<u32>,
}

/// The sprites of a frame, as [`SpritePass`](crate::pass::SpritePass) draws them.
#[derive(Clone, Debug)]
pub struct SpriteFrame {
    pub(crate) rows: wgpu::Buffer,
    /// Where each sprite was in the frame before. Only for a frame with motion vectors.
    pub(crate) before: Option<wgpu::Buffer>,
    pub(crate) runs: Arc<[SpriteRun]>,
}

/// Puts sprites on the GPU.
pub struct Sprites {
    layout: BindGroupLayout,
    rows: KeptBuffer,
    before: KeptBuffer,
}

impl Sprites {
    /// Makes what every picture is bound with.
    #[must_use]
    pub fn new(device: &Device) -> Self {
        Self {
            layout: picture_layout(device),
            rows: KeptBuffer::new("Sprites", wgpu::BufferUsages::VERTEX),
            before: KeptBuffer::new("Sprites Before", wgpu::BufferUsages::VERTEX),
        }
    }

    /// Binds a picture, whose colours are multiplied by their transparency.
    #[must_use]
    pub fn picture(
        &self,
        device: &Device,
        view: &wgpu::TextureView,
        sampler: &wgpu::Sampler,
        nearest: bool,
    ) -> SpritePicture {
        let resources = [
            wgpu::BindingResource::TextureView(view),
            wgpu::BindingResource::Sampler(sampler),
        ];
        let entries = (0..).zip(resources);
        let entries = entries.map(|(binding, resource)| wgpu::BindGroupEntry { binding, resource });
        let entries: Vec<_> = entries.collect();
        let group = device.make_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Sprite Picture"),
            layout: &self.layout,
            entries: &entries,
        });
        SpritePicture { group, nearest }
    }

    /// Takes the sprites of a frame, from the back to the front, and returns what the pass
    /// draws. `before` has the place of each in the frame before, if the frame has motion
    /// vectors. `None` before the first sprite.
    ///
    /// Nothing is sent when the rows are those of the frame before.
    pub fn place(
        &mut self,
        (device, queue): (&Device, &Queue),
        rows: &[SpriteRow],
        before: Option<&[SpritePlace]>,
        runs: Vec<SpriteRun>,
    ) -> Option<SpriteFrame> {
        self.rows.write(device, queue, bytemuck::cast_slice(rows));
        if let Some(before) = before {
            let before = bytemuck::cast_slice(before);
            self.before.write(device, queue, before);
        }
        let moves = before.is_some();
        Some(SpriteFrame {
            rows: self.rows.buffer.clone()?,
            before: self.before.buffer.clone().filter(|_| moves),
            runs: runs.into(),
        })
    }
}

/// The layout of the group of a picture: the texture and its sampler.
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
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Sprite Picture"),
        entries: &[
            // The size of a sprite follows from that of its picture.
            entry(0, wgpu::ShaderStages::VERTEX_FRAGMENT, texture),
            entry(1, wgpu::ShaderStages::FRAGMENT, sampler),
        ],
    })
}

/// How the shader reads a [`SpriteRow`].
pub(crate) const ROW_LAYOUT: wgpu::VertexBufferLayout<'static> =
    instances::<SpriteRow>(&wgpu::vertex_attr_array![
        0 => Float32x3, 1 => Float32x3, 2 => Float32x3, 3 => Float32x2, 4 => Uint16x4,
        5 => Float32x4
    ]);

/// How the shader reads the [`SpritePlace`] of the frame before.
pub(crate) const PLACE_LAYOUT: wgpu::VertexBufferLayout<'static> =
    instances::<SpritePlace>(&wgpu::vertex_attr_array![
        6 => Float32x3, 7 => Float32x3, 8 => Float32x3
    ]);

const fn instances<T>(attributes: &[VertexAttribute]) -> wgpu::VertexBufferLayout<'_> {
    wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<T>() as wgpu::BufferAddress,
        step_mode: wgpu::VertexStepMode::Instance,
        attributes,
    }
}
