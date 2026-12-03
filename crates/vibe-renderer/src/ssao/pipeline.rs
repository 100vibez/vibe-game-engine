//! GPU resources and passes of ambient occlusion.

use wgpu::util::DeviceExt;
use wgpu::{
    BindGroupLayout, BindingType, Buffer, CommandEncoder, Device, Queue, RenderPipeline, Texture,
    TextureFormat, TextureSampleType, TextureView,
};

use super::{
    generate_hemisphere_samples, SsaoCameraUniform, SsaoParams, SsaoSettings, MAX_SSAO_SAMPLES,
    NOISE_TEXTURE_SIZE,
};

/// Occlusion and distance, at half the resolution.
const WORK_FORMAT: TextureFormat = TextureFormat::Rg16Float;
/// The result, at the resolution of the picture.
const OUTPUT_FORMAT: TextureFormat = TextureFormat::R8Unorm;

/// SSAO rendering pipeline.
///
/// Computes occlusion at half the resolution, smooths it, and brings it to the
/// resolution of the picture.
pub struct SsaoPipeline {
    generate: Stage,
    blur: Stage,
    upscale: Stage,
    noise_view: TextureView,
    params_buffer: Buffer,
    camera_buffer: Buffer,
    /// One step along a row, and one along a column.
    blur_directions: [Buffer; 2],
    targets: Targets,
    settings: SsaoSettings,
}

/// The textures that depend on the size of the picture.
struct Targets {
    width: u32,
    height: u32,
    /// The occlusion, and a second texture for smoothing it.
    work: [TextureView; 2],
    output: TextureView,
}

impl Targets {
    fn new(device: &Device, width: u32, height: u32) -> Self {
        let half = (width.div_ceil(2), height.div_ceil(2));
        let work = || create_target(device, "SSAO Work Texture", half, WORK_FORMAT);
        Self {
            width,
            height,
            work: [work(), work()],
            output: create_target(device, "SSAO Texture", (width, height), OUTPUT_FORMAT),
        }
    }
}

impl SsaoPipeline {
    /// Creates a new SSAO pipeline for pictures of the given size.
    #[must_use]
    pub fn new(
        device: &Device,
        queue: &Queue,
        width: u32,
        height: u32,
        settings: &SsaoSettings,
    ) -> Self {
        let uniform = |label, contents: &[u8]| {
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(label),
                contents,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            })
        };
        let float = texture_type(TextureSampleType::Float { filterable: false });
        let depth = texture_type(TextureSampleType::Depth);
        Self {
            generate: Stage::new(
                device,
                "SSAO",
                include_str!("../shaders/ssao.wgsl"),
                WORK_FORMAT,
                &[depth, float, float, uniform_type(), uniform_type()],
            ),
            blur: Stage::new(
                device,
                "SSAO Blur",
                include_str!("../shaders/ssao_blur.wgsl"),
                WORK_FORMAT,
                &[uniform_type(), float],
            ),
            upscale: Stage::new(
                device,
                "SSAO Upscale",
                include_str!("../shaders/ssao_upscale.wgsl"),
                OUTPUT_FORMAT,
                &[uniform_type(), float, depth],
            ),
            noise_view: create_noise_texture(device, queue),
            params_buffer: uniform("SSAO Params", bytemuck::bytes_of(&params(settings))),
            camera_buffer: uniform(
                "SSAO Camera",
                bytemuck::bytes_of(&SsaoCameraUniform::default()),
            ),
            blur_directions: [[1, 0, 0, 0], [0, 1, 0, 0]]
                .map(|step: [i32; 4]| uniform("SSAO Blur Direction", bytemuck::bytes_of(&step))),
            targets: Targets::new(device, width, height),
            settings: settings.clone(),
        }
    }

    /// Resizes the SSAO textures to match the new dimensions.
    pub fn resize(&mut self, device: &Device, width: u32, height: u32) {
        if (width, height) != (self.targets.width, self.targets.height) {
            self.targets = Targets::new(device, width, height);
        }
    }

    /// Updates the SSAO settings.
    pub fn update_settings(&mut self, queue: &Queue, settings: &SsaoSettings) {
        self.settings = settings.clone();
        queue.write_buffer(
            &self.params_buffer,
            0,
            bytemuck::bytes_of(&params(settings)),
        );
    }

    /// Updates the camera uniform for SSAO.
    pub fn update_camera(&self, queue: &Queue, camera: &SsaoCameraUniform) {
        queue.write_buffer(&self.camera_buffer, 0, bytemuck::bytes_of(camera));
    }

    /// Renders SSAO and returns the result, at the resolution of the picture.
    ///
    /// `normal_view` has normals in view space.
    pub fn render(
        &self,
        device: &Device,
        encoder: &mut CommandEncoder,
        depth_view: &TextureView,
        normal_view: &TextureView,
    ) -> &TextureView {
        use wgpu::BindingResource::TextureView as View;

        let Targets { work, output, .. } = &self.targets;
        if !self.settings.enabled {
            return output;
        }
        let camera = self.camera_buffer.as_entire_binding();
        self.generate.draw(
            device,
            encoder,
            &work[0],
            vec![
                View(depth_view),
                View(normal_view),
                View(&self.noise_view),
                self.params_buffer.as_entire_binding(),
                camera.clone(),
            ],
        );
        for _ in 0..self.settings.blur_radius {
            // Rows go from the first texture to the second, and columns go back.
            for (i, direction) in self.blur_directions.iter().enumerate() {
                let inputs = vec![direction.as_entire_binding(), View(&work[i])];
                self.blur.draw(device, encoder, &work[1 - i], inputs);
            }
        }
        let inputs = vec![camera, View(&work[0]), View(depth_view)];
        self.upscale.draw(device, encoder, output, inputs);
        output
    }

    /// Returns a reference to the SSAO texture view.
    #[must_use]
    pub fn texture_view(&self) -> &TextureView {
        &self.targets.output
    }

    /// Returns the current settings.
    #[must_use]
    pub fn settings(&self) -> &SsaoSettings {
        &self.settings
    }

    /// Returns whether SSAO is enabled.
    #[must_use]
    pub fn is_enabled(&self) -> bool {
        self.settings.enabled
    }
}

