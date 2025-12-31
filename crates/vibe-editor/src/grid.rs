//! Grid renderer for the 3D viewport.
//!
//! Renders an XZ plane grid with major and minor lines, and colored axis lines.

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};
use wgpu::util::DeviceExt;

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
            bind_group_layouts: &[&camera_bind_group_layout],
            immediate_size: 0,
        });

        // Create render pipeline with line list topology
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Grid Render Pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[LineVertex::desc()],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: surface_format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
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
                depth_write_enabled: true,
                depth_compare: wgpu::CompareFunction::Less,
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

    /// Generates grid vertices for an XZ plane.
    fn generate_grid_vertices() -> Vec<LineVertex> {
        let mut vertices = Vec::new();

        // Grid parameters
        let grid_size = 50; // Half-size of the grid
        let major_interval = 10; // Major lines every 10 units

        // Colors
        let minor_color = [0.3, 0.3, 0.3, 0.5]; // Gray for minor lines
        let major_color = [0.5, 0.5, 0.5, 0.7]; // Lighter gray for major lines
        let x_axis_color = [0.9, 0.2, 0.2, 1.0]; // Red for X axis
        let z_axis_color = [0.2, 0.4, 0.9, 1.0]; // Blue for Z axis

        // Generate grid lines parallel to X axis (varying Z)
        for z in -grid_size..=grid_size {
            let color = if z == 0 {
                x_axis_color // X axis in red
            } else if z % major_interval == 0 {
                major_color
            } else {
                minor_color
            };

            let z = z as f32;

            // Skip the axis line for now, we'll draw it separately
            if z == 0.0 {
                continue;
            }

            vertices.push(LineVertex::new(
                Vec3::new(-grid_size as f32, 0.0, z),
                color,
            ));
            vertices.push(LineVertex::new(Vec3::new(grid_size as f32, 0.0, z), color));
        }

        // Generate grid lines parallel to Z axis (varying X)
        for x in -grid_size..=grid_size {
            let color = if x == 0 {
                z_axis_color // Z axis in blue
            } else if x % major_interval == 0 {
                major_color
            } else {
                minor_color
            };

            let x = x as f32;

            // Skip the axis line for now, we'll draw it separately
            if x == 0.0 {
                continue;
            }

            vertices.push(LineVertex::new(
                Vec3::new(x, 0.0, -grid_size as f32),
                color,
            ));
            vertices.push(LineVertex::new(Vec3::new(x, 0.0, grid_size as f32), color));
        }

        // Draw axis lines last so they're on top
        // X axis (red)
        vertices.push(LineVertex::new(
            Vec3::new(-grid_size as f32, 0.0, 0.0),
            x_axis_color,
        ));
        vertices.push(LineVertex::new(
            Vec3::new(grid_size as f32, 0.0, 0.0),
            x_axis_color,
        ));

        // Z axis (blue)
        vertices.push(LineVertex::new(
            Vec3::new(0.0, 0.0, -grid_size as f32),
            z_axis_color,
        ));
        vertices.push(LineVertex::new(
            Vec3::new(0.0, 0.0, grid_size as f32),
            z_axis_color,
        ));

        vertices
    }

    /// Updates the camera uniform buffer.
    pub fn update_camera(&self, queue: &wgpu::Queue, view_proj: Mat4) {
        let camera_uniform = GridCameraUniform::from_matrix(view_proj);
        queue.write_buffer(&self.camera_buffer, 0, bytemuck::cast_slice(&[camera_uniform]));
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
