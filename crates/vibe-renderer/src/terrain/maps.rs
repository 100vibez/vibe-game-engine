//! The maps of a terrain as textures: the heights, the far colour and the roads.

use wgpu::util::TextureDataOrder;

use super::data::{smaller_sizes, TerrainData, APRON};
use crate::work::prelude::*;

/// The maps of a terrain on the GPU.
pub(super) struct Maps {
    /// The heights of every tile with its apron, a layer a tile.
    pub heights: wgpu::TextureView,
    /// The far colour of every tile with its smaller sizes, a layer a tile.
    pub colour: wgpu::TextureView,
    /// For each tile of the finest level the layer of its road map, or -1.
    pub table: wgpu::TextureView,
    /// The road maps, a layer a tile that has one.
    pub road: wgpu::TextureView,
    /// The tile at the first place of the table.
    pub road_first: [i32; 2],
    /// The tiles along x and z in the table.
    pub road_size: [i32; 2],
    /// The bytes of all four.
    pub bytes: u64,
}

/// Sends the maps of the `count` tiles of a terrain.
pub(super) fn send(gpu: (&wgpu::Device, &wgpu::Queue), data: &TerrainData, count: u32) -> Maps {
    let padded = data.posts() + 2 * APRON as u32;
    let mut heights = Vec::with_capacity((padded * padded * count) as usize * 2);
    let mut colours = Vec::new();
    let mut mips = 0;
    for (level, at, maps) in data.in_layers() {
        let with_apron = data.heights_with_apron(level, at);
        heights.extend_from_slice(bytemuck::cast_slice(&with_apron));
        let sizes = smaller_sizes(data.posts(), &maps.colour);
        mips = sizes.len() as u32;
        colours.extend(sizes.into_iter().flat_map(|(_, texels)| texels));
    }
    let heights_format = (wgpu::TextureFormat::R16Uint, padded, count, 1);
    let colour_format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let colour_format = (colour_format, data.posts(), count, mips);
    let (road_first, road_size, table, roads) = road_maps(data);
    let road_layers = (roads.len() / (data.posts() * data.posts() * 2) as usize) as u32;
    let road_format = (wgpu::TextureFormat::R16Sint, data.posts(), road_layers, 1);
    Maps {
        heights: layers(gpu, "Terrain Heights", heights_format, &heights),
        colour: layers(gpu, "Terrain Colour", colour_format, &colours),
        table: road_table(gpu, road_size, &table),
        road: layers(gpu, "Terrain Road", road_format, &roads),
        road_first,
        road_size,
        bytes: (heights.len() + colours.len() + roads.len() + table.len() * 4) as u64,
    }
}

/// A texture of layers with its data, and its view as an array.
fn layers(
    (device, queue): (&wgpu::Device, &wgpu::Queue),
    label: &str,
    (format, side, count, mips): (wgpu::TextureFormat, u32, u32, u32),
    data: &[u8],
) -> wgpu::TextureView {
    let texture = device.make_texture_with_data(
        queue,
        &wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width: side,
                height: side,
                depth_or_array_layers: count,
            },
            mip_level_count: mips,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            // Also with one layer it is read as layers.
            texture_binding_view_dimension: Some(wgpu::TextureViewDimension::D2Array),
        },
        TextureDataOrder::LayerMajor,
        data,
    );
    texture.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::D2Array),
        ..Default::default()
    })
}

/// The table of the road maps: for each tile of the finest level its layer, or -1. With
/// the first tile and the size of the table, and the maps layer after layer.
fn road_maps(data: &TerrainData) -> ([i32; 2], [i32; 2], Vec<i32>, Vec<u8>) {
    let with_road = data.levels[0]
        .iter()
        .filter(|(_, maps)| maps.road.is_some());
    let tiles: Vec<_> = with_road.map(|(at, _)| *at).collect();
    let posts = (data.posts() * data.posts()) as usize;
    if tiles.is_empty() {
        // One empty layer far outside every road, so that the group is whole.
        let far = i16::MAX.to_le_bytes().repeat(posts);
        return ([0, 0], [1, 1], vec![-1], far);
    }
    let low = [0, 1].map(|axis| tiles.iter().map(|at| at[axis]).min().unwrap_or(0));
    let high = [0, 1].map(|axis| tiles.iter().map(|at| at[axis]).max().unwrap_or(0));
    let size = [high[0] - low[0] + 1, high[1] - low[1] + 1];
    let mut table = vec![-1; (size[0] * size[1]) as usize];
    let mut maps = Vec::with_capacity(tiles.len() * posts * 2);
    for (layer, at) in tiles.iter().enumerate() {
        table[((at[1] - low[1]) * size[0] + at[0] - low[0]) as usize] = layer as i32;
        let road = data.levels[0][at].road.as_ref();
        maps.extend_from_slice(bytemuck::cast_slice(road.map_or(&[][..], Vec::as_slice)));
    }
    (low, size, table, maps)
}

/// The table of the road maps as a texture.
fn road_table(
    (device, queue): (&wgpu::Device, &wgpu::Queue),
    size: [i32; 2],
    table: &[i32],
) -> wgpu::TextureView {
    let texture = device.make_texture_with_data(
        queue,
        &wgpu::TextureDescriptor {
            label: Some("Terrain Road Table"),
            size: wgpu::Extent3d {
                width: size[0] as u32,
                height: size[1] as u32,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R32Sint,
            usage: wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        },
        TextureDataOrder::LayerMajor,
        bytemuck::cast_slice(table),
    );
    texture.create_view(&wgpu::TextureViewDescriptor::default())
}
