//! The grid of the viewport (REQ-EDITOR-071, REQ-EDITOR-180).
//!
//! A pass of its own over the picture of the scene: one triangle covers the picture, and the
//! shader (`shaders/grid.wgsl`) finds for each pixel where its ray meets the plane of the
//! grid and how much of the pixel the lines there cover. The grid has no edge: it reaches the
//! horizon, its lines are never finer than a pixel, and lines that would lie closer together
//! than a few pixels give way to lines ten times as far apart.
//!
//! The grid is drawn twice. Over empty space the second pass lays the lines over the picture.
//! On a surface at the grid's height the first pass multiplies its light by most of what the
//! lines do, so that they keep to its brightness, and the second lays the rest of them and the
//! axes, in their colours, over it, so that they stay readable on a dark floor (REQ-EDITOR-180,
//! criterion 8). A pixel is shared between the two by how far below the plane the scene's
//! surface there lies.

use bytemuck::{Pod, Zeroable};
use glam::Vec3;
use wgpu::util::DeviceExt;

use vibe_renderer::Projection;

use crate::shell::theme::tokens::{AXIS_X, AXIS_Y, AXIS_Z};
use crate::viewport::OrbitCamera;

/// How much nearer than it is the grid counts in perspective, as a share of the distance, so
/// that it is seen on a floor that lies in its plane. The depth of a perspective picture loses
/// precision with the square of the distance, so the margin grows with it.
const LIFT: f32 = 0.002;
/// The step of the depth near its far end, where a perspective picture has its distant
/// things: that of a 32-bit float under 1, and of 24 bits.
const DEPTH_STEP: f32 = 1.0 / 16_777_216.0;
/// The least by which the grid counts as nearer in perspective, in steps of the depth. At a
/// kilometre [`LIFT`] is three steps, and a graphics card does not give the depth of a floor
/// to the step where it is seen at the horizon: on an RTX 2080 SUPER the grid had gaps there
/// with 8 steps and none from 12 on (ADR-0198).
const LEAST_LIFT: f32 = 32.0;
/// How much nearer than it is the grid counts in orthographic projection, in metres. There
/// the depth is a linear function of the distance and as precise near as far: what the grid
/// works out and what the floor's triangles give differ by the rounding of 32-bit floats, a
/// few hundredths of a millimetre at a kilometre. Two millimetres hold the floor's grid
/// without gaps, and hide it under anything thicker (issue #817).
const ORTHOGRAPHIC_LIFT: f32 = 0.002;
/// The colour of a minor line, every metre, in linear light with its opacity.
const MINOR: [f32; 4] = [0.8, 0.8, 0.8, 0.24];
/// The colour of a major line, every ten metres.
const MAJOR: [f32; 4] = [0.8, 0.8, 0.8, 0.42];
/// The widths of a minor line, a major line and an axis, in points.
const WIDTHS: [f32; 3] = [1.0, 1.5, 2.0];
/// The spacing in points below which minor lines fade out, giving way to the major lines.
/// They are gone at a tenth of it.
const GIVE_WAY: f32 = 16.0;
/// The band above the horizon, in points, over which the lines turn into their average
/// colour: below its lower end only the average is drawn.
const HORIZON: [f32; 2] = [2.0, 12.0];
/// How far below the plane, in metres, the scene's surface at a pixel still counts wholly as
/// lying in it, and from where it counts as empty space. The first is about the relief of a
/// floor's surface, cobbles or boards; the second the height of a step.
const SURFACE_BAND: [f32; 2] = [0.05, 0.25];
/// The brightness in linear light of the surface on which the lines do what they do over
/// empty space: about that of the floor of a new scene in the sun (REQ-EDITOR-097). On a
/// surface at the grid's height, the lines together do to this brightness what they do over
/// empty space, and a darker surface gets fainter lines of much the same contrast.
const SURFACE_REFERENCE: f32 = 0.33;
/// The share of the lines' opacity that is laid over a surface at the grid's height, so that
/// they stay readable on a dark one; the rest of what they do there multiplies its light.
const LAID_ON_SURFACE: f32 = 0.2;
/// The opacity of the axes on a surface at the grid's height, as a share of theirs over
/// empty space: laid over it in their colours, so that they read as the axes on any floor.
const AXES_ON_SURFACE: f32 = 0.85;

/// The plane that the grid lies in: through the origin, across one axis of the world.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GridPlane {
    /// The ground, across Y: the plane of X and Z.
    Ground,
    /// Across Z: the plane of X and Y, seen from the front or the back.
    Front,
    /// Across X: the plane of Z and Y, seen from a side.
    Side,
}

