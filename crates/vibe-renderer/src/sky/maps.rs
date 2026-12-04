//! Cube maps of the sky: as it is, as a matt surface receives it, and as rough mirrors show it.

use std::sync::Arc;

use bytemuck::{Pod, Zeroable};
use wgpu::util::DeviceExt;
use wgpu::{
    BindGroup, BindGroupLayout, CommandEncoder, Device, Queue, RenderPipeline, Sampler, Texture,
    TextureFormat, TextureView, TextureViewDimension,
};

use crate::brdf_lut::{f32_to_f16, BrdfLut};
use crate::pbr::{create_ibl_bind_group, create_ibl_bind_group_layout};
use crate::shader;

/// Levels of the map for mirrors. The first is for smooth ones, the last for the roughest.
pub const MIRRORED_LEVELS: u32 = 5;
const MIRRORED_SIZE: u32 = 256;
const MATT_SIZE: u32 = 32;
/// Pixels along a side of a face, for a sky without a picture and at most.
const BUILT_IN_SIZE: u32 = 256;
const MAX_SIZE: u32 = 1024;
const FORMAT: TextureFormat = TextureFormat::Rgba16Float;
/// The largest number that the format can hold.
const MAX_LIGHT: f32 = 65504.0;

/// A picture that shows all directions (equirectangular), in linear light.
pub struct SkyPicture {
    size: u32,
    view: TextureView,
}

impl SkyPicture {
    /// Sends a picture to the GPU. `pixels` are rows of red, green and blue, from the top.
    ///
    /// Returns `None` if the size is zero, too large for the GPU, or not that of `pixels`.
    #[must_use]
    pub fn new(device: &Device, queue: &Queue, width: u32, pixels: &[f32]) -> Option<Self> {
        let height = u32::try_from(pixels.len() / 3).ok()?.checked_div(width)?;
        let limit = device.limits().max_texture_dimension_2d;
        let is_whole = pixels.len() == width as usize * height as usize * 3;
        if height == 0 || width.max(height) > limit || !is_whole {
            return None;
        }
        let data: Vec<[u16; 4]> = pixels
            .as_chunks::<3>()
            .0
            .iter()
            .map(|p| {
                [p[0], p[1], p[2], 1.0].map(|v| {
                    let light = if v.is_finite() { v } else { 0.0 };
                    f32_to_f16(light.clamp(0.0, MAX_LIGHT))
                })
            })
            .collect();
        let texture = device.create_texture_with_data(
            queue,
            &wgpu::TextureDescriptor {
                label: Some("Sky Picture"),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: FORMAT,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            bytemuck::cast_slice(&data),
        );
        Some(Self {
            size: (width / 4).clamp(1, MAX_SIZE).next_power_of_two(),
            view: texture.create_view(&wgpu::TextureViewDescriptor::default()),
        })
    }
}

/// What the sky looks like.
pub enum SkySource<'a> {
    /// The blue gradient, with a factor for its brightness.
    BuiltIn { intensity: f32 },
    /// The same light from all directions. Its effect on every surface is known, so it is
    /// used for checking the light model.
    Uniform { brightness: f32 },
    /// A picture, turned to the left by an angle in radians.
    Picture {
        picture: &'a SkyPicture,
        rotation: f32,
        intensity: f32,
    },
}

/// The numbers of a face as the shader reads them.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Params {
    face: u32,
    kind: u32,
    intensity: f32,
    rotation: f32,
    roughness: f32,
    size: f32,
    _padding: [f32; 2],
}

/// A cube map that is drawn by the GPU.
struct CubeMap {
    texture: Texture,
    view: Arc<TextureView>,
}

impl CubeMap {
    fn new(device: &Device, label: &str, size: u32, levels: u32) -> Self {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width: size,
                height: size,
                depth_or_array_layers: 6,
            },
            mip_level_count: levels,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(TextureViewDimension::Cube),
            ..Default::default()
        });
        Self {
            texture,
            view: Arc::new(view),
        }
    }

    fn level(&self, level: u32) -> TextureView {
        self.texture.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(TextureViewDimension::Cube),
            base_mip_level: level,
            mip_level_count: Some(1),
            ..Default::default()
        })
    }
}

