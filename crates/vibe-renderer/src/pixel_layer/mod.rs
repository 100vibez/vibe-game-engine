//! A picture of a fixed size in pixels, drawn on in its own pixels and shown over a target as a
//! fixed view is shown (REQ-UI-008, `docs/decisions/ADR-0131-menus-in-the-pixels-of-a-fixed-view.md`).

use crate::timing::TimedEncoder;
use crate::work::prelude::*;

/// The shader that shows the picture over a target.
const SHADER: &str = include_str!("pixel_layer.wgsl");

/// A picture of a fixed size in pixels, such as that of a [`FixedView`](crate::FixedView), on
/// which boxes and texts are drawn in its own pixels, and which is then shown over a target,
/// each of its pixels a square of whole pixels of the target.
///
/// Each time what it shows changes: [`Self::resize`], [`Self::begin`] to draw on it from
/// transparent, and [`Self::place`]. Each frame: [`Self::draw`] in a render pass of the target.
/// The picture holds premultiplied alpha in [`Self::FORMAT`], so what is drawn on it and then
/// shown over a target looks as if it was drawn on the target in the same order.
pub struct PixelLayer {
    nearest: wgpu::RenderPipeline,
    mixed: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    place: wgpu::Buffer,
    picture: Option<Picture>,
}

/// The picture and what reads it.
struct Picture {
    size: [u32; 2],
    view: wgpu::TextureView,
    bind_group: wgpu::BindGroup,
}

impl PixelLayer {
    /// The format of the picture: what is drawn on it has to be drawn for this format.
    pub const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

    /// Makes the GPU objects that show the picture over targets of `format`. The picture is
    /// made by [`Self::resize`].
    #[must_use]
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let layout = bind_group_layout(device);
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Pixel Layer Shader"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let pipelines = (layout_of(device, &layout), &module, format);
        Self {
            nearest: render_pipeline(device, &pipelines, "fs_nearest"),
            mixed: render_pipeline(device, &pipelines, "fs_mixed"),
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("Pixel Layer"),
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            }),
            place: device.make_buffer(&wgpu::BufferDescriptor {
                label: Some("Pixel Layer Place"),
                size: 32,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            layout,
            picture: None,
        }
    }

    /// The size of the picture in pixels, once it is made.
    #[must_use]
    pub fn size(&self) -> Option<[u32; 2]> {
        self.picture.as_ref().map(|picture| picture.size)
    }

    /// Makes the picture `size` pixels large, if it has another size. A side of zero is taken
    /// as one pixel.
    pub fn resize(&mut self, device: &wgpu::Device, size: [u32; 2]) {
        let size = size.map(|side| side.max(1));
        if self.size() == Some(size) {
            return;
        }
        let texture = device.make_texture(&wgpu::TextureDescriptor {
            label: Some("Pixel Layer"),
            size: wgpu::Extent3d {
                width: size[0],
                height: size[1],
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: Self::FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let bind_group = device.make_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Pixel Layer Bind Group"),
            layout: &self.layout,
            entries: &[
                entry(0, self.place.as_entire_binding()),
                entry(1, wgpu::BindingResource::TextureView(&view)),
                entry(2, wgpu::BindingResource::Sampler(&self.sampler)),
            ],
        });
        self.picture = Some(Picture {
            size,
            view,
            bind_group,
        });
    }

    /// A render pass that draws on the picture, which it first makes transparent. `None` before
    /// the picture is made.
    pub fn begin<'e>(&self, encoder: &'e mut wgpu::CommandEncoder) -> Option<wgpu::RenderPass<'e>> {
        let picture = self.picture.as_ref()?;
        Some(encoder.start_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Pixel Layer Pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &picture.view,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
                depth_slice: None,
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        }))
    }

    /// Where the picture is shown on a target of `target` pixels: `rect` is its left, top,
    /// width and height there, in pixels.
    pub fn place(&self, queue: &wgpu::Queue, rect: [f32; 4], target: [u32; 2]) {
        let target = [target[0].max(1) as f32, target[1].max(1) as f32];
        let place = [
            rect[0], rect[1], rect[2], rect[3], target[0], target[1], 0.0, 0.0,
        ];
        queue.upload_buffer(&self.place, 0, bytemuck::bytes_of(&place));
    }

    /// Shows the picture where [`Self::place`] put it, in a render pass of a target of the
    /// format given to [`Self::new`]. With `nearest`, each pixel of the target takes the pixel
    /// of the picture that it lies in, for a picture shown by a whole factor; otherwise the four
    /// nearest are mixed, for one that is made smaller.
    pub fn draw(&self, pass: &mut wgpu::RenderPass<'_>, nearest: bool) {
        let Some(picture) = &self.picture else {
            return;
        };
        pass.set_pipeline(if nearest { &self.nearest } else { &self.mixed });
        pass.set_bind_group(0, &picture.bind_group, &[]);
        pass.draw_counted(0..6, 0..1);
    }
}

fn entry(binding: u32, resource: wgpu::BindingResource<'_>) -> wgpu::BindGroupEntry<'_> {
    wgpu::BindGroupEntry { binding, resource }
}

fn bind_group_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    let fragment = wgpu::ShaderStages::FRAGMENT;
    let entries = [
        wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::VERTEX,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        },
        wgpu::BindGroupLayoutEntry {
            binding: 1,
            visibility: fragment,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        },
        wgpu::BindGroupLayoutEntry {
            binding: 2,
            visibility: fragment,
            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
            count: None,
        },
    ];
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Pixel Layer Bind Group Layout"),
        entries: &entries,
    })
}

fn layout_of(device: &wgpu::Device, layout: &wgpu::BindGroupLayout) -> wgpu::PipelineLayout {
    device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("Pixel Layer Pipeline Layout"),
        bind_group_layouts: &[Some(layout)],
        immediate_size: 0,
    })
}

/// The pipeline that shows the picture with the fragment shader `fragment`, over what the
/// target shows.
fn render_pipeline(
    device: &wgpu::Device,
    (layout, module, format): &(
        wgpu::PipelineLayout,
        &wgpu::ShaderModule,
        wgpu::TextureFormat,
    ),
    fragment: &str,
) -> wgpu::RenderPipeline {
    device.make_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("Pixel Layer Pipeline"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module,
            entry_point: Some("vs_main"),
            buffers: &[],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some(fragment),
            targets: &[Some(wgpu::ColorTargetState {
                format: *format,
                blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        }),
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            ..wgpu::PrimitiveState::default()
        },
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    })
}

#[cfg(test)]
mod tests {
    use wgpu::naga;

    use super::SHADER;

    #[test]
    fn req_ui_008_the_shader_of_the_layer_is_valid() {
        let module = naga::front::wgsl::parse_str(SHADER).expect("the shader parses");
        let flags = naga::valid::ValidationFlags::all();
        let mut validator = naga::valid::Validator::new(flags, naga::valid::Capabilities::all());
        validator.validate(&module).expect("the shader is valid");
    }
}
