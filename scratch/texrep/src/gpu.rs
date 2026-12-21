//! Device, material sets, pipelines, rendering, readback and timing.

use crate::prep::{self, Img};

pub struct Gpu {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub layout: wgpu::BindGroupLayout,
    plain: wgpu::ShaderModule,
    full: wgpu::ShaderModule,
    pipeline_layout: wgpu::PipelineLayout,
    pub samp: wgpu::Sampler,
    pub lut_samp: wgpu::Sampler,
    pub uniform: wgpu::Buffer,
}

/// One map as the GPU stores it, with its byte count (all levels).
pub struct Map {
    pub view: wgpu::TextureView,
    pub bytes: u64,
}

/// Five maps, their Gaussianised copies and inverse tables.
pub struct Set {
    pub maps: Vec<Map>,
    pub gauss: Vec<Map>,
    pub luts: Vec<Map>,
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Params {
    pub view: [f32; 4],
    pub cam: [f32; 4],
    pub mode: [f32; 4],
    pub light: [f32; 4],
}

impl Gpu {
    pub fn new() -> Gpu {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::all().with_env(),
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        });
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: None,
            force_fallback_adapter: false,
            apply_limit_buckets: false,
        }))
        .expect("adapter");
        eprintln!("adapter: {:?}", adapter.get_info());
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("texrep"),
            required_features: wgpu::Features::TIMESTAMP_QUERY,
            ..Default::default()
        }))
        .expect("device");
        let tex = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let smp = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
            count: None,
        };
        let mut entries = vec![
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            },
            smp(1),
            smp(2),
        ];
        entries.extend((3..16).map(tex));
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("texrep"),
            entries: &entries,
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("texrep"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let src = include_str!("shader.wgsl");
        let module = |s: String| {
            device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("texrep"),
                source: wgpu::ShaderSource::Wgsl(s.into()),
            })
        };
        let full = module(src.to_string());
        let plain = module(src.replace("HAS_VARIATION: bool = true", "HAS_VARIATION: bool = false"));
        let sampler = |address, aniso| {
            device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("texrep"),
                address_mode_u: address,
                address_mode_v: address,
                address_mode_w: address,
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::MipmapFilterMode::Linear,
                lod_min_clamp: 0.0,
                lod_max_clamp: 100.0,
                compare: None,
                anisotropy_clamp: aniso,
                border_color: None,
            })
        };
        let samp = sampler(wgpu::AddressMode::Repeat, 16);
        let lut_samp = sampler(wgpu::AddressMode::ClampToEdge, 1);
        let uniform = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("params"),
            size: 64 * 64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Gpu { device, queue, layout, plain, full, pipeline_layout, samp, lut_samp, uniform }
    }

    pub fn pipeline(&self, plain: bool, format: wgpu::TextureFormat) -> wgpu::RenderPipeline {
        let module = if plain { &self.plain } else { &self.full };
        self.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("texrep"),
            layout: Some(&self.pipeline_layout),
            vertex: wgpu::VertexState {
                module,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        })
    }

    pub fn upload(&self, levels: &[Vec<u8>], w: u32, h: u32, format: wgpu::TextureFormat, bpp: u32) -> Map {
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("map"),
            size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            mip_level_count: levels.len() as u32,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let mut bytes = 0;
        for (i, data) in levels.iter().enumerate() {
            let (lw, lh) = ((w >> i).max(1), (h >> i).max(1));
            bytes += data.len() as u64;
            self.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &texture,
                    mip_level: i as u32,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                data,
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(lw * bpp), rows_per_image: Some(lh) },
                wgpu::Extent3d { width: lw, height: lh, depth_or_array_layers: 1 },
            );
        }
        Map { view: texture.create_view(&Default::default()), bytes }
    }

    /// Uploads a map with its mip chain, plus its Gaussianised copy and inverse table
    /// when `channels` > 0.
    pub fn prepare(&self, top: Img, srgb: bool, channels: usize) -> (Map, Option<(Map, Map)>) {
        let fmt = if srgb { wgpu::TextureFormat::Rgba8UnormSrgb } else { wgpu::TextureFormat::Rgba8Unorm };
        let (w, h) = (top.w, top.h);
        let chain = prep::mips(top.clone());
        let (bytes, orig): (Vec<_>, Vec<_>) = chain.iter().map(|l| prep::quantize(l, srgb)).unzip();
        let map = self.upload(&bytes, w, h, fmt, 4);
        if channels == 0 {
            return (map, None);
        }
        let (_, g0) = prep::quantize(&prep::gaussianize(&orig[0], channels), false);
        let gchain = prep::mips(g0);
        let (gbytes, gq): (Vec<_>, Vec<_>) = gchain.iter().map(|l| prep::quantize(l, false)).unzip();
        let gmap = self.upload(&gbytes, w, h, wgpu::TextureFormat::Rgba8Unorm, 4);
        let lut = prep::inverse_lut(&orig, &gq, channels);
        let lbytes: Vec<u8> =
            lut.iter().flat_map(|p| p.iter().flat_map(|v| prep::f16_bits(*v).to_le_bytes())).collect();
        let lmap = self.upload(&[lbytes], 256, orig.len() as u32, wgpu::TextureFormat::Rgba16Float, 8);
        (map, Some((gmap, lmap)))
    }

    pub fn bind(&self, set: &Set, slot: u64) -> wgpu::BindGroup {
        let mut entries = vec![
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &self.uniform,
                    offset: slot * 256,
                    size: wgpu::BufferSize::new(64),
                }),
            },
            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.samp) },
            wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&self.lut_samp) },
        ];
        let views = set.maps.iter().chain(&set.gauss).chain(&set.luts);
        for (i, m) in views.enumerate() {
            entries.push(wgpu::BindGroupEntry {
                binding: 3 + i as u32,
                resource: wgpu::BindingResource::TextureView(&m.view),
            });
        }
        self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("texrep"),
            layout: &self.layout,
            entries: &entries,
        })
    }

    pub fn set_params(&self, slot: u64, p: Params) {
        self.queue.write_buffer(&self.uniform, slot * 256, bytemuck::bytes_of(&p));
    }

    pub fn target(&self, w: u32, h: u32, format: wgpu::TextureFormat) -> wgpu::Texture {
        self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("target"),
            size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
    }

    pub fn pass(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        pipeline: &wgpu::RenderPipeline,
        group: &wgpu::BindGroup,
        stamps: Option<(&wgpu::QuerySet, u32)>,
    ) {
        let timestamp_writes = stamps.map(|(query_set, i)| wgpu::RenderPassTimestampWrites {
            query_set,
            beginning_of_pass_write_index: Some(i),
            end_of_pass_write_index: Some(i + 1),
        });
        let mut rp = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("plane"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                depth_slice: None,
            })],
            depth_stencil_attachment: None,
            timestamp_writes,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        rp.set_pipeline(pipeline);
        rp.set_bind_group(0, group, &[]);
        rp.draw(0..3, 0..1);
    }

    /// Renders once into an Rgba32Float target and reads it back.
    pub fn render_f32(&self, set: &Set, p: Params, plain: bool) -> Vec<[f32; 4]> {
        let (w, h) = (p.view[2] as u32, p.view[3] as u32);
        let format = wgpu::TextureFormat::Rgba32Float;
        let target = self.target(w, h, format);
        let view = target.create_view(&Default::default());
        let pipeline = self.pipeline(plain, format);
        self.set_params(0, p);
        let group = self.bind(set, 0);
        let mut enc = self.device.create_command_encoder(&Default::default());
        self.pass(&mut enc, &view, &pipeline, &group, None);
        let row = w * 16;
        let buf = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("readback"),
            size: (row * h) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        enc.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &target,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &buf,
                layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: Some(h) },
            },
            wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
        self.queue.submit([enc.finish()]);
        let data = self.read(&buf);
        bytemuck::cast_slice::<u8, [f32; 4]>(&data).to_vec()
    }

    pub fn read(&self, buf: &wgpu::Buffer) -> Vec<u8> {
        buf.slice(..).map_async(wgpu::MapMode::Read, |r| r.expect("map"));
        self.device.poll(wgpu::PollType::wait_indefinitely()).expect("poll");
        let data = buf.slice(..).get_mapped_range().expect("mapped").to_vec();
        buf.unmap();
        data
    }
}
