//! Times the software rays of the engine on a whole scene. Study program for issue #178.
use glam::*;
use std::time::Instant;
use vibe_renderer::gi::{Bvh, ProxyMesh, TraceTriangle};
use vibe_renderer::Vertex;
use wgpu::util::DeviceExt;
const W: u32 = 1920; const H: u32 = 1080;
fn walk(n: gltf::Node, m: Mat4, buf: &[Vec<u8>], full: &mut Vec<[Vec3; 3]>, simple: &mut Vec<[Vec3; 3]>) {
    let m = m * Mat4::from_cols_array_2d(&n.transform().matrix());
    if let Some(mesh) = n.mesh() {
        for p in mesh.primitives() {
            let r = p.reader(|b| Some(&buf[b.index()]));
            let v: Vec<Vertex> = r.read_positions().unwrap().map(|p| Vertex { position: m.transform_point3(p.into()).to_array(), normal: [0.; 3], uv: [0.; 2], tangent: [0.; 4] }).collect();
            let idx: Vec<u32> = r.read_indices().unwrap().into_u32().collect();
            full.extend(idx.chunks_exact(3).map(|t| [0, 1, 2].map(|k| Vec3::from(v[t[k] as usize].position))));
            simple.extend_from_slice(ProxyMesh::new(&v, &idx).triangles());
        }
    }
    for c in n.children() { walk(c, m, buf, full, simple); }
}
fn main() {
    let path = std::env::args().nth(1).unwrap();
    let g = gltf::Gltf::open(&path).unwrap();
    let dir = std::path::Path::new(&path).parent().unwrap();
    let buf: Vec<Vec<u8>> = g.buffers().map(|b| match b.source() { gltf::buffer::Source::Uri(u) => std::fs::read(dir.join(u)).unwrap(), _ => panic!() }).collect();
    let (mut full, mut simple) = (vec![], vec![]);
    for n in g.default_scene().unwrap().nodes() { walk(n, Mat4::IDENTITY, &buf, &mut full, &mut simple); }
    let inst = wgpu::Instance::new(wgpu::InstanceDescriptor { backends: wgpu::Backends::all().with_env(), ..wgpu::InstanceDescriptor::new_without_display_handle() });
    let ad = pollster::block_on(inst.request_adapter(&wgpu::RequestAdapterOptions { power_preference: wgpu::PowerPreference::HighPerformance, ..Default::default() })).unwrap();
    println!("{} {:?}", ad.get_info().name, ad.get_info().backend);
    let (dev, q) = pollster::block_on(ad.request_device(&wgpu::DeviceDescriptor { required_features: wgpu::Features::TIMESTAMP_QUERY, required_limits: ad.limits(), ..Default::default() })).unwrap();
    use wgpu::BufferUsages as B;
    let eye = vec3(-8.81, 1.59, -0.86);
    let fwd = (vec3(-7.84, 1.8, -0.75) - eye).normalize(); let th = (58.5f32.to_radians() / 2.).tan();
    let right = fwd.cross(Vec3::Y).normalize(); let up = right.cross(fwd); let sun = vec3(-0.25, -1.0, -0.2).normalize();
    let mut ub: Vec<u8> = vec![];
    for v in [eye, right * th * W as f32 / H as f32, up * th, fwd, sun] { ub.extend(bytemuck::bytes_of(&v.extend(0.).to_array())); }
    ub.extend(bytemuck::bytes_of(&[W, H, 1u32, 0]));
    let ub = dev.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: None, contents: &ub, usage: B::UNIFORM });
    let mk = |s: u64, u| dev.create_buffer(&wgpu::BufferDescriptor { label: None, size: s, usage: u, mapped_at_creation: false });
    let px = (W * H) as u64;
    let sm = dev.create_shader_module(wgpu::ShaderModuleDescriptor { label: None, source: wgpu::ShaderSource::Wgsl(include_str!("t.wgsl").into()) });
    let rd = |ty| wgpu::BindingType::Buffer { ty, has_dynamic_offset: false, min_binding_size: None };
    let ro = rd(wgpu::BufferBindingType::Storage { read_only: true }); let rw = rd(wgpu::BufferBindingType::Storage { read_only: false });
    let tys = [ro, rd(wgpu::BufferBindingType::Uniform), ro, rw, rw];
    let le: Vec<_> = tys.iter().enumerate().map(|(i, ty)| wgpu::BindGroupLayoutEntry { binding: i as u32, visibility: wgpu::ShaderStages::COMPUTE, ty: *ty, count: None }).collect();
    let bl = dev.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: None, entries: &le });
    let pl = dev.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&bl)], immediate_size: 0 });
    let qs = dev.create_query_set(&wgpu::QuerySetDescriptor { label: None, ty: wgpu::QueryType::Timestamp, count: 2 });
    let qr = mk(16, B::QUERY_RESOLVE | B::COPY_SRC);
    let wait = || { dev.poll(wgpu::PollType::wait_indefinitely()).unwrap(); };
    let read = |src: &wgpu::Buffer, n: u64| { let m = mk(n, B::MAP_READ | B::COPY_DST); let mut e = dev.create_command_encoder(&Default::default()); e.copy_buffer_to_buffer(src, 0, &m, 0, n); q.submit([e.finish()]); m.slice(..).map_async(wgpu::MapMode::Read, |r| r.unwrap()); wait(); let v = m.slice(..).get_mapped_range().unwrap().to_vec(); v };
    for (name, tris) in [("all triangles", full), ("simplified as the engine does for each mesh", simple)] {
        let n = tris.len();
        let t = Instant::now();
        let bvh = Bvh::new(tris.into_iter().map(|t| TraceTriangle::new(t, Vec3::splat(0.5), Vec3::ZERO)).collect());
        println!("\n{name}: {n} triangles, tree built on the CPU in {:.0} ms, {} nodes, {:.0} MB", t.elapsed().as_secs_f64() * 1e3, bvh.nodes.len(), (bvh.nodes.len() * 32 + bvh.triangles.len() * 64) as f64 / 1e6);
        let nb = dev.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: None, contents: bytemuck::cast_slice(&bvh.nodes), usage: B::STORAGE });
        let tb = dev.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: None, contents: bytemuck::cast_slice(&bvh.triangles), usage: B::STORAGE });
        let gb = mk(px * 32, B::STORAGE | B::COPY_SRC); let ob = mk(px * 16, B::STORAGE | B::COPY_SRC);
        let res = [nb.as_entire_binding(), ub.as_entire_binding(), tb.as_entire_binding(), gb.as_entire_binding(), ob.as_entire_binding()];
        let be: Vec<_> = res.into_iter().enumerate().map(|(i, resource)| wgpu::BindGroupEntry { binding: i as u32, resource }).collect();
        let bg = dev.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &bl, entries: &be });
        for pass in ["primary", "shadow", "bounce", "bounce_lit"] {
            let p = dev.create_compute_pipeline(&wgpu::ComputePipelineDescriptor { label: None, layout: Some(&pl), module: &sm, entry_point: Some(pass), compilation_options: Default::default(), cache: None });
            let mut ts = vec![];
            for _ in 0..40 {
                let mut e = dev.create_command_encoder(&Default::default());
                { let mut c = e.begin_compute_pass(&wgpu::ComputePassDescriptor { label: None, timestamp_writes: Some(wgpu::ComputePassTimestampWrites { query_set: &qs, beginning_of_pass_write_index: Some(0), end_of_pass_write_index: Some(1) }) });
                  c.set_pipeline(&p); c.set_bind_group(0, &bg, &[]); c.dispatch_workgroups(W / 8, H.div_ceil(8), 1); }
                e.resolve_query_set(&qs, 0..2, &qr, 0); q.submit([e.finish()]);
                let r: Vec<u64> = bytemuck::pod_collect_to_vec(&read(&qr, 16));
                ts.push((r[1] - r[0]) as f64 * q.get_timestamp_period() as f64 / 1e6);
            }
            ts.sort_by(f64::total_cmp);
            println!("{pass}: median {:.2} ms, p95 {:.2} ms", ts[20], ts[37]);
            if pass == "primary" { let d: Vec<[f32; 4]> = bytemuck::pod_collect_to_vec(&read(&ob, px * 16)); let hit: Vec<f32> = d.iter().map(|p| p[3]).filter(|t| *t > 0.0).collect(); println!("  mean distance of the first hit {:.4} m over {} pixels", hit.iter().sum::<f32>() / hit.len() as f32, hit.len()); }
        }
    }
}
