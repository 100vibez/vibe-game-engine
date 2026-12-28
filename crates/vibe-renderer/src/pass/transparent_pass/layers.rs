//! One ordinary blend pipeline and three lazy channel pipelines for thin glass.
use std::sync::Arc;

use crate::pass::PassResources;
use crate::pipeline_builder::Unmade;
use crate::vertex::Vertex;
use crate::work::CountedDevice;
use wgpu::{
    BlendComponent, BlendFactor, BlendOperation, BlendState, ColorTargetState, Device,
    FragmentState, MultisampleState, PipelineLayout, PrimitiveState, RenderPipeline, TextureFormat,
    VertexState,
};

/// Keep the same bindings and vertex data for all four blend pipelines.
pub(super) struct Layers {
    pub(super) layout: PipelineLayout,
    pub(super) shader: wgpu::ShaderModule,
    pub(super) surface_format: TextureFormat,
    pub(super) depth_format: TextureFormat,
    pub(super) channels: std::sync::OnceLock<[RenderPipeline; 3]>,
}

impl Layers {
    /// For a target of these formats, of colour and of depth.
    pub(super) fn new(
        layout: PipelineLayout,
        shader: wgpu::ShaderModule,
        (surface_format, depth_format): (TextureFormat, TextureFormat),
    ) -> Arc<Self> {
        Arc::new(Self {
            layout,
            shader,
            surface_format,
            depth_format,
            channels: Default::default(),
        })
    }

    /// The channels, when a frame of `resources` has thin glass, in view or not, and they are
    /// not made.
    pub(super) fn unmade(self: &Arc<Self>, resources: &PassResources) -> Option<Unmade> {
        if self.channels.get().is_some() || !resources.object_table().ok()?.has_thin_glass() {
            return None;
        }
        let layers = Arc::clone(self);
        Some(Unmade::new("thin glass", move |gpu| {
            layers.channels(gpu.device);
        }))
    }

    pub(super) fn channels(&self, device: &Device) -> &[RenderPipeline; 3] {
        use wgpu::ColorWrites;
        self.channels.get_or_init(|| {
            [
                self.pipeline(device, "fs_red", ColorWrites::RED),
                self.pipeline(device, "fs_green", ColorWrites::GREEN),
                self.pipeline(device, "fs_blue", ColorWrites::BLUE),
            ]
        })
    }

    pub(super) fn pipeline(
        &self,
        device: &Device,
        entry: &str,
        mask: wgpu::ColorWrites,
    ) -> RenderPipeline {
        let over = BlendComponent {
            src_factor: BlendFactor::One,
            dst_factor: BlendFactor::OneMinusSrcAlpha,
            operation: BlendOperation::Add,
        };
        let mut blend = BlendState {
            color: over,
            alpha: over,
        };
        if mask == wgpu::ColorWrites::ALL {
            blend.color.src_factor = BlendFactor::SrcAlpha;
        }
        device.make_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Transparent Render Pipeline"),
            layout: Some(&self.layout),
            vertex: VertexState {
                module: &self.shader,
                entry_point: Some("vs_main"),
                buffers: &Vertex::with_second_coordinates(),
                compilation_options: Default::default(),
            },
            fragment: Some(FragmentState {
                module: &self.shader,
                entry_point: Some(entry),
                targets: &[Some(ColorTargetState {
                    format: self.surface_format,
                    blend: Some(blend),
                    write_mask: mask,
                })],
                compilation_options: Default::default(),
            }),
            primitive: PrimitiveState::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: self.depth_format,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        })
    }
}