struct Pipelines {
    layout: BindGroupLayout,
    sky: RenderPipeline,
    half: RenderPipeline,
    matt: RenderPipeline,
    mirrored: RenderPipeline,
}

/// The sky and the light that comes from it.
pub struct SkyMaps {
    pipelines: Pipelines,
    sampler: Arc<Sampler>,
    /// For turning around the edge of a picture.
    picture_sampler: Sampler,
    no_picture: TextureView,
    sky: CubeMap,
    matt: CubeMap,
    mirrored: CubeMap,
    brdf: BrdfLut,
    light_layout: BindGroupLayout,
    light: Arc<BindGroup>,
}

impl SkyMaps {
    /// Creates the maps and draws a sky into them.
    #[must_use]
    pub fn new(device: &Device, queue: &Queue, source: &SkySource<'_>) -> Self {
        let sampler = |address_mode_u| {
            device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("Sky Sampler"),
                address_mode_u,
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::MipmapFilterMode::Linear,
                ..Default::default()
            })
        };
        let map_sampler = Arc::new(sampler(wgpu::AddressMode::ClampToEdge));
        let no_picture = device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("No Sky Picture"),
                size: wgpu::Extent3d::default(),
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: FORMAT,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&wgpu::TextureViewDescriptor::default());
        let sky = new_sky(device, size_of(source));
        let matt = CubeMap::new(device, "Light on Matt Surfaces", MATT_SIZE, 1);
        let mirrored = CubeMap::new(device, "Mirrored Sky", MIRRORED_SIZE, MIRRORED_LEVELS);
        let brdf = BrdfLut::generate(device, queue);
        let light_layout = create_ibl_bind_group_layout(device);
        let light = create_ibl_bind_group(
            device,
            &light_layout,
            &brdf,
            &matt.view,
            &mirrored.view,
            &map_sampler,
        );
        let maps = Self {
            pipelines: Pipelines::new(device),
            picture_sampler: sampler(wgpu::AddressMode::Repeat),
            sampler: map_sampler,
            no_picture,
            sky,
            matt,
            mirrored,
            brdf,
            light_layout,
            light: Arc::new(light),
        };
        maps.draw(device, queue, source);
        maps
    }

    /// Replaces the sky.
    pub fn update(&mut self, device: &Device, queue: &Queue, source: &SkySource<'_>) {
        let size = size_of(source);
        if self.sky.texture.width() != size {
            self.sky = new_sky(device, size);
        }
        self.draw(device, queue, source);
    }

    /// The sky itself.
    #[must_use]
    pub fn sky(&self) -> &Arc<TextureView> {
        &self.sky.view
    }

    /// The sky in mirrors of rising roughness, one for each level.
    #[must_use]
    pub fn mirrored(&self) -> &Arc<TextureView> {
        &self.mirrored.view
    }

    /// Sampler for all maps.
    #[must_use]
    pub fn sampler(&self) -> &Arc<Sampler> {
        &self.sampler
    }

    /// Bindings of the light for shaders of surfaces (group 5).
    #[must_use]
    pub fn light(&self) -> &Arc<BindGroup> {
        &self.light
    }

    fn draw(&self, device: &Device, queue: &Queue, source: &SkySource<'_>) {
        let mut params = Params {
            face: 0,
            kind: 0,
            intensity: 1.0,
            rotation: 0.0,
            roughness: 0.0,
            size: self.sky.texture.width() as f32,
            _padding: [0.0; 2],
        };
        let mut picture = &self.no_picture;
        match source {
            SkySource::BuiltIn { intensity } => params.intensity = *intensity,
            SkySource::Uniform { brightness } => (params.kind, params.intensity) = (1, *brightness),
            SkySource::Picture {
                picture: shown,
                rotation,
                intensity,
            } => {
                picture = &shown.view;
                (params.kind, params.intensity, params.rotation) = (2, *intensity, *rotation);
            }
        }

        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("Sky Maps"),
        });
        let mut draw = |pipeline, target: &CubeMap, level, params, from: &TextureView, sampler| {
            let inputs = Inputs {
                params,
                picture,
                sky: from,
                sampler,
            };
            self.pipelines
                .draw_cube(device, &mut encoder, pipeline, target, level, &inputs);
        };
        // The sky is drawn without reading it, so another map stands in for it.
        let unused = &self.matt.view;
        draw(
            &self.pipelines.sky,
            &self.sky,
            0,
            params,
            unused,
            &self.picture_sampler,
        );
        for level in 1..self.sky.texture.mip_level_count() {
            let above = self.sky.level(level - 1);
            draw(
                &self.pipelines.half,
                &self.sky,
                level,
                params,
                &above,
                &self.sampler,
            );
        }
        let sky = &self.sky.view;
        draw(
            &self.pipelines.matt,
            &self.matt,
            0,
            params,
            sky,
            &self.sampler,
        );
        for level in 0..MIRRORED_LEVELS {
            let mut params = params;
            params.roughness = level as f32 / (MIRRORED_LEVELS - 1) as f32;
            draw(
                &self.pipelines.mirrored,
                &self.mirrored,
                level,
                params,
                sky,
                &self.sampler,
            );
        }
        queue.submit(Some(encoder.finish()));
    }
}