impl GridPlane {
    /// The plane for the camera: the ground in perspective, and in orthographic projection
    /// the plane that faces the camera most, so that a view from the front or a side shows
    /// a grid rather than the edge of the ground.
    #[must_use]
    pub fn for_camera(camera: &OrbitCamera) -> Self {
        if !camera.orthographic {
            return Self::Ground;
        }
        let forward = camera.forward().abs();
        if forward.y >= forward.x && forward.y >= forward.z {
            Self::Ground
        } else if forward.z >= forward.x {
            Self::Front
        } else {
            Self::Side
        }
    }

    /// The normal and the two axes in the plane, `u` and `v`.
    #[must_use]
    pub fn axes(self) -> (Vec3, Vec3, Vec3) {
        match self {
            Self::Ground => (Vec3::Y, Vec3::X, Vec3::Z),
            Self::Front => (Vec3::Z, Vec3::X, Vec3::Y),
            Self::Side => (Vec3::X, Vec3::Z, Vec3::Y),
        }
    }

    /// The colours of the lines where `u` is 0 and where `v` is 0: each that of the axis
    /// of the world that it follows.
    fn axis_colours(self) -> (egui::Color32, egui::Color32) {
        match self {
            Self::Ground => (AXIS_Z, AXIS_X),
            Self::Front => (AXIS_Y, AXIS_X),
            Self::Side => (AXIS_Y, AXIS_Z),
        }
    }
}

/// What the shader of the grid is given, as `Grid` in `grid.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct GridUniform {
    view_proj: [[f32; 4]; 4],
    inverse: [[f32; 4]; 4],
    normal: [f32; 4],
    u_axis: [f32; 4],
    v_axis: [f32; 4],
    u_zero: [f32; 4],
    v_zero: [f32; 4],
    minor: [f32; 4],
    major: [f32; 4],
    sizes: [f32; 4],
    horizon: [f32; 4],
    frame: [f32; 4],
    surface: [f32; 4],
    axes_on_surface: [f32; 4],
}

impl GridUniform {
    /// The grid as `camera` sees it in a picture of `size` pixels, with `scale` pixels to a
    /// point.
    #[must_use]
    pub fn new(camera: &OrbitCamera, [width, height]: [u32; 2], scale: f32) -> Self {
        let (width, height) = (width.max(1) as f32, height.max(1) as f32);
        let view_proj = camera.view_projection_matrix(width / height);
        let plane = GridPlane::for_camera(camera);
        let (normal, u, v) = plane.axes();
        let (u_zero, v_zero) = plane.axis_colours();
        // Lines are never finer than a pixel.
        let [minor, major, axis] = WIDTHS.map(|width| (width * scale).max(1.0));
        Self {
            view_proj: view_proj.to_cols_array_2d(),
            inverse: view_proj.inverse().to_cols_array_2d(),
            normal: normal.extend(0.0).to_array(),
            u_axis: u.extend(0.0).to_array(),
            v_axis: v.extend(0.0).to_array(),
            u_zero: linear(u_zero),
            v_zero: linear(v_zero),
            minor: MINOR,
            major: MAJOR,
            sizes: [minor, major, axis, GIVE_WAY * scale],
            horizon: [HORIZON[0] * scale, HORIZON[1] * scale, 0.0, 0.0],
            frame: [width, height, depth_lift(camera), least_lift(camera)],
            surface: [
                SURFACE_BAND[0],
                SURFACE_BAND[1],
                SURFACE_REFERENCE,
                LAID_ON_SURFACE,
            ],
            axes_on_surface: [AXES_ON_SURFACE, 0.0, 0.0, 0.0],
        }
    }
}

/// How much the grid's depth is taken down, in the units of the clip space's z, so that it
/// is nearer by [`LIFT`] of its distance in perspective and by [`ORTHOGRAPHIC_LIFT`] in
/// orthographic projection. The shader divides it by the clip space's w, which is the
/// distance in perspective and 1 in orthographic projection.
fn depth_lift(camera: &OrbitCamera) -> f32 {
    match camera.lens().projection {
        Projection::Perspective { near, .. } => near * LIFT,
        Projection::Orthographic { near, far, .. } => {
            ORTHOGRAPHIC_LIFT / (far - near).max(f32::EPSILON)
        }
    }
}

/// The least by which the grid's depth is taken down in perspective, in the units of the
/// depth itself: [`LEAST_LIFT`] of its steps. None in orthographic projection, whose depth is
/// as precise far away as near.
fn least_lift(camera: &OrbitCamera) -> f32 {
    match camera.lens().projection {
        Projection::Perspective { .. } => LEAST_LIFT * DEPTH_STEP,
        Projection::Orthographic { .. } => 0.0,
    }
}

