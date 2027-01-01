//! A terrain on the GPU: its maps, and for each view the pieces that are drawn.

use std::ops::Range;
use std::sync::Mutex;

use super::data::{TerrainData, APRON};
use super::pieces::{Detail, Piece, MORPH_PART};
use super::tiles::TerrainTiles;
use crate::kept_buffer::KeptBuffer;
use crate::work::prelude::*;

/// Ground further inside the paved part of a road than this is not drawn, in millimetres.
const ROAD_CUT: f32 = -100.0;

/// The views that draw a terrain, each with its own choice of pieces.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TerrainView {
    /// The camera.
    Camera,
    /// A map of the sun's shadows, by its number.
    SunMap(usize),
}

impl TerrainView {
    const COUNT: usize = 5;

    fn slot(self) -> usize {
        match self {
            Self::Camera => 0,
            Self::SunMap(map) => 1 + map.min(Self::COUNT - 2),
        }
    }
}

/// The numbers of a terrain for one view, as the shader has them (`Terrain` in
/// `terrain.wgsl`).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
struct Numbers {
    origin: [f32; 2],
    eye: [f32; 2],
    spacing: f32,
    reach: f32,
    morph_part: f32,
    height_low: f32,
    height_step: f32,
    tile_cells: i32,
    apron: i32,
    picture_finest: f32,
    road_first: [i32; 2],
    road_size: [i32; 2],
    road_cut: f32,
    picture_drift: f32,
}

/// One piece as the shader takes it (`Piece` in `terrain.wgsl`).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
struct PieceRow {
    post: [i32; 2],
    what: [u32; 4],
    tile: [i32; 2],
}

/// The buffers of one view.
struct Slot {
    numbers: wgpu::Buffer,
    written: Option<Numbers>,
    group: wgpu::BindGroup,
    pieces: KeptBuffer,
    whole: Range<u32>,
    quarters: Range<u32>,
}

/// The triangles of a piece of `cells` cells a side, and of a quarter of one.
struct Grids {
    cells: u32,
    whole: (wgpu::Buffer, u32),
    quarter: (wgpu::Buffer, u32),
}

/// A terrain on the GPU.
pub struct TerrainOnGpu {
    tiles: TerrainTiles,
    numbers: Numbers,
    slots: Mutex<Vec<Slot>>,
    grids: Mutex<Option<Grids>>,
    bytes: u64,
}

impl std::fmt::Debug for TerrainOnGpu {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let tiles: Vec<_> = self.tiles.levels.iter().map(|level| level.len()).collect();
        f.debug_struct("TerrainOnGpu")
            .field("tiles", &tiles)
            .finish()
    }
}

/// The layout of the group that holds a terrain, as `terrain.wgsl` reads it.
#[must_use]
pub fn terrain_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    use wgpu::{BindingType, ShaderStages, TextureSampleType, TextureViewDimension};
    let stages = ShaderStages::VERTEX | ShaderStages::FRAGMENT;
    let texture = |binding, sample_type, view_dimension| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: stages,
        ty: BindingType::Texture {
            sample_type,
            view_dimension,
            multisampled: false,
        },
        count: None,
    };
    let numbers = wgpu::BindGroupLayoutEntry {
        binding: 0,
        visibility: stages,
        ty: BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    };
    let sampler = wgpu::BindGroupLayoutEntry {
        binding: 3,
        visibility: ShaderStages::FRAGMENT,
        ty: BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
        count: None,
    };
    let colour = TextureSampleType::Float { filterable: true };
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Terrain Bind Group Layout"),
        entries: &[
            numbers,
            texture(1, TextureSampleType::Uint, TextureViewDimension::D2Array),
            texture(2, colour, TextureViewDimension::D2Array),
            sampler,
            texture(4, TextureSampleType::Sint, TextureViewDimension::D2),
            texture(5, TextureSampleType::Sint, TextureViewDimension::D2Array),
        ],
    })
}

