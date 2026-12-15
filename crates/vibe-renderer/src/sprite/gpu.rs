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
    /// Their rows: in the rows of the frame, or in `block`.
    pub rows: Range<u32>,
    /// Rows that stay on the GPU from frame to frame, such as those of a block of tiles.
    /// `None` for rows of the frame.
    pub block: Option<SpriteBlock>,
}

/// Rows that stay on the GPU from frame to frame, apart from the rows of the frame: they are
/// sent when they are made and when they change, and not with every frame. The tiles of a tile
/// map are kept so, a block of them in each.
///
/// Where it was in the frame before is where it is now: for motion vectors it stands still,
/// and only the camera moves.
#[derive(Clone, Debug)]
pub struct SpriteBlock {
    pub(crate) buffer: wgpu::Buffer,
    count: u32,
}

impl SpriteBlock {
    /// Sends rows to the GPU. `None` without rows.
    #[must_use]
    pub fn new((device, queue): (&Device, &Queue), rows: &[SpriteRow]) -> Option<Self> {
        let count = u32::try_from(rows.len()).ok().filter(|count| *count > 0)?;
        let buffer = device.make_buffer(&wgpu::BufferDescriptor {
            label: Some("Sprite Block"),
            size: std::mem::size_of_val(rows) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        queue.upload_buffer(&buffer, 0, bytemuck::cast_slice(rows));
        Some(Self { buffer, count })
    }

    /// Sends other rows: into the same buffer when they are as many, or else into a new one.
    /// `None` without rows.
    #[must_use]
    pub fn rewrite(self, (device, queue): (&Device, &Queue), rows: &[SpriteRow]) -> Option<Self> {
        if rows.len() != self.count as usize {
            return Self::new((device, queue), rows);
        }
        queue.upload_buffer(&self.buffer, 0, bytemuck::cast_slice(rows));
        Some(self)
    }

    /// The number of rows.
    #[must_use]
    pub fn len(&self) -> u32 {
        self.count
    }

    /// Whether it has no rows. It always has some.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.count == 0
    }

    /// The run that draws all its rows with a picture.
    #[must_use]
    pub fn run(&self, picture: SpritePicture) -> SpriteRun {
        SpriteRun {
            picture,
            rows: 0..self.count,
            block: Some(self.clone()),
        }
    }
}

/// The sprites of a frame, as [`SpritePass`](crate::pass::SpritePass) draws them.
#[derive(Clone, Debug)]
pub struct SpriteFrame {
    /// `None` while no sprite of a frame has had a row, as when all are tiles.
    pub(crate) rows: Option<wgpu::Buffer>,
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
    /// vectors. `None` before the first sprite. `runs` can draw [`SpriteBlock`]s between the
    /// rows of the frame.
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
        if self.rows.buffer.is_none() && runs.is_empty() {
            return None;
        }
        Some(SpriteFrame {
            rows: self.rows.buffer.clone(),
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
    instances::<SpritePlace>(&BEFORE_ATTRIBUTES);

/// How the shader reads the place of a row of a [`SpriteBlock`] as that of the frame before:
/// a row begins with its place.
pub(crate) const BLOCK_PLACE_LAYOUT: wgpu::VertexBufferLayout<'static> =
    instances::<SpriteRow>(&BEFORE_ATTRIBUTES);

const BEFORE_ATTRIBUTES: [VertexAttribute; 3] = wgpu::vertex_attr_array![
    6 => Float32x3, 7 => Float32x3, 8 => Float32x3
];

const fn instances<T>(attributes: &[VertexAttribute]) -> wgpu::VertexBufferLayout<'_> {
    wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<T>() as wgpu::BufferAddress,
        step_mode: wgpu::VertexStepMode::Instance,
        attributes,
    }
}
