//! The picture of the living sun: a render pass of the game. The lamp gives the light.
//!
//! The pass comes after the solid objects and before reflections. It draws where a small dim
//! ball stands in the scene, which gives the sun its depth.
use std::sync::{Arc, Mutex};

use glam::{Mat4, Vec3};
use vibe_engine::renderer::graph::{RenderPassBuilder, RenderPassExecutionContext};
use vibe_engine::renderer::work::prelude::*;
use vibe_engine::renderer::{
    Added, FrameBuilder, FrameTargets, GameFeature, KeptPass, NodeContext, PassResources, Point,
    RenderFeature,
};

use crate::bowl::Sun;

/// What the sun looks like in this frame. The game sets it from the curve of the lamp.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SunLook {
    /// Middle of the sun in the world, in metres.
    pub centre: Vec3,
    /// Radius in metres. Nothing is drawn at 0.
    pub radius: f32,
    /// Luminance of the hot surface in cd/m², as the picture shows it.
    pub luminance: f32,
    /// Luminance that the glow and the tongues beside the ball are measured by, in cd/m². The same
    /// as `luminance` for a picture without local exposure, which would flatten a strong glow into
    /// a disc.
    pub glow: f32,
    /// EV100 of the camera, as in its `CameraExposure`: the picture is exposed before the pass.
    pub ev100: f32,
    /// 0 for the quiet ember, 1 for the open sun.
    pub life: f32,
    /// Seconds. The surface moves with it and stands still when it does.
    pub time: f32,
}

/// Diameters in metres between which the quiet ember becomes the living sun.
const EMBER_TO_SUN: (f32, f32) = (0.016, 0.05);

impl SunLook {
    /// The look of the sun at a point of the game's one curve, which also sets the lamp.
    /// `luminance` and `glow` are those of the open sun, whose brightness on the curve is 1.
    #[must_use]
    pub fn of(sun: &Sun, centre: Vec3, [luminance, glow]: [f32; 2], ev100: f32, time: f32) -> Self {
        let (ember, open) = EMBER_TO_SUN;
        let grown = ((sun.diameter - ember) / (open - ember)).clamp(0.0, 1.0);
        Self {
            centre,
            radius: sun.diameter * 0.5,
            luminance: luminance * sun.brightness,
            glow: glow * sun.brightness,
            ev100,
            life: grown * grown * (3.0 - 2.0 * grown),
            time,
        }
    }
}

/// How much the lamp gives at a time, around 1: the light of the walls moves with the surface.
/// It stays 1 while `on` is false.
#[must_use]
pub fn breath(time: f32, on: bool) -> f32 {
    if !on {
        return 1.0;
    }
    1.0 + 0.02 * (time * 0.9).sin() + 0.012 * (time * 2.3 + 1.0).sin()
}

/// The handle that the game keeps, to change the look from frame to frame.
#[derive(Clone)]
pub struct LivingSun(Arc<Mutex<SunLook>>);
vibe_engine::resource!(LivingSun);

impl Default for LivingSun {
    /// No sun yet: its radius is 0.
    fn default() -> Self {
        Self::new(SunLook {
            centre: Vec3::ZERO,
            radius: 0.0,
            luminance: 0.0,
            glow: 0.0,
            ev100: 0.0,
            life: 0.0,
            time: 0.0,
        })
    }
}

impl LivingSun {
    /// A sun with this look.
    #[must_use]
    pub fn new(look: SunLook) -> Self {
        Self(Arc::new(Mutex::new(look)))
    }

    /// Sets the look of the next frame.
    pub fn set(&self, look: SunLook) {
        *self.0.lock().expect("sun look lock poisoned") = look;
    }

    /// The look that the next frame has.
    #[must_use]
    pub fn look(&self) -> SunLook {
        *self.0.lock().expect("sun look lock poisoned")
    }

