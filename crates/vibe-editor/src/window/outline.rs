//! The line around the silhouette of the selection (REQ-EDITOR-071, criterion 3;
//! REQ-EDITOR-240; ADR-0096).
//!
//! The selected meshes' depth is the mask. Eight passes, in `outline.wgsl`: which tiles of
//! 8 by 8 pixels have the mask, and which are within the radius of those; the offset to the
//! nearest pixel of the mask along each row, then along the columns (the exact distance up
//! to a radius); which tiles have pixels far from the mask, and which are within the radius
//! of those; the distance along each row to the pixels far from the mask; and the line,
//! which takes that distance along the columns. The passes over pixels stop at once in the
//! tiles that nothing is near, which is most of the picture.

use crate::shell::SELECTION_COLOUR;

/// The width of the line in points.
const WIDTH: f32 = 2.0;
/// The radius in points with which the mask is closed: gaps up to twice as wide, such as
/// those between the bars of a gate, count as inside and get no line.
const CLOSING: f32 = 12.0;
/// How opaque the line is where the selection is hidden behind something else.
const HIDDEN: f32 = 0.35;
/// The largest radius in pixels, which the offsets of 8 bits hold.
const MOST_PIXELS: f32 = 100.0;

/// The formats of the textures between the passes: an offset along a row, and the offset
/// to the nearest pixel of the mask.
const ROW_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::R8Sint;
const OFFSET_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rg8Sint;
/// The format of the tiles' flags.
const TILE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::R8Uint;
/// The side of a tile in pixels, as `TILE` in `outline.wgsl`.
const TILE: u32 = 8;

/// What the shader is given, as `Outline` in `outline.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct OutlineUniform {
    colour: [f32; 4],
    sizes: [f32; 4],
}

impl OutlineUniform {
    /// The line at `scale` pixels to a point.
    fn new(scale: f32) -> Self {
        // The picture is in an sRGB texture, so the shader gives linear light.
        let [r, g, b, _] = egui::Rgba::from(SELECTION_COLOUR).to_array();
        let width = (WIDTH * scale).max(1.0);
        let radius = (CLOSING * scale)
            .round()
            .clamp(width.ceil() + 1.0, MOST_PIXELS);
        Self {
            colour: [r, g, b, HIDDEN],
            sizes: [width, radius, 0.0, 0.0],
        }
    }
}

/// The textures between the passes: those of the tiles, and those at the size of the
/// picture.
struct Between {
    size: [u32; 2],
    tiles: wgpu::TextureView,
    near_tiles: wgpu::TextureView,
    away_tiles: wgpu::TextureView,
    near_away_tiles: wgpu::TextureView,
    rows: wgpu::TextureView,
    nearest: wgpu::TextureView,
    away: wgpu::TextureView,
}

impl Between {
    fn new(device: &wgpu::Device, size: [u32; 2]) -> Self {
        let tiled = size.map(|side| side.div_ceil(TILE));
        let make = |label, format, size: [u32; 2]| {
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
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
                texture_binding_view_dimension: None,
            });
            texture.create_view(&wgpu::TextureViewDescriptor::default())
        };
        Self {
            size,
            tiles: make("Outline Tiles", TILE_FORMAT, tiled),
            near_tiles: make("Outline Near Tiles", TILE_FORMAT, tiled),
            away_tiles: make("Outline Away Tiles", TILE_FORMAT, tiled),
            near_away_tiles: make("Outline Near Away Tiles", TILE_FORMAT, tiled),
            rows: make("Outline Rows", ROW_FORMAT, size),
            nearest: make("Outline Nearest", OFFSET_FORMAT, size),
            away: make("Outline Away", ROW_FORMAT, size),
        }
    }
}

