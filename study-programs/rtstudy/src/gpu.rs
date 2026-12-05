//! The GPU side of the study program.
use crate::scene::Scene;
use glam::*;
use std::collections::HashMap;
use std::time::Instant;
use wgpu::util::DeviceExt;
use wgpu::BufferUsages as B;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable, Default)]
pub struct U {
    pub cam: [[f32; 4]; 4],
    pub pcam: [[f32; 4]; 4],
    pub sun: [f32; 4],
    pub sky: [f32; 4],
    pub grid0: [f32; 4],
    pub gridn: [u32; 4],
    pub size: [u32; 2],
    pub fsize: [u32; 2],
    pub frame: u32,
    pub spp: u32,
    pub bounces: u32,
    pub flag: u32,
    pub alpha: f32,
    pub radius: f32,
    pub step: u32,
    pub round: u32,
    pub jmode: u32,
    pub spatial: u32,
    pub src: u32,
    pub part: u32,
}

#[derive(Clone, Copy)]
pub struct Cam {
    pub eye: Vec3,
    pub target: Vec3,
    pub fov: f32,
}

impl Cam {
    pub fn vecs(&self, aspect: f32) -> [[f32; 4]; 4] {
        let fwd = (self.target - self.eye).normalize();
        let th = (self.fov.to_radians() / 2.0).tan();
        let right = fwd.cross(Vec3::Y).normalize();
        let up = right.cross(fwd);
        [self.eye, right * th * aspect, up * th, fwd].map(|v| v.extend(0.0).to_array())
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Gather {
    Pixel,
    Restir,
    Probes,
    /// Probes on the screen, with this many pixels between them.
    Screen(u32),
    Nothing,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Denoise {
    None,
    Temporal,
    Svgf(f32),
    /// The recurrent blur.
    Recurrent,
}

#[derive(Clone, Copy, Debug)]
pub struct Cfg {
    pub name: &'static str,
    pub gather: Gather,
    pub denoise: Denoise,
    pub half: bool,
    /// Neighbours that ReSTIR GI asks.
    pub spatial: u32,
}

const NAMES: [&str; 22] = [
    "gbuf", "gbuf_full", "trace", "ref_acc", "temporal", "atrous", "restir_time", "restir_space", "probe_trace", "probe_light",
    "probe_depth", "probe_shade", "compose", "rtemporal", "rblur", "rstab", "sp_place", "sp_trace", "sp_filter", "sp_sh", "sp_gather",
    "sp_temporal",
];
pub const PRAYS: u32 = 128;

pub struct Gpu {
    pub dev: wgpu::Device,
    pub q: wgpu::Queue,
    ub: wgpu::Buffer,
    bgs: [wgpu::BindGroup; 2],
    pipes: HashMap<&'static str, wgpu::ComputePipeline>,
    qs: wgpu::QuerySet,
    qr: wgpu::Buffer,
    fin: wgpu::Buffer,
    pub times: HashMap<String, Vec<f64>>,
    pub u: U,
    parity: usize,
    pub full: [u32; 2],
    _blas: Vec<wgpu::Blas>,
    pub info: String,
    pub out: String,
    enc: Option<wgpu::CommandEncoder>,
    slot: u32,
    pending: Vec<String>,
    timed: Option<Vec<Vec<String>>>,
}

impl Gpu {
    pub fn new(s: &Scene, full: [u32; 2]) -> Self {
        let inst = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::all().with_env(),
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        });
        let ad = pollster::block_on(inst.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            ..Default::default()
        }))
        .unwrap();
        let mut info = format!("{} {:?} {}\n", ad.get_info().name, ad.get_info().backend, ad.get_info().driver_info);
        let (dev, q) = pollster::block_on(ad.request_device(&wgpu::DeviceDescriptor {
            required_features: wgpu::Features::EXPERIMENTAL_RAY_QUERY | wgpu::Features::TIMESTAMP_QUERY,
            required_limits: ad.limits(),
            // SAFETY: a throw-away study program; experimental features may have bugs.
            experimental_features: unsafe { wgpu::ExperimentalFeatures::enabled() },
            ..Default::default()
        }))
        .unwrap();
        let pb = dev.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: None,
            contents: bytemuck::cast_slice(&s.pos),
            usage: B::STORAGE | B::BLAS_INPUT,
        });
        let ab = dev.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: None, contents: bytemuck::cast_slice(&s.alb), usage: B::STORAGE });
        let fl = wgpu::AccelerationStructureFlags::PREFER_FAST_TRACE;
        let sizes: Vec<_> = s
            .parts
            .iter()
            .map(|p| wgpu::BlasTriangleGeometrySizeDescriptor {
                vertex_format: wgpu::VertexFormat::Float32x3,
                vertex_count: p.1 * 3,
                index_format: None,
                index_count: None,
                flags: wgpu::AccelerationStructureGeometryFlags::OPAQUE,
            })
            .collect();
        let t = Instant::now();
        let blas: Vec<_> = sizes
            .iter()
            .map(|sz| {
                dev.create_blas(
                    &wgpu::CreateBlasDescriptor { label: None, flags: fl, update_mode: wgpu::AccelerationStructureUpdateMode::Build },
                    wgpu::BlasGeometrySizeDescriptors::Triangles { descriptors: vec![sz.clone()] },
                )
            })
            .collect();
        let entries: Vec<_> = (0..s.parts.len())
            .map(|i| wgpu::BlasBuildEntry {
                blas: &blas[i],
                geometry: wgpu::BlasGeometries::TriangleGeometries(vec![wgpu::BlasTriangleGeometry {
                    size: &sizes[i],
                    vertex_buffer: &pb,
                    first_vertex: s.parts[i].0 * 3,
                    vertex_stride: 12,
                    index_buffer: None,
                    first_index: None,
                    transform_buffer: None,
                    transform_buffer_offset: None,
                }]),
            })
            .collect();
        let wait = || {
            dev.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        };
        let mut e = dev.create_command_encoder(&Default::default());
        e.build_acceleration_structures(&entries, &[]);
        q.submit([e.finish()]);
        wait();
        info += &format!("{} triangles in {} parts; BLAS builds {:.0} ms\n", s.pos.len() / 9, s.parts.len(), t.elapsed().as_secs_f64() * 1e3);
        let mut tlas = dev.create_tlas(&wgpu::CreateTlasDescriptor {
            label: None,
            max_instances: s.parts.len() as u32,
            flags: fl,
            update_mode: wgpu::AccelerationStructureUpdateMode::Build,
        });
        let id = [1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0.];
        for (i, p) in s.parts.iter().enumerate() {
            tlas[i] = Some(wgpu::TlasInstance::new(&blas[i], id, p.0, 0xff));
        }
        let mut tl = vec![];
        for _ in 0..9 {
            let t = Instant::now();
            let mut e = dev.create_command_encoder(&Default::default());
            e.build_acceleration_structures(&[], [&tlas]);
            q.submit([e.finish()]);
            wait();
            tl.push(t.elapsed().as_secs_f64() * 1e3);
        }
        tl.sort_by(f64::total_cmp);
        info += &format!("TLAS build with wait {:.2} ms\n", tl[4]);
        drop(entries);

        let px = (full[0] * full[1]) as u64;
        let mk = |n: u64, usage| dev.create_buffer(&wgpu::BufferDescriptor { label: None, size: n, usage, mapped_at_creation: false });
        let st = |vecs: u64| mk(vecs * 16, B::STORAGE | B::COPY_SRC);
        let ub = mk(16 * 256, B::UNIFORM | B::COPY_DST);
        let g = [st(px * 2), st(px * 2)];
        let h = [st(px * 2), st(px * 2)];
        let r = [st(px * 3), st(px * 3)];
        let (noisy, fa, fb, accb, gf, fin) = (st(px), st(px), st(px), st(px), st(px * 2), st(px));
        let (psh, pdep, prays) = (st(4096 * 9), st(4096 * 256), st(4096 * PRAYS as u64 * 2));
        let sprobes = (full[0].div_ceil(8) * full[1].div_ceil(8)) as u64;
        let (sph, spr, spf, spsh, spsg) = (st(sprobes * 2), st(sprobes * 128), st(sprobes * 64), st(sprobes * 9), st(sprobes * 9));
        let sm = dev.create_shader_module(wgpu::ShaderModuleDescriptor { label: None, source: wgpu::ShaderSource::Wgsl(include_str!("s.wgsl").into()) });
        let rd = |ty| wgpu::BindingType::Buffer { ty, has_dynamic_offset: false, min_binding_size: None };
        let rw = rd(wgpu::BufferBindingType::Storage { read_only: false });
        let ro = rd(wgpu::BufferBindingType::Storage { read_only: true });
        let uni = wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: true, min_binding_size: wgpu::BufferSize::new(256) };
        let mut tys = vec![wgpu::BindingType::AccelerationStructure { vertex_return: false }, uni, ro, ro];
        tys.extend([rw; 20]);
        let le: Vec<_> = tys
            .iter()
            .enumerate()
            .map(|(i, ty)| wgpu::BindGroupLayoutEntry { binding: i as u32, visibility: wgpu::ShaderStages::COMPUTE, ty: *ty, count: None })
            .collect();
        let bl = dev.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: None, entries: &le });
        let bgs = [0usize, 1].map(|k| {
            let o = 1 - k;
            let res = [
                tlas.as_binding(),
                wgpu::BindingResource::Buffer(wgpu::BufferBinding { buffer: &ub, offset: 0, size: wgpu::BufferSize::new(256) }),
                pb.as_entire_binding(),
                ab.as_entire_binding(),
                g[k].as_entire_binding(),
                g[o].as_entire_binding(),
                noisy.as_entire_binding(),
                h[k].as_entire_binding(),
                h[o].as_entire_binding(),
                fa.as_entire_binding(),
                fb.as_entire_binding(),
                accb.as_entire_binding(),
                r[k].as_entire_binding(),
                r[o].as_entire_binding(),
                psh.as_entire_binding(),
                pdep.as_entire_binding(),
                gf.as_entire_binding(),
                fin.as_entire_binding(),
                prays.as_entire_binding(),
                sph.as_entire_binding(),
                spr.as_entire_binding(),
                spf.as_entire_binding(),
                spsh.as_entire_binding(),
                spsg.as_entire_binding(),
            ];
            let be: Vec<_> = res.into_iter().enumerate().map(|(i, resource)| wgpu::BindGroupEntry { binding: i as u32, resource }).collect();
            dev.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &bl, entries: &be })
        });
        let pl = dev.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&bl)], immediate_size: 0 });
        let pipes = NAMES
            .iter()
            .map(|n| {
                let p = dev.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                    label: None,
                    layout: Some(&pl),
                    module: &sm,
                    entry_point: Some(n),
                    compilation_options: Default::default(),
                    cache: None,
                });
                (*n, p)
            })
            .collect();
        let qs = dev.create_query_set(&wgpu::QuerySetDescriptor { label: None, ty: wgpu::QueryType::Timestamp, count: 32 });
        let qr = mk(512 * 256, B::QUERY_RESOLVE | B::COPY_SRC);
        let u = U { fsize: full, size: full, sky: [1.0; 4], spp: 1, bounces: 4, radius: 30.0, spatial: 2, jmode: 1, ..Default::default() };
        Self { dev, q, ub, bgs, pipes, qs, qr, fin, times: HashMap::new(), u, parity: 0, full, _blas: blas, info, out: String::new(), enc: None, slot: 0, pending: vec![], timed: None }
    }

    /// Sends the passes that wait. While times are taken, a frame is one submission and nothing waits for it.
    pub fn flush(&mut self) {
        let Some(mut e) = self.enc.take() else { return };
        if let Some(t) = &mut self.timed {
            e.resolve_query_set(&self.qs, 0..self.slot * 2, &self.qr, t.len() as u64 * 256);
            t.push(std::mem::take(&mut self.pending));
        }
        self.pending.clear();
        self.slot = 0;
        self.q.submit([e.finish()]);
    }

    pub fn start_timing(&mut self) {
        self.flush();
        self.timed = Some(vec![]);
    }

    pub fn stop_timing(&mut self) {
        self.flush();
        let frames = self.timed.take().unwrap();
        let qr = self.qr.clone();
        let r: Vec<u64> = bytemuck::pod_collect_to_vec(&self.read(&qr, frames.len() as u64 * 256));
        let period = self.q.get_timestamp_period() as f64 / 1e6;
        for (f, names) in frames.iter().enumerate() {
            for (k, n) in names.iter().enumerate() {
                let ms = r[f * 32 + k * 2 + 1].wrapping_sub(r[f * 32 + k * 2]) as f64 * period;
                self.times.entry(n.clone()).or_default().push(ms);
            }
        }
    }

    fn read(&mut self, src: &wgpu::Buffer, n: u64) -> Vec<u8> {
        self.flush();
        let m = self.dev.create_buffer(&wgpu::BufferDescriptor { label: None, size: n, usage: B::MAP_READ | B::COPY_DST, mapped_at_creation: false });
        let mut e = self.dev.create_command_encoder(&Default::default());
        e.copy_buffer_to_buffer(src, 0, &m, 0, n);
        self.q.submit([e.finish()]);
        m.slice(..).map_async(wgpu::MapMode::Read, |r| r.unwrap());
        self.dev.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        let v = m.slice(..).get_mapped_range().unwrap().to_vec();
        v
    }

    pub fn run(&mut self, name: &'static str, n: [u32; 3]) {
        if self.slot == 16 {
            self.flush();
        }
        let mut e = self.enc.take().unwrap_or_else(|| self.dev.create_command_encoder(&Default::default()));
        self.q.write_buffer(&self.ub, self.slot as u64 * 256, bytemuck::bytes_of(&self.u));
        {
            let mut c = e.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: None,
                timestamp_writes: Some(wgpu::ComputePassTimestampWrites {
                    query_set: &self.qs,
                    beginning_of_pass_write_index: Some(self.slot * 2),
                    end_of_pass_write_index: Some(self.slot * 2 + 1),
                }),
            });
            c.set_pipeline(&self.pipes[name]);
            c.set_bind_group(0, &self.bgs[self.parity], &[self.slot * 256]);
            c.dispatch_workgroups(n[0], n[1], n[2]);
        }
        self.enc = Some(e);
        self.pending.push(format!("{name}@{}", self.u.size[1]));
        self.slot += 1;
    }

    fn tiles(s: [u32; 2]) -> [u32; 3] {
        [s[0].div_ceil(8), s[1].div_ceil(8), 1]
    }

    fn aim(&mut self, cam: Cam, prev: Cam, sun: Vec4) {
        let aspect = self.full[0] as f32 / self.full[1] as f32;
        self.u.cam = cam.vecs(aspect);
        self.u.pcam = prev.vecs(aspect);
        self.u.sun = sun.to_array();
    }

    /// One frame of a candidate. `frame` 0 has no history.
    pub fn frame(&mut self, cfg: Cfg, cam: Cam, prev: Cam, sun: Vec4, frame: u32) {
        self.flush();
        self.passes(cfg, cam, prev, sun, frame);
    }

    fn passes(&mut self, cfg: Cfg, cam: Cam, prev: Cam, sun: Vec4, frame: u32) {
        self.parity = 1 - self.parity;
        self.aim(cam, prev, sun);
        self.u.frame = frame;
        self.u.size = if cfg.half { [self.full[0] / 2, self.full[1] / 2] } else { self.full };
        self.u.radius = if cfg.half { 15.0 } else { 30.0 };
        self.u.spatial = cfg.spatial;
        let t = Self::tiles(self.u.size);
        self.run("gbuf", t);
        self.run("gbuf_full", Self::tiles(self.full));
        match cfg.gather {
            Gather::Nothing => return,
            Gather::Pixel => self.run("trace", t),
            Gather::Restir => {
                self.run("restir_time", t);
                self.run("restir_space", t);
            }
            Gather::Probes => {
                self.run("probe_shade", t);
                self.u.src = 1;
                return;
            }
            Gather::Screen(px) => {
                assert!(!cfg.half);
                self.u.spatial = px;
                let n = self.full[0].div_ceil(px) * self.full[1].div_ceil(px);
                self.run("sp_place", [n.div_ceil(64), 1, 1]);
                self.run("sp_trace", [n, 1, 1]);
                self.run("sp_sh", [n.div_ceil(64), 1, 1]);
                self.run("sp_filter", [n.div_ceil(64), 1, 1]);
                self.run("sp_gather", t);
                self.u.alpha = 1.0 / 16.0;
                self.u.flag = (cfg.denoise != Denoise::None) as u32;
                self.run("sp_temporal", t);
                self.u.flag = 0;
                self.u.src = 2;
                return;
            }
        }
        self.u.src = 0;
        let alpha = match cfg.denoise {
            Denoise::None => return,
            Denoise::Temporal => 1.0 / 32.0,
            Denoise::Svgf(a) => a,
            Denoise::Recurrent => {
                self.u.alpha = 1.0 / 32.0;
                self.u.step = 0;
                self.run("rblur", t);
                self.run("rtemporal", t);
                self.u.step = 1;
                self.run("rblur", t);
                self.u.step = 2;
                self.run("rblur", t);
                self.run("rstab", t);
                self.u.step = 0;
                self.u.src = 2;
                return;
            }
        };
        self.u.alpha = alpha;
        self.run("temporal", t);
        self.u.src = 1;
        if cfg.denoise == Denoise::Temporal {
            return;
        }
        for k in 0..5 {
            self.u.step = 1 << k;
            self.u.flag = k & 1;
            self.run("atrous", t);
        }
        self.u.step = 0;
        self.u.flag = 0;
        self.u.src = 2;
    }

    /// The picture of the last frame: everything (0) or the indirect light alone (1).
    pub fn compose(&mut self) {
        self.u.part = 0;
        self.run("compose", Self::tiles(self.full));
        self.flush();
    }

    pub fn picture(&mut self, part: u32) -> Vec<[f32; 4]> {
        self.u.part = part;
        self.run("compose", Self::tiles(self.full));
        let fin = self.fin.clone();
        bytemuck::pod_collect_to_vec(&self.read(&fin, (self.full[0] * self.full[1]) as u64 * 16))
    }

    /// Many paths for each pixel, as what is right.
    pub fn reference(&mut self, cam: Cam, sun: Vec4, rounds: u32, seed: u32) {
        self.aim(cam, cam, sun);
        self.u.size = self.full;
        let t = Self::tiles(self.full);
        self.run("gbuf_full", t);
        self.u.spp = 16;
        let keep = self.u.bounces;
        self.u.bounces = 4;
        for r in 0..rounds {
            self.u.frame = seed + r;
            self.u.flag = (r == 0) as u32;
            self.run("ref_acc", t);
        }
        self.u.spp = 1;
        self.u.bounces = keep;
        self.u.flag = 0;
        self.u.src = 3;
        self.u.round = rounds;
    }

    /// Fills the probes for a scene and a sun, until they do not change.
    pub fn probes(&mut self, s: &Scene, sun: Vec4, rounds: u32, bounces: u32) -> String {
        let size = s.max - s.min;
        let mut sp = (size.element_product() / 4096.0).cbrt().clamp(0.5, 2.5);
        let count = |sp: f32| (size / sp).ceil().as_uvec3() + 1;
        while count(sp).element_product() > 4096 {
            sp *= 1.05;
        }
        let n = count(sp);
        let first = s.min - ((n - 1).as_vec3() * sp - size) * 0.5;
        self.u.grid0 = first.extend(sp).to_array();
        self.u.gridn = [n.x, n.y, n.z, n.element_product()];
        self.u.sun = sun.to_array();
        let all = n.element_product();
        let keep = self.u.bounces;
        self.u.bounces = bounces;
        for r in 0..rounds {
            self.u.round = r;
            self.run("probe_trace", [(all * PRAYS).div_ceil(64), 1, 1]);
            self.run("probe_light", [all.div_ceil(64), 1, 1]);
            self.run("probe_depth", [all * 4, 1, 1]);
        }
        self.flush();
        self.u.bounces = keep;
        self.u.round = 0;
        format!("{} probes ({} x {} x {}), {:.2} m apart", all, n.x, n.y, n.z, sp)
    }

    pub fn median(&self, key: &str) -> f64 {
        let mut v = self.times.get(key).cloned().unwrap_or_default();
        if v.is_empty() {
            return f64::NAN;
        }
        v.sort_by(f64::total_cmp);
        v[v.len() / 2]
    }
}
