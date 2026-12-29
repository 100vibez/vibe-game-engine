//! The texture and the buffer with the cells of all windows.

use std::sync::Arc;

use glam::UVec3;
use wgpu::{Buffer, Device, Sampler, Texture, TextureView};

use super::OpenBlock;
use crate::sky_openness::{up_table, Detail, Window, BLOCK_CELLS, UP_HEAD, WINDOW_BLOCKS};
use crate::work::{CountedDevice, CountedQueue};

/// Rows of a window. NOTE: must match `OPEN_ROWS` in `surface/indirect_sky_open.wgsl`.
const ROWS: u32 = WINDOW_BLOCKS.y as u32 * BLOCK_CELLS + 2;

/// The windows above one another, the narrowest cells first. Along x and z a window goes around
/// the texture. Along y it goes around within its own rows, so the last row stands before the
/// first one again and the first after the last, for the filter.
///
/// The light of the sun that comes back stands in the same way above all of them.
pub(super) struct Cells {
    texture: Texture,
    pub view: Arc<TextureView>,
    pub sampler: Arc<Sampler>,
    /// The bits of the cells ([`OpenBlock::up`]), block after block, behind [`up_table`].
    pub up: Arc<Buffer>,
    /// How often the smallest cell is doubled for each window.
    doubled: Vec<u32>,
    detail: Detail,
}

impl Cells {
    /// The texture for cells that are `doubled` so often, the narrowest first.
    pub fn new(device: &Device, doubled: &[u32], detail: Detail) -> Self {
        let width = |blocks: i32| blocks as u32 * BLOCK_CELLS;
        let texture = device.make_texture(&wgpu::TextureDescriptor {
            label: Some("Open Sky Cells"),
            size: wgpu::Extent3d {
                width: width(WINDOW_BLOCKS.x),
                height: 2 * ROWS * doubled.len() as u32,
                depth_or_array_layers: width(WINDOW_BLOCKS.z),
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D3,
            format: wgpu::TextureFormat::Rgba8Snorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Open Sky Cells"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_w: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let blocks = WINDOW_BLOCKS.element_product() as usize * doubled.len();
        let cells = blocks * BLOCK_CELLS.pow(3) as usize;
        let up = device.make_buffer(&wgpu::BufferDescriptor {
            label: Some("Open Sky Bits"),
            size: (UP_HEAD * size_of::<[u32; 2]>() + cells * detail.words() * size_of::<u32>())
                as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            up: Arc::new(up),
            view: Arc::new(texture.create_view(&wgpu::TextureViewDescriptor::default())),
            texture,
            sampler: Arc::new(sampler),
            doubled: doubled.to_vec(),
            detail,
        }
    }

    /// Writes what stays the same, before the first block.
    pub fn begin(&self, queue: &wgpu::Queue) {
        queue.upload_buffer(&self.up, 0, bytemuck::cast_slice(&up_table(self.detail)));
    }

    /// Puts a block at its place in the window of its cells.
    pub fn write(&self, queue: &wgpu::Queue, block: &OpenBlock) {
        let levels = &self.doubled;
        let Some(level) = levels.iter().position(|d| *d == block.place.doubled) else {
            return;
        };
        let cell = Window::cell_of(block.place);
        for (part, data) in [&block.cells, &block.lit].into_iter().enumerate() {
            let start = (level + part * levels.len()) as u32 * ROWS;
            let to = UVec3::new(cell.x, start + 1 + cell.y, cell.z);
            self.copy(queue, data, 0..BLOCK_CELLS, to);
            if cell.y == 0 {
                self.copy(queue, data, 0..1, to.with_y(start + ROWS - 1));
            }
            if cell.y + BLOCK_CELLS == ROWS - 2 {
                let last = BLOCK_CELLS - 1;
                self.copy(queue, data, last..BLOCK_CELLS, to.with_y(start));
            }
        }
        let blocks = WINDOW_BLOCKS.element_product() as usize;
        let before = level * blocks + Window::slot_of(block.place) as usize;
        let head = UP_HEAD * size_of::<[u32; 2]>();
        let offset = head + before * size_of_val(block.up.as_slice());
        queue.upload_buffer(&self.up, offset as u64, bytemuck::cast_slice(&block.up));
    }

    /// Copies some rows of a block.
    fn copy(&self, queue: &wgpu::Queue, cells: &[[i8; 4]], rows: std::ops::Range<u32>, to: UVec3) {
        let row_bytes = BLOCK_CELLS * 4;
        // The data ends with the last row that is copied.
        let data: &[u8] = bytemuck::cast_slice(cells);
        let texture = wgpu::TexelCopyTextureInfo {
            texture: &self.texture,
            mip_level: 0,
            origin: wgpu::Origin3d {
                x: to.x,
                y: to.y,
                z: to.z,
            },
            aspect: wgpu::TextureAspect::All,
        };
        let layout = wgpu::TexelCopyBufferLayout {
            offset: u64::from(rows.start * row_bytes),
            bytes_per_row: Some(row_bytes),
            rows_per_image: Some(BLOCK_CELLS),
        };
        let size = wgpu::Extent3d {
            width: BLOCK_CELLS,
            height: rows.end - rows.start,
            depth_or_array_layers: BLOCK_CELLS,
        };
        queue.upload_texture(texture, data, layout, size);
    }
}
