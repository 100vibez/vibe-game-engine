//! What is seen through beside the picture: transparent bodies and sprites (REQ-RND-111, ADR-0193).
//!
//! They are drawn over each other from the back to the front into the samples of the small
//! picture, and then all together over the light of the solid bodies. White is taken off last, as
//! many thin ones can be brighter than white only together.

use std::sync::{Arc, OnceLock};

use wgpu::{BindGroup, BindingResource, BlendFactor, Buffer, Device, RenderPipeline, TextureView};
use wgpu::{BlendComponent, BlendOperation, BlendState, ColorTargetState, TextureFormat};

use super::texture;
use crate::bloom::beside_pipelines::{
    create_sides, place_target, read_depth, write_depth, Sides, SAMPLES,
};
use crate::objects::DrawObject;
use crate::pass::{GlowSettings, NodeContext, SpriteGlow};
use crate::shader;
use crate::work::prelude::*;

/// The brightness of a target, for one number.
const BRIGHTNESS: TextureFormat = TextureFormat::R16Float;

/// The shader and the layout of the bodies that glow.
type BodyShader = (wgpu::PipelineLayout, wgpu::ShaderModule);

/// What draws what is seen through.
pub(super) struct OverPipelines {
    bodies: Sides,
    /// The depth of the solid bodies that glow, a pixel wider than they are drawn.
    fronts: Sides,
    layout: wgpu::BindGroupLayout,
    /// Covers what is behind, and adds the light.
    lay: [RenderPipeline; 2],
}

impl OverPipelines {
    fn new(device: &Device, (layout, module): &BodyShader) -> Self {
        let shader = (layout, module);
        let bodies = ("vs_glow", Some("fs_over"));
        let fronts = ("vs_front", Some("fs_hide_masked"));
        let lay_layout = lay_layout(device);
        Self {
            bodies: create_sides(device, shader, bodies, (&targets(), &read_depth())),
            fronts: create_sides(device, shader, fronts, (&[], &write_depth())),
            lay: lay_pipelines(device, &lay_layout),
            layout: lay_layout,
        }
    }

    pub fn body(&self, object: &DrawObject) -> &RenderPipeline {
        &self.bodies[usize::from(object.double_sided)]
    }

    pub fn front(&self, object: &DrawObject) -> &RenderPipeline {
        &self.fronts[usize::from(object.double_sided)]
    }
}

/// Everything for what is seen through. What it holds is made with the first of them.
pub(super) struct Over {
    shader: BodyShader,
    pipelines: Arc<OnceLock<OverPipelines>>,
    /// Without and with their motion.
    sprites: [Arc<OnceLock<std::sync::Mutex<SpriteGlow>>>; 2],
    /// The samples of the brightness, of the size of the small picture.
    brightness: Option<TextureView>,
}

fn sprite_glow(device: &Device, moves: bool) -> std::sync::Mutex<SpriteGlow> {
    let settings = GlowSettings {
        targets: &targets(),
        depth_stencil: read_depth(),
        samples: SAMPLES,
        moves,
    };
    SpriteGlow::new(device, &settings).into()
}

impl Over {
    pub fn new(shader: BodyShader) -> Self {
        Self {
            shader,
            pipelines: Arc::default(),
            sprites: Default::default(),
            brightness: None,
        }
    }

    /// Forgets the samples, for another size.
    pub fn forget_size(&mut self) {
        self.brightness = None;
    }

