//! Device, textures, targets, pipelines and passes.

use crate::scene::{Camera, GpuBox};
use crate::textures::{self, Img};
use glam::Vec3;
use wgpu::util::DeviceExt;

pub const NORMALS: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
pub const REFLECTANCE: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
pub const BASE: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
pub const EMISSIVE: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
pub const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
pub const PICTURE: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct CameraUniform {
    view_proj: [[f32; 4]; 4],
    inv_view_proj: [[f32; 4]; 4],
    view: [[f32; 4]; 4],
    eye: [f32; 4],
    forward: [f32; 4],
    screen: [f32; 4],
    clusters: [f32; 4],
    sun: [f32; 4],
}

pub fn camera_uniform(cam: &Camera, w: u32, h: u32) -> CameraUniform {
    let view = cam.view();
    let vp = cam.proj(w as f32 / h as f32) * view;
    CameraUniform {
        view_proj: vp.to_cols_array_2d(),
        inv_view_proj: vp.inverse().to_cols_array_2d(),
        view: view.to_cols_array_2d(),
        eye: cam.eye.extend(1.0).into(),
        forward: cam.forward().extend(0.0).into(),
        screen: [w as f32, h as f32, 1.0 / w as f32, 1.0 / h as f32],
        clusters: [crate::clusters::FIRST, crate::clusters::slices_per_log(cam.far), cam.far, 0.0],
        sun: Vec3::new(0.4, 0.8, 0.3).normalize().extend(0.0).into(),
    }
}

pub struct Gpu {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    g0: wgpu::BindGroupLayout,
    pub g1: wgpu::BindGroupLayout,
    a0: wgpu::BindGroupLayout,
    sh: wgpu::BindGroupLayout,
    pub gbuffer: Vec<wgpu::RenderPipeline>,
    pub abox: [wgpu::RenderPipeline; 2],
    shade: wgpu::RenderPipeline,
    msamp: wgpu::Sampler,
    pub dsamp: wgpu::Sampler,
    maps: Vec<wgpu::TextureView>,
    pub decal_maps: Vec<wgpu::TextureView>,
    pub decal_bytes: u64,
}

fn entry(binding: u32, ty: wgpu::BindingType) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry { binding, visibility: wgpu::ShaderStages::VERTEX_FRAGMENT, ty, count: None }
}
fn tex(dim: wgpu::TextureViewDimension) -> wgpu::BindingType {
    wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: dim, multisampled: false }
}
fn tex_nf() -> wgpu::BindingType {
    wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: false }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }
}
fn depth_tex() -> wgpu::BindingType {
    wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Depth, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }
}
fn storage() -> wgpu::BindingType {
    wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Storage { read_only: true }, has_dynamic_offset: false, min_binding_size: None }
}
fn uniform() -> wgpu::BindingType {
    wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }
}
const SAMPLER: wgpu::BindingType = wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering);
const D2: wgpu::TextureViewDimension = wgpu::TextureViewDimension::D2;
const D2A: wgpu::TextureViewDimension = wgpu::TextureViewDimension::D2Array;

fn target_state(format: wgpu::TextureFormat) -> Option<wgpu::ColorTargetState> {
    Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL })
}

