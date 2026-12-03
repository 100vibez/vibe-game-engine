//! Grid renderer for the 3D viewport.
//!
//! Renders an XZ plane grid with major and minor lines, and colored axis lines.

#![allow(dead_code)]

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};
use wgpu::util::DeviceExt;

/// Grid boundary size (half-extent in each direction).
const GRID_SIZE: i32 = 50;

/// Distance from edge where fading begins (in grid units).
const FADE_DISTANCE: f32 = 5.0;

/// Margin inside the grid boundary to prevent edge artifacts.
/// Lines will stop this many units before the grid boundary.
const EDGE_MARGIN: f32 = 0.5;

/// Vertex for line rendering (position + color).
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct LineVertex {
    pub position: [f32; 3],
    pub color: [f32; 4],
}

impl LineVertex {
    pub fn new(position: Vec3, color: [f32; 4]) -> Self {
        Self {
            position: position.to_array(),
            color,
        }
    }

    /// Creates a new vertex with alpha fading applied based on distance from grid edge.
    ///
    /// The `effective_boundary` is the actual visual boundary of the grid (`grid_size` - margin).
    pub fn with_edge_fade(position: Vec3, mut color: [f32; 4], effective_boundary: f32) -> Self {
        // Calculate distance from effective edge for both X and Z
        let edge_dist_x = effective_boundary - position.x.abs();
        let edge_dist_z = effective_boundary - position.z.abs();
        let min_edge_dist = edge_dist_x.min(edge_dist_z);

        // Apply fade when within FADE_DISTANCE of edge
        if min_edge_dist < FADE_DISTANCE {
            let fade_factor = (min_edge_dist / FADE_DISTANCE).clamp(0.0, 1.0);
            // Smooth the fade using smoothstep-like curve
            let fade_factor = fade_factor * fade_factor * (3.0 - 2.0 * fade_factor);
            color[3] *= fade_factor;
        }

        Self {
            position: position.to_array(),
            color,
        }
    }

    pub fn desc() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<LineVertex>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &[
                // Position
                wgpu::VertexAttribute {
                    offset: 0,
                    shader_location: 0,
                    format: wgpu::VertexFormat::Float32x3,
                },
                // Color
                wgpu::VertexAttribute {
                    offset: std::mem::size_of::<[f32; 3]>() as wgpu::BufferAddress,
                    shader_location: 1,
                    format: wgpu::VertexFormat::Float32x4,
                },
            ],
        }
    }
}

/// Camera uniform for the grid shader.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct GridCameraUniform {
    pub view_proj: [[f32; 4]; 4],
}

impl GridCameraUniform {
    pub fn from_matrix(view_proj: Mat4) -> Self {
        Self {
            view_proj: view_proj.to_cols_array_2d(),
        }
    }
}

/// Grid renderer pipeline and resources.
pub struct GridRenderer {
    pipeline: wgpu::RenderPipeline,
    vertex_buffer: wgpu::Buffer,
    vertex_count: u32,
    camera_buffer: wgpu::Buffer,
    camera_bind_group: wgpu::BindGroup,
}

