//! The sprites of a frame on the GPU.

use std::ops::Range;
use std::sync::Arc;

use wgpu::{Device, Queue, VertexAttribute};

use super::balls::{balls_of, SpriteBall};
use super::pictures::PictureGroups;
use super::{SpritePicture, SpritePictures, SpritePlace, SpriteRow};
use crate::kept_buffer::{Contents, KeptBuffer};
use crate::work::prelude::*;

/// Sprites that follow each other in the order and show no more than
/// [`PICTURES_PER_DRAW`](super::PICTURES_PER_DRAW) pictures together. They are drawn with one
/// draw call.
#[derive(Clone, Debug)]
pub struct SpriteRun {
    /// What they show. [`SpriteRow::picture`] names one of them.
    pub pictures: SpritePictures,
    /// Their rows: in the rows of the frame, or in `block`.
    pub rows: Range<u32>,
    /// Rows that stay on the GPU from frame to frame, such as those of a block of tiles.
    /// `None` for rows of the frame.
    pub block: Option<SpriteBlock>,
    /// How far from their places the rows are drawn. None for most runs.
    pub shift: SpriteShift,
}

/// How far from their places the rows of a run are drawn, in the world: the rows stay as they
/// are on the GPU, and the shader moves them. A layer of tiles that follows the camera by a part
/// is drawn so (REQ-RND-070).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SpriteShift {
    /// In this frame.
    pub now: [f32; 3],
    /// In the frame before, for motion vectors.
    pub before: [f32; 3],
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
    pub(super) ball: SpriteBall,
}