impl TerrainOnGpu {
    /// Sends a terrain to the GPU.
    ///
    /// # Errors
    ///
    /// When a map of the terrain does not have the numbers of its posts, or the terrain has
    /// more tiles than the device takes as layers of one texture.
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        data: &TerrainData,
    ) -> Result<Self, String> {
        if !data.is_whole() {
            return Err("a map of the terrain does not have the numbers of its posts".into());
        }
        let count = data.in_layers().count() as u32;
        let most = device.limits().max_texture_array_layers;
        if count > most {
            return Err(format!(
                "the terrain has {count} tiles, and the device takes {most}"
            ));
        }
        let maps = super::maps::send((device, queue), data, count);
        let numbers = Numbers {
            origin: data.origin,
            eye: [0.0; 2],
            spacing: data.spacing,
            reach: 0.0,
            morph_part: MORPH_PART,
            height_low: data.height_low,
            height_step: data.height_step,
            tile_cells: data.tile_cells as i32,
            apron: APRON,
            picture_finest: 0.0,
            road_first: maps.road_first,
            road_size: maps.road_size,
            road_cut: ROAD_CUT,
            picture_drift: 0.0,
        };
        let layout = terrain_layout(device);
        let sampler = crate::texture_utils::create_material_sampler(
            device,
            wgpu::FilterMode::Linear,
            wgpu::AddressMode::ClampToEdge,
        );
        let views = [&maps.heights, &maps.colour, &maps.table, &maps.road];
        let slots = (0..TerrainView::COUNT).map(|_| slot(device, &layout, views, &sampler));
        Ok(Self {
            tiles: data.tiles().bounded_by_finer(),
            numbers,
            slots: Mutex::new(slots.collect()),
            grids: Mutex::new(None),
            bytes: maps.bytes,
        })
    }

    /// The tiles of the terrain.
    #[must_use]
    pub fn tiles(&self) -> &TerrainTiles {
        &self.tiles
    }

    /// The bytes of its maps on the GPU.
    #[must_use]
    pub fn bytes(&self) -> u64 {
        self.bytes
    }

    /// Sets what a view draws in this frame: its pieces, and the eye and the detail that
    /// they were chosen for. Without an eye no post is moved between two spacings. A map of
    /// the sun has the eye of the picture as `picture`, and how far that may go from there
    /// before the map is drawn again: where the picture has posts of another spacing than the
    /// map, the map has the ground deeper than it lies.
    pub fn set_view(
        &self,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        view: TerrainView,
        (eye, detail): (Option<[f32; 2]>, Detail),
        picture: Option<([f32; 2], f32)>,
        pieces: &[Piece],
    ) {
        let (grid, reach) = detail.used(&self.tiles);
        let reach = reach * grid as f32 * self.tiles.spacing;
        let grid = grid as u32;
        let mut grids = self.grids.lock().expect("terrain grids lock poisoned");
        if grids.as_ref().is_none_or(|grids| grids.cells != grid) {
            *grids = Some(Grids::new(device, grid));
        }
        // Only a map of the sun asks for it.
        let finest = |piece: &Piece| {
            let side = (piece.cells(grid) as i32) << piece.ring;
            picture.map_or(0, |_| {
                self.tiles.finest_ring_in(piece.post, side, piece.level)
            })
        };
        let row = |piece: &Piece| PieceRow {
            post: piece.post,
            // The cells, over them for each side how much wider the piece beyond is, and over
            // those the finest ring that the picture can have there.
            what: [
                piece.ring,
                piece.cells(grid) | ends_in_bits(piece.ends) << 8 | finest(piece) << 24,
                piece.level,
                piece.on_gpu.layer,
            ],
            tile: piece.tile,
        };
        let whole = pieces.iter().filter(|piece| !piece.quarter).map(row);
        let quarters = pieces.iter().filter(|piece| piece.quarter).map(row);
        let rows: Vec<PieceRow> = whole.chain(quarters).collect();
        let wholes = pieces.iter().filter(|piece| !piece.quarter).count() as u32;
        let numbers = Numbers {
            eye: eye.or(picture.map(|(eye, _)| eye)).unwrap_or_default(),
            reach: eye.map_or(0.0, |_| reach),
            picture_finest: picture.map_or(0.0, |_| reach * (1.0 - MORPH_PART)),
            picture_drift: picture.map_or(0.0, |(_, drift)| drift),
            ..self.numbers
        };
        let mut slots = self.slots.lock().expect("terrain views lock poisoned");
        let slot = &mut slots[view.slot()];
        if slot.written != Some(numbers) {
            queue.upload_buffer(&slot.numbers, 0, bytemuck::bytes_of(&numbers));
            slot.written = Some(numbers);
        }
        slot.pieces
            .write(device, queue, bytemuck::cast_slice(&rows));
        slot.whole = 0..wholes;
        slot.quarters = wholes..rows.len() as u32;
    }

    /// Draws the pieces of a view with the pipeline that is set, with the terrain as the
    /// bind group `group`. The pieces are the instances of the first vertex buffer.
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, group: u32, view: TerrainView) {
        let slots = self.slots.lock().expect("terrain views lock poisoned");
        let slot = &slots[view.slot()];
        let grids = self.grids.lock().expect("terrain grids lock poisoned");
        let (Some(grids), Some(pieces)) = (grids.as_ref(), slot.pieces.buffer.as_ref()) else {
            return;
        };
        pass.set_bind_group(group, &slot.group, &[]);
        pass.set_vertex_buffer(0, pieces.slice(..));
        let parts = [
            (&grids.whole, &slot.whole),
            (&grids.quarter, &slot.quarters),
        ];
        for ((indices, count), instances) in parts {
            if instances.is_empty() {
                continue;
            }
            pass.set_index_buffer(indices.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed_counted(0..*count, 0, instances.clone());
        }
    }

    /// Draws every corner of every piece of a view as a point, with the pipeline that is
    /// set and the terrain as the bind group 1: for a test that reads the corners back.
    /// `corners` are those of a whole piece; the pieces are in the order in which
    /// [`TerrainOnGpu::set_view`] sends them, the whole ones before the quarters.
    #[cfg(test)]
    pub(super) fn draw_corners(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        view: TerrainView,
        corners: u32,
    ) {
        let slots = self.slots.lock().expect("terrain views lock poisoned");
        let slot = &slots[view.slot()];
        let Some(pieces) = slot.pieces.buffer.as_ref() else {
            return;
        };
        pass.set_bind_group(1, &slot.group, &[]);
        pass.set_vertex_buffer(0, pieces.slice(..));
        pass.draw_counted(0..corners, 0..slot.quarters.end);
    }

    /// How a pipeline that draws the terrain takes its pieces: one for each instance.
    #[must_use]
    pub fn piece_layout() -> wgpu::VertexBufferLayout<'static> {
        const ATTRIBUTES: [wgpu::VertexAttribute; 3] =
            wgpu::vertex_attr_array![0 => Sint32x2, 1 => Uint32x4, 2 => Sint32x2];
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<PieceRow>() as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &ATTRIBUTES,
        }
    }
}