impl GridRenderer {
    /// Creates a new grid renderer.
    pub fn new(device: &wgpu::Device, surface_format: wgpu::TextureFormat) -> Self {
        // Create shader module
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Grid Shader"),
            source: wgpu::ShaderSource::Wgsl(GRID_SHADER.into()),
        });

        // Create camera bind group layout
        let camera_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Grid Camera Bind Group Layout"),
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

        // Create camera buffer
        let camera_uniform = GridCameraUniform::from_matrix(Mat4::IDENTITY);
        let camera_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Grid Camera Buffer"),
            contents: bytemuck::cast_slice(&[camera_uniform]),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });

        // Create camera bind group
        let camera_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Grid Camera Bind Group"),
            layout: &camera_bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: camera_buffer.as_entire_binding(),
            }],
        });

        // Create pipeline layout
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Grid Pipeline Layout"),
            bind_group_layouts: &[Some(&camera_bind_group_layout)],
            immediate_size: 0,
        });

        // Create render pipeline with line list topology
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Grid Render Pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[Some(LineVertex::desc())],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: surface_format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::LineList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: None,
                polygon_mode: wgpu::PolygonMode::Fill,
                unclipped_depth: false,
                conservative: false,
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState {
                count: 1,
                mask: !0,
                alpha_to_coverage_enabled: false,
            },
            multiview_mask: None,
            cache: None,
        });

        // Generate grid vertices
        let vertices = Self::generate_grid_vertices();
        let vertex_count = vertices.len() as u32;

        let vertex_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Grid Vertex Buffer"),
            contents: bytemuck::cast_slice(&vertices),
            usage: wgpu::BufferUsages::VERTEX,
        });

        Self {
            pipeline,
            vertex_buffer,
            vertex_count,
            camera_buffer,
            camera_bind_group,
        }
    }

    /// Generates grid vertices for an XZ plane with smooth edge fading.
    ///
    /// To achieve smooth fading at edges, lines are segmented with intermediate
    /// vertices at the fade boundary. This allows proper linear interpolation
    /// of alpha values along the line length.
    fn generate_grid_vertices() -> Vec<LineVertex> {
        let mut vertices = Vec::new();

        // Grid parameters
        let grid_size = GRID_SIZE;
        let grid_size_f = grid_size as f32;
        let major_interval = 10; // Major lines every 10 units

        // Effective boundary (where lines actually stop, inside the full grid size)
        let effective_boundary = grid_size_f - EDGE_MARGIN;

        // Colors
        let minor_color = [0.3, 0.3, 0.3, 0.5]; // Gray for minor lines
        let major_color = [0.5, 0.5, 0.5, 0.7]; // Lighter gray for major lines
        let x_axis_color = [0.9, 0.2, 0.2, 1.0]; // Red for X axis
        let z_axis_color = [0.2, 0.4, 0.9, 1.0]; // Blue for Z axis

        // Generate grid lines parallel to X axis (varying Z)
        // Skip outermost lines that would be at or beyond effective boundary
        for z in (-grid_size + 1)..grid_size {
            let z_f = z as f32;

            // Skip lines too close to the Z boundary
            if z_f.abs() >= effective_boundary {
                continue;
            }

            // Skip the axis line for now, we'll draw it separately
            if z == 0 {
                continue;
            }

            let color = if z % major_interval == 0 {
                major_color
            } else {
                minor_color
            };

            // Add line with intermediate fade points
            Self::add_line_with_fade(
                &mut vertices,
                Vec3::new(-effective_boundary, 0.0, z_f),
                Vec3::new(effective_boundary, 0.0, z_f),
                color,
                effective_boundary,
            );
        }

        // Generate grid lines parallel to Z axis (varying X)
        // Skip outermost lines that would be at or beyond effective boundary
        for x in (-grid_size + 1)..grid_size {
            let x_f = x as f32;

            // Skip lines too close to the X boundary
            if x_f.abs() >= effective_boundary {
                continue;
            }

            // Skip the axis line for now, we'll draw it separately
            if x == 0 {
                continue;
            }

            let color = if x % major_interval == 0 {
                major_color
            } else {
                minor_color
            };

            // Add line with intermediate fade points
            Self::add_line_with_fade(
                &mut vertices,
                Vec3::new(x_f, 0.0, -effective_boundary),
                Vec3::new(x_f, 0.0, effective_boundary),
                color,
                effective_boundary,
            );
        }

        // Draw axis lines last so they're on top
        // X axis (red) - with fade points
        Self::add_line_with_fade(
            &mut vertices,
            Vec3::new(-effective_boundary, 0.0, 0.0),
            Vec3::new(effective_boundary, 0.0, 0.0),
            x_axis_color,
            effective_boundary,
        );

        // Z axis (blue) - with fade points
        Self::add_line_with_fade(
            &mut vertices,
            Vec3::new(0.0, 0.0, -effective_boundary),
            Vec3::new(0.0, 0.0, effective_boundary),
            z_axis_color,
            effective_boundary,
        );

        vertices
    }

    /// Adds a line segment with intermediate vertices at fade boundaries.
    ///
    /// This creates multiple line segments to ensure smooth alpha fading:
    /// - Outer segments (in fade zone) have faded endpoints
    /// - Inner segment maintains full opacity
    fn add_line_with_fade(
        vertices: &mut Vec<LineVertex>,
        start: Vec3,
        end: Vec3,
        color: [f32; 4],
        effective_boundary: f32,
    ) {
        let direction = end - start;
        let length = direction.length();
        if length < 0.001 {
            return;
        }
        let dir_normalized = direction / length;

        // Determine the axis of the line (X or Z)
        let is_x_axis = dir_normalized.x.abs() > dir_normalized.z.abs();

        // Calculate inner boundary points (where fade begins)
        let fade_boundary = effective_boundary - FADE_DISTANCE;

        if is_x_axis {
            // Line runs along X axis
            let z = start.z;

            // Check if Z is in fade zone
            let z_in_fade = z.abs() > fade_boundary;

            // Calculate X fade points
            let inner_start_x = (-fade_boundary).max(start.x);
            let inner_end_x = fade_boundary.min(end.x);

            if z_in_fade || inner_start_x > start.x || inner_end_x < end.x {
                // Need segmented line for fade
                // Start -> fade_start -> fade_end -> End
                let fade_start = Vec3::new(inner_start_x, 0.0, z);
                let fade_end = Vec3::new(inner_end_x, 0.0, z);

                // Outer start segment (if exists)
                if start.x < inner_start_x {
                    vertices.push(LineVertex::with_edge_fade(start, color, effective_boundary));
                    vertices.push(LineVertex::with_edge_fade(
                        fade_start,
                        color,
                        effective_boundary,
                    ));
                }

                // Inner segment (full opacity, but may have Z fade)
                vertices.push(LineVertex::with_edge_fade(
                    fade_start,
                    color,
                    effective_boundary,
                ));
                vertices.push(LineVertex::with_edge_fade(
                    fade_end,
                    color,
                    effective_boundary,
                ));

                // Outer end segment (if exists)
                if end.x > inner_end_x {
                    vertices.push(LineVertex::with_edge_fade(
                        fade_end,
                        color,
                        effective_boundary,
                    ));
                    vertices.push(LineVertex::with_edge_fade(end, color, effective_boundary));
                }
            } else {
                // Simple line, no fade needed
                vertices.push(LineVertex::with_edge_fade(start, color, effective_boundary));
                vertices.push(LineVertex::with_edge_fade(end, color, effective_boundary));
            }
        } else {
            // Line runs along Z axis
            let x = start.x;

            // Check if X is in fade zone
            let x_in_fade = x.abs() > fade_boundary;

            // Calculate Z fade points
            let inner_start_z = (-fade_boundary).max(start.z);
            let inner_end_z = fade_boundary.min(end.z);

            if x_in_fade || inner_start_z > start.z || inner_end_z < end.z {
                // Need segmented line for fade
                let fade_start = Vec3::new(x, 0.0, inner_start_z);
                let fade_end = Vec3::new(x, 0.0, inner_end_z);

                // Outer start segment (if exists)
                if start.z < inner_start_z {
                    vertices.push(LineVertex::with_edge_fade(start, color, effective_boundary));
                    vertices.push(LineVertex::with_edge_fade(
                        fade_start,
                        color,
                        effective_boundary,
                    ));
                }

                // Inner segment (full opacity, but may have X fade)
                vertices.push(LineVertex::with_edge_fade(
                    fade_start,
                    color,
                    effective_boundary,
                ));
                vertices.push(LineVertex::with_edge_fade(
                    fade_end,
                    color,
                    effective_boundary,
                ));

                // Outer end segment (if exists)
                if end.z > inner_end_z {
                    vertices.push(LineVertex::with_edge_fade(
                        fade_end,
                        color,
                        effective_boundary,
                    ));
                    vertices.push(LineVertex::with_edge_fade(end, color, effective_boundary));
                }
            } else {
                // Simple line, no fade needed
                vertices.push(LineVertex::with_edge_fade(start, color, effective_boundary));
                vertices.push(LineVertex::with_edge_fade(end, color, effective_boundary));
            }
        }
    }

    /// Updates the camera uniform buffer.
    pub fn update_camera(&self, queue: &wgpu::Queue, view_proj: Mat4) {
        let camera_uniform = GridCameraUniform::from_matrix(view_proj);
        queue.write_buffer(
            &self.camera_buffer,
            0,
            bytemuck::cast_slice(&[camera_uniform]),
        );
    }

    /// Renders the grid.
    pub fn render<'a>(&'a self, render_pass: &mut wgpu::RenderPass<'a>) {
        render_pass.set_pipeline(&self.pipeline);
        render_pass.set_bind_group(0, &self.camera_bind_group, &[]);
        render_pass.set_vertex_buffer(0, self.vertex_buffer.slice(..));
        render_pass.draw(0..self.vertex_count, 0..1);
    }
}

/// Grid shader source code.
const GRID_SHADER: &str = r#"
// Grid line shader

struct CameraUniform {
    view_proj: mat4x4<f32>,
}

@group(0) @binding(0) var<uniform> camera: CameraUniform;

struct VertexInput {
    @location(0) position: vec3<f32>,
    @location(1) color: vec4<f32>,
}

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) color: vec4<f32>,
}

@vertex
fn vs_main(in: VertexInput) -> VertexOutput {
    var out: VertexOutput;
    out.clip_position = camera.view_proj * vec4<f32>(in.position, 1.0);
    out.color = in.color;
    return out;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    return in.color;
}
"#;
