//! Renderer for transform gizmos.

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Quat, Vec2, Vec3};
use wgpu::util::DeviceExt;

use super::{GizmoAxis, GizmoDragState, GizmoMode};
use crate::picking::Ray;

/// Gizmo vertex for rendering.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct GizmoVertex {
    pub position: [f32; 3],
    pub color: [f32; 4],
}

impl GizmoVertex {
    pub fn new(position: Vec3, color: [f32; 4]) -> Self {
        Self {
            position: position.to_array(),
            color,
        }
    }

    pub fn desc() -> wgpu::VertexBufferLayout<'static> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<GizmoVertex>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &[
                wgpu::VertexAttribute {
                    offset: 0,
                    shader_location: 0,
                    format: wgpu::VertexFormat::Float32x3,
                },
                wgpu::VertexAttribute {
                    offset: std::mem::size_of::<[f32; 3]>() as wgpu::BufferAddress,
                    shader_location: 1,
                    format: wgpu::VertexFormat::Float32x4,
                },
            ],
        }
    }
}

/// Uniform for gizmo rendering.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct GizmoUniform {
    pub view_proj: [[f32; 4]; 4],
    pub model: [[f32; 4]; 4],
}

impl Default for GizmoUniform {
    fn default() -> Self {
        Self {
            view_proj: Mat4::IDENTITY.to_cols_array_2d(),
            model: Mat4::IDENTITY.to_cols_array_2d(),
        }
    }
}

/// Maximum vertices for gizmo geometry.
const MAX_GIZMO_VERTICES: usize = 4096;

/// Gizmo shader source.
const GIZMO_SHADER: &str = r#"
struct GizmoUniform {
    view_proj: mat4x4<f32>,
    model: mat4x4<f32>,
}

@group(0) @binding(0) var<uniform> gizmo: GizmoUniform;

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
    out.clip_position = gizmo.view_proj * gizmo.model * vec4<f32>(in.position, 1.0);
    out.color = in.color;
    return out;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    return in.color;
}
"#;

/// Renderer for transform gizmos.
pub struct GizmoRenderer {
    /// Render pipeline for triangles (arrows, cubes).
    triangle_pipeline: wgpu::RenderPipeline,
    /// Render pipeline for lines (rotation circles).
    line_pipeline: wgpu::RenderPipeline,
    /// Vertex buffer for triangle geometry.
    triangle_vertex_buffer: wgpu::Buffer,
    /// Vertex buffer for line geometry.
    line_vertex_buffer: wgpu::Buffer,
    /// Uniform buffer.
    uniform_buffer: wgpu::Buffer,
    /// Bind group for uniforms.
    bind_group: wgpu::BindGroup,
    /// Current gizmo mode.
    mode: GizmoMode,
    /// Currently hovered axis.
    hovered_axis: GizmoAxis,
    /// Currently dragging axis.
    dragging_axis: GizmoAxis,
    /// Position where gizmo should render.
    gizmo_position: Vec3,
    /// Rotation of the entity (for local space gizmo).
    gizmo_rotation: Quat,
    /// Whether gizmo is visible.
    visible: bool,
    /// Triangle vertex count.
    triangle_vertex_count: u32,
    /// Line vertex count.
    line_vertex_count: u32,
    /// Current drag state.
    drag_state: Option<GizmoDragState>,
}

