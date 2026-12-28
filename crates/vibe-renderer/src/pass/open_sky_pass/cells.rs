//! The texture with the cells of all windows.

use std::sync::Arc;

use glam::UVec3;
use wgpu::{Device, Sampler, Texture, TextureView};

use super::OpenBlock;
use crate::sky_openness::{Window, BLOCK_CELLS, WINDOW_BLOCKS};
use crate::work::{CountedDevice, CountedQueue};

/// Rows of a window. NOTE: must match `OPEN_ROWS` in `surface/indirect_sky_open.wgsl`.
const ROWS: u32 = WINDOW_BLOCKS.y as u32 * BLOCK_CELLS + 2;

/// The windows above one another, the narrowest cells first. Along x and z a window goes around
/// the texture. Along y it goes around within its own rows, so the last row stands before the
/// first one again and the first after the last, for the filter.
pub(super) struct Cells {
    texture: Texture,
    pub view: Arc<TextureView>,
    pub sampler: Arc<Sampler>,
    /// How often the smallest cell is doubled for each window.
    doubled: Vec<u32>,
}

impl Cells {
    /// The texture for cells that are `doubled` so often, the narrowest first.
    pub fn new(device: &Device, doubled: &[u32]) -> Self {
        let width = |blocks: i32| blocks as u32 * BLOCK_CELLS;
        let texture = device.make_texture(&wgpu::TextureDescriptor {
            label: Some("Open Sky Cells"),
            size: wgpu::Extent3d {
                width: width(WINDOW_BLOCKS.x),
                height: ROWS * doubled.len() as u32,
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
        Self {
            view: Arc::new(texture.create_view(&wgpu::TextureViewDescriptor::default())),
            texture,
            sampler: Arc::new(sampler),
            doubled: doubled.to_vec(),
        }
    }

    /// Puts a block at its place in the window of its cells.
    pub fn write(&self, queue: &wgpu::Queue, block: &OpenBlock) {
        let levels = &self.doubled;
        let Some(level) = levels.iter().position(|d| *d == block.place.doubled) else {
            return;
        };
        let cell = Window::cell_of(block.place);
        let start = level as u32 * ROWS;
        let to = UVec3::new(cell.x, start + 1 + cell.y, cell.z);
        self.copy(queue, block, 0..BLOCK_CELLS, to);
        if cell.y == 0 {
            self.copy(queue, block, 0..1, to.with_y(start + ROWS - 1));
        }
        if cell.y + BLOCK_CELLS == ROWS - 2 {
            let last = BLOCK_CELLS - 1;
            self.copy(queue, block, last..BLOCK_CELLS, to.with_y(start));
        }
    }

    /// Copies some rows of a block.
    fn copy(&self, queue: &wgpu::Queue, block: &OpenBlock, rows: std::ops::Range<u32>, to: UVec3) {
        let row_bytes = BLOCK_CELLS * 4;
        // The data ends with the last row that is copied.
        let data: &[u8] = bytemuck::cast_slice(&block.cells);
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
