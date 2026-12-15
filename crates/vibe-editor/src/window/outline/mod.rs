//! The line around the silhouette of the selection (REQ-EDITOR-071, criterion 3;
//! REQ-EDITOR-240; ADR-0096).
//!
//! The selected meshes' depth is the mask. Compute passes over tiles of 8 by 8 pixels, in
//! `tiles.wgsl`, flag the tiles that have the mask and those within the radius of it, and
//! list the tiles near it that are not wholly in it. Only the tiles of that list are worked
//! out: the offset to the nearest pixel of the mask along each row, then along the columns
//! (the exact distance up to a radius), and, for the tiles near a pixel far from the mask,
//! the distance along each row to such pixels. The line, in `line.wgsl`, is drawn over
//! those tiles alone, with an indirect draw.

mod buffers;

use buffers::{Buffers, DISPATCH_A, DISPATCH_B, DISPATCH_PIXELS, DRAW};

use crate::shell::SELECTION_COLOUR;

/// The width of the line in points.
const WIDTH: f32 = 2.0;
/// The radius in points with which the mask is closed: gaps up to twice as wide, such as
/// those between the bars of a gate, count as inside and get no line.
const CLOSING: f32 = 12.0;
/// How opaque the line is where the selection is hidden behind something else.
const HIDDEN: f32 = 0.35;
/// The largest radius in cells, as `MOST` in `common.wgsl`: it sets the size of the strips
/// that the workgroups keep in shared memory.
const MOST_CELLS: f32 = 40.0;
/// The largest side of a cell in pixels.
const MOST_FACTOR: f32 = 3.0;
/// How far in pixels the line pass looks for the mask at most, as the block of `cs_line`
/// keeps room for.
const MOST_REACH: f32 = 8.0;
/// How many pixels the distance read between the cells may put the closed shape's edge
/// further out than the mask's own pixels do, where the two meet: the cells' mask reaches
/// up to a pixel further out.
const CELL_MARGIN: f32 = 1.0;
/// At and below what distance out a pixel is in the closed shape, with cells of more than a
/// pixel: between the -0.5 of a pixel in a closed gap and the 0 of a pixel outside the mask in
/// a cell that holds some of it.
const INSIDE: f32 = -0.25;

/// What the shaders are given, as `Outline` in `common.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct OutlineUniform {
    colour: [f32; 4],
    sizes: [f32; 4],
    grid: [f32; 4],
}

/// The side in pixels of the cells on which the closing is worked out at `scale` pixels to a
/// point: about a point.
fn cell_factor(scale: f32) -> u32 {
    scale.round().clamp(1.0, MOST_FACTOR) as u32
}

impl OutlineUniform {
    /// The line at `scale` pixels to a point, over `tiles` tiles across and down.
    fn new(scale: f32, tiles: [u32; 2]) -> Self {
        // The picture is in an sRGB texture, so the shader gives linear light.
        let [r, g, b, _] = egui::Rgba::from(SELECTION_COLOUR).to_array();
        let factor = cell_factor(scale) as f32;
        let width = (WIDTH * scale).max(1.0);
        let radius = (CLOSING * scale / factor).round().clamp(2.0, MOST_CELLS);
        let reach = (width.ceil() + 1.0).min(MOST_REACH);
        let (margin, inside) = if factor > 1.0 {
            (CELL_MARGIN, INSIDE)
        } else {
            (0.0, 0.0)
        };
        let [across, down] = tiles.map(|count| count as f32);
        Self {
            colour: [r, g, b, HIDDEN],
            sizes: [width, radius, across, down],
            grid: [factor, reach, margin, inside],
        }
    }
}

/// The depth textures that the line is drawn from, and the picture that it is drawn into,
/// all of one size.
pub(super) struct OutlineTargets<'a> {
    /// The depth of the selected meshes alone: the mask.
    pub shape: &'a wgpu::TextureView,
    /// The depth of the whole scene.
    pub scene: &'a wgpu::TextureView,
    pub color: &'a wgpu::TextureView,
    pub size: [u32; 2],
}

/// How many workgroups a compute pass is dispatched with.
#[derive(Clone, Copy)]
enum Dispatch {
    /// One for each tile.
    Tiles,
    /// One thread for each tile, 64 to a workgroup.
    TileThreads,
    /// One.
    Once,
    /// As many as the arguments at this offset of the lists say.
    Listed(u64),
}

impl Dispatch {
    /// Dispatches the pass that `pass` has set up.
    fn run(self, pass: &mut wgpu::ComputePass<'_>, buffers: &Buffers) {
        match self {
            Self::Tiles => pass.dispatch_workgroups(buffers.tiles[0], buffers.tiles[1], 1),
            Self::TileThreads => pass.dispatch_workgroups(buffers.tile_count().div_ceil(64), 1, 1),
            Self::Once => pass.dispatch_workgroups(1, 1, 1),
            Self::Listed(offset) => pass.dispatch_workgroups_indirect(&buffers.lists, offset),
        }
    }
}

