//! Transform gizmos for the 3D viewport.
//!
//! This module provides interactive gizmos for manipulating entity transforms:
//! - Translate gizmo: 3 arrows for moving along X/Y/Z axes
//! - Rotate gizmo: 3 circles for rotating around X/Y/Z axes
//! - Scale gizmo: 3 cubes for scaling along X/Y/Z axes
//!
//! Gizmos maintain constant screen size regardless of camera distance and provide
//! visual feedback when axes are hovered.

#![allow(dead_code)]

use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Quat, Vec2, Vec3};
use wgpu::util::DeviceExt;

use crate::picking::Ray;

/// The current gizmo manipulation mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GizmoMode {
    /// Select mode: no gizmo, just selection (Q shortcut).
    Select,
    /// Translate mode: move entities along axes (W shortcut).
    #[default]
    Translate,
    /// Rotate mode: rotate entities around axes (E shortcut).
    Rotate,
    /// Scale mode: scale entities along axes (R shortcut).
    Scale,
}

impl GizmoMode {
    /// Returns the short display name for this mode.
    pub fn short_name(&self) -> &'static str {
        match self {
            GizmoMode::Select => "Sel",
            GizmoMode::Translate => "Move",
            GizmoMode::Rotate => "Rot",
            GizmoMode::Scale => "Scl",
        }
    }

    /// Returns the full display name for this mode.
    pub fn display_name(&self) -> &'static str {
        match self {
            GizmoMode::Select => "Select",
            GizmoMode::Translate => "Move",
            GizmoMode::Rotate => "Rotate",
            GizmoMode::Scale => "Scale",
        }
    }

    /// Returns the keyboard shortcut for this mode.
    pub fn shortcut(&self) -> &'static str {
        match self {
            GizmoMode::Select => "Q",
            GizmoMode::Translate => "W",
            GizmoMode::Rotate => "E",
            GizmoMode::Scale => "R",
        }
    }
}

/// The axis being hovered or manipulated.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GizmoAxis {
    /// No axis selected.
    #[default]
    None,
    /// X axis (red).
    X,
    /// Y axis (green).
    Y,
    /// Z axis (blue).
    Z,
}

impl GizmoAxis {
    /// Returns the unit vector for this axis.
    pub fn direction(&self) -> Vec3 {
        match self {
            GizmoAxis::None => Vec3::ZERO,
            GizmoAxis::X => Vec3::X,
            GizmoAxis::Y => Vec3::Y,
            GizmoAxis::Z => Vec3::Z,
        }
    }

    /// Returns the color for this axis.
    pub fn color(&self, highlighted: bool) -> [f32; 4] {
        let intensity = if highlighted { 1.0 } else { 0.8 };
        match self {
            GizmoAxis::None => [0.5, 0.5, 0.5, 1.0],
            GizmoAxis::X => [intensity, 0.2 * intensity, 0.2 * intensity, 1.0],
            GizmoAxis::Y => [0.2 * intensity, intensity, 0.2 * intensity, 1.0],
            GizmoAxis::Z => [0.2 * intensity, 0.2 * intensity, intensity, 1.0],
        }
    }
}

