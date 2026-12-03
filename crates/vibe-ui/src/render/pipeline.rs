//! 2D UI rendering pipeline.

use std::mem;

use bytemuck::{Pod, Zeroable};
use wgpu::util::DeviceExt;
use wgpu::{
    BindGroup, BindGroupLayout, Buffer, Device, Queue, RenderPass, RenderPipeline, TextureFormat,
};

use crate::draw::{DrawCommand, DrawList};
use crate::widget::Rect;

/// Shader source included at compile time.
const UI_SHADER: &str = include_str!("shaders/ui.wgsl");

/// Maximum number of vertices per batch.
const MAX_VERTICES: usize = 65536;

/// Maximum number of indices per batch.
const MAX_INDICES: usize = MAX_VERTICES * 6 / 4; // Assuming quads

/// Vertex data for UI rendering.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct UiVertex {
    /// Position in screen space (pixels).
    pub position: [f32; 2],
    /// Texture coordinates (0-1).
    pub uv: [f32; 2],
    /// RGBA color.
    pub color: [f32; 4],
    /// Rectangle position (for SDF).
    pub rect_pos: [f32; 2],
    /// Rectangle size (for SDF).
    pub rect_size: [f32; 2],
    /// Corner radius for rounded rectangles.
    pub corner_radius: f32,
    /// Border width (0 = filled).
    pub border_width: f32,
}

impl UiVertex {
    /// Vertex buffer layout descriptor.
    #[must_use]
    pub fn desc() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: mem::size_of::<UiVertex>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &[
                // position
                wgpu::VertexAttribute {
                    offset: 0,
                    shader_location: 0,
                    format: wgpu::VertexFormat::Float32x2,
                },
                // uv
                wgpu::VertexAttribute {
                    offset: 8,
                    shader_location: 1,
                    format: wgpu::VertexFormat::Float32x2,
                },
                // color
                wgpu::VertexAttribute {
                    offset: 16,
                    shader_location: 2,
                    format: wgpu::VertexFormat::Float32x4,
                },
                // rect_pos
                wgpu::VertexAttribute {
                    offset: 32,
                    shader_location: 3,
                    format: wgpu::VertexFormat::Float32x2,
                },
                // rect_size
                wgpu::VertexAttribute {
                    offset: 40,
                    shader_location: 4,
                    format: wgpu::VertexFormat::Float32x2,
                },
                // corner_radius
                wgpu::VertexAttribute {
                    offset: 48,
                    shader_location: 5,
                    format: wgpu::VertexFormat::Float32,
                },
                // border_width
                wgpu::VertexAttribute {
                    offset: 52,
                    shader_location: 6,
                    format: wgpu::VertexFormat::Float32,
                },
            ],
        }
    }
}

/// Global uniform data.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
struct Globals {
    screen_size: [f32; 2],
    _padding: [f32; 2],
}

/// The main UI rendering pipeline.
pub struct UiPipeline {
    /// Render pipeline.
    pipeline: RenderPipeline,

    /// Bind group layout.
    #[allow(dead_code)] // Kept alive for wgpu resource lifetime
    bind_group_layout: BindGroupLayout,

    /// Global uniform buffer.
    globals_buffer: Buffer,

    /// Globals bind group.
    globals_bind_group: BindGroup,

    /// Vertex buffer.
    vertex_buffer: Buffer,

    /// Index buffer.
    index_buffer: Buffer,

    /// Current screen size (logical pixels for coordinate transform).
    screen_size: [f32; 2],

    /// Physical screen size (for scissor rects on `HiDPI` displays).
    physical_size: [u32; 2],

    /// Vertices for current frame.
    vertices: Vec<UiVertex>,

    /// Indices for current frame.
    indices: Vec<u32>,

    /// Batches to render.
    batches: Vec<DrawBatch>,
}

/// A batch of draw commands.
#[derive(Debug)]
struct DrawBatch {
    /// Starting index in the index buffer.
    index_start: u32,
    /// Number of indices to draw.
    index_count: u32,
    /// Scissor rectangle (if any).
    scissor: Option<Rect>,
}