impl GizmoRenderer {
    /// Creates a new gizmo renderer.
    pub fn new(device: &wgpu::Device, surface_format: wgpu::TextureFormat) -> Self {
        // Create shader module
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Gizmo Shader"),
            source: wgpu::ShaderSource::Wgsl(GIZMO_SHADER.into()),
        });

        // Create bind group layout
        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Gizmo Bind Group Layout"),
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

        // Create uniform buffer
        let uniform = GizmoUniform::default();
        let uniform_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Gizmo Uniform Buffer"),
            contents: bytemuck::cast_slice(&[uniform]),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });

        // Create bind group
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Gizmo Bind Group"),
            layout: &bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform_buffer.as_entire_binding(),
            }],
        });

        // Create pipeline layout
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Gizmo Pipeline Layout"),
            bind_group_layouts: &[Some(&bind_group_layout)],
            immediate_size: 0,
        });

        // Create triangle pipeline (for arrows and cubes)
        let triangle_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Gizmo Triangle Pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[Some(GizmoVertex::desc())],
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
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: None, // No culling for gizmo
                polygon_mode: wgpu::PolygonMode::Fill,
                unclipped_depth: false,
                conservative: false,
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: Some(false), // Don't write depth
                depth_compare: Some(wgpu::CompareFunction::Always), // Always render on top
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

        // Create line pipeline (for rotation circles)
        let line_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Gizmo Line Pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[Some(GizmoVertex::desc())],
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
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::Always),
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

        // Create vertex buffers
        let triangle_vertex_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Gizmo Triangle Vertex Buffer"),
            size: (MAX_GIZMO_VERTICES * std::mem::size_of::<GizmoVertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let line_vertex_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Gizmo Line Vertex Buffer"),
            size: (MAX_GIZMO_VERTICES * std::mem::size_of::<GizmoVertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        Self {
            triangle_pipeline,
            line_pipeline,
            triangle_vertex_buffer,
            line_vertex_buffer,
            uniform_buffer,
            bind_group,
            mode: GizmoMode::Translate,
            hovered_axis: GizmoAxis::None,
            dragging_axis: GizmoAxis::None,
            gizmo_position: Vec3::ZERO,
            gizmo_rotation: Quat::IDENTITY,
            visible: false,
            triangle_vertex_count: 0,
            line_vertex_count: 0,
            drag_state: None,
        }
    }

    /// Sets the gizmo mode.
    pub fn set_mode(&mut self, mode: GizmoMode) {
        self.mode = mode;
    }

    /// Gets the current gizmo mode.
    pub fn mode(&self) -> GizmoMode {
        self.mode
    }

    /// Sets the gizmo position and rotation.
    pub fn set_transform(&mut self, position: Vec3, rotation: Quat) {
        self.gizmo_position = position;
        self.gizmo_rotation = rotation;
    }

    /// Sets the gizmo visibility.
    pub fn set_visible(&mut self, visible: bool) {
        self.visible = visible;
    }

    /// Returns whether the gizmo is visible.
    pub fn is_visible(&self) -> bool {
        self.visible
    }

    /// Sets the hovered axis (for visual feedback).
    pub fn set_hovered_axis(&mut self, axis: GizmoAxis) {
        self.hovered_axis = axis;
    }

    /// Gets the hovered axis.
    pub fn hovered_axis(&self) -> GizmoAxis {
        self.hovered_axis
    }

    /// Returns whether a drag is in progress.
    pub fn is_dragging(&self) -> bool {
        self.drag_state.is_some()
    }

    /// Gets the current drag state.
    pub fn drag_state(&self) -> Option<&GizmoDragState> {
        self.drag_state.as_ref()
    }

    /// Starts a drag operation.
    pub fn start_drag(
        &mut self,
        axis: GizmoAxis,
        position: Vec3,
        rotation: Quat,
        scale: Vec3,
        mouse_pos: Vec2,
        world_point: Vec3,
    ) {
        if axis == GizmoAxis::None {
            return;
        }
        self.dragging_axis = axis;
        self.drag_state = Some(GizmoDragState {
            axis,
            mode: self.mode,
            start_position: position,
            start_rotation: rotation,
            start_scale: scale,
            start_mouse: mouse_pos,
            start_world_point: world_point,
        });
    }

    /// Ends the current drag operation.
    pub fn end_drag(&mut self) {
        self.dragging_axis = GizmoAxis::None;
        self.drag_state = None;
    }

    /// Picks an axis from a ray. Returns the axis and the world point on that axis.
    pub fn pick_axis(&self, ray: &Ray, camera_distance: f32) -> (GizmoAxis, Option<Vec3>) {
        if !self.visible {
            return (GizmoAxis::None, None);
        }

        super::picking::pick_axis(ray, self.mode, self.gizmo_position, camera_distance)
    }

    /// Calculates a new position during translate drag.
    pub fn calculate_translate_delta(&self, ray: &Ray, camera_pos: Vec3) -> Option<Vec3> {
        let drag = self.drag_state.as_ref()?;
        drag.calculate_translate_delta(ray, camera_pos, self.gizmo_position)
    }

    /// Calculates a rotation delta during rotate drag.
    pub fn calculate_rotate_delta(&self, ray: &Ray, camera_pos: Vec3) -> Option<Quat> {
        let drag = self.drag_state.as_ref()?;
        drag.calculate_rotate_delta(ray, camera_pos, self.gizmo_position)
    }

    /// Calculates a scale delta during scale drag.
    pub fn calculate_scale_delta(&self, ray: &Ray, camera_pos: Vec3) -> Option<Vec3> {
        let drag = self.drag_state.as_ref()?;
        drag.calculate_scale_delta(ray, camera_pos, self.gizmo_position)
    }

    /// Prepares gizmo geometry for rendering.
    pub fn prepare(&mut self, queue: &wgpu::Queue, view_proj: Mat4, camera_distance: f32) {
        if !self.visible {
            return;
        }

        // Scale gizmo for constant screen size
        let gizmo_scale = camera_distance * 0.15;

        // Generate geometry based on mode
        let (triangle_vertices, line_vertices) = match self.mode {
            GizmoMode::Select => return, // Select mode doesn't render a gizmo
            GizmoMode::Translate => self.generate_translate_geometry(gizmo_scale),
            GizmoMode::Rotate => self.generate_rotate_geometry(gizmo_scale),
            GizmoMode::Scale => self.generate_scale_geometry(gizmo_scale),
        };

        // Update uniform buffer
        let uniform = GizmoUniform {
            view_proj: view_proj.to_cols_array_2d(),
            model: Mat4::from_translation(self.gizmo_position).to_cols_array_2d(),
        };
        queue.write_buffer(&self.uniform_buffer, 0, bytemuck::cast_slice(&[uniform]));

        // Update vertex buffers
        if !triangle_vertices.is_empty() {
            queue.write_buffer(
                &self.triangle_vertex_buffer,
                0,
                bytemuck::cast_slice(&triangle_vertices),
            );
        }
        self.triangle_vertex_count = triangle_vertices.len() as u32;

        if !line_vertices.is_empty() {
            queue.write_buffer(
                &self.line_vertex_buffer,
                0,
                bytemuck::cast_slice(&line_vertices),
            );
        }
        self.line_vertex_count = line_vertices.len() as u32;
    }

    /// Generates geometry for translate gizmo (arrows).
    fn generate_translate_geometry(&self, scale: f32) -> (Vec<GizmoVertex>, Vec<GizmoVertex>) {
        let mut triangles = Vec::new();
        let mut lines = Vec::new();

        let dragging = self.dragging_axis;
        let hovered = self.hovered_axis;

        for axis in [GizmoAxis::X, GizmoAxis::Y, GizmoAxis::Z] {
            let highlighted = axis == dragging || (dragging == GizmoAxis::None && axis == hovered);
            let color = axis.color(highlighted);
            let dir = axis.direction();

            // Arrow shaft as lines
            lines.push(GizmoVertex::new(Vec3::ZERO, color));
            lines.push(GizmoVertex::new(dir * scale * 0.85, color));

            // Arrowhead as triangles (cone)
            let cone_base = dir * scale * 0.75;
            let cone_tip = dir * scale;
            let cone_radius = scale * 0.08;

            // Get perpendicular vectors
            let perp1 = if dir.y.abs() < 0.99 {
                dir.cross(Vec3::Y).normalize()
            } else {
                dir.cross(Vec3::X).normalize()
            };
            let perp2 = dir.cross(perp1).normalize();

            // Generate cone triangles
            let segments = 12;
            for i in 0..segments {
                let angle1 = (i as f32 / segments as f32) * std::f32::consts::TAU;
                let angle2 = ((i + 1) as f32 / segments as f32) * std::f32::consts::TAU;

                let p1 = cone_base
                    + perp1 * angle1.cos() * cone_radius
                    + perp2 * angle1.sin() * cone_radius;
                let p2 = cone_base
                    + perp1 * angle2.cos() * cone_radius
                    + perp2 * angle2.sin() * cone_radius;

                // Side triangle
                triangles.push(GizmoVertex::new(cone_tip, color));
                triangles.push(GizmoVertex::new(p1, color));
                triangles.push(GizmoVertex::new(p2, color));

                // Base triangle
                triangles.push(GizmoVertex::new(cone_base, color));
                triangles.push(GizmoVertex::new(p2, color));
                triangles.push(GizmoVertex::new(p1, color));
            }
        }

        (triangles, lines)
    }

    /// Generates geometry for rotate gizmo (circles).
    fn generate_rotate_geometry(&self, scale: f32) -> (Vec<GizmoVertex>, Vec<GizmoVertex>) {
        let triangles = Vec::new();
        let mut lines = Vec::new();

        let ring_radius = scale * 0.8;
        let segments = 64;

        let dragging = self.dragging_axis;
        let hovered = self.hovered_axis;

        for axis in [GizmoAxis::X, GizmoAxis::Y, GizmoAxis::Z] {
            let highlighted = axis == dragging || (dragging == GizmoAxis::None && axis == hovered);
            let color = axis.color(highlighted);

            // Get basis vectors for the circle plane
            let (u, v) = match axis {
                GizmoAxis::X => (Vec3::Y, Vec3::Z),
                GizmoAxis::Y => (Vec3::Z, Vec3::X),
                GizmoAxis::Z => (Vec3::X, Vec3::Y),
                GizmoAxis::None => continue,
            };

            // Generate circle as line segments
            for i in 0..segments {
                let angle1 = (i as f32 / segments as f32) * std::f32::consts::TAU;
                let angle2 = ((i + 1) as f32 / segments as f32) * std::f32::consts::TAU;

                let p1 = u * angle1.cos() * ring_radius + v * angle1.sin() * ring_radius;
                let p2 = u * angle2.cos() * ring_radius + v * angle2.sin() * ring_radius;

                lines.push(GizmoVertex::new(p1, color));
                lines.push(GizmoVertex::new(p2, color));
            }
        }

        (triangles, lines)
    }

    /// Generates geometry for scale gizmo (cubes on axes).
    fn generate_scale_geometry(&self, scale: f32) -> (Vec<GizmoVertex>, Vec<GizmoVertex>) {
        let mut triangles = Vec::new();
        let mut lines = Vec::new();

        let box_size = scale * 0.1;

        let dragging = self.dragging_axis;
        let hovered = self.hovered_axis;

        for axis in [GizmoAxis::X, GizmoAxis::Y, GizmoAxis::Z] {
            let highlighted = axis == dragging || (dragging == GizmoAxis::None && axis == hovered);
            let color = axis.color(highlighted);
            let dir = axis.direction();

            // Axis line
            lines.push(GizmoVertex::new(Vec3::ZERO, color));
            lines.push(GizmoVertex::new(dir * scale * 0.9, color));

            // Cube at end of axis
            let cube_center = dir * scale;
            let half = box_size * 0.5;

            // Cube vertices
            let corners = [
                cube_center + Vec3::new(-half, -half, -half),
                cube_center + Vec3::new(half, -half, -half),
                cube_center + Vec3::new(half, half, -half),
                cube_center + Vec3::new(-half, half, -half),
                cube_center + Vec3::new(-half, -half, half),
                cube_center + Vec3::new(half, -half, half),
                cube_center + Vec3::new(half, half, half),
                cube_center + Vec3::new(-half, half, half),
            ];

            // Cube faces (6 faces, 2 triangles each)
            let faces = [
                [0, 1, 2, 3], // back
                [5, 4, 7, 6], // front
                [4, 0, 3, 7], // left
                [1, 5, 6, 2], // right
                [3, 2, 6, 7], // top
                [4, 5, 1, 0], // bottom
            ];

            for face in faces {
                triangles.push(GizmoVertex::new(corners[face[0]], color));
                triangles.push(GizmoVertex::new(corners[face[1]], color));
                triangles.push(GizmoVertex::new(corners[face[2]], color));

                triangles.push(GizmoVertex::new(corners[face[0]], color));
                triangles.push(GizmoVertex::new(corners[face[2]], color));
                triangles.push(GizmoVertex::new(corners[face[3]], color));
            }
        }

        (triangles, lines)
    }

    /// Renders the gizmo.
    pub fn render<'a>(&'a self, render_pass: &mut wgpu::RenderPass<'a>) {
        if !self.visible {
            return;
        }

        // Render triangles (arrows, cubes)
        if self.triangle_vertex_count > 0 {
            render_pass.set_pipeline(&self.triangle_pipeline);
            render_pass.set_bind_group(0, &self.bind_group, &[]);
            render_pass.set_vertex_buffer(0, self.triangle_vertex_buffer.slice(..));
            render_pass.draw(0..self.triangle_vertex_count, 0..1);
        }

        // Render lines (rotation circles, axis lines)
        if self.line_vertex_count > 0 {
            render_pass.set_pipeline(&self.line_pipeline);
            render_pass.set_bind_group(0, &self.bind_group, &[]);
            render_pass.set_vertex_buffer(0, self.line_vertex_buffer.slice(..));
            render_pass.draw(0..self.line_vertex_count, 0..1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_gizmo_vertex_creation() {
        let vertex = GizmoVertex::new(Vec3::new(1.0, 2.0, 3.0), [1.0, 0.0, 0.0, 1.0]);
        assert_eq!(vertex.position, [1.0, 2.0, 3.0]);
        assert_eq!(vertex.color, [1.0, 0.0, 0.0, 1.0]);
    }

    #[test]
    fn test_gizmo_vertex_layout() {
        let layout = GizmoVertex::desc();
        assert_eq!(
            layout.array_stride as usize,
            std::mem::size_of::<GizmoVertex>()
        );
        assert_eq!(layout.attributes.len(), 2); // position and color
    }

    #[test]
    fn test_gizmo_uniform_default() {
        let uniform = GizmoUniform::default();
        // Should be identity matrices
        assert_eq!(uniform.view_proj[0][0], 1.0);
        assert_eq!(uniform.view_proj[1][1], 1.0);
        assert_eq!(uniform.view_proj[2][2], 1.0);
        assert_eq!(uniform.view_proj[3][3], 1.0);
        assert_eq!(uniform.model[0][0], 1.0);
        assert_eq!(uniform.model[3][3], 1.0);
    }
}