/// The numbers of the four sides of a piece ([`Piece::ends`]) in four bits each, the first
/// side lowest, as the shader reads them.
fn ends_in_bits(ends: [u8; 4]) -> u32 {
    let sides = ends.iter().rev();
    sides.fold(0, |all, side| all << 4 | u32::from(*side).min(15))
}

/// The buffers and the group of one view.
fn slot(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    [heights, colour, table, road]: [&wgpu::TextureView; 4],
    sampler: &wgpu::Sampler,
) -> Slot {
    let numbers = device.make_buffer(&wgpu::BufferDescriptor {
        label: Some("Terrain Numbers"),
        size: std::mem::size_of::<Numbers>() as u64,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let view = |binding, view| wgpu::BindGroupEntry {
        binding,
        resource: wgpu::BindingResource::TextureView(view),
    };
    let group = device.make_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("Terrain Bind Group"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: numbers.as_entire_binding(),
            },
            view(1, heights),
            view(2, colour),
            wgpu::BindGroupEntry {
                binding: 3,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
            view(4, table),
            view(5, road),
        ],
    });
    Slot {
        numbers,
        written: None,
        group,
        pieces: KeptBuffer::new("Terrain Pieces", wgpu::BufferUsages::VERTEX),
        whole: 0..0,
        quarters: 0..0,
    }
}

impl Grids {
    fn new(device: &wgpu::Device, cells: u32) -> Self {
        let indices = |cells: u32| {
            let list = grid_triangles(cells);
            let buffer = device.make_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Terrain Grid"),
                contents: bytemuck::cast_slice(&list),
                usage: wgpu::BufferUsages::INDEX,
            });
            (buffer, list.len() as u32)
        };
        Self {
            cells,
            whole: indices(cells),
            quarter: indices(cells / 2),
        }
    }
}

/// The triangles of a grid of `cells` by `cells` cells, by the numbers of its corners,
/// which are counted by rows. The common edge of the two triangles of a cell goes from the
/// corner at +z to the corner at +x, as in the collider of a grid of heights
/// (REQ-PHYS-046), and a triangle is seen from above with its corners against the clock.
#[must_use]
pub fn grid_triangles(cells: u32) -> Vec<u32> {
    let side = cells + 1;
    let cell = |index: u32| {
        let first = index / cells * side + index % cells;
        let (beside, behind) = (first + 1, first + side);
        [first, behind, beside, beside, behind, behind + 1]
    };
    (0..cells * cells).flat_map(cell).collect()
}