/// The colour of a theme in linear light, as the shader gives it to an sRGB picture.
fn linear(colour: egui::Color32) -> [f32; 4] {
    egui::Rgba::from(colour).to_array()
}

/// The pipelines of the grid and what they read.
pub struct GridRenderer {
    /// Everywhere: the grid laid over the picture, all of it over empty space and on a
    /// surface a part of the lines' opacity and the axes.
    laid: wgpu::RenderPipeline,
    /// On a surface at the grid's height: the lines multiply its light.
    multiply: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    uniform: wgpu::Buffer,
    /// The uniform and the depth of the scene, once the depth is known.
    group: Option<wgpu::BindGroup>,
}

impl GridRenderer {
    /// Creates the pipelines for pictures of the format `format`, with a depth texture of the
    /// format `Depth32Float` that holds the depth of the scene. Nothing is drawn before
    /// [`GridRenderer::set_depth`].
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Grid Shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shaders/grid.wgsl").into()),
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Grid Layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        });
        let uniform = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Grid"),
            contents: bytemuck::bytes_of(&GridUniform::new(&OrbitCamera::default(), [1, 1], 1.0)),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let pipeline =
            |entry, blend| create_pipeline(device, &layout, &module, (format, blend), entry);
        Self {
            laid: pipeline("fs_over", wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
            multiply: pipeline("fs_multiply", MULTIPLY_TWICE),
            layout,
            uniform,
            group: None,
        }
    }

    /// Sets the depth of the scene that the grid is drawn over: the view of the texture that
    /// the pass of [`GridRenderer::render`] has as its depth, read-only.
    pub fn set_depth(&mut self, device: &wgpu::Device, depth: &wgpu::TextureView) {
        self.group = Some(device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Grid"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(depth),
                },
            ],
        }));
    }

    /// Sets the camera, the size of the picture in pixels and the pixels to a point.
    pub fn update(&self, queue: &wgpu::Queue, camera: &OrbitCamera, size: [u32; 2], scale: f32) {
        let grid = GridUniform::new(camera, size, scale);
        queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&grid));
    }

    /// Draws the grid: what multiplies the surfaces at its height, then what is laid over.
    pub fn render(&self, pass: &mut wgpu::RenderPass<'_>) {
        let Some(group) = &self.group else {
            return;
        };
        pass.set_bind_group(0, group, &[]);
        for pipeline in [&self.multiply, &self.laid] {
            pass.set_pipeline(pipeline);
            pass.draw(0..3, 0..1);
        }
    }
}

/// The blending of the grid on a surface: the picture times twice the shader's colour, so
/// that a colour of 0.5 leaves it as it is and the lines can make it up to twice as bright.
/// The picture's alpha is kept.
const MULTIPLY_TWICE: wgpu::BlendState = wgpu::BlendState {
    color: wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::Dst,
        dst_factor: wgpu::BlendFactor::Src,
        operation: wgpu::BlendOperation::Add,
    },
    alpha: wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::Zero,
        dst_factor: wgpu::BlendFactor::One,
        operation: wgpu::BlendOperation::Add,
    },
};

