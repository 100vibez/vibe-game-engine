//! Deferred lighting: the opaque pass lights the pictures that the G-buffer pass has drawn.

use wgpu::{
    BindGroup, Device, LoadOp, Operations, RenderPassColorAttachment, RenderPassDescriptor,
    StoreOp, TextureFormat, TextureView,
};

use crate::pass::{KeptBindGroups, NodeContext, NodeError, PassResources};
use crate::pbr::{PbrPipeline, SurfaceEntry};
use crate::timing::TimedEncoder;
use crate::{shader, work::prelude::*};

/// Lights the pictures of the G-buffer pass.
pub(super) struct DeferredLighting {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
}

impl DeferredLighting {
    /// Creates the pipeline. It shares the bind groups of the forward pipeline, except for
    /// those of the objects and their materials.
    pub(super) fn new(device: &Device, forward: &PbrPipeline, color_format: TextureFormat) -> Self {
        let layout = deferred_layout(device);
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Deferred Lighting Layout"),
            bind_group_layouts: &[
                Some(&forward.camera_bind_group_layout),
                Some(&forward.lighting_bind_group_layout),
                Some(&layout),
                Some(&forward.shadow_bind_group_layout),
                None,
                Some(&forward.skybox_bind_group_layout),
                Some(&forward.fog_bind_group_layout),
            ],
            immediate_size: 0,
        });
        let source = forward.shader().source(SurfaceEntry::Deferred);
        let module = shader::create_shader_module(device, &source, "Deferred Lighting");
        let pipeline = device.make_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Deferred Lighting"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_deferred"),
                buffers: &[],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_deferred"),
                targets: &[Some(color_format.into())],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });
        Self { pipeline, layout }
    }

    /// The bind group of the pictures (group 2).
    pub(super) fn pictures(
        &self,
        groups: &mut KeptBindGroups,
        resources: &PassResources,
        depth_view: &TextureView,
    ) -> Result<BindGroup, NodeError> {
        let outputs = resources.outputs.borrow();
        let targets = &resources.targets;
        let pictures = [
            ("normals", &targets.normals),
            ("roughness", &targets.roughness),
            ("base_color", &outputs.base_color),
            ("emissive", &outputs.emissive),
        ]
        .map(|(name, picture)| picture.clone().ok_or(name));
        let missing = |name: &str| NodeError::MissingResource(name.into());
        let pictures: Vec<_> = pictures
            .into_iter()
            .collect::<Result<_, _>>()
            .map_err(missing)?;
        let views = pictures.iter().map(AsRef::as_ref).chain([depth_view]);
        let entries: Vec<_> = (2..)
            .zip(views)
            .map(|(binding, view)| wgpu::BindGroupEntry {
                binding,
                resource: wgpu::BindingResource::TextureView(view),
            })
            .collect();
        Ok(groups.get(&wgpu::BindGroupDescriptor {
            label: Some("Deferred Lighting"),
            layout: &self.layout,
            entries: &entries,
        }))
    }

    pub(super) fn run(
        &self,
        ctx: &mut NodeContext<'_>,
        hdr: &TextureView,
        groups: &[(u32, &BindGroup)],
    ) {
        let mut pass = ctx.encoder.start_render_pass(&RenderPassDescriptor {
            label: Some("Deferred Lighting"),
            color_attachments: &[Some(RenderPassColorAttachment {
                view: hdr,
                resolve_target: None,
                ops: Operations {
                    load: LoadOp::Load,
                    store: StoreOp::Store,
                },
                depth_slice: None,
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&self.pipeline);
        for (index, group) in groups {
            pass.set_bind_group(*index, *group, &[]);
        }
        pass.draw_counted(0..3, 0..1);
    }
}

/// Four pictures and the depth, at the bindings 2 to 6.
fn deferred_layout(device: &Device) -> wgpu::BindGroupLayout {
    let picture = |binding, sample_type| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type,
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    };
    let color = wgpu::TextureSampleType::Float { filterable: false };
    let mut entries: Vec<_> = (2..6).map(|binding| picture(binding, color)).collect();
    entries.push(picture(6, wgpu::TextureSampleType::Depth));
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Deferred Lighting Pictures"),
        entries: &entries,
    })
}