/// A shader that fills a whole texture.
struct Stage {
    label: &'static str,
    pipeline: RenderPipeline,
    layout: BindGroupLayout,
}

impl Stage {
    /// Creates a stage. `inputs` are the types of its bindings, in their order.
    fn new(
        device: &Device,
        label: &'static str,
        source: &str,
        format: TextureFormat,
        inputs: &[BindingType],
    ) -> Self {
        let entries: Vec<_> = (0..)
            .zip(inputs)
            .map(|(binding, ty)| wgpu::BindGroupLayoutEntry {
                binding,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: *ty,
                count: None,
            })
            .collect();
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some(label),
            entries: &entries,
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some(label),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some(label),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(label),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs_main"),
                targets: &[Some(format.into())],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });
        Self {
            label,
            pipeline,
            layout,
        }
    }

    fn draw(
        &self,
        device: &Device,
        encoder: &mut CommandEncoder,
        target: &TextureView,
        inputs: Vec<wgpu::BindingResource<'_>>,
    ) {
        let entries: Vec<_> = (0..)
            .zip(inputs)
            .map(|(binding, resource)| wgpu::BindGroupEntry { binding, resource })
            .collect();
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(self.label),
            layout: &self.layout,
            entries: &entries,
        });
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some(self.label),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::WHITE),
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
        pass.set_bind_group(0, &bind_group, &[]);
        pass.draw(0..3, 0..1);
    }
}

fn texture_type(sample_type: TextureSampleType) -> BindingType {
    BindingType::Texture {
        sample_type,
        view_dimension: wgpu::TextureViewDimension::D2,
        multisampled: false,
    }
}

fn uniform_type() -> BindingType {
    BindingType::Buffer {
        ty: wgpu::BufferBindingType::Uniform,
        has_dynamic_offset: false,
        min_binding_size: None,
    }
}

fn params(settings: &SsaoSettings) -> SsaoParams {
    let mut params = SsaoParams {
        sample_count: settings.sample_count.clamp(1, MAX_SSAO_SAMPLES as u32),
        radius: settings.radius,
        bias: settings.bias,
        intensity: settings.intensity,
        ..Default::default()
    };
    let samples = generate_hemisphere_samples(params.sample_count);
    params.samples[..samples.len()].copy_from_slice(&samples);
    params
}

fn create_target(
    device: &Device,
    label: &str,
    (width, height): (u32, u32),
    format: TextureFormat,
) -> TextureView {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    texture.create_view(&wgpu::TextureViewDescriptor::default())
}

/// Creates the 4x4 texture with the directions in which the samples are turned.
fn create_noise_texture(device: &Device, queue: &Queue) -> TextureView {
    let size = NOISE_TEXTURE_SIZE;
    let data: Vec<u8> = (0..size * size)
        .flat_map(|i| {
            let angle = (i as f32 * 7.0 + 0.5) * std::f32::consts::TAU / (size * size) as f32;
            let encode = |value: f32| ((value * 0.5 + 0.5) * 255.0) as u8;
            [encode(angle.cos()), encode(angle.sin()), 0, 255]
        })
        .collect();
    let texture: Texture = device.create_texture_with_data(
        queue,
        &wgpu::TextureDescriptor {
            label: Some("SSAO Noise Texture"),
            size: wgpu::Extent3d {
                width: size,
                height: size,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        },
        wgpu::util::TextureDataOrder::LayerMajor,
        &data,
    );
    texture.create_view(&wgpu::TextureViewDescriptor::default())
}
