//! The finished picture as light, before it is rounded to the steps of the display: what a
//! test reads when the rounding would hide what it measures (#1516).
//!
//! A feature of a game that stands after tone mapping gets that picture (REQ-RND-108,
//! criterion 8). The one here hands it on unchanged and keeps a copy. It uses the public
//! interface of the engine only.

use std::sync::{mpsc, Arc, Mutex};

use vibe_engine::renderer::graph::RenderPassBuilder;
use vibe_engine::renderer::work::prelude::*;
use vibe_engine::renderer::{
    Added, FrameBuilder, FrameTargets, GameFeature, KeptPass, NodeContext, PassGpu, Point, Reads,
    RenderConfig, RenderFeature,
};

const SHADER: &str = r"
@group(0) @binding(0) var picture: texture_2d<f32>;

struct Both {
    @location(0) on: vec4<f32>,
    @location(1) kept: vec4<f32>,
}

@vertex
fn vs(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let corner = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u));
    return vec4<f32>(corner * 2.0 - 1.0, 0.0, 1.0);
}

@fragment
fn fs(@builtin(position) at: vec4<f32>) -> Both {
    let colour = textureLoad(picture, vec2<i32>(at.xy), 0);
    return Both(colour, colour);
}
";

/// The format of the copy: it holds every value of the picture exactly.
const COPY: wgpu::TextureFormat = wgpu::TextureFormat::Rgba32Float;

/// The copy of the last picture, and what reads it back.
struct Held {
    device: wgpu::Device,
    queue: wgpu::Queue,
    copy: wgpu::Texture,
}

type Slot = Arc<Mutex<Option<Held>>>;

/// The pass of [`Keeping`]: its pipeline and the view of its copy, made once.
struct KeepPass {
    pipeline: wgpu::RenderPipeline,
    copy: wgpu::TextureView,
}

/// The pipeline that writes the picture to the next pass and to the copy.
fn pipeline(device: &wgpu::Device, format: wgpu::TextureFormat) -> wgpu::RenderPipeline {
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("keep"),
        source: wgpu::ShaderSource::Wgsl(SHADER.into()),
    });
    device.make_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("keep"),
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
            targets: &[Some(format.into()), Some(COPY.into())],
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    })
}

impl KeepPass {
    fn new(gpu: &PassGpu<'_>, format: wgpu::TextureFormat, size: (u32, u32), slot: &Slot) -> Self {
        let device = gpu.device;
        let copy = device.make_texture(&wgpu::TextureDescriptor {
            label: Some("the picture before the rounding"),
            size: wgpu::Extent3d {
                width: size.0,
                height: size.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: COPY,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = copy.create_view(&wgpu::TextureViewDescriptor::default());
        *slot.lock().expect("the slot") = Some(Held {
            device: device.clone(),
            queue: gpu.queue.clone(),
            copy,
        });
        Self {
            pipeline: pipeline(device, format),
            copy: view,
        }
    }

    fn draw(&self, ctx: &mut NodeContext<'_>, picture: &wgpu::TextureView, on: &wgpu::TextureView) {
        let group = ctx.device.make_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("keep"),
            layout: &self.pipeline.get_bind_group_layout(0),
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(picture),
            }],
        });
        let target = |view| {
            Some(wgpu::RenderPassColorAttachment {
                view,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
                depth_slice: None,
            })
        };
        let mut pass = ctx.encoder.start_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("keep"),
            color_attachments: &[target(on), target(&self.copy)],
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

/// The feature: it hands the tone mapped picture on as it is and keeps a copy of it.
struct Keeping {
    slot: Slot,
    passes: KeptPass<KeepPass>,
}

impl RenderFeature for Keeping {
    fn name(&self) -> &'static str {
        "keep"
    }

    fn reads(&self) -> Reads {
        Reads {
            tone_mapped: true,
            ..Reads::NOTHING
        }
    }

    fn build(&mut self, frame: &mut FrameBuilder, targets: &mut FrameTargets) {
        let picture = frame.need("keep", "the tone mapped picture", targets.ldr_output);
        let Some(picture) = picture else {
            return;
        };
        let desc = frame.tone_mapped_desc();
        let (format, size) = (desc.format, (desc.width, desc.height));
        let on = frame.create_texture("keep", desc);
        let pass = RenderPassBuilder::new("keep")
            .read_many([picture])
            .add_color_attachment(on, None)
            .write(on);
        let node = self.passes.node(frame.plan(), &());
        let slot = self.slot.clone();
        let init = move |gpu: PassGpu<'_>| KeepPass::new(&gpu, format, size, &slot);
        frame.add_pass(pass, targets, node, init, move |pass, ctx, resources| {
            let picture = resources.texture(picture)?;
            let on = resources.texture(on)?;
            pass.draw(ctx, &picture, &on);
            Ok(())
        });
        targets.ldr_output = Some(on);
    }
}

/// Reads the picture before the rounding of a renderer whose configuration has it added.
pub struct BeforeRounding {
    slot: Slot,
    feature: GameFeature,
}

impl BeforeRounding {
    pub fn new() -> Self {
        let slot = Slot::default();
        let feature = GameFeature::new(Keeping {
            slot: slot.clone(),
            passes: KeptPass::default(),
        });
        Self { slot, feature }
    }

    /// `base` with the feature that keeps the picture, after tone mapping.
    pub fn added_to(&self, base: &RenderConfig) -> RenderConfig {
        let mut config = base.clone();
        config.added.push(Added {
            point: Point::AfterToneMapping,
            feature: self.feature.clone(),
        });
        config
    }

    /// The light of the last picture that was drawn: linear, from 0 at black to 1 at white,
    /// row by row, four values for each pixel.
    pub fn light(&self) -> Vec<f32> {
        let held = self.slot.lock().expect("the slot");
        let held = held.as_ref().expect("a picture was drawn");
        let (width, height) = (held.copy.width(), held.copy.height());
        let row = width * 16;
        assert_eq!(
            row % wgpu::COPY_BYTES_PER_ROW_ALIGNMENT,
            0,
            "a width without gaps"
        );
        let buffer = held.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("the picture before the rounding"),
            size: u64::from(row) * u64::from(height),
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut encoder = held
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        encoder.copy_texture_to_buffer(
            held.copy.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: Some(height),
                },
            },
            held.copy.size(),
        );
        held.queue.submit(std::iter::once(encoder.finish()));
        let (sender, receiver) = mpsc::channel();
        buffer
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |result| {
                let _ = sender.send(result);
            });
        let _ = held.device.poll(wgpu::PollType::wait_indefinitely());
        receiver.recv().expect("an answer").expect("mapped");
        let bytes = buffer.slice(..).get_mapped_range().expect("the bytes");
        let values = bytes.as_chunks::<4>().0.iter();
        values.map(|value| f32::from_le_bytes(*value)).collect()
    }
}

/// The step of 255 that linear light is at, before it is rounded to a whole one.
pub fn step(light: f32) -> f32 {
    let light = light.clamp(0.0, 1.0);
    let encoded = if light <= 0.003_130_8 {
        light * 12.92
    } else {
        1.055 * light.powf(1.0 / 2.4) - 0.055
    };
    encoded * 255.0
}