/// The compute passes in order: their entry in `tiles.wgsl`, how they are dispatched, and
/// the bindings that they use.
const PASSES: [(&str, Dispatch, &[u32]); 10] = [
    ("cs_classify", Dispatch::Tiles, &[0, 1, 6, 18]),
    ("cs_near", Dispatch::TileThreads, &[0, 6, 7, 8]),
    ("cs_arguments_a", Dispatch::Once, &[7, 8]),
    ("cs_rows", Dispatch::Listed(DISPATCH_A), &[0, 1, 10, 14, 19]),
    (
        "cs_nearest",
        Dispatch::Listed(DISPATCH_A),
        &[0, 1, 3, 6, 11, 14],
    ),
    ("cs_near_away", Dispatch::TileThreads, &[0, 6, 7, 9]),
    ("cs_arguments_b", Dispatch::Once, &[0, 7, 9]),
    (
        "cs_away",
        Dispatch::Listed(DISPATCH_B),
        &[0, 1, 4, 6, 12, 15],
    ),
    (
        "cs_closing",
        Dispatch::Listed(DISPATCH_B),
        &[0, 1, 5, 6, 15, 17],
    ),
    (
        "cs_line",
        Dispatch::Listed(DISPATCH_PIXELS),
        &[0, 1, 2, 4, 6, 13, 15, 16],
    ),
];
/// The bindings of the pass that draws the line.
const LINE: &[u32] = &[0, 13, 15];

/// Draws one line around the silhouette of the selection.
pub(super) struct OutlineRenderer {
    passes: Vec<wgpu::ComputePipeline>,
    line: wgpu::RenderPipeline,
    uniform: wgpu::Buffer,
    buffers: Option<Buffers>,
    /// The bind groups of the passes and of the line, and the depth textures they hold.
    groups: Option<Groups>,
}

/// The bind groups of the passes, in order, then that of the line, for the depth textures
/// `shape` and `scene` and the buffers of one size.
struct Groups {
    shape: wgpu::TextureView,
    scene: wgpu::TextureView,
    groups: Vec<wgpu::BindGroup>,
}