fn create_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    module: &wgpu::ShaderModule,
    (format, blend): (wgpu::TextureFormat, wgpu::BlendState),
    entry_point: &str,
) -> wgpu::RenderPipeline {
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("Grid Pipeline Layout"),
        bind_group_layouts: &[Some(layout)],
        immediate_size: 0,
    });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("Grid Pipeline"),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some("vs_main"),
            buffers: &[],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some(entry_point),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: Some(blend),
                write_mask: wgpu::ColorWrites::ALL,
            })],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: Some(wgpu::DepthStencilState {
            format: wgpu::TextureFormat::Depth32Float,
            depth_write_enabled: Some(false),
            depth_compare: Some(wgpu::CompareFunction::Less),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::viewport::AxisView;
    use glam::Vec4;

    fn orthographic(view: AxisView) -> OrbitCamera {
        let mut camera = OrbitCamera::default();
        camera.orthographic = true;
        camera.look_along(view);
        camera
    }

    /// REQ-EDITOR-180, criterion 5: in perspective the grid is the ground, and an
    /// orthographic view along an axis has the grid across that axis.
    #[test]
    fn req_editor_180_the_plane_faces_an_orthographic_view() {
        assert_eq!(
            GridPlane::for_camera(&OrbitCamera::default()),
            GridPlane::Ground
        );
        let mut low = OrbitCamera::default();
        low.pitch = 0.01;
        assert_eq!(GridPlane::for_camera(&low), GridPlane::Ground);
        let planes = [
            (AxisView::Top, GridPlane::Ground),
            (AxisView::Bottom, GridPlane::Ground),
            (AxisView::Front, GridPlane::Front),
            (AxisView::Back, GridPlane::Front),
            (AxisView::Right, GridPlane::Side),
            (AxisView::Left, GridPlane::Side),
        ];
        for (view, plane) in planes {
            assert_eq!(
                GridPlane::for_camera(&orthographic(view)),
                plane,
                "{view:?}"
            );
            let normal = GridUniform::new(&orthographic(view), [300, 200], 1.0).normal;
            let normal = Vec4::from_array(normal).truncate();
            assert!(
                normal.dot(orthographic(view).forward()).abs() > 0.99,
                "{view:?}"
            );
        }
    }

    /// REQ-EDITOR-180, criterion 2: no line is finer than a pixel, at any scale.
    #[test]
    fn req_editor_180_no_line_is_finer_than_a_pixel() {
        for scale in [0.5, 1.0, 1.5, 2.0, 3.0] {
            let sizes = GridUniform::new(&OrbitCamera::default(), [300, 200], scale).sizes;
            let widths = &sizes[..3];
            assert!(
                widths.iter().all(|width| *width >= 1.0),
                "{scale}: {widths:?}"
            );
            assert!(widths[0] <= widths[1] && widths[1] <= widths[2]);
        }
    }

    /// The depth that the shader writes for a point of the grid, as `fs_main` works it out.
    fn grid_depth(camera: &OrbitCamera, point: Vec3) -> f32 {
        let grid = GridUniform::new(camera, [300, 200], 1.0);
        let clip = camera.view_projection_matrix(1.5) * point.extend(1.0);
        clip.z / clip.w - (grid.frame[2] / clip.w).max(grid.frame[3])
    }

    /// The depth of a point as the scene's triangles give it.
    fn scene_depth(camera: &OrbitCamera, point: Vec3) -> f32 {
        let clip = camera.view_projection_matrix(1.5) * point.extend(1.0);
        clip.z / clip.w
    }

    /// REQ-EDITOR-180, criterion 7: in orthographic projection the grid counts 2 millimetres
    /// nearer than it is, from close and from far, and in perspective 0.2 % of its distance,
    /// and not less than 32 steps of the depth:
    /// something a centimetre above its plane is in front of it in the Top and Front views.
    #[test]
    fn req_editor_180_the_grid_is_lifted_by_millimetres_in_orthographic_projection() {
        for (view, up) in [(AxisView::Top, Vec3::Y), (AxisView::Front, Vec3::Z)] {
            for distance in [2.0, 65.0, 600.0] {
                let mut camera = orthographic(view);
                // Off the origin, in the plane of the grid.
                let flat = |v: Vec3| v - up * v.dot(up);
                camera.target = flat(Vec3::new(3.0, 1.0, -2.0));
                camera.distance = distance;
                let point = camera.target + flat(Vec3::new(1.5, 0.5, 0.5));
                let grid = grid_depth(&camera, point);
                let lifted = scene_depth(&camera, point + up * ORTHOGRAPHIC_LIFT);
                let error = (grid - lifted).abs() / (lifted - scene_depth(&camera, point));
                assert!(error < 0.01, "{view:?} from {distance} m: {error}");
                let above = scene_depth(&camera, point + up * 0.01);
                assert!(above < grid, "{view:?} from {distance} m");
            }
        }
        let camera = OrbitCamera::default();
        let point = Vec3::new(1.0, 0.0, -1.0);
        let distance = camera.position().distance(point);
        let toward = (camera.position() - point).normalize();
        let lifted = scene_depth(&camera, point + toward * distance * LIFT);
        let grid = grid_depth(&camera, point);
        assert!((grid - lifted).abs() < 1e-6, "{grid} and {lifted}");
        // Far away, where that share is less than the depth can tell, by 32 of its steps.
        let far = Vec3::new(0.0, 0.0, -1500.0);
        let lift = scene_depth(&camera, far) - grid_depth(&camera, far);
        assert!(
            (lift / DEPTH_STEP - LEAST_LIFT).abs() < 1.0,
            "{}",
            lift / DEPTH_STEP
        );
        let share = scene_depth(&camera, far)
            - scene_depth(&camera, far + (camera.position() - far) * LIFT);
        assert!(share < lift, "{share} and {lift}");
    }

    /// REQ-EDITOR-180, criterion 4: the lines on the axes have the colours of the axes.
    #[test]
    fn req_editor_180_the_axes_have_their_colours() {
        let (z, x) = GridPlane::Ground.axis_colours();
        assert_eq!((z, x), (AXIS_Z, AXIS_X));
        assert_eq!(GridPlane::Front.axis_colours(), (AXIS_Y, AXIS_X));
        assert_eq!(GridPlane::Side.axis_colours(), (AXIS_Y, AXIS_Z));
    }
}
