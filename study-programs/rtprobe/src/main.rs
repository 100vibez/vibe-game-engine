use glam::*;
use std::time::Instant;
use wgpu::util::DeviceExt;
const W: u32 = 1920; const H: u32 = 1080;
fn walk(n: gltf::Node, m: Mat4, buf: &[Vec<u8>], out: &mut Vec<f32>, parts: &mut Vec<(u32, u32)>) {
    let m = m * Mat4::from_cols_array_2d(&n.transform().matrix());
    if let Some(mesh) = n.mesh() {
        let first = (out.len() / 9) as u32;
        for p in mesh.primitives() {
            let r = p.reader(|b| Some(&buf[b.index()]));
            let v: Vec<Vec3> = r.read_positions().unwrap().map(|p| m.transform_point3(p.into())).collect();
            for i in r.read_indices().unwrap().into_u32() { out.extend(v[i as usize].to_array()); }
        }
        parts.push((first, (out.len() / 9) as u32 - first));
    }
    for c in n.children() { walk(c, m, buf, out, parts); }
}
fn main() {
    let path = std::env::args().nth(1).unwrap();
    let g = gltf::Gltf::open(&path).unwrap();
    let dir = std::path::Path::new(&path).parent().unwrap();
    let buf: Vec<Vec<u8>> = g.buffers().map(|b| match b.source() { gltf::buffer::Source::Uri(u) => std::fs::read(dir.join(u)).unwrap(), _ => panic!() }).collect();
    let (mut pos, mut parts) = (vec![], vec![]);
    for n in g.default_scene().unwrap().nodes() { walk(n, Mat4::IDENTITY, &buf, &mut pos, &mut parts); }
    let tris = pos.len() / 9;
    println!("{tris} triangles in {} instances", parts.len());
    let inst = wgpu::Instance::new(wgpu::InstanceDescriptor { backends: wgpu::Backends::all().with_env(), ..wgpu::InstanceDescriptor::new_without_display_handle() });
    let ad = pollster::block_on(inst.request_adapter(&wgpu::RequestAdapterOptions { power_preference: wgpu::PowerPreference::HighPerformance, ..Default::default() })).unwrap();
    println!("{} {:?} {}", ad.get_info().name, ad.get_info().backend, ad.get_info().driver_info);
    let (dev, q) = pollster::block_on(ad.request_device(&wgpu::DeviceDescriptor {
        required_features: wgpu::Features::EXPERIMENTAL_RAY_QUERY | wgpu::Features::TIMESTAMP_QUERY,
        required_limits: ad.limits(),
        // SAFETY: a throw-away probe; experimental features may have bugs, which is what it looks for.
        experimental_features: unsafe { wgpu::ExperimentalFeatures::enabled() },
        ..Default::default() })).unwrap();
    use wgpu::BufferUsages as B;
    let pb = dev.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: None, contents: bytemuck::cast_slice(&pos), usage: B::STORAGE | B::BLAS_INPUT });
    let fl = wgpu::AccelerationStructureFlags::PREFER_FAST_TRACE;
    let sizes: Vec<_> = parts.iter().map(|p| wgpu::BlasTriangleGeometrySizeDescriptor { vertex_format: wgpu::VertexFormat::Float32x3, vertex_count: p.1 * 3, index_format: None, index_count: None, flags: wgpu::AccelerationStructureGeometryFlags::OPAQUE }).collect();
    let t = Instant::now();
    let blas: Vec<_> = sizes.iter().map(|s| dev.create_blas(&wgpu::CreateBlasDescriptor { label: None, flags: fl, update_mode: wgpu::AccelerationStructureUpdateMode::Build }, wgpu::BlasGeometrySizeDescriptors::Triangles { descriptors: vec![s.clone()] })).collect();
    let entries: Vec<_> = (0..parts.len()).map(|i| wgpu::BlasBuildEntry { blas: &blas[i], geometry: wgpu::BlasGeometries::TriangleGeometries(vec![wgpu::BlasTriangleGeometry { size: &sizes[i], vertex_buffer: &pb, first_vertex: parts[i].0 * 3, vertex_stride: 12, index_buffer: None, first_index: None, transform_buffer: None, transform_buffer_offset: None }]) }).collect();
    let wait = || { dev.poll(wgpu::PollType::wait_indefinitely()).unwrap(); };
    let mut e = dev.create_command_encoder(&Default::default());
    e.build_acceleration_structures(&entries, &[]);
    q.submit([e.finish()]); wait();
    println!("BLAS builds: {:.0} ms", t.elapsed().as_secs_f64() * 1e3);
    let mut tlas = dev.create_tlas(&wgpu::CreateTlasDescriptor { label: None, max_instances: parts.len() as u32, flags: fl, update_mode: wgpu::AccelerationStructureUpdateMode::Build });
    let id = [1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0.];
    for (i, p) in parts.iter().enumerate() { tlas[i] = Some(wgpu::TlasInstance::new(&blas[i], id, p.0, 0xff)); }
    let mut tl = vec![];
    for _ in 0..20 { let t = Instant::now(); let mut e = dev.create_command_encoder(&Default::default()); e.build_acceleration_structures(&[], [&tlas]); q.submit([e.finish()]); wait(); tl.push(t.elapsed().as_secs_f64() * 1e3); }
    tl.sort_by(f64::total_cmp); println!("TLAS build with wait: {:.2} ms", tl[10]);
    // Camera of the comparison scene
    let eye = vec3(-8.81, 1.59, -0.86); let a: Vec<f32> = std::env::args().skip(2).map(|x| x.parse().unwrap()).collect();
    let fwd = (vec3(a[0], a[1], a[2]) - eye).normalize(); let th = (58.5f32.to_radians() / 2.).tan();
    let right = fwd.cross(Vec3::Y).normalize(); let up = right.cross(fwd); let sun = vec3(-0.25, -1.0, -0.2).normalize();
    let mut ub: Vec<u8> = vec![];
    for v in [eye, right * th * W as f32 / H as f32, up * th, fwd, sun] { ub.extend(bytemuck::bytes_of(&v.extend(0.).to_array())); }
    ub.extend(bytemuck::bytes_of(&[W, H, 1u32, 0]));
    let ub = dev.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: None, contents: &ub, usage: B::UNIFORM });
    let mk = |s: u64, u| dev.create_buffer(&wgpu::BufferDescriptor { label: None, size: s, usage: u, mapped_at_creation: false });
    let px = (W * H) as u64;
    let gb = mk(px * 32, B::STORAGE | B::COPY_SRC); let ob = mk(px * 16, B::STORAGE | B::COPY_SRC);
    let sm = dev.create_shader_module(wgpu::ShaderModuleDescriptor { label: None, source: wgpu::ShaderSource::Wgsl(include_str!("t.wgsl").into()) });
    let rd = |ty| wgpu::BindingType::Buffer { ty, has_dynamic_offset: false, min_binding_size: None };
    let tys = [wgpu::BindingType::AccelerationStructure { vertex_return: false }, rd(wgpu::BufferBindingType::Uniform), rd(wgpu::BufferBindingType::Storage { read_only: true }), rd(wgpu::BufferBindingType::Storage { read_only: false }), rd(wgpu::BufferBindingType::Storage { read_only: false })];
    let le: Vec<_> = tys.iter().enumerate().map(|(i, ty)| wgpu::BindGroupLayoutEntry { binding: i as u32, visibility: wgpu::ShaderStages::COMPUTE, ty: *ty, count: None }).collect();
    let bl = dev.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: None, entries: &le });
    let res = [tlas.as_binding(), ub.as_entire_binding(), pb.as_entire_binding(), gb.as_entire_binding(), ob.as_entire_binding()];
    let be: Vec<_> = res.into_iter().enumerate().map(|(i, resource)| wgpu::BindGroupEntry { binding: i as u32, resource }).collect();
    let bg = dev.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &bl, entries: &be });
    let pl = dev.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[Some(&bl)], immediate_size: 0 });
    let qs = dev.create_query_set(&wgpu::QuerySetDescriptor { label: None, ty: wgpu::QueryType::Timestamp, count: 2 });
    let qr = mk(16, B::QUERY_RESOLVE | B::COPY_SRC);
    let read = |src: &wgpu::Buffer, n: u64| { let m = mk(n, B::MAP_READ | B::COPY_DST); let mut e = dev.create_command_encoder(&Default::default()); e.copy_buffer_to_buffer(src, 0, &m, 0, n); q.submit([e.finish()]); m.slice(..).map_async(wgpu::MapMode::Read, |r| r.unwrap()); wait(); let v = m.slice(..).get_mapped_range().unwrap().to_vec(); v };
    for name in ["primary", "shadow", "bounce", "bounce_lit"] {
        let p = dev.create_compute_pipeline(&wgpu::ComputePipelineDescriptor { label: None, layout: Some(&pl), module: &sm, entry_point: Some(name), compilation_options: Default::default(), cache: None });
        let mut ts = vec![];
        for _ in 0..60 {
            let mut e = dev.create_command_encoder(&Default::default());
            { let mut c = e.begin_compute_pass(&wgpu::ComputePassDescriptor { label: None, timestamp_writes: Some(wgpu::ComputePassTimestampWrites { query_set: &qs, beginning_of_pass_write_index: Some(0), end_of_pass_write_index: Some(1) }) });
              c.set_pipeline(&p); c.set_bind_group(0, &bg, &[]); c.dispatch_workgroups(W / 8, H.div_ceil(8), 1); }
            e.resolve_query_set(&qs, 0..2, &qr, 0); q.submit([e.finish()]);
            let r: Vec<u64> = bytemuck::pod_collect_to_vec(&read(&qr, 16));
            ts.push((r[1] - r[0]) as f64 * q.get_timestamp_period() as f64 / 1e6);
        }
        ts.sort_by(f64::total_cmp);
        println!("{name}: median {:.2} ms, p95 {:.2} ms", ts[30], ts[57]);
        let d: Vec<[f32; 4]> = bytemuck::pod_collect_to_vec(&read(&ob, px * 16));
        let mut ppm = format!("P6 {W} {H} 255\n").into_bytes();
        for p in &d { for k in 0..3 { ppm.push((p[k].clamp(0., 1.) * 255.) as u8); } }
        std::fs::write(format!("{name}.ppm"), ppm).unwrap();
        if name == "primary" {
            // Brute force on the CPU for some pixels
            let n = 1500usize; let th_n = std::thread::available_parallelism().unwrap().get();
            let bad: Vec<(usize, f32, f32)> = std::thread::scope(|s| { let hs: Vec<_> = (0..th_n).map(|k| { let (pos, d) = (&pos, &d); s.spawn(move || { let mut bad = vec![]; for j in (k..n).step_by(th_n) {
                let i = j * 1381 % (W * H) as usize; let (x, y) = (i as u32 % W, i as u32 / W);
                let uv = (vec2(x as f32, y as f32) + 0.5) / vec2(W as f32, H as f32) * 2. - 1.;
                let dir = (fwd + uv.x * right * th * W as f32 / H as f32 - uv.y * up * th).normalize();
                let mut best = f32::INFINITY;
                for t in pos.chunks_exact(9) { let (a, b, c) = (vec3(t[0], t[1], t[2]), vec3(t[3], t[4], t[5]), vec3(t[6], t[7], t[8])); let (e1, e2) = (b - a, c - a); let pv = dir.cross(e2); let det = e1.dot(pv); if det == 0. { continue; } let tv = eye - a; let u = tv.dot(pv) / det; if !(0. ..=1.).contains(&u) { continue; } let qv = tv.cross(e1); let v = dir.dot(qv) / det; if v < 0. || u + v > 1. { continue; } let t = e2.dot(qv) / det; if t > 0.001 && t < best { best = t; } }
                let cpu = if best.is_finite() { best } else { -1. };
                if (cpu - d[i][3]).abs() > 1e-3 * cpu.abs().max(1.) { bad.push((i, cpu, d[i][3])); } } bad }) }).collect(); hs.into_iter().flat_map(|h| h.join().unwrap()).collect() });
            println!("against brute force on the CPU: {} of {n} pixels differ {:?}", bad.len(), &bad[..bad.len().min(5)]);
        }
    }
}