impl SpriteBlock {
    /// Sends rows to the GPU. `None` without rows.
    #[must_use]
    pub fn new((device, queue): (&Device, &Queue), rows: &[SpriteRow]) -> Option<Self> {
        let count = u32::try_from(rows.len()).ok().filter(|count| *count > 0)?;
        let ball = SpriteBall::around(rows)?;
        let buffer = device.make_buffer(&wgpu::BufferDescriptor {
            label: Some("Sprite Block"),
            size: std::mem::size_of_val(rows) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        queue.upload_buffer(&buffer, 0, bytemuck::cast_slice(rows));
        Some(Self {
            buffer,
            count,
            ball,
        })
    }

    /// Sends other rows: into the same buffer when they are as many, or else into a new one.
    /// `None` without rows.
    #[must_use]
    pub fn rewrite(self, (device, queue): (&Device, &Queue), rows: &[SpriteRow]) -> Option<Self> {
        if rows.len() != self.count as usize {
            return Self::new((device, queue), rows);
        }
        queue.upload_buffer(&self.buffer, 0, bytemuck::cast_slice(rows));
        let ball = SpriteBall::around(rows)?;
        Some(Self { ball, ..self })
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

    /// The run that draws all its rows with pictures. Its rows show the first, unless their
    /// [`SpriteRow::picture`] says otherwise.
    #[must_use]
    pub fn run(&self, pictures: SpritePictures) -> SpriteRun {
        SpriteRun {
            pictures,
            rows: 0..self.count,
            block: Some(self.clone()),
            shift: SpriteShift::default(),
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
    /// Whether the scene has blocks of tiles, in view or not.
    pub(crate) has_blocks: bool,
    /// What `rows` holds.
    contents: Contents,
}

impl SpriteFrame {
    /// `frame` in a scene that has blocks, which the camera may not see: the pass makes itself
    /// ready for them.
    #[must_use]
    pub fn with_blocks(frame: Option<Self>) -> Self {
        let nothing_in_view = || Self {
            rows: None,
            before: None,
            runs: Arc::from([]),
            has_blocks: true,
            contents: Contents::default(),
        };
        Self {
            has_blocks: true,
            ..frame.unwrap_or_else(nothing_in_view)
        }
    }

    /// Where the sprites and the blocks are that can be brighter than white at this `exposure`.
    pub(crate) fn bright_balls(&self, exposure: f32) -> Vec<SpriteBall> {
        balls_of(&self.runs, &self.contents.lock(), |light| {
            light * exposure > 1.0
        })
    }
}

/// Puts sprites on the GPU.
pub struct Sprites {
    groups: PictureGroups,
    rows: KeptBuffer,
    before: KeptBuffer,
}

impl Sprites {
    /// Makes what the pictures are bound with.
    #[must_use]
    pub fn new(device: &Device) -> Self {
        Self {
            groups: PictureGroups::new(device),
            rows: KeptBuffer::new("Sprites", wgpu::BufferUsages::VERTEX),
            before: KeptBuffer::new("Sprites Before", wgpu::BufferUsages::VERTEX),
        }
    }

    /// Binds pictures for one draw call, in this order: a [`SpriteRow::picture`] is the place
    /// of its picture in `pictures`. The same pictures in the same order give the same group
    /// while a frame of the last 60 asked for it.
    ///
    /// # Panics
    ///
    /// Without a picture, or with more than [`PICTURES_PER_DRAW`](super::PICTURES_PER_DRAW).
    #[must_use]
    pub fn pictures(&mut self, device: &Device, pictures: &[SpritePicture]) -> SpritePictures {
        self.groups.get(device, pictures)
    }

    /// Takes the sprites of a frame, from the back to the front, and returns what the pass
    /// draws. `before` has the place of each in the frame before, if the frame has motion
    /// vectors. `None` before the first sprite. `runs` can draw [`SpriteBlock`]s between the
    /// rows of the frame.
    ///
    /// Only the rows that differ from those of the frame before are sent. Groups of pictures
    /// that were not asked for in the last 60 frames are dropped.
    pub fn place(
        &mut self,
        (device, queue): (&Device, &Queue),
        rows: &[SpriteRow],
        before: Option<&[SpritePlace]>,
        runs: Vec<SpriteRun>,
    ) -> Option<SpriteFrame> {
        const ROW: usize = std::mem::size_of::<SpriteRow>();
        const PLACE: usize = std::mem::size_of::<SpritePlace>();
        self.groups.forget_unused();
        self.rows
            .write_rows::<ROW>(device, queue, bytemuck::cast_slice(rows));
        if let Some(before) = before {
            let before = bytemuck::cast_slice(before);
            self.before.write_rows::<PLACE>(device, queue, before);
        }
        let moves = before.is_some();
        if self.rows.buffer.is_none() && runs.is_empty() {
            return None;
        }
        Some(SpriteFrame {
            rows: self.rows.buffer.clone(),
            before: self.before.buffer.clone().filter(|_| moves),
            has_blocks: runs.iter().any(|run| run.block.is_some()),
            contents: self.rows.contents(),
            runs: runs.into(),
        })
    }
}

/// How the shader reads a [`SpriteRow`].
pub(crate) const ROW_LAYOUT: wgpu::VertexBufferLayout<'static> =
    instances::<SpriteRow>(&wgpu::vertex_attr_array![
        0 => Float32x3, 1 => Float32x3, 2 => Float32x3, 3 => Float32x2, 4 => Uint16x4,
        5 => Float32x4, 6 => Uint16x2
    ]);

/// How the shader reads the [`SpritePlace`] of the frame before.
pub(crate) const PLACE_LAYOUT: wgpu::VertexBufferLayout<'static> =
    instances::<SpritePlace>(&BEFORE_ATTRIBUTES);

/// How the shader reads the place of a row of a [`SpriteBlock`] as that of the frame before:
/// a row begins with its place.
pub(crate) const BLOCK_PLACE_LAYOUT: wgpu::VertexBufferLayout<'static> =
    instances::<SpriteRow>(&BEFORE_ATTRIBUTES);

const BEFORE_ATTRIBUTES: [VertexAttribute; 3] = wgpu::vertex_attr_array![
    7 => Float32x3, 8 => Float32x3, 9 => Float32x3
];

const fn instances<T>(attributes: &[VertexAttribute]) -> wgpu::VertexBufferLayout<'_> {
    wgpu::VertexBufferLayout {
        array_stride: std::mem::size_of::<T>() as wgpu::BufferAddress,
        step_mode: wgpu::VertexStepMode::Instance,
        attributes,
    }
}