    /// The feature for [`vibe_engine::renderer::RenderConfig::added`].
    #[must_use]
    pub fn feature(&self) -> Added {
        Added {
            point: Point::AfterSolid,
            feature: GameFeature::new(SunFeature {
                look: Arc::clone(&self.0),
                passes: KeptPass::default(),
            }),
        }
    }
}

struct SunFeature {
    look: Arc<Mutex<SunLook>>,
    passes: KeptPass<SunPass>,
}

impl RenderFeature for SunFeature {
    fn name(&self) -> &'static str {
        "living sun"
    }

    fn build(&mut self, frame: &mut FrameBuilder, targets: &mut FrameTargets) {
        let (picture, depth, desc) = (targets.hdr, targets.depth, frame.picture_desc());
        let format = desc.format;
        let with_sun = frame.create_texture(self.name(), desc);
        let pass = RenderPassBuilder::new(self.name())
            .read_many([picture, depth])
            .add_color_attachment(with_sun, None)
            .write(with_sun);
        let node = self.passes.node(frame.plan(), &());
        let init = move |ctx: &RenderPassExecutionContext<'_>| SunPass::new(ctx.device, format);
        let look = Arc::clone(&self.look);
        frame.add_pass(pass, targets, node, init, move |pass, ctx, resources| {
            let look = *look.lock().expect("sun look lock poisoned");
            let views = [resources.texture(picture)?, resources.texture(depth)?];
            let target = resources.texture(with_sun)?;
            pass.draw(
                ctx,
                [&*views[0], &*views[1]],
                &target,
                &numbers(&look, resources),
            );
            Ok(())
        });
        targets.replace_picture(with_sun);
    }
}

/// The numbers of the shader, in the order of its `Sun`.
fn numbers(look: &SunLook, resources: &PassResources) -> Vec<u8> {
    let to_clip: Mat4 = resources.camera_projection * resources.camera_view;
    let pixel = 2.0 / (resources.camera_projection.y_axis.y * resources.target_size.1 as f32);
    to_clip
        .to_cols_array()
        .into_iter()
        .chain(to_clip.inverse().to_cols_array())
        .chain(resources.camera_position.extend(look.time).to_array())
        .chain(look.centre.extend(look.radius).to_array())
        .chain([
            look.luminance / (1.2 * look.ev100.exp2()),
            look.life,
            pixel,
            look.glow / (1.2 * look.ev100.exp2()),
        ])
        .flat_map(f32::to_le_bytes)
        .collect()
}

/// Bytes of the shader's `Sun`.
const NUMBERS: u64 = (16 + 16 + 4 + 4 + 4) * 4;

struct SunPass {
    pipeline: wgpu::RenderPipeline,
    numbers: wgpu::Buffer,
}

impl SunPass {
    fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("living sun"),
            source: wgpu::ShaderSource::Wgsl(include_str!("living_sun/sun.wgsl").into()),
        });
        let pipeline = device.make_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("living sun"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(format.into())],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });
        let numbers = device.make_buffer(&wgpu::BufferDescriptor {
            label: Some("living sun"),
            size: NUMBERS,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Self { pipeline, numbers }
    }

    fn draw(
        &self,
        ctx: &mut NodeContext<'_>,
        [picture, depth]: [&wgpu::TextureView; 2],
        target: &wgpu::TextureView,
        numbers: &[u8],
    ) {
        ctx.queue.upload_buffer(&self.numbers, 0, numbers);
        let entry = |binding, resource| wgpu::BindGroupEntry { binding, resource };
        let group = ctx.device.make_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("living sun"),
            layout: &self.pipeline.get_bind_group_layout(0),
            entries: &[
                entry(0, wgpu::BindingResource::TextureView(picture)),
                entry(1, wgpu::BindingResource::TextureView(depth)),
                entry(2, self.numbers.as_entire_binding()),
            ],
        });
        let mut pass = ctx.encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("living sun"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
                depth_slice: None,
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.draw_counted(0..3, 0..1);
    }
}