/// Pixels along a side of the faces that a sky needs.
fn size_of(source: &SkySource<'_>) -> u32 {
    match source {
        SkySource::Picture { picture, .. } => picture.size,
        _ => BUILT_IN_SIZE,
    }
}

fn new_sky(device: &Device, size: u32) -> CubeMap {
    CubeMap::new(device, "Sky", size, size.ilog2() + 1)
}

/// What the shader reads for a face.
struct Inputs<'a> {
    params: Params,
    picture: &'a TextureView,
    sky: &'a TextureView,
    sampler: &'a Sampler,
}

impl Pipelines {
    fn new(device: &Device) -> Self {
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty,
            count: None,
        };
        let texture = |view_dimension| wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension,
            multisampled: false,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Sky Maps"),
            entries: &[
                entry(
                    0,
                    wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                ),
                entry(1, texture(TextureViewDimension::D2)),
                entry(2, texture(TextureViewDimension::Cube)),
                entry(
                    3,
                    wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                ),
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Sky Maps"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let source = include_str!("../shaders/sky_maps.wgsl");
        let module = shader::create_shader_module(device, source, "Sky Maps");
        let pipeline = |entry_point| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(entry_point),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs_main"),
                    buffers: &[],
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(entry_point),
                    targets: &[Some(FORMAT.into())],
                    compilation_options: wgpu::PipelineCompilationOptions::default(),
                }),
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: None,
                multisample: wgpu::MultisampleState::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        Self {
            sky: pipeline("fs_sky"),
            half: pipeline("fs_half"),
            matt: pipeline("fs_matt"),
            mirrored: pipeline("fs_mirrored"),
            layout,
        }
    }

    /// Draws the six faces of a level.
    fn draw_cube(
        &self,
        device: &Device,
        encoder: &mut CommandEncoder,
        pipeline: &RenderPipeline,
        target: &CubeMap,
        level: u32,
        inputs: &Inputs<'_>,
    ) {
        for face in 0..6 {
            let params = Params {
                face,
                ..inputs.params
            };
            let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("Sky Maps"),
                contents: bytemuck::bytes_of(&params),
                usage: wgpu::BufferUsages::UNIFORM,
            });
            use wgpu::BindingResource::{Sampler, TextureView};
            let bindings = [
                buffer.as_entire_binding(),
                TextureView(inputs.picture),
                TextureView(inputs.sky),
                Sampler(inputs.sampler),
            ];
            let entries: Vec<_> = (0..)
                .zip(bindings)
                .map(|(binding, resource)| wgpu::BindGroupEntry { binding, resource })
                .collect();
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Sky Maps"),
                layout: &self.layout,
                entries: &entries,
            });
            let view = target.texture.create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(TextureViewDimension::D2),
                base_mip_level: level,
                mip_level_count: Some(1),
                base_array_layer: face,
                array_layer_count: Some(1),
                ..Default::default()
            });
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Sky Maps"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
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
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, &group, &[]);
            pass.draw(0..3, 0..1);
        }
    }
}
