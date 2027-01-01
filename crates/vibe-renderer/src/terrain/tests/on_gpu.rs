//! The corners of the pieces as the shader of the ground places them (`terrain_corner` in
//! `terrain.wgsl`), read back from the GPU and held against [`corner`]: the arithmetic of a
//! corner is written twice and has to be one (REQ-RND-161, criteria 2 to 5).

use glam::Vec3;

use super::posts::ground;
use crate::terrain::{
    corner, pieces, pieces_of_ring, terrain_layout, Detail, Piece, TerrainData, TerrainOnGpu,
    TerrainView,
};
use crate::work::prelude::*;
use crate::RenderContext;

/// Cells along a side of a tile, and of a piece: a piece is half a tile wide.
const CELLS: i32 = 16;
const GRID: u32 = 8;
/// The corners of a whole piece.
const CORNERS: u32 = (GRID + 1) * (GRID + 1);
/// The picture has a pixel for each corner of a piece in a row, and a row for each piece.
/// Its width is a multiple of 16 pixels, as a copy into a buffer asks.
const WIDTH: u32 = CORNERS.next_multiple_of(16);
const ROWS: u32 = 256;

/// Draws each corner of each piece into the pixel of its number and its piece, with its
/// place in the world as the colour.
fn entry() -> String {
    format!(
        "
struct Corner {{
    @builtin(position) position: vec4<f32>,
    @location(0) world: vec3<f32>,
}}

@vertex
fn vs_main(
    piece: Piece,
    @builtin(vertex_index) vertex: u32,
    @builtin(instance_index) instance: u32,
) -> Corner {{
    let pixel = vec2<f32>(f32(vertex), f32(instance)) + 0.5;
    let place = pixel / vec2<f32>({WIDTH}.0, {ROWS}.0);
    var out: Corner;
    out.position = vec4<f32>(place.x * 2.0 - 1.0, 1.0 - place.y * 2.0, 0.0, 1.0);
    out.world = terrain_corner(piece, vertex).world;
    return out;
}}

@fragment
fn fs_main(in: Corner) -> @location(0) vec4<f32> {{
    return vec4<f32>(in.world, 1.0);
}}
"
    )
}

/// The pipeline of `entry`, and the empty group that stands where a pass has its camera.
fn pipeline(device: &wgpu::Device) -> (wgpu::RenderPipeline, wgpu::BindGroup) {
    let source = [shader_file!("terrain.wgsl"), entry().into()].concat();
    let module = crate::shader::create_shader_module(device, &source, "Terrain Corners");
    let none = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: None,
        entries: &[],
    });
    let terrain = terrain_layout(device);
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: None,
        bind_group_layouts: &[Some(&none), Some(&terrain)],
        immediate_size: 0,
    });
    let pipeline = device.make_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("Terrain Corners"),
        layout: Some(&layout),
        vertex: wgpu::VertexState {
            module: &module,
            entry_point: Some("vs_main"),
            buffers: &[Some(TerrainOnGpu::piece_layout())],
            compilation_options: Default::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: &module,
            entry_point: Some("fs_main"),
            targets: &[Some(wgpu::TextureFormat::Rgba32Float.into())],
            compilation_options: Default::default(),
        }),
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::PointList,
            ..Default::default()
        },
        depth_stencil: None,
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    });
    let group = device.make_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout: &none,
        entries: &[],
    });
    (pipeline, group)
}

/// The places of the corners of the pieces of a view as the shader gives them: a row of
/// the picture for each piece, in the order in which the pieces were sent. The fourth
/// number of a pixel is 1 where a corner was drawn.
fn placed(
    context: &RenderContext,
    (pipeline, group): &(wgpu::RenderPipeline, wgpu::BindGroup),
    terrain: &TerrainOnGpu,
    view: TerrainView,
) -> Vec<[f32; 4]> {
    let device = &context.device;
    let target = device.make_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d {
            width: WIDTH,
            height: ROWS,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba32Float,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let picture = target.create_view(&Default::default());
    let mut encoder = device.create_command_encoder(&Default::default());
    let mut pass = encoder.start_render_pass(&wgpu::RenderPassDescriptor {
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: &picture,
            resolve_target: None,
            ops: wgpu::Operations::default(),
            depth_slice: None,
        })],
        ..Default::default()
    });
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, group, &[]);
    terrain.draw_corners(&mut pass, view, CORNERS);
    drop(pass);
    read(context, encoder, &target)
}

/// The floats of a picture, after the work of `encoder`.
fn read(
    context: &RenderContext,
    mut encoder: wgpu::CommandEncoder,
    picture: &wgpu::Texture,
) -> Vec<[f32; 4]> {
    let buffer = context.device.make_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: u64::from(WIDTH * ROWS * 16),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let to = wgpu::TexelCopyBufferInfo {
        buffer: &buffer,
        layout: wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(WIDTH * 16),
            rows_per_image: None,
        },
    };
    encoder.copy_texture_to_buffer(picture.as_image_copy(), to, picture.size());
    context.queue.submit([encoder.finish()]);
    let all = buffer.slice(..);
    all.map_async(wgpu::MapMode::Read, |result| result.expect("readable"));
    let polled = context.device.poll(wgpu::PollType::wait_indefinitely());
    polled.expect("the GPU answers");
    let bytes = all.get_mapped_range();
    bytemuck::cast_slice(&bytes.expect("mapped")).to_vec()
}