impl Between {
    /// What each pass reads, by its binding in `outline.wgsl`.
    fn inputs<'a>(
        &'a self,
        uniform: &'a wgpu::Buffer,
        targets: &OutlineTargets<'a>,
    ) -> [Vec<(u32, wgpu::BindingResource<'a>)>; 8] {
        let texture = wgpu::BindingResource::TextureView;
        // The uniform, for the passes that use it.
        let sizes = || (0, uniform.as_entire_binding());
        let shape = || (1, texture(targets.shape));
        let nearest = || (4, texture(&self.nearest));
        let near = || (7, texture(&self.near_tiles));
        let near_away = || (8, texture(&self.near_away_tiles));
        [
            vec![shape()],
            vec![sizes(), (6, texture(&self.tiles))],
            vec![sizes(), shape(), near()],
            vec![sizes(), (3, texture(&self.rows)), near()],
            vec![sizes(), nearest()],
            vec![sizes(), (6, texture(&self.away_tiles))],
            vec![sizes(), nearest(), near(), near_away()],
            vec![
                sizes(),
                shape(),
                (2, texture(targets.scene)),
                nearest(),
                (5, texture(&self.away)),
                near(),
                near_away(),
            ],
        ]
    }

    /// What each pass writes: the last one, the line, into the picture `color`.
    fn outputs<'a>(&'a self, color: &'a wgpu::TextureView) -> [&'a wgpu::TextureView; 8] {
        [
            &self.tiles,
            &self.near_tiles,
            &self.rows,
            &self.nearest,
            &self.away_tiles,
            &self.near_away_tiles,
            &self.away,
            color,
        ]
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

/// Draws one line around the silhouette of the selection.
pub(super) struct OutlineRenderer {
    /// The passes, in order.
    pipelines: [wgpu::RenderPipeline; 8],
    uniform: wgpu::Buffer,
    between: Option<Between>,
}

impl OutlineRenderer {
    /// Creates the pipelines for pictures of the format `format`.
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let module = device.create_shader_module(wgpu::include_wgsl!("outline.wgsl"));
        let line = wgpu::ColorTargetState {
            format,
            blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
            write_mask: wgpu::ColorWrites::ALL,
        };
        let pipelines = [
            ("fs_tiles", TILE_FORMAT.into()),
            ("fs_near_tiles", TILE_FORMAT.into()),
            ("fs_rows", ROW_FORMAT.into()),
            ("fs_nearest", OFFSET_FORMAT.into()),
            ("fs_away_tiles", TILE_FORMAT.into()),
            ("fs_near_tiles", TILE_FORMAT.into()),
            ("fs_away", ROW_FORMAT.into()),
            ("fs_line", line),
        ]
        .map(|(entry, target)| create_pipeline(device, &module, entry, target));
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Outline"),
            size: std::mem::size_of::<OutlineUniform>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self {
            pipelines,
            uniform,
            between: None,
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
        queue.write_buffer(
            &self.uniform,
            0,
            bytemuck::bytes_of(&OutlineUniform::new(scale)),
        );
        if self.between.as_ref().is_none_or(|b| b.size != targets.size) {
            self.between = Some(Between::new(device, targets.size));
        }
        let Some(between) = &self.between else {
            return;
        };
        let inputs = between.inputs(&self.uniform, targets);
        let outputs = between.outputs(targets.color);
        let passes = self.pipelines.iter().zip(&inputs).zip(outputs);
        for (index, ((pipeline, inputs), output)) in passes.enumerate() {
            let group = bind_group(device, pipeline, inputs);
            // The line goes over the picture; every pixel of the others is written.
            let load = if index == outputs.len() - 1 {
                wgpu::LoadOp::Load
            } else {
                wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT)
            };
            run_pass(encoder, pipeline, &group, output, load);
        }
    }
}

/// The bind group of `inputs` for the pass of `pipeline`.
fn bind_group(
    device: &wgpu::Device,
    pipeline: &wgpu::RenderPipeline,
    inputs: &[(u32, wgpu::BindingResource<'_>)],
) -> wgpu::BindGroup {
    let entries: Vec<_> = inputs
        .iter()
        .map(|(binding, resource)| wgpu::BindGroupEntry {
            binding: *binding,
            resource: resource.clone(),
        })
        .collect();
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("Outline"),
        layout: &pipeline.get_bind_group_layout(0),
        entries: &entries,
    })
}

/// One pass over the picture into `output`.
fn run_pass(
    encoder: &mut wgpu::CommandEncoder,
    pipeline: &wgpu::RenderPipeline,
    group: &wgpu::BindGroup,
    output: &wgpu::TextureView,
    load: wgpu::LoadOp<wgpu::Color>,
) {
    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("Outline Pass"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: output,
            resolve_target: None,
            ops: wgpu::Operations {
                load,
                store: wgpu::StoreOp::Store,
            },
            depth_slice: None,
        })],
        ..Default::default()
    });
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, group, &[]);
    pass.draw(0..3, 0..1);
}

/// A pipeline of one triangle over the picture with the fragment shader `entry`. Its layout
/// is the one that the shader's entry uses.
fn create_pipeline(
    device: &wgpu::Device,
    module: &wgpu::ShaderModule,
    entry: &str,
    target: wgpu::ColorTargetState,
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(entry),
        layout: None,
        vertex: wgpu::VertexState {
            module,
            entry_point: Some("vs_main"),
            buffers: &[],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some(entry),
            targets: &[Some(target)],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    })
}