/// State of an active gizmo drag operation.
#[derive(Debug, Clone)]
pub struct GizmoDragState {
    /// The axis being dragged.
    pub axis: GizmoAxis,
    /// The gizmo mode.
    pub mode: GizmoMode,
    /// The initial position of the entity when drag started.
    pub start_position: Vec3,
    /// The initial rotation of the entity when drag started.
    pub start_rotation: Quat,
    /// The initial scale of the entity when drag started.
    pub start_scale: Vec3,
    /// The initial mouse position in screen space.
    pub start_mouse: Vec2,
    /// The initial world position on the manipulation plane.
    pub start_world_point: Vec3,
}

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
            bind_group_layouts: &[&bind_group_layout],
            immediate_size: 0,
        });

        // Create triangle pipeline (for arrows and cubes)
        let triangle_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Gizmo Triangle Pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[GizmoVertex::desc()],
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
                depth_write_enabled: false, // Don't write depth
                depth_compare: wgpu::CompareFunction::Always, // Always render on top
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
                buffers: &[GizmoVertex::desc()],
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
                depth_write_enabled: false,
                depth_compare: wgpu::CompareFunction::Always,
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

        // Scale gizmo size based on camera distance for constant screen size
        let gizmo_scale = camera_distance * 0.15;
        let pick_threshold = gizmo_scale * 0.15; // Hit threshold

        match self.mode {
            GizmoMode::Select => (GizmoAxis::None, None), // Select mode doesn't have gizmo axes
            GizmoMode::Translate => self.pick_translate_axis(ray, gizmo_scale, pick_threshold),
            GizmoMode::Rotate => self.pick_rotate_axis(ray, gizmo_scale, pick_threshold),
            GizmoMode::Scale => self.pick_scale_axis(ray, gizmo_scale, pick_threshold),
        }
    }

    /// Picks an axis for translate gizmo (arrow picking).
    fn pick_translate_axis(
        &self,
        ray: &Ray,
        gizmo_scale: f32,
        threshold: f32,
    ) -> (GizmoAxis, Option<Vec3>) {
        let arrow_length = gizmo_scale;
        let mut best_axis = GizmoAxis::None;
        let mut best_distance = f32::MAX;
        let mut best_point = None;

        for axis in [GizmoAxis::X, GizmoAxis::Y, GizmoAxis::Z] {
            let axis_dir = axis.direction();
            let axis_start = self.gizmo_position;
            let axis_end = self.gizmo_position + axis_dir * arrow_length;

            if let Some((t, point)) =
                ray_cylinder_intersection(ray, axis_start, axis_end, threshold)
            {
                if t < best_distance && t >= 0.0 {
                    best_distance = t;
                    best_axis = axis;
                    best_point = Some(point);
                }
            }
        }

        (best_axis, best_point)
    }

    /// Picks an axis for rotate gizmo (circle/torus picking).
    fn pick_rotate_axis(
        &self,
        ray: &Ray,
        gizmo_scale: f32,
        threshold: f32,
    ) -> (GizmoAxis, Option<Vec3>) {
        let ring_radius = gizmo_scale * 0.8;
        let mut best_axis = GizmoAxis::None;
        let mut best_distance = f32::MAX;
        let mut best_point = None;

        for axis in [GizmoAxis::X, GizmoAxis::Y, GizmoAxis::Z] {
            let normal = axis.direction();

            if let Some((t, point)) =
                ray_torus_intersection(ray, self.gizmo_position, normal, ring_radius, threshold)
            {
                if t < best_distance && t >= 0.0 {
                    best_distance = t;
                    best_axis = axis;
                    best_point = Some(point);
                }
            }
        }

        (best_axis, best_point)
    }

    /// Picks an axis for scale gizmo (box at end of axis).
    fn pick_scale_axis(
        &self,
        ray: &Ray,
        gizmo_scale: f32,
        threshold: f32,
    ) -> (GizmoAxis, Option<Vec3>) {
        let axis_length = gizmo_scale;
        let box_size = gizmo_scale * 0.15;
        let mut best_axis = GizmoAxis::None;
        let mut best_distance = f32::MAX;
        let mut best_point = None;

        for axis in [GizmoAxis::X, GizmoAxis::Y, GizmoAxis::Z] {
            let axis_dir = axis.direction();
            let box_center = self.gizmo_position + axis_dir * axis_length;

            if let Some((t, point)) = ray_box_intersection(ray, box_center, Vec3::splat(box_size)) {
                if t < best_distance && t >= 0.0 {
                    best_distance = t;
                    best_axis = axis;
                    best_point = Some(point);
                }
            }

            // Also check the axis line itself
            let axis_start = self.gizmo_position;
            let axis_end = box_center;

            if let Some((t, point)) =
                ray_cylinder_intersection(ray, axis_start, axis_end, threshold * 0.5)
            {
                if t < best_distance && t >= 0.0 {
                    best_distance = t;
                    best_axis = axis;
                    best_point = Some(point);
                }
            }
        }

        (best_axis, best_point)
    }

    /// Calculates a new position during translate drag.
    pub fn calculate_translate_delta(&self, ray: &Ray, camera_pos: Vec3) -> Option<Vec3> {
        let drag = self.drag_state.as_ref()?;
        if drag.mode != GizmoMode::Translate {
            return None;
        }

        let axis_dir = drag.axis.direction();

        // Create a plane that contains the axis and faces the camera
        let to_camera = (camera_pos - self.gizmo_position).normalize();
        let plane_normal = axis_dir.cross(to_camera).cross(axis_dir).normalize();

        if plane_normal.length_squared() < 0.001 {
            return None;
        }

        // Intersect ray with plane
        let plane_d = -plane_normal.dot(drag.start_world_point);
        let denom = plane_normal.dot(ray.direction);

        if denom.abs() < 0.0001 {
            return None;
        }

        let t = -(plane_normal.dot(ray.origin) + plane_d) / denom;
        if t < 0.0 {
            return None;
        }

        let hit_point = ray.point_at(t);

        // Project the movement onto the axis
        let movement = hit_point - drag.start_world_point;
        let axis_movement = movement.dot(axis_dir);

        Some(drag.start_position + axis_dir * axis_movement)
    }

    /// Calculates a rotation delta during rotate drag.
    pub fn calculate_rotate_delta(&self, ray: &Ray, _camera_pos: Vec3) -> Option<Quat> {
        let drag = self.drag_state.as_ref()?;
        if drag.mode != GizmoMode::Rotate {
            return None;
        }

        let axis = drag.axis.direction();
        let plane_normal = axis;

        // Intersect ray with the rotation plane
        let plane_d = -plane_normal.dot(self.gizmo_position);
        let denom = plane_normal.dot(ray.direction);

        if denom.abs() < 0.0001 {
            return None;
        }

        let t = -(plane_normal.dot(ray.origin) + plane_d) / denom;
        if t < 0.0 {
            return None;
        }

        let hit_point = ray.point_at(t);

        // Calculate angle from start point to current point
        let start_dir = (drag.start_world_point - self.gizmo_position).normalize();
        let current_dir = (hit_point - self.gizmo_position).normalize();

        // Avoid NaN from normalize of zero vector
        if start_dir.length_squared() < 0.001 || current_dir.length_squared() < 0.001 {
            return None;
        }

        // Calculate rotation angle
        let dot = start_dir.dot(current_dir).clamp(-1.0, 1.0);
        let angle = dot.acos();

        // Determine rotation direction using cross product
        let cross = start_dir.cross(current_dir);
        let sign = if cross.dot(axis) >= 0.0 { 1.0 } else { -1.0 };

        let rotation_delta = Quat::from_axis_angle(axis, angle * sign);
        Some(rotation_delta * drag.start_rotation)
    }

    /// Calculates a scale delta during scale drag.
    pub fn calculate_scale_delta(&self, ray: &Ray, camera_pos: Vec3) -> Option<Vec3> {
        let drag = self.drag_state.as_ref()?;
        if drag.mode != GizmoMode::Scale {
            return None;
        }

        let axis_dir = drag.axis.direction();

        // Create a plane that contains the axis and faces the camera
        let to_camera = (camera_pos - self.gizmo_position).normalize();
        let plane_normal = axis_dir.cross(to_camera).cross(axis_dir).normalize();

        if plane_normal.length_squared() < 0.001 {
            return None;
        }

        // Intersect ray with plane
        let plane_d = -plane_normal.dot(drag.start_world_point);
        let denom = plane_normal.dot(ray.direction);

        if denom.abs() < 0.0001 {
            return None;
        }

        let t = -(plane_normal.dot(ray.origin) + plane_d) / denom;
        if t < 0.0 {
            return None;
        }

        let hit_point = ray.point_at(t);

        // Calculate distance from gizmo center for scaling
        let start_dist = (drag.start_world_point - self.gizmo_position).dot(axis_dir);
        let current_dist = (hit_point - self.gizmo_position).dot(axis_dir);

        if start_dist.abs() < 0.001 {
            return None;
        }

        let scale_factor = current_dist / start_dist;
        let scale_factor = scale_factor.clamp(0.1, 10.0); // Limit scale range

        // Apply scale only on the dragged axis
        let mut new_scale = drag.start_scale;
        match drag.axis {
            GizmoAxis::X => new_scale.x *= scale_factor,
            GizmoAxis::Y => new_scale.y *= scale_factor,
            GizmoAxis::Z => new_scale.z *= scale_factor,
            GizmoAxis::None => {}
        }

        Some(new_scale)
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

// ============================================================================
// Intersection helpers
// ============================================================================

/// Tests ray intersection with a cylinder (for arrow picking).
/// Returns the distance along the ray and the hit point.
fn ray_cylinder_intersection(ray: &Ray, p0: Vec3, p1: Vec3, radius: f32) -> Option<(f32, Vec3)> {
    let axis = p1 - p0;
    let axis_length = axis.length();
    if axis_length < 0.0001 {
        return None;
    }
    let axis_norm = axis / axis_length;

    let oc = ray.origin - p0;

    // Project ray direction and origin offset onto plane perpendicular to axis
    let d_perp = ray.direction - axis_norm * ray.direction.dot(axis_norm);
    let oc_perp = oc - axis_norm * oc.dot(axis_norm);

    let a = d_perp.length_squared();
    let b = 2.0 * oc_perp.dot(d_perp);
    let c = oc_perp.length_squared() - radius * radius;

    // Handle degenerate case: ray parallel to cylinder axis
    if a < 0.0001 {
        // Ray is parallel to axis - check if it's inside the cylinder radius
        if c > 0.0 {
            return None; // Ray is outside the cylinder
        }
        // Ray passes through cylinder interior
        // Find where ray enters/exits the cylinder's length
        let t_start = -oc.dot(axis_norm) / ray.direction.dot(axis_norm);
        let t_end = t_start + axis_length / ray.direction.dot(axis_norm);
        let t = t_start.min(t_end).max(0.0);
        if t >= 0.0 {
            let hit = ray.point_at(t);
            let proj = (hit - p0).dot(axis_norm);
            if proj >= 0.0 && proj <= axis_length {
                return Some((t, hit));
            }
        }
        return None;
    }

    let discriminant = b * b - 4.0 * a * c;
    if discriminant < 0.0 {
        return None;
    }

    let sqrt_disc = discriminant.sqrt();
    let t1 = (-b - sqrt_disc) / (2.0 * a);
    let t2 = (-b + sqrt_disc) / (2.0 * a);

    for t in [t1, t2] {
        if t < 0.0 {
            continue;
        }

        let hit = ray.point_at(t);
        let proj = (hit - p0).dot(axis_norm);

        if proj >= 0.0 && proj <= axis_length {
            return Some((t, hit));
        }
    }

    None
}

/// Tests ray intersection with a torus (for rotation ring picking).
/// Simplified to a ring intersection on a plane.
fn ray_torus_intersection(
    ray: &Ray,
    center: Vec3,
    normal: Vec3,
    major_radius: f32,
    minor_radius: f32,
) -> Option<(f32, Vec3)> {
    // Intersect ray with the plane containing the ring
    let plane_d = -normal.dot(center);
    let denom = normal.dot(ray.direction);

    if denom.abs() < 0.0001 {
        return None;
    }

    let t = -(normal.dot(ray.origin) + plane_d) / denom;
    if t < 0.0 {
        return None;
    }

    let hit = ray.point_at(t);
    let to_hit = hit - center;

    // Distance from center on the plane
    let dist_from_center = to_hit.length();

    // Check if hit is within the ring (major_radius +/- minor_radius)
    if (dist_from_center - major_radius).abs() <= minor_radius {
        return Some((t, hit));
    }

    None
}

/// Tests ray intersection with an axis-aligned box.
fn ray_box_intersection(ray: &Ray, center: Vec3, half_extents: Vec3) -> Option<(f32, Vec3)> {
    let min = center - half_extents;
    let max = center + half_extents;

    let mut t_min = f32::NEG_INFINITY;
    let mut t_max = f32::INFINITY;

    for i in 0..3 {
        let origin = [ray.origin.x, ray.origin.y, ray.origin.z][i];
        let dir = [ray.direction.x, ray.direction.y, ray.direction.z][i];
        let box_min = [min.x, min.y, min.z][i];
        let box_max = [max.x, max.y, max.z][i];

        if dir.abs() > f32::EPSILON {
            let t1 = (box_min - origin) / dir;
            let t2 = (box_max - origin) / dir;
            let t_near = t1.min(t2);
            let t_far = t1.max(t2);
            t_min = t_min.max(t_near);
            t_max = t_max.min(t_far);
        } else if origin < box_min || origin > box_max {
            return None;
        }
    }

    if t_max >= t_min && t_max >= 0.0 {
        let t = if t_min >= 0.0 { t_min } else { t_max };
        Some((t, ray.point_at(t)))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // =========================================================================
    // GizmoAxis tests
    // =========================================================================

    #[test]
    fn test_gizmo_axis_direction() {
        assert_eq!(GizmoAxis::X.direction(), Vec3::X);
        assert_eq!(GizmoAxis::Y.direction(), Vec3::Y);
        assert_eq!(GizmoAxis::Z.direction(), Vec3::Z);
        assert_eq!(GizmoAxis::None.direction(), Vec3::ZERO);
    }

    #[test]
    fn test_gizmo_axis_color_normal() {
        // X axis is red
        let x_color = GizmoAxis::X.color(false);
        assert!(x_color[0] > x_color[1]); // Red > Green
        assert!(x_color[0] > x_color[2]); // Red > Blue

        // Y axis is green
        let y_color = GizmoAxis::Y.color(false);
        assert!(y_color[1] > y_color[0]); // Green > Red
        assert!(y_color[1] > y_color[2]); // Green > Blue

        // Z axis is blue
        let z_color = GizmoAxis::Z.color(false);
        assert!(z_color[2] > z_color[0]); // Blue > Red
        assert!(z_color[2] > z_color[1]); // Blue > Green

        // None is gray
        let none_color = GizmoAxis::None.color(false);
        assert_eq!(none_color[0], none_color[1]);
        assert_eq!(none_color[1], none_color[2]);
    }

    #[test]
    fn test_gizmo_axis_color_highlighted() {
        // Highlighted colors should be brighter
        let normal = GizmoAxis::X.color(false);
        let highlighted = GizmoAxis::X.color(true);
        assert!(highlighted[0] >= normal[0]);
    }

    #[test]
    fn test_gizmo_axis_equality() {
        assert_eq!(GizmoAxis::X, GizmoAxis::X);
        assert_ne!(GizmoAxis::X, GizmoAxis::Y);
        assert_eq!(GizmoAxis::None, GizmoAxis::default());
    }

    // =========================================================================
    // GizmoMode tests
    // =========================================================================

    #[test]
    fn test_gizmo_mode_default() {
        assert_eq!(GizmoMode::default(), GizmoMode::Translate);
    }

    #[test]
    fn test_gizmo_mode_equality() {
        assert_eq!(GizmoMode::Translate, GizmoMode::Translate);
        assert_ne!(GizmoMode::Translate, GizmoMode::Rotate);
        assert_ne!(GizmoMode::Rotate, GizmoMode::Scale);
        assert_ne!(GizmoMode::Select, GizmoMode::Translate);
    }

    #[test]
    fn test_gizmo_mode_short_name() {
        assert_eq!(GizmoMode::Select.short_name(), "Sel");
        assert_eq!(GizmoMode::Translate.short_name(), "Move");
        assert_eq!(GizmoMode::Rotate.short_name(), "Rot");
        assert_eq!(GizmoMode::Scale.short_name(), "Scl");
    }

    #[test]
    fn test_gizmo_mode_display_name() {
        assert_eq!(GizmoMode::Select.display_name(), "Select");
        assert_eq!(GizmoMode::Translate.display_name(), "Move");
        assert_eq!(GizmoMode::Rotate.display_name(), "Rotate");
        assert_eq!(GizmoMode::Scale.display_name(), "Scale");
    }

    #[test]
    fn test_gizmo_mode_shortcut() {
        assert_eq!(GizmoMode::Select.shortcut(), "Q");
        assert_eq!(GizmoMode::Translate.shortcut(), "W");
        assert_eq!(GizmoMode::Rotate.shortcut(), "E");
        assert_eq!(GizmoMode::Scale.shortcut(), "R");
    }

    // =========================================================================
    // GizmoDragState tests
    // =========================================================================

    #[test]
    fn test_gizmo_drag_state_creation() {
        let state = GizmoDragState {
            axis: GizmoAxis::X,
            mode: GizmoMode::Translate,
            start_position: Vec3::new(1.0, 2.0, 3.0),
            start_rotation: Quat::IDENTITY,
            start_scale: Vec3::ONE,
            start_mouse: Vec2::new(100.0, 200.0),
            start_world_point: Vec3::new(1.5, 2.0, 3.0),
        };

        assert_eq!(state.axis, GizmoAxis::X);
        assert_eq!(state.mode, GizmoMode::Translate);
        assert_eq!(state.start_position, Vec3::new(1.0, 2.0, 3.0));
    }

    #[test]
    fn test_gizmo_drag_state_clone() {
        let state = GizmoDragState {
            axis: GizmoAxis::Y,
            mode: GizmoMode::Rotate,
            start_position: Vec3::ZERO,
            start_rotation: Quat::from_rotation_y(1.0),
            start_scale: Vec3::splat(2.0),
            start_mouse: Vec2::ZERO,
            start_world_point: Vec3::ZERO,
        };

        let cloned = state.clone();
        assert_eq!(cloned.axis, state.axis);
        assert_eq!(cloned.mode, state.mode);
    }

    // =========================================================================
    // Ray-cylinder intersection tests
    // =========================================================================

    #[test]
    fn test_ray_cylinder_intersection_hit() {
        // Ray slightly above the X axis, pointing at the cylinder
        let ray = Ray::new(Vec3::new(-5.0, 0.05, 0.0), Vec3::X);
        let result = ray_cylinder_intersection(&ray, Vec3::ZERO, Vec3::new(1.0, 0.0, 0.0), 0.1);
        assert!(result.is_some());

        let (t, hit_point) = result.unwrap();
        assert!(t > 0.0);
        assert!(hit_point.x >= 0.0 && hit_point.x <= 1.0);
    }

    #[test]
    fn test_ray_cylinder_intersection_miss() {
        // Ray parallel but outside cylinder radius
        let ray = Ray::new(Vec3::new(-5.0, 0.5, 0.0), Vec3::X);
        let result = ray_cylinder_intersection(&ray, Vec3::ZERO, Vec3::new(1.0, 0.0, 0.0), 0.1);
        assert!(result.is_none());
    }

    #[test]
    fn test_ray_cylinder_intersection_behind() {
        // Ray pointing away from cylinder
        let ray = Ray::new(Vec3::new(-5.0, 0.05, 0.0), Vec3::NEG_X);
        let result = ray_cylinder_intersection(&ray, Vec3::ZERO, Vec3::new(1.0, 0.0, 0.0), 0.1);
        assert!(result.is_none());
    }

    #[test]
    fn test_ray_cylinder_intersection_y_axis() {
        // Ray hitting a vertical cylinder (Y axis)
        let ray = Ray::new(Vec3::new(0.05, -5.0, 0.0), Vec3::Y);
        let result = ray_cylinder_intersection(&ray, Vec3::ZERO, Vec3::new(0.0, 1.0, 0.0), 0.1);
        assert!(result.is_some());
    }

    #[test]
    fn test_ray_cylinder_intersection_z_axis() {
        // Ray hitting a Z-aligned cylinder
        let ray = Ray::new(Vec3::new(0.05, 0.0, -5.0), Vec3::Z);
        let result = ray_cylinder_intersection(&ray, Vec3::ZERO, Vec3::new(0.0, 0.0, 1.0), 0.1);
        assert!(result.is_some());
    }

    #[test]
    fn test_ray_cylinder_intersection_degenerate() {
        // Zero-length cylinder
        let ray = Ray::new(Vec3::new(-5.0, 0.0, 0.0), Vec3::X);
        let result = ray_cylinder_intersection(&ray, Vec3::ZERO, Vec3::ZERO, 0.1);
        assert!(result.is_none());
    }

    #[test]
    fn test_ray_cylinder_intersection_past_end() {
        // Ray hits infinite cylinder but outside finite segment
        let ray = Ray::new(Vec3::new(2.0, 0.05, 0.0), Vec3::NEG_X);
        let result = ray_cylinder_intersection(&ray, Vec3::ZERO, Vec3::new(1.0, 0.0, 0.0), 0.1);
        // Should hit the cylinder between 0 and 1
        assert!(result.is_some());
    }

    // =========================================================================
    // Ray-torus intersection tests
    // =========================================================================

    #[test]
    fn test_ray_torus_intersection_hit() {
        // Ray hitting a rotation ring in the XY plane (Z normal)
        let ray = Ray::new(Vec3::new(0.8, 0.0, 5.0), Vec3::NEG_Z);
        let result = ray_torus_intersection(&ray, Vec3::ZERO, Vec3::Z, 0.8, 0.1);
        assert!(result.is_some());
    }

    #[test]
    fn test_ray_torus_intersection_miss_center() {
        // Ray through center of ring (inside hole)
        let ray = Ray::new(Vec3::new(0.0, 0.0, 5.0), Vec3::NEG_Z);
        let result = ray_torus_intersection(&ray, Vec3::ZERO, Vec3::Z, 0.8, 0.1);
        assert!(result.is_none()); // Hits center, not ring
    }

    #[test]
    fn test_ray_torus_intersection_miss_outside() {
        // Ray outside the ring
        let ray = Ray::new(Vec3::new(2.0, 0.0, 5.0), Vec3::NEG_Z);
        let result = ray_torus_intersection(&ray, Vec3::ZERO, Vec3::Z, 0.8, 0.1);
        assert!(result.is_none());
    }

    #[test]
    fn test_ray_torus_intersection_parallel() {
        // Ray parallel to ring plane
        let ray = Ray::new(Vec3::new(0.8, 0.0, 0.0), Vec3::X);
        let result = ray_torus_intersection(&ray, Vec3::ZERO, Vec3::Z, 0.8, 0.1);
        assert!(result.is_none());
    }

    // =========================================================================
    // Ray-box intersection tests
    // =========================================================================

    #[test]
    fn test_ray_box_intersection_hit() {
        let ray = Ray::new(Vec3::new(-5.0, 0.0, 0.0), Vec3::X);
        let result = ray_box_intersection(&ray, Vec3::ZERO, Vec3::splat(0.5));
        assert!(result.is_some());

        let (t, hit_point) = result.unwrap();
        assert!(t > 0.0);
        assert!((hit_point.x - (-0.5)).abs() < 0.001); // Should hit left face
    }

    #[test]
    fn test_ray_box_intersection_miss() {
        let ray = Ray::new(Vec3::new(-5.0, 2.0, 0.0), Vec3::X);
        let result = ray_box_intersection(&ray, Vec3::ZERO, Vec3::splat(0.5));
        assert!(result.is_none());
    }

    #[test]
    fn test_ray_box_intersection_behind() {
        let ray = Ray::new(Vec3::new(-5.0, 0.0, 0.0), Vec3::NEG_X);
        let result = ray_box_intersection(&ray, Vec3::ZERO, Vec3::splat(0.5));
        assert!(result.is_none());
    }

    #[test]
    fn test_ray_box_intersection_from_inside() {
        // Ray starting inside the box
        let ray = Ray::new(Vec3::ZERO, Vec3::X);
        let result = ray_box_intersection(&ray, Vec3::ZERO, Vec3::splat(0.5));
        assert!(result.is_some());

        let (t, hit_point) = result.unwrap();
        assert!(t > 0.0);
        assert!((hit_point.x - 0.5).abs() < 0.001); // Exits through right face
    }

    #[test]
    fn test_ray_box_intersection_corner() {
        // Ray hitting corner area
        let ray = Ray::new(Vec3::new(-5.0, 0.4, 0.4), Vec3::X);
        let result = ray_box_intersection(&ray, Vec3::ZERO, Vec3::splat(0.5));
        assert!(result.is_some());
    }

    #[test]
    fn test_ray_box_intersection_offset_center() {
        // Box not at origin
        let ray = Ray::new(Vec3::new(-5.0, 5.0, 5.0), Vec3::X);
        let result = ray_box_intersection(&ray, Vec3::new(0.0, 5.0, 5.0), Vec3::splat(0.5));
        assert!(result.is_some());
    }

    // =========================================================================
    // GizmoVertex tests
    // =========================================================================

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

    // =========================================================================
    // GizmoUniform tests
    // =========================================================================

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
