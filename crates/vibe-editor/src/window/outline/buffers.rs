//! The textures and buffers of the outline's passes, for one size of the picture.

/// The side of a tile in pixels, as `TILE` in `common.wgsl`.
pub(super) const TILE: u32 = 8;
/// The size in bytes of `Lists` in `tiles.wgsl`: two counts, the arguments of two
/// dispatches and of a draw.
const LISTS_SIZE: u64 = 12 * 4;
/// Where the arguments of the dispatches over list A and list B, and of the draw of the
/// line, are in `Lists`.
pub(super) const DISPATCH_A: u64 = 2 * 4;
pub(super) const DISPATCH_B: u64 = 5 * 4;
pub(super) const DRAW: u64 = 8 * 4;

/// What the passes write and read, at the size of the picture or of its tiles.
pub(super) struct Buffers {
    pub size: [u32; 2],
    pub tiles: [u32; 2],
    /// The offset along the row to the nearest pixel of the mask.
    pub rows: wgpu::TextureView,
    /// The offset to the nearest pixel of the mask.
    pub nearest: wgpu::TextureView,
    /// The distance along the row to the nearest pixel far from the mask.
    pub away: wgpu::TextureView,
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
    /// The buffers for a picture of `size` pixels.
    pub fn new(device: &wgpu::Device, size: [u32; 2]) -> Self {
        let tiles = size.map(|side| side.div_ceil(TILE));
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
            size,
            tiles,
            rows: texture("Outline Rows", wgpu::TextureFormat::R32Sint, size),
            nearest: texture("Outline Nearest", wgpu::TextureFormat::Rg32Sint, size),
            away: texture("Outline Away", wgpu::TextureFormat::R32Sint, size),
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
