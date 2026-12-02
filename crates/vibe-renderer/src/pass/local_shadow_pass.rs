//! Renders the shadow maps of point and spot lights.

use std::sync::{Arc, Mutex};

use wgpu::{
    util::DeviceExt, Device, LoadOp, Operations, RenderPassDepthStencilAttachment,
    RenderPassDescriptor, StoreOp, Texture, TextureViewDescriptor, TextureViewDimension,
};

use crate::local_shadows::LocalShadowUniform;
use crate::shadow::{ShadowLightUniform, ShadowPipeline, SHADOW_DEPTH_FORMAT};

use super::node::{resources, Node, NodeContext, NodeError, PassResources};

/// Renders one depth layer for each entry of
/// [`PassResources::local_shadow_matrices`].
pub struct LocalShadowPass {
    pipeline: ShadowPipeline,
    resolution: u32,
    /// Depth texture array, replaced when more layers are needed.
    maps: Mutex<Texture>,
}

impl LocalShadowPass {
    /// Creates the pass with the given size for each shadow map.
    #[must_use]
    pub fn new(device: &Device, resolution: u32) -> Self {
        Self {
            pipeline: ShadowPipeline::new(device),
            resolution,
            maps: Mutex::new(create_maps(device, resolution, 1)),
        }
    }
}

fn create_maps(device: &Device, resolution: u32, layers: u32) -> Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Local Shadow Maps"),
        size: wgpu::Extent3d {
            width: resolution,
            height: resolution,
            depth_or_array_layers: layers,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: SHADOW_DEPTH_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    })
}

impl Node for LocalShadowPass {
    fn name(&self) -> &str {
        "local_shadows"
    }

    fn run(&self, ctx: &mut NodeContext<'_>, resources: &PassResources) -> Result<(), NodeError> {
        let matrices = &resources.local_shadow_matrices;
        let mut maps = self.maps.lock().expect("local shadow maps lock poisoned");
        if maps.depth_or_array_layers() < matrices.len() as u32 {
            *maps = create_maps(ctx.device, self.resolution, matrices.len() as u32);
        }

        let uniform = LocalShadowUniform::new(matrices, self.resolution);
        let uniform_buffer = ctx
            .device
            .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Local Shadow Uniform Buffer"),
                contents: bytemuck::bytes_of(&uniform),
                usage: wgpu::BufferUsages::UNIFORM,
            });
        let all_layers = maps.create_view(&TextureViewDescriptor {
            label: Some("Local Shadow Maps View"),
            dimension: Some(TextureViewDimension::D2Array),
            ..Default::default()
        });
        resources.add_buffer_output(resources::LOCAL_SHADOWS, Arc::new(uniform_buffer));
        resources.add_texture_output(resources::LOCAL_SHADOW_MAPS, Arc::new(all_layers));

        let casters: Vec<_> = resources
            .draw_calls
            .iter()
            .filter(|call| !call.is_transparent)
            .map(|call| {
                let bind_group = self
                    .pipeline
                    .create_model_bind_group(ctx.device, &call.model_buffer);
                (call, bind_group)
            })
            .collect();

        for (layer, matrix) in matrices.iter().enumerate() {
            let view = maps.create_view(&TextureViewDescriptor {
                label: Some("Local Shadow Map Layer"),
                dimension: Some(TextureViewDimension::D2),
                base_array_layer: layer as u32,
                array_layer_count: Some(1),
                ..Default::default()
            });
            let light_buffer = ctx
                .device
                .create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("Local Shadow Light Buffer"),
                    contents: bytemuck::bytes_of(&ShadowLightUniform::new(*matrix)),
                    usage: wgpu::BufferUsages::UNIFORM,
                });
            let light_bind_group = self
                .pipeline
                .create_light_bind_group(ctx.device, &light_buffer);

            let mut pass = ctx.encoder.begin_render_pass(&RenderPassDescriptor {
                label: Some("Local Shadow Map Pass"),
                color_attachments: &[],
                depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                    view: &view,
                    depth_ops: Some(Operations {
                        load: LoadOp::Clear(1.0),
                        store: StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.pipeline.pipeline);
            pass.set_bind_group(0, &light_bind_group, &[]);
            for (call, bind_group) in &casters {
                pass.set_bind_group(1, bind_group, &[]);
                pass.set_vertex_buffer(0, call.vertex_buffer.slice(..));
                pass.set_index_buffer(call.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..call.index_count, 0, 0..1);
            }
        }
        Ok(())
    }

    fn outputs(&self) -> Vec<&'static str> {
        vec![resources::LOCAL_SHADOW_MAPS, resources::LOCAL_SHADOWS]
    }
}