/// A height without order for each post of the finest level, from 4 m to 12 m.
fn rough([x, z]: [i32; 2]) -> f32 {
    let mixed = (x.wrapping_mul(73_856_093) ^ z.wrapping_mul(19_349_663)) as u32;
    4.0 + (mixed.wrapping_mul(2_654_435_761) >> 16) as f32 / 8192.0
}

/// The height of a post of a tile, as the shader reads it from the heights of the tile.
fn height_of(data: &TerrainData, level: u32, tile: [i32; 2], inside: [u32; 2]) -> f32 {
    let maps = &data.levels[level as usize][&tile];
    let code = maps.heights[(inside[1] * data.posts() + inside[0]) as usize];
    data.height_low + f32::from(code) * data.height_step
}

/// Checks every corner of the pieces of one view against the arithmetic of the pieces,
/// and gives how many corners it checked. Without an eye no post is moved between two
/// spacings, as in a map of the sun.
fn check(
    (context, pipeline): (&RenderContext, &(wgpu::RenderPipeline, wgpu::BindGroup)),
    (terrain, data): (&TerrainOnGpu, &TerrainData),
    (eye, detail): (Option<[f32; 2]>, Detail),
    chosen: &[Piece],
) -> usize {
    assert!(chosen.len() <= ROWS as usize, "{} pieces", chosen.len());
    let view = eye.map_or(TerrainView::SunMap(0), |_| TerrainView::Camera);
    let gpu = (&context.device, &context.queue);
    terrain.set_view(gpu, view, (eye, detail), None, chosen);
    let from_shader = placed(context, pipeline, terrain, view);
    // The arithmetic of the pieces has no view without an eye: a reach that nothing comes
    // near moves no post either.
    let unmoved = Detail {
        reach: 1e6,
        ..detail
    };
    let (eye, detail) = eye.map_or(([0.0; 2], unmoved), |eye| (eye, detail));
    let read = |level, tile, inside| height_of(data, level, tile, inside);
    // As the pieces are sent: the whole ones, then the quarters.
    let whole = chosen.iter().filter(|piece| !piece.quarter);
    let rows = whole.chain(chosen.iter().filter(|piece| piece.quarter));
    let mut checked = 0;
    for (row, piece) in rows.enumerate() {
        let cells = piece.cells(GRID);
        for index in (0..=cells).flat_map(|z| (0..=cells).map(move |x| [x, z])) {
            let expected = corner(terrain.tiles(), detail, piece, index, eye, read);
            let number = index[1] * (cells + 1) + index[0];
            let [x, y, z, drawn] = from_shader[row * WIDTH as usize + number as usize];
            assert!(drawn == 1.0, "corner {index:?} of {piece:?} was not drawn");
            let apart = Vec3::from(expected).distance(Vec3::new(x, y, z));
            assert!(
                apart < 1e-4,
                "corner {index:?} of {piece:?}: the shader has it at {:?}, the pieces at \
                 {expected:?}",
                [x, y, z]
            );
            checked += 1;
        }
    }
    checked
}

#[test]
fn req_rnd_161_the_shader_places_every_corner_where_the_arithmetic_of_the_pieces_does() {
    let Some(context) = crate::pass::test_context() else {
        return;
    };
    // Tiles of 16 cells: 4 m, 16 m and 64 m a side. The finest tile (3, 0) and the tile of
    // the next level both end at x = 16 m, where only the widest level goes on; the finest
    // tile (2, 1) ends inside the next level on every side.
    let data = ground(CELLS, &[&[[3, 0], [2, 1]], &[[0, 0]], &[[0, 0]]], rough);
    let made = TerrainOnGpu::new(&context.device, &context.queue, &data);
    let terrain = made.expect("a whole terrain");
    let detail = Detail {
        grid: GRID,
        reach: 0.0,
    };
    let (tiles, pipeline) = (terrain.tiles(), pipeline(&context.device));
    let all = |_: [f32; 3], _: [f32; 3]| true;
    let eyes = [
        [17.0, 2.0],
        [13.0, 3.5],
        [9.0, 7.0],
        [30.0, 30.0],
        [-4.0, 1.0],
    ];
    let for_eyes = eyes.map(|eye| (Some(eye), pieces(tiles, detail, eye, all)));
    let for_maps = [0, 1].map(|ring| (None, pieces_of_ring(tiles, detail, ring, all)));
    let (mut checked, mut two_wider) = (0, 0);
    for (eye, chosen) in for_eyes.into_iter().chain(for_maps) {
        let on_gpu = (&context, &pipeline);
        checked += check(on_gpu, (&terrain, &data), (eye, detail), &chosen);
        let ends_two_wider = |piece: &&Piece| piece.ends.contains(&2);
        two_wider += chosen.iter().filter(ends_two_wider).count();
    }
    assert!(checked > 5000, "{checked} corners");
    // Sides at which a level ends against one that is two levels wider were among them.
    assert!(two_wider > 0);
}