impl Gpu {
    pub fn new(assets: &std::path::Path) -> Gpu {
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
            label: Some("decals"),
            required_features: wgpu::Features::TIMESTAMP_QUERY | wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS,
            ..Default::default()
        }))
        .expect("device");
        let layout = |entries: &[wgpu::BindGroupLayoutEntry]| {
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: None, entries })
        };
        let g0 = layout(&[
            entry(0, uniform()), entry(1, storage()), entry(2, SAMPLER),
            entry(3, tex(D2)), entry(4, tex(D2)), entry(5, tex(D2)), entry(6, tex(D2)), entry(7, tex(D2)),
        ]);
        let g1 = layout(&[
            entry(0, storage()), entry(1, storage()), entry(2, tex(D2A)), entry(3, tex(D2A)), entry(4, tex(D2A)), entry(5, SAMPLER),
        ]);
        let a0 = layout(&[
            entry(0, uniform()), entry(1, storage()), entry(2, storage()), entry(3, depth_tex()),
            entry(4, tex_nf()), entry(5, tex_nf()), entry(6, tex_nf()),
            entry(7, tex(D2A)), entry(8, tex(D2A)), entry(9, tex(D2A)), entry(10, SAMPLER),
        ]);
        let sh = layout(&[entry(0, uniform()), entry(1, tex_nf()), entry(2, tex_nf()), entry(3, tex_nf()), entry(4, tex_nf()), entry(5, depth_tex())]);
        let common = include_str!("common.wgsl");
        let module = |src: String| {
            device.create_shader_module(wgpu::ShaderModuleDescriptor { label: None, source: wgpu::ShaderSource::Wgsl(format!("{common}\n{src}").into()) })
        };
        let playout = |groups: &[Option<&wgpu::BindGroupLayout>]| {
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: groups, immediate_size: 0 })
        };
        let gl = playout(&[Some(&g0), Some(&g1)]);
        let gsrc = include_str!("gbuffer.wgsl");
        let gbuffer = (0..5)
            .map(|mode| {
                let m = module(gsrc.replace("const MODE: u32 = 0u;", &format!("const MODE: u32 = {mode}u;")));
                pipeline(&device, &gl, &m, &[target_state(NORMALS), target_state(REFLECTANCE), target_state(BASE), target_state(EMISSIVE)], wgpu::Face::Back, true)
            })
            .collect();
        let al = playout(&[Some(&a0)]);
        let asrc = include_str!("decal_box.wgsl");
        let abox = [false, true].map(|fixed| {
            let m = module(asrc.replace("const FIXED: bool = false;", &format!("const FIXED: bool = {fixed};")));
            pipeline(&device, &al, &m, &[target_state(NORMALS), target_state(REFLECTANCE), target_state(BASE)], wgpu::Face::Front, false)
        });
        let sl = playout(&[Some(&sh)]);
        let shade = pipeline(&device, &sl, &module(include_str!("shade.wgsl").to_string()), &[target_state(PICTURE)], wgpu::Face::Back, false);
        let sampler = |address, aniso| {
            device.create_sampler(&wgpu::SamplerDescriptor {
                label: None,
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
        let msamp = sampler(wgpu::AddressMode::Repeat, 16);
        let dsamp = sampler(wgpu::AddressMode::ClampToEdge, 16);
        let mut gpu = Gpu { device, queue, g0, g1, a0, sh, gbuffer, abox, shade, msamp, dsamp, maps: vec![], decal_maps: vec![], decal_bytes: 0 };
        let rock = |name: &str, srgb| textures::load(&assets.join(format!("Rock051_1K-PNG_{name}.png")), srgb);
        let color = rock("Color", true);
        let rough = rock("Roughness", false);
        let mr = Img { w: rough.w, h: rough.h, px: rough.px.iter().map(|p| [0.0, p[0], 0.0, 1.0]).collect() };
        let maps = [(color.clone(), true), (mr, false), (rock("NormalGL", false), false), (color, true), (rock("AmbientOcclusion", false), false)];
        gpu.maps = maps.into_iter().map(|(img, srgb)| gpu.upload(&[img], srgb).0).collect();
        let layers: Vec<[Img; 3]> = (0..4).map(textures::decal_layer).collect();
        for (k, srgb) in [(0, true), (1, false), (2, false)] {
            let imgs: Vec<Img> = layers.iter().map(|l| l[k].clone()).collect();
            let (view, bytes) = gpu.upload(&imgs, srgb);
            gpu.decal_maps.push(view);
            gpu.decal_bytes += bytes;
        }
        gpu
    }

    /// Uploads layers of one size with their mip chains, as a 2D array when there are several.
    fn upload(&self, layers: &[Img], srgb: bool) -> (wgpu::TextureView, u64) {
        let (w, h) = (layers[0].w, layers[0].h);
        let chains: Vec<Vec<Img>> = layers.iter().map(|l| textures::mips(l.clone())).collect();
        let levels = chains[0].len() as u32;
        let format = if srgb { wgpu::TextureFormat::Rgba8UnormSrgb } else { wgpu::TextureFormat::Rgba8Unorm };
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: layers.len() as u32 },
            mip_level_count: levels,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let mut bytes = 0;
        for (layer, chain) in chains.iter().enumerate() {
            for (level, img) in chain.iter().enumerate() {
                let data = textures::bytes(img, srgb);
                bytes += data.len() as u64;
                self.queue.write_texture(
                    wgpu::TexelCopyTextureInfo {
                        texture: &texture,
                        mip_level: level as u32,
                        origin: wgpu::Origin3d { x: 0, y: 0, z: layer as u32 },
                        aspect: wgpu::TextureAspect::All,
                    },
                    &data,
                    wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(img.w * 4), rows_per_image: Some(img.h) },
                    wgpu::Extent3d { width: img.w, height: img.h, depth_or_array_layers: 1 },
                );
            }
        }
        let dim = if layers.len() > 1 { Some(D2A) } else { Some(D2) };
        (texture.create_view(&wgpu::TextureViewDescriptor { dimension: dim, ..Default::default() }), bytes)
    }

    pub fn buffer<T: bytemuck::Pod>(&self, data: &[T], usage: wgpu::BufferUsages) -> wgpu::Buffer {
        let bytes: &[u8] = bytemuck::cast_slice(data);
        let padded: Vec<u8> = if bytes.is_empty() { vec![0; 256] } else { bytes.to_vec() };
        self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: None, contents: &padded, usage })
    }

    pub fn camera(&self, cam: &Camera, w: u32, h: u32) -> wgpu::Buffer {
        self.buffer(&[camera_uniform(cam, w, h)], wgpu::BufferUsages::UNIFORM)
    }

    pub fn scene_group(&self, camera: &wgpu::Buffer, boxes: &[GpuBox]) -> (wgpu::BindGroup, u32) {
        let b = self.buffer(boxes, wgpu::BufferUsages::STORAGE);
        let mut e = vec![
            wgpu::BindGroupEntry { binding: 0, resource: camera.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: b.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&self.msamp) },
        ];
        for (i, v) in self.maps.iter().enumerate() {
            e.push(wgpu::BindGroupEntry { binding: 3 + i as u32, resource: wgpu::BindingResource::TextureView(v) });
        }
        (self.device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &self.g0, entries: &e }), boxes.len() as u32)
    }

    pub fn decal_group(&self, decals: &wgpu::Buffer, lists: &wgpu::Buffer) -> wgpu::BindGroup {
        let mut e = vec![
            wgpu::BindGroupEntry { binding: 0, resource: decals.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: lists.as_entire_binding() },
        ];
        for (i, v) in self.decal_maps.iter().enumerate() {
            e.push(wgpu::BindGroupEntry { binding: 2 + i as u32, resource: wgpu::BindingResource::TextureView(v) });
        }
        e.push(wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::Sampler(&self.dsamp) });
        self.device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &self.g1, entries: &e })
    }

    pub fn box_group(&self, camera: &wgpu::Buffer, decals: &wgpu::Buffer, to_world: &wgpu::Buffer, t: &Targets) -> wgpu::BindGroup {
        let view = wgpu::BindingResource::TextureView;
        let mut e = vec![
            wgpu::BindGroupEntry { binding: 0, resource: camera.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: decals.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 2, resource: to_world.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 3, resource: view(&t.depth.1) },
            wgpu::BindGroupEntry { binding: 4, resource: view(&t.copies[0].1) },
            wgpu::BindGroupEntry { binding: 5, resource: view(&t.copies[1].1) },
            wgpu::BindGroupEntry { binding: 6, resource: view(&t.copies[2].1) },
        ];
        for (i, v) in self.decal_maps.iter().enumerate() {
            e.push(wgpu::BindGroupEntry { binding: 7 + i as u32, resource: view(v) });
        }
        e.push(wgpu::BindGroupEntry { binding: 10, resource: wgpu::BindingResource::Sampler(&self.dsamp) });
        self.device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &self.a0, entries: &e })
    }

    pub fn shade_group(&self, camera: &wgpu::Buffer, t: &Targets) -> wgpu::BindGroup {
        let view = wgpu::BindingResource::TextureView;
        let e = [
            wgpu::BindGroupEntry { binding: 0, resource: camera.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: view(&t.g[0].1) },
            wgpu::BindGroupEntry { binding: 2, resource: view(&t.g[1].1) },
            wgpu::BindGroupEntry { binding: 3, resource: view(&t.g[2].1) },
            wgpu::BindGroupEntry { binding: 4, resource: view(&t.g[3].1) },
            wgpu::BindGroupEntry { binding: 5, resource: view(&t.depth.1) },
        ];
        self.device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &self.sh, entries: &e })
    }

    pub fn targets(&self, w: u32, h: u32) -> Targets {
        let make = |format| {
            let t = self.device.create_texture(&wgpu::TextureDescriptor {
                label: None,
                size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING
                    | wgpu::TextureUsages::COPY_SRC
                    | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
                texture_binding_view_dimension: None,
            });
            let v = t.create_view(&Default::default());
            (t, v)
        };
        Targets {
            w,
            h,
            g: [make(NORMALS), make(REFLECTANCE), make(BASE), make(EMISSIVE)],
            copies: [make(NORMALS), make(REFLECTANCE), make(BASE)],
            depth: make(DEPTH),
            picture: make(PICTURE),
        }
    }

    pub fn gbuffer_pass(
        &self,
        enc: &mut wgpu::CommandEncoder,
        t: &Targets,
        mode: usize,
        scene: &(wgpu::BindGroup, u32),
        decals: &wgpu::BindGroup,
        stamps: Option<(&wgpu::QuerySet, u32)>,
    ) {
        let attach = |v| {
            Some(wgpu::RenderPassColorAttachment {
                view: v,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store },
                depth_slice: None,
            })
        };
        let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("surfaces"),
            color_attachments: &[attach(&t.g[0].1), attach(&t.g[1].1), attach(&t.g[2].1), attach(&t.g[3].1)],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &t.depth.1,
                depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }),
                stencil_ops: None,
            }),
            timestamp_writes: stamps.map(|(query_set, i)| wgpu::RenderPassTimestampWrites {
                query_set,
                beginning_of_pass_write_index: Some(i),
                end_of_pass_write_index: Some(i + 1),
            }),
            occlusion_query_set: None,
            multiview_mask: None,
        });
        rp.set_pipeline(&self.gbuffer[mode]);
        rp.set_bind_group(0, &scene.0, &[]);
        rp.set_bind_group(1, decals, &[]);
        rp.draw(0..36, 0..scene.1);
    }

    pub fn copy_targets(&self, enc: &mut wgpu::CommandEncoder, t: &Targets) {
        for i in 0..3 {
            enc.copy_texture_to_texture(
                t.g[i].0.as_image_copy(),
                t.copies[i].0.as_image_copy(),
                wgpu::Extent3d { width: t.w, height: t.h, depth_or_array_layers: 1 },
            );
        }
    }

    pub fn box_pass(
        &self,
        enc: &mut wgpu::CommandEncoder,
        t: &Targets,
        fixed: bool,
        group: &wgpu::BindGroup,
        count: u32,
        stamps: Option<(&wgpu::QuerySet, u32)>,
    ) {
        let attach = |v| {
            Some(wgpu::RenderPassColorAttachment {
                view: v,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
                depth_slice: None,
            })
        };
        let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("decal boxes"),
            color_attachments: &[attach(&t.g[0].1), attach(&t.g[1].1), attach(&t.g[2].1)],
            depth_stencil_attachment: None,
            timestamp_writes: stamps.map(|(query_set, i)| wgpu::RenderPassTimestampWrites {
                query_set,
                beginning_of_pass_write_index: Some(i),
                end_of_pass_write_index: Some(i + 1),
            }),
            occlusion_query_set: None,
            multiview_mask: None,
        });
        rp.set_pipeline(&self.abox[fixed as usize]);
        rp.set_bind_group(0, group, &[]);
        rp.draw(0..36, 0..count);
    }

    pub fn shade_pass(&self, enc: &mut wgpu::CommandEncoder, t: &Targets, group: &wgpu::BindGroup) {
        let mut rp = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("shade"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &t.picture.1,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
                depth_slice: None,
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        rp.set_pipeline(&self.shade);
        rp.set_bind_group(0, group, &[]);
        rp.draw(0..3, 0..1);
    }

    /// Reads a texture of 4 or 8 bytes per pixel back.
    pub fn read_texture(&self, texture: &wgpu::Texture, bpp: u32) -> Vec<u8> {
        let (w, h) = (texture.width(), texture.height());
        let row = (w * bpp).div_ceil(256) * 256;
        let buf = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: (row * h) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut enc = self.device.create_command_encoder(&Default::default());
        enc.copy_texture_to_buffer(
            texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo { buffer: &buf, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: Some(h) } },
            wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
        self.queue.submit([enc.finish()]);
        let data = self.read(&buf);
        let mut out = Vec::with_capacity((w * h * bpp) as usize);
        for y in 0..h {
            let s = (y * row) as usize;
            out.extend_from_slice(&data[s..s + (w * bpp) as usize]);
        }
        out
    }

    pub fn read(&self, buf: &wgpu::Buffer) -> Vec<u8> {
        buf.slice(..).map_async(wgpu::MapMode::Read, |r| r.expect("map"));
        self.device.poll(wgpu::PollType::wait_indefinitely()).expect("poll");
        let data = buf.slice(..).get_mapped_range().expect("mapped").to_vec();
        buf.unmap();
        data
    }
}

pub struct Targets {
    pub w: u32,
    pub h: u32,
    /// Normals, reflectance, base colour, emissive.
    pub g: [(wgpu::Texture, wgpu::TextureView); 4],
    /// Copies of the first three, which candidate A reads.
    pub copies: [(wgpu::Texture, wgpu::TextureView); 3],
    pub depth: (wgpu::Texture, wgpu::TextureView),
    pub picture: (wgpu::Texture, wgpu::TextureView),
}

fn pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    module: &wgpu::ShaderModule,
    targets: &[Option<wgpu::ColorTargetState>],
    cull: wgpu::Face,
    depth: bool,
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: None,
        layout: Some(layout),
        vertex: wgpu::VertexState { module, entry_point: Some("vs_main"), compilation_options: Default::default(), buffers: &[] },
        primitive: wgpu::PrimitiveState { cull_mode: Some(cull), ..Default::default() },
        depth_stencil: depth.then(|| wgpu::DepthStencilState {
            format: DEPTH,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::Less),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState { module, entry_point: Some("fs_main"), compilation_options: Default::default(), targets }),
        multiview_mask: None,
        cache: None,
    })
}