impl UiPipeline {
    /// Creates a new UI pipeline.
    #[must_use]
    pub fn new(device: &Device, format: TextureFormat) -> Self {
        // Create shader module
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("UI Shader"),
            source: wgpu::ShaderSource::Wgsl(UI_SHADER.into()),
        });

        // Create bind group layout
        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("UI Bind Group Layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });

        // Create pipeline layout
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("UI Pipeline Layout"),
            bind_group_layouts: &[Some(&bind_group_layout)],
            immediate_size: 0,
        });

        // Create render pipeline
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("UI Render Pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[Some(UiVertex::desc())],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: None,
                unclipped_depth: false,
                polygon_mode: wgpu::PolygonMode::Fill,
                conservative: false,
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });

        // Create globals buffer
        let globals = Globals {
            screen_size: [800.0, 600.0],
            _padding: [0.0, 0.0],
        };

        let globals_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("UI Globals Buffer"),
            contents: bytemuck::cast_slice(&[globals]),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });

        // Create bind group
        let globals_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("UI Globals Bind Group"),
            layout: &bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: globals_buffer.as_entire_binding(),
            }],
        });

        // Create vertex buffer
        let vertex_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("UI Vertex Buffer"),
            size: (MAX_VERTICES * mem::size_of::<UiVertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        // Create index buffer
        let index_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("UI Index Buffer"),
            size: (MAX_INDICES * mem::size_of::<u32>()) as u64,
            usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        Self {
            pipeline,
            bind_group_layout,
            globals_buffer,
            globals_bind_group,
            vertex_buffer,
            index_buffer,
            screen_size: [800.0, 600.0],
            physical_size: [800, 600],
            vertices: Vec::with_capacity(MAX_VERTICES),
            indices: Vec::with_capacity(MAX_INDICES),
            batches: Vec::new(),
        }
    }

    /// Updates the screen size (in logical pixels for coordinate transform).
    pub fn set_screen_size(&mut self, width: f32, height: f32) {
        self.screen_size = [width, height];
    }

    /// Updates the physical screen size (for scissor rects).
    pub fn set_physical_size(&mut self, width: u32, height: u32) {
        self.physical_size = [width, height];
    }

    /// Prepares the draw list for rendering.
    pub fn prepare(&mut self, _device: &Device, queue: &Queue, draw_list: &DrawList) {
        self.vertices.clear();
        self.indices.clear();
        self.batches.clear();

        // Update globals
        let globals = Globals {
            screen_size: self.screen_size,
            _padding: [0.0, 0.0],
        };
        queue.write_buffer(&self.globals_buffer, 0, bytemuck::cast_slice(&[globals]));

        // Track current scissor state
        let mut current_scissor: Option<Rect> = None;
        let mut batch_start_index = 0u32;

        for command in &draw_list.commands {
            match command {
                DrawCommand::Rect {
                    rect,
                    color,
                    corner_radius,
                } => {
                    self.add_rect(*rect, color.to_array(), *corner_radius, 0.0);
                }

                DrawCommand::RectOutline {
                    rect,
                    color,
                    thickness,
                    corner_radius,
                } => {
                    self.add_rect(*rect, color.to_array(), *corner_radius, *thickness);
                }

                DrawCommand::Text { .. } => {
                    // Text rendering handled separately by TextRenderer
                    // For now, skip
                }

                DrawCommand::Image { .. } => {
                    // Image rendering requires texture support
                    // For now, skip
                }

                DrawCommand::PushClip(rect) => {
                    // Flush current batch before changing scissor
                    let index_count = self.indices.len() as u32 - batch_start_index;
                    if index_count > 0 {
                        self.batches.push(DrawBatch {
                            index_start: batch_start_index,
                            index_count,
                            scissor: current_scissor,
                        });
                        batch_start_index = self.indices.len() as u32;
                    }
                    current_scissor = Some(*rect);
                }

                DrawCommand::PopClip => {
                    // Flush current batch before changing scissor
                    let index_count = self.indices.len() as u32 - batch_start_index;
                    if index_count > 0 {
                        self.batches.push(DrawBatch {
                            index_start: batch_start_index,
                            index_count,
                            scissor: current_scissor,
                        });
                        batch_start_index = self.indices.len() as u32;
                    }
                    current_scissor = None;
                }
            }
        }

        // Final batch
        let index_count = self.indices.len() as u32 - batch_start_index;
        if index_count > 0 {
            self.batches.push(DrawBatch {
                index_start: batch_start_index,
                index_count,
                scissor: current_scissor,
            });
        }

        // Upload vertices and indices
        if !self.vertices.is_empty() {
            queue.write_buffer(&self.vertex_buffer, 0, bytemuck::cast_slice(&self.vertices));
        }
        if !self.indices.is_empty() {
            queue.write_buffer(&self.index_buffer, 0, bytemuck::cast_slice(&self.indices));
        }
    }

    /// Adds a rectangle (filled or outline) to the vertex/index buffers.
    fn add_rect(&mut self, rect: Rect, color: [f32; 4], corner_radius: f32, border_width: f32) {
        let base_vertex = self.vertices.len() as u32;

        // Four vertices for a quad
        let positions = [
            [rect.x, rect.y],                            // Top-left
            [rect.x + rect.width, rect.y],               // Top-right
            [rect.x + rect.width, rect.y + rect.height], // Bottom-right
            [rect.x, rect.y + rect.height],              // Bottom-left
        ];

        let uvs = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];

        for i in 0..4 {
            self.vertices.push(UiVertex {
                position: positions[i],
                uv: uvs[i],
                color,
                rect_pos: [rect.x, rect.y],
                rect_size: [rect.width, rect.height],
                corner_radius,
                border_width,
            });
        }

        // Two triangles for the quad
        self.indices.extend_from_slice(&[
            base_vertex,
            base_vertex + 1,
            base_vertex + 2,
            base_vertex,
            base_vertex + 2,
            base_vertex + 3,
        ]);
    }

    /// Renders the prepared UI.
    pub fn render<'a>(&'a self, pass: &mut RenderPass<'a>) {
        if self.batches.is_empty() {
            return;
        }

        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.globals_bind_group, &[]);
        pass.set_vertex_buffer(0, self.vertex_buffer.slice(..));
        pass.set_index_buffer(self.index_buffer.slice(..), wgpu::IndexFormat::Uint32);

        for batch in &self.batches {
            // Set scissor if needed
            if let Some(scissor) = &batch.scissor {
                pass.set_scissor_rect(
                    scissor.x as u32,
                    scissor.y as u32,
                    scissor.width as u32,
                    scissor.height as u32,
                );
            } else {
                // Reset scissor to full screen (using physical pixels for HiDPI)
                pass.set_scissor_rect(0, 0, self.physical_size[0], self.physical_size[1]);
            }

            pass.draw_indexed(
                batch.index_start..(batch.index_start + batch.index_count),
                0,
                0..1,
            );
        }
    }

    /// Returns the number of vertices in the current frame.
    #[must_use]
    pub fn vertex_count(&self) -> usize {
        self.vertices.len()
    }

    /// Returns the number of indices in the current frame.
    #[must_use]
    pub fn index_count(&self) -> usize {
        self.indices.len()
    }

    /// Returns the number of batches in the current frame.
    #[must_use]
    pub fn batch_count(&self) -> usize {
        self.batches.len()
    }
}
