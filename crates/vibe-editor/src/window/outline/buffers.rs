//! The textures and buffers of the outline's passes, for one size of the picture.

/// The side of a tile in cells, as `TILE` in `common.wgsl`.
pub(super) const TILE: u32 = 8;
/// The size in bytes of `Lists` in `tiles.wgsl`: two counts, the arguments of three
/// dispatches and of a draw.
const LISTS_SIZE: u64 = 15 * 4;
/// Where the arguments of the dispatches over list A, list B and the pixels of list B, and of
/// the draw of the line, are in `Lists`.
pub(super) const DISPATCH_A: u64 = 2 * 4;
pub(super) const DISPATCH_B: u64 = 5 * 4;
pub(super) const DISPATCH_PIXELS: u64 = 8 * 4;
pub(super) const DRAW: u64 = 11 * 4;

/// What the passes write and read, at the size of the picture, of its cells or of its tiles.
pub(super) struct Buffers {
    /// The size of the picture, and the side of a cell in pixels.
    pub size: ([u32; 2], u32),
    pub tiles: [u32; 2],
    /// For each cell, the offset along the row to the nearest cell of the mask.
    pub rows: wgpu::TextureView,
    /// For each cell, the offset to the nearest cell of the mask.
    pub nearest: wgpu::TextureView,
    /// For each cell, the distance along the row to the nearest cell far from the mask.
    pub away: wgpu::TextureView,
    /// For each cell, the distance to the nearest cell far from the mask.
    pub closing: wgpu::TextureView,
    /// For each cell, whether it has a pixel of the mask.
    pub cell_mask: wgpu::TextureView,
    /// How much the line covers each pixel.
    pub line: wgpu::TextureView,
    /// The flags of each tile.
    pub flags: wgpu::Buffer,
    /// The counts of the lists and the arguments of the indirect dispatches and draw.
    pub lists: wgpu::Buffer,
    /// The tiles near the mask and not wholly in it, after their count.
    pub list_a: wgpu::Buffer,
    /// The tiles of list A near a pixel far from the mask, after their count.
    pub list_b: wgpu::Buffer,
}

impl Buffers {
    /// The buffers for a picture of `size` pixels with cells of `factor` by `factor` pixels.
    pub fn new(device: &wgpu::Device, size: [u32; 2], factor: u32) -> Self {
        let cells = size.map(|side| side.div_ceil(factor));
        let tiles = cells.map(|side| side.div_ceil(TILE));
        let count = u64::from(tiles[0]) * u64::from(tiles[1]);
        let texture = |label, format, size: [u32; 2]| {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width: size[0],
                    height: size[1],
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
                texture_binding_view_dimension: None,
            });
            texture.create_view(&wgpu::TextureViewDescriptor::default())
        };
        let buffer = |label, size, usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size,
                usage: wgpu::BufferUsages::STORAGE | usage,
                mapped_at_creation: false,
            })
        };
        let none = wgpu::BufferUsages::empty();
        let indirect = wgpu::BufferUsages::INDIRECT | wgpu::BufferUsages::COPY_DST;
        Self {
            size: (size, factor),
            tiles,
            rows: texture("Outline Rows", wgpu::TextureFormat::R32Sint, cells),
            nearest: texture("Outline Nearest", wgpu::TextureFormat::Rg32Sint, cells),
            away: texture("Outline Away", wgpu::TextureFormat::R32Sint, cells),
            closing: texture("Outline Closing", wgpu::TextureFormat::R32Float, cells),
            cell_mask: texture("Outline Cell Mask", wgpu::TextureFormat::R32Uint, cells),
            line: texture("Outline Line", wgpu::TextureFormat::R32Float, size),
            flags: buffer("Outline Tile Flags", count * 16, none),
            lists: buffer("Outline Lists", LISTS_SIZE, indirect),
            list_a: buffer("Outline List A", (count + 1) * 4, none),
            list_b: buffer("Outline List B", (count + 1) * 4, none),
        }
    }

    /// Sets the counts of the lists to 0, before the passes fill them.
    pub fn clear(&self, queue: &wgpu::Queue) {
        queue.write_buffer(&self.lists, 0, &[0; LISTS_SIZE as usize]);
    }

    /// The number of tiles.
    pub fn tile_count(&self) -> u32 {
        self.tiles[0] * self.tiles[1]
    }
}
