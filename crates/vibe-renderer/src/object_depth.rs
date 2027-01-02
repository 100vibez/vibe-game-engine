//! Draws how far objects are, into a depth texture of the caller.
//!
//! A program that draws something of its own over a finished picture needs the distance of
//! what the picture shows. The depth of the frame itself does not fit: it has the size that
//! is drawn, which can be another than that of the picture, and temporal anti-aliasing moves
//! it by a part of a pixel in each frame.

use glam::Mat4;
use wgpu::{BindGroup, Buffer, BufferUsages, Device, Queue, RenderPipeline, TextureView};

use crate::culling::Frustum;
use crate::objects::{create_objects_layout, DrawObject, ObjectTable, SurfaceKind};
use crate::pbr::{create_material_texture_bind_group, create_material_texture_bind_group_layout};
use crate::shader::create_material_shader;
use crate::terrain::{shadow_pipeline, TerrainFrame, TerrainView};
use crate::texture_utils::DefaultTextures;
use crate::timing::TimedEncoder;
use crate::vertex::Vertex;
use crate::work::{CountedDevice, CountedQueue};

/// The format of the depth textures that [`ObjectDepth`] draws into.
pub const OBJECT_DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

/// Which triangles a pipeline draws.
#[derive(Clone, Copy)]
struct Kind {
    /// With the holes of materials with an alpha cutoff.
    masked: bool,
    /// From both sides.
    both_sides: bool,
}

/// Draws the depth of objects as a camera sees them.
///
/// It draws the same triangles as the picture: the back of a surface only where the picture
/// shows it, and no holes of a material with an alpha cutoff.
pub struct ObjectDepth {
    /// Solid and masked surfaces, each from the front only and from both sides.
    pipelines: [[RenderPipeline; 2]; 2],
    /// For the ground from a grid of heights, made when a scene first has one.
    ground: std::sync::OnceLock<RenderPipeline>,
    camera_layout: wgpu::BindGroupLayout,
    camera: Buffer,
    camera_group: BindGroup,
    untextured: BindGroup,
}

impl ObjectDepth {
    /// Creates the pipelines.
    #[must_use]
    pub fn new(device: &Device, queue: &Queue) -> Self {
        let camera_layout = create_camera_layout(device);
        let material_layout =
            create_material_texture_bind_group_layout(device, "Object Depth Material Layout");
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Object Depth Pipeline Layout"),
            bind_group_layouts: &[
                Some(&camera_layout),
                Some(&create_objects_layout(device)),
                Some(&material_layout),
            ],
            immediate_size: 0,
        });
        let pipelines = [false, true].map(|masked| {
            [false, true]
                .map(|both_sides| create_pipeline(device, &layout, Kind { masked, both_sides }))
        });
        let camera = device.make_buffer(&wgpu::BufferDescriptor {
            label: Some("Object Depth Camera"),
            size: std::mem::size_of::<[[f32; 4]; 4]>() as u64,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let camera_group = device.make_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Object Depth Camera"),
            layout: &camera_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: camera.as_entire_binding(),
            }],
        });
        let textures = DefaultTextures::new(device, queue);
        let untextured = create_material_texture_bind_group(
            device,
            &material_layout,
            &textures.material_views(),
            "Object Depth Default Material",
        );
        Self {
            pipelines,
            ground: std::sync::OnceLock::new(),
            camera_layout,
            camera,
            camera_group,
            untextured,
        }
    }

    /// Clears `target` to the far end and draws the objects of `table` that `sees` chooses,
    /// as seen with the view and projection `view_proj`. `target` has the format
    /// [`OBJECT_DEPTH_FORMAT`] and any size.
    ///
    /// With `ground`, the ground from a grid of heights is drawn too, in the pieces that
    /// the camera of the last frame saw, without what lies under a road.
    ///
    /// Call it between two frames: it takes the place of the lists of the last one.
    pub fn draw(
        &self,
        (device, queue): (&Device, &Queue),
        (table, ground): (&mut ObjectTable, Option<&TerrainFrame>),
        view_proj: &Mat4,
        target: &TextureView,
        sees: impl Fn(&DrawObject) -> bool,
    ) {
        let matrix = view_proj.to_cols_array_2d();
        queue.upload_buffer(&self.camera, 0, bytemuck::bytes_of(&matrix));
        table.begin_frame(device, 1);
        let frustum = Frustum::from_view_proj(view_proj);
        let list = table.list(queue, None, |object| {
            sees(object) && frustum.intersects_sphere(object.bounds.center, object.bounds.radius)
        });

        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("Object Depth"),
        });
        {
            let mut pass = encoder.start_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Object Depth Pass"),
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: target,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_bind_group(0, &self.camera_group, &[]);
            let textures = Some((2, &self.untextured));
            table.draw(&mut pass, &list, 1, textures, |object| self.choose(object));
            if let Some(ground) = ground {
                self.draw_ground(device, &mut pass, ground);
            }
        }
        queue.submit([encoder.finish()]);
    }

    /// Draws the ground from a grid of heights into `pass`, with the camera of the pass.
    fn draw_ground(&self, device: &Device, pass: &mut wgpu::RenderPass<'_>, ground: &TerrainFrame) {
        let pipeline = self.ground.get_or_init(|| {
            let depth = (false, true);
            shadow_pipeline(device, &self.camera_layout, OBJECT_DEPTH_FORMAT, depth)
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &self.camera_group, &[]);
        ground.on_gpu.draw(pass, 1, TerrainView::Camera);
    }

    /// The pipeline for an object. The picture shows both sides of transparent surfaces.
    fn choose(&self, object: &DrawObject) -> &RenderPipeline {
        let masked = object.kind == SurfaceKind::Masked;
        let both_sides = object.double_sided || object.kind == SurfaceKind::Transparent;
        &self.pipelines[usize::from(masked)][usize::from(both_sides)]
    }
}

fn create_camera_layout(device: &Device) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Object Depth Camera Layout"),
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
    })
}

/// A pipeline with the shader of the shadow maps, which writes the depth of what a light
/// sees. Here a camera is in the place of the light.
fn create_pipeline(device: &Device, layout: &wgpu::PipelineLayout, kind: Kind) -> RenderPipeline {
    let module =
        create_material_shader(device, &shader_file!("shadow.wgsl"), "Object Depth Shader");
    let vertex = if kind.masked { "vs_masked" } else { "vs_main" };
    device.make_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("Object Depth Pipeline"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: &module,
            entry_point: Some(vertex),
            buffers: &[Some(Vertex::desc())],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        },
        fragment: kind.masked.then(|| wgpu::FragmentState {
            module: &module,
            entry_point: Some("fs_masked"),
            targets: &[],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        }),
        primitive: wgpu::PrimitiveState {
            cull_mode: (!kind.both_sides).then_some(wgpu::Face::Back),
            ..Default::default()
        },
        depth_stencil: Some(wgpu::DepthStencilState {
            format: OBJECT_DEPTH_FORMAT,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::Less),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        }),
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    })
}
