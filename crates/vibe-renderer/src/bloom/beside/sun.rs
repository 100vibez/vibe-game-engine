//! The disc of the sun in the small picture of what glows beside the picture (REQ-RND-111).

use std::sync::{Arc, OnceLock};

use bytemuck::{Pod, Zeroable};
use glam::Vec3;
use wgpu::{BindingResource, Buffer, Device, RenderPipeline, TextureView};

use super::band::Band;
use super::LEAST_WIDTH;
use crate::bloom::beside_pipelines::{light_targets, read_depth, SAMPLES};
use crate::pass::kept_uniform::KeptUniform;
use crate::pass::{NodeContext, NodeError, PassResources};
use crate::shader;
use crate::work::prelude::*;

/// The angle from the middle of the sun to its edge. NOTE: It must match SUN_RADIUS in
/// sun_disc.wgsl!
const SUN_RADIUS: f32 = 0.004_653;
/// NOTE: Three times CORNERS in glow_beside_sun.wgsl.
const VERTICES: u32 = 96;

/// The disc at the far plane, where the camera sees it, as the shader reads it.
#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub(super) struct SunDisc {
    middle: [f32; 3],
    /// How many times wider it is drawn.
    wider: f32,
    right: [f32; 4],
    up: [f32; 4],
}

impl SunDisc {
    /// The disc of the sun of a frame, if the camera looks that way.
    pub fn of(resources: &PassResources, band: &Band) -> Option<Self> {
        let (towards, light) = resources.air.as_ref()?.sun?;
        let far = resources.camera_projection_unjittered.inverse();
        // A little nearer, so that rounding does not put it behind the far plane.
        let deep = far.project_point3(Vec3::Z).z.abs() * 0.999;
        let steep = towards.dot(-resources.camera_view.row(2).truncate());
        if light <= 0.0 || steep < 0.01 || !deep.is_finite() {
            return None;
        }
        let distance = deep / steep;
        let middle = band.eye + towards * distance;
        let radius = distance * SUN_RADIUS.tan();
        let (right, up) = towards.any_orthonormal_pair();
        let least = LEAST_WIDTH / 2.0 * band.pixel(middle);
        Some(Self {
            middle: middle.to_array(),
            wider: (least / radius).max(1.0),
            right: (right * radius).extend(0.0).to_array(),
            up: (up * radius).extend(0.0).to_array(),
        })
    }

    /// The ball around it, as it is drawn.
    pub fn ball(&self) -> (Vec3, f32) {
        let radius = Vec3::from_slice(&self.right[..3]).length();
        (Vec3::from(self.middle), radius * self.wider)
    }
}

/// The pipeline of the disc and its layout. Made with the first sun near the edge.
type Made = Arc<OnceLock<(wgpu::BindGroupLayout, RenderPipeline)>>;

/// Draws the disc.
#[derive(Default)]
pub(super) struct SunPass {
    made: Made,
    disc: Option<KeptUniform>,
}

impl SunPass {
    /// What makes the pipeline, until it is made.
    pub fn unmade(&self) -> Option<impl FnOnce(&Device) + Send + 'static> {
        let made = Arc::clone(&self.made);
        made.get().is_none().then(|| {
            move |device: &Device| {
                made.get_or_init(|| create(device));
            }
        })
    }

    /// Writes the disc, and binds what the shader reads.
    pub fn write(
        &mut self,
        ctx: &mut NodeContext<'_>,
        resources: &PassResources,
        disc: &SunDisc,
        (wide_view_proj, exposure, hiding): (&Buffer, &Buffer, &TextureView),
    ) -> Result<wgpu::BindGroup, NodeError> {
        let size = std::mem::size_of::<SunDisc>();
        let kept = self
            .disc
            .get_or_insert_with(|| KeptUniform::new(ctx.device, "Sun Beside", size));
        kept.write(ctx.queue, bytemuck::bytes_of(disc));
        let (layout, _) = self.made.get_or_init(|| create(ctx.device));
        let view = resources.view()?;
        let read = [
            wide_view_proj.as_entire_binding(),
            view.camera.as_entire_binding(),
            kept.buffer().as_entire_binding(),
            resources.scene()?.fog.as_entire_binding(),
            exposure.as_entire_binding(),
            BindingResource::TextureView(hiding),
            view.sky.as_entire_binding(),
        ];
        let entries = (0..)
            .zip(read)
            .map(|(binding, resource)| wgpu::BindGroupEntry { binding, resource });
        Ok(ctx.bind_groups.get(&wgpu::BindGroupDescriptor {
            label: Some("Sun Beside"),
            layout,
            entries: &entries.collect::<Vec<_>>(),
        }))
    }

    /// Draws it with what [`Self::write`] has bound.
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, group: &wgpu::BindGroup) {
        if let Some((_, pipeline)) = self.made.get() {
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, group, &[]);
            pass.draw_counted(0..VERTICES, 0..1);
        }
    }
}

/// The camera of the small picture and of the frame, the disc, the fog, the exposure, the depth and
/// the sky.
fn sun_layout(device: &Device) -> wgpu::BindGroupLayout {
    let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
        ty,
        count: None,
    };
    let uniform = |binding| {
        let ty = wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        };
        entry(binding, ty)
    };
    let depth = wgpu::BindingType::Texture {
        sample_type: wgpu::TextureSampleType::Depth,
        view_dimension: wgpu::TextureViewDimension::D2,
        multisampled: true,
    };
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Sun Beside"),
        entries: &[
            uniform(0),
            uniform(1),
            uniform(2),
            uniform(3),
            uniform(4),
            entry(5, depth),
            uniform(6),
        ],
    })
}

fn create(device: &Device) -> (wgpu::BindGroupLayout, RenderPipeline) {
    let layout = sun_layout(device);
    let source = [
        shader_file!("fog.wgsl"),
        shader_file!("sun_disc.wgsl"),
        shader_file!("glow_beside_seen.wgsl"),
        shader_file!("glow_beside_wide.wgsl"),
        shader_file!("glow_beside_sun.wgsl"),
        shader_file!("clip_of_place.wgsl"),
    ]
    .concat();
    let module = shader::create_shader_module(device, &source, "Sun Beside");
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("Sun Beside"),
        bind_group_layouts: &[Some(&layout)],
        immediate_size: 0,
    });
    let pipeline = device.make_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("Sun Beside"),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState {
            module: &module,
            entry_point: Some("vs_sun"),
            buffers: &[],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: &module,
            entry_point: Some("fs_sun"),
            targets: &light_targets(false),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: Some(read_depth()),
        multisample: wgpu::MultisampleState {
            count: SAMPLES,
            ..Default::default()
        },
        multiview_mask: None,
        cache: None,
    });
    (layout, pipeline)
}