    /// What makes the pipelines that a frame needs, until they are made.
    /// `moves` is whether the sprites are drawn with their motion.
    pub fn unmade(
        &self,
        has_sprites: bool,
        moves: bool,
    ) -> Option<impl FnOnce(&Device) + Send + 'static> {
        let pipelines = Arc::clone(&self.pipelines);
        let sprites = Arc::clone(&self.sprites[usize::from(moves)]);
        let waits = has_sprites && sprites.get().is_none();
        if !waits && pipelines.get().is_some() {
            return None;
        }
        let shader = self.shader.clone();
        Some(move |device: &Device| {
            pipelines.get_or_init(|| OverPipelines::new(device, &shader));
            if has_sprites {
                sprites.get_or_init(|| sprite_glow(device, moves));
            }
        })
    }

    pub fn pipelines(&self, device: &Device) -> &OverPipelines {
        let make = || OverPipelines::new(device, &self.shader);
        self.pipelines.get_or_init(make)
    }

    pub fn sprites(&self, device: &Device, moves: bool) -> std::sync::MutexGuard<'_, SpriteGlow> {
        let sprites = &self.sprites[usize::from(moves)];
        let sprites = sprites.get_or_init(|| sprite_glow(device, moves));
        sprites.lock().expect("sprites lock poisoned")
    }

    /// Makes the samples of the brightness for a small picture of this size.
    pub fn need_samples(&mut self, device: &Device, size: (u32, u32)) {
        let make = || texture(device, size, BRIGHTNESS, SAMPLES);
        self.brightness.get_or_insert_with(make);
    }

    /// Begins the pass over the `light` samples, which only asks the `depth` of the solid bodies.
    pub fn start<'a>(
        &self,
        ctx: &'a mut NodeContext<'_>,
        light: &TextureView,
        (place_samples, places): (&TextureView, &TextureView),
        depth: &TextureView,
    ) -> wgpu::RenderPass<'a> {
        let target = |view| {
            Some(wgpu::RenderPassColorAttachment {
                view,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
                depth_slice: None,
            })
        };
        let brightness = self.brightness.as_ref().expect("made before the pass");
        // On top of what the solid bodies have written.
        let place = Some(wgpu::RenderPassColorAttachment {
            view: place_samples,
            resolve_target: Some(places),
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Load,
                store: wgpu::StoreOp::Discard,
            },
            depth_slice: None,
        });
        ctx.encoder.start_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Glow Beside Over Pass"),
            color_attachments: &[target(light), target(brightness), place],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: depth,
                depth_ops: None,
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        })
    }

    /// Lays what the pass has drawn over the small `picture`.
    pub fn lay(
        &self,
        ctx: &mut NodeContext<'_>,
        light: &TextureView,
        exposure: &Buffer,
        picture: &TextureView,
    ) {
        let pipelines = self.pipelines(ctx.device);
        let brightness = self.brightness.as_ref().expect("made before the pass");
        let group = self.group(ctx, &pipelines.layout, (light, brightness, exposure));
        let mut pass = ctx.encoder.start_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Glow Beside Lay Pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: picture,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
                depth_slice: None,
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_bind_group(0, &group, &[]);
        for pipeline in &pipelines.lay {
            pass.set_pipeline(pipeline);
            pass.draw_counted(0..3, 0..1);
        }
    }

    fn group(
        &self,
        ctx: &mut NodeContext<'_>,
        layout: &wgpu::BindGroupLayout,
        (light, brightness, exposure): (&TextureView, &TextureView, &Buffer),
    ) -> BindGroup {
        let read = [
            BindingResource::TextureView(light),
            BindingResource::TextureView(brightness),
            exposure.as_entire_binding(),
        ];
        let entries = (0..)
            .zip(read)
            .map(|(binding, resource)| wgpu::BindGroupEntry { binding, resource });
        ctx.bind_groups.get(&wgpu::BindGroupDescriptor {
            label: Some("Glow Beside Lay Bind Group"),
            layout,
            entries: &entries.collect::<Vec<_>>(),
        })
    }
}

const fn blend(src_factor: BlendFactor, dst_factor: BlendFactor) -> BlendState {
    let both = BlendComponent {
        src_factor,
        dst_factor,
        operation: BlendOperation::Add,
    };
    BlendState {
        color: both,
        alpha: both,
    }
}

fn target(format: TextureFormat, blend: BlendState) -> Option<ColorTargetState> {
    Some(ColorTargetState {
        format,
        blend: Some(blend),
        write_mask: wgpu::ColorWrites::ALL,
    })
}

/// The targets of what is seen through: the light with its cover, the brightness, and the places.
fn targets() -> [Option<ColorTargetState>; 3] {
    let over = blend(BlendFactor::One, BlendFactor::OneMinusSrcAlpha);
    let [light, brightness] = [TextureFormat::Rgba16Float, BRIGHTNESS].map(|f| target(f, over));
    [light, brightness, Some(place_target())]
}

fn lay_layout(device: &Device) -> wgpu::BindGroupLayout {
    let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty,
        count: None,
    };
    let samples = wgpu::BindingType::Texture {
        sample_type: wgpu::TextureSampleType::Float { filterable: false },
        view_dimension: wgpu::TextureViewDimension::D2,
        multisampled: true,
    };
    let exposure = wgpu::BindingType::Buffer {
        ty: wgpu::BufferBindingType::Uniform,
        has_dynamic_offset: false,
        min_binding_size: None,
    };
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Glow Beside Lay Layout"),
        entries: &[entry(0, samples), entry(1, samples), entry(2, exposure)],
    })
}

fn lay_pipelines(device: &Device, layout: &wgpu::BindGroupLayout) -> [RenderPipeline; 2] {
    let source = shader_file!("glow_beside_over.wgsl");
    let module = shader::create_shader_module(device, &source, "Glow Beside Lay Shader");
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("Glow Beside Lay Layout"),
        bind_group_layouts: &[Some(layout)],
        immediate_size: 0,
    });
    let cover = blend(BlendFactor::Zero, BlendFactor::OneMinusSrcAlpha);
    let add = blend(BlendFactor::One, BlendFactor::One);
    [("fs_cover", cover), ("fs_add", add)].map(|(fragment, blend)| {
        device.make_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Glow Beside Lay Pipeline"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_over"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some(fragment),
                targets: &[target(TextureFormat::Rgba16Float, blend)],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        })
    })
}