impl OutlineRenderer {
    /// Creates the pipelines for pictures of the format `format`.
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let common = include_str!("common.wgsl");
        let tiles = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Outline Tiles Shader"),
            source: wgpu::ShaderSource::Wgsl(
                [
                    common,
                    include_str!("tiles.wgsl"),
                    include_str!("pixels.wgsl"),
                ]
                .concat()
                .into(),
            ),
        });
        let line = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Outline Line Shader"),
            source: wgpu::ShaderSource::Wgsl([common, include_str!("line.wgsl")].concat().into()),
        });
        let passes = PASSES
            .iter()
            .map(|(entry, _, _)| {
                device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                    label: Some(entry),
                    layout: None,
                    module: &tiles,
                    entry_point: Some(entry),
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                    cache: None,
                })
            })
            .collect();
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Outline"),
            size: std::mem::size_of::<OutlineUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            passes,
            line: create_line_pipeline(device, &line, format),
            uniform,
            buffers: None,
            groups: None,
        }
    }

    /// Draws the line around what `targets.shape` has a depth for into `targets.color`, at
    /// `scale` pixels to a point.
    pub fn draw(
        &mut self,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        encoder: &mut wgpu::CommandEncoder,
        targets: &OutlineTargets<'_>,
        scale: f32,
    ) {
        let size = (targets.size, cell_factor(scale));
        if self.buffers.as_ref().is_none_or(|b| b.size != size) {
            self.buffers = Some(Buffers::new(device, size.0, size.1));
            self.groups = None;
        }
        let Some(buffers) = &self.buffers else {
            return;
        };
        let uniform = OutlineUniform::new(scale, buffers.tiles);
        queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&uniform));
        buffers.clear(queue);
        let fresh = self
            .groups
            .as_ref()
            .is_some_and(|groups| groups.shape == *targets.shape && groups.scene == *targets.scene);
        if !fresh {
            self.groups = Some(self.make_groups(device, buffers, targets));
        }
        let (Some(groups), Some(buffers)) = (&self.groups, &self.buffers) else {
            return;
        };
        self.encode(encoder, buffers, &groups.groups, targets.color);
    }

    /// Draws the line of the last [`Self::draw`] again into `color`, without working it out:
    /// for a picture in which nothing that it depends on changed. Draws nothing before the
    /// first.
    pub fn redraw(&self, encoder: &mut wgpu::CommandEncoder, color: &wgpu::TextureView) {
        let (Some(groups), Some(buffers)) = (&self.groups, &self.buffers) else {
            return;
        };
        draw_line(
            encoder,
            &self.line,
            &groups.groups[PASSES.len()],
            buffers,
            color,
        );
    }

    /// The bind groups of the passes and of the line.
    fn make_groups(
        &self,
        device: &wgpu::Device,
        buffers: &Buffers,
        targets: &OutlineTargets<'_>,
    ) -> Groups {
        let resource = |binding| self.resource(buffers, targets, binding);
        let layouts = self.passes.iter().map(|pass| pass.get_bind_group_layout(0));
        let bindings = PASSES.iter().map(|(_, _, bindings)| *bindings);
        let mut groups: Vec<_> = layouts
            .zip(bindings)
            .map(|(layout, bindings)| bind_group(device, &layout, bindings, &resource))
            .collect();
        let layout = self.line.get_bind_group_layout(0);
        groups.push(bind_group(device, &layout, LINE, &resource));
        Groups {
            shape: targets.shape.clone(),
            scene: targets.scene.clone(),
            groups,
        }
    }

    /// The passes over the tiles, then the line over `color`.
    fn encode(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        buffers: &Buffers,
        groups: &[wgpu::BindGroup],
        color: &wgpu::TextureView,
    ) {
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("Outline Tiles"),
                timestamp_writes: None,
            });
            let passes = self.passes.iter().zip(PASSES).zip(groups);
            for ((pipeline, (_, dispatch, _)), group) in passes {
                pass.set_pipeline(pipeline);
                pass.set_bind_group(0, group, &[]);
                dispatch.run(&mut pass, buffers);
            }
        }
        draw_line(encoder, &self.line, &groups[PASSES.len()], buffers, color);
    }

    /// What the binding `binding` of the shaders is.
    fn resource<'a>(
        &'a self,
        buffers: &'a Buffers,
        targets: &OutlineTargets<'a>,
        binding: u32,
    ) -> wgpu::BindingResource<'a> {
        let texture = wgpu::BindingResource::TextureView;
        match binding {
            0 => self.uniform.as_entire_binding(),
            1 => texture(targets.shape),
            2 => texture(targets.scene),
            3 | 10 => texture(&buffers.rows),
            4 | 11 => texture(&buffers.nearest),
            5 | 12 => texture(&buffers.away),
            6 => buffers.flags.as_entire_binding(),
            7 => buffers.lists.as_entire_binding(),
            8 | 14 => buffers.list_a.as_entire_binding(),
            13 => texture(&buffers.line),
            16 | 17 => texture(&buffers.closing),
            18 | 19 => texture(&buffers.cell_mask),
            _ => buffers.list_b.as_entire_binding(),
        }
    }
}

/// The line over the tiles of list B, blended into `color` with an indirect draw.
fn draw_line(
    encoder: &mut wgpu::CommandEncoder,
    pipeline: &wgpu::RenderPipeline,
    group: &wgpu::BindGroup,
    buffers: &Buffers,
    color: &wgpu::TextureView,
) {
    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("Outline Line"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: color,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Load,
                store: wgpu::StoreOp::Store,
            },
            depth_slice: None,
        })],
        ..Default::default()
    });
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, group, &[]);
    pass.draw_indirect(&buffers.lists, DRAW);
}

/// The bind group of `bindings` with `layout`.
fn bind_group<'a>(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    bindings: &[u32],
    resource: &impl Fn(u32) -> wgpu::BindingResource<'a>,
) -> wgpu::BindGroup {
    let entries: Vec<_> = bindings
        .iter()
        .map(|binding| wgpu::BindGroupEntry {
            binding: *binding,
            resource: resource(*binding),
        })
        .collect();
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("Outline"),
        layout,
        entries: &entries,
    })
}

/// The pipeline of the line: a square for each tile of a list, drawn over the picture.
fn create_line_pipeline(
    device: &wgpu::Device,
    module: &wgpu::ShaderModule,
    format: wgpu::TextureFormat,
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("Outline Line"),
        layout: None,
        vertex: wgpu::VertexState {
            module,
            entry_point: Some("vs_tile"),
            buffers: &[],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some("fs_line"),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    })
}

#[cfg(test)]
mod tests {
    use super::buffers::TILE;

    /// The tiles and the largest radius are those of the shaders.
    #[test]
    fn req_editor_240_the_sizes_are_those_of_the_shaders() {
        let common = include_str!("common.wgsl");
        assert!(common.contains(&format!("const TILE: i32 = {TILE};")));
        assert!(common.contains(&format!("const MOST: i32 = {};", super::MOST_CELLS)));
    }
}
