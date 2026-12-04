//! Asks the device two things about ray queries in wgpu 30.0.2. Study program for issue #178.
use glam::*;
use wgpu::util::DeviceExt;
use wgpu::BufferUsages as B;
const W: u32 = 256; const H: u32 = 144;
fn sponza(path: &str) -> Vec<f32> {
    fn walk(n: gltf::Node, m: Mat4, buf: &[Vec<u8>], out: &mut Vec<f32>) {
        let m = m * Mat4::from_cols_array_2d(&n.transform().matrix());
        if let Some(mesh) = n.mesh() { for p in mesh.primitives() {
            let r = p.reader(|b| Some(&buf[b.index()]));
            let v: Vec<Vec3> = r.read_positions().unwrap().map(|p| m.transform_point3(p.into())).collect();
            for i in r.read_indices().unwrap().into_u32() { out.extend((v[i as usize] + vec3(0.0, -1.6, 9.0)).to_array()); }
        } }
        for c in n.children() { walk(c, m, buf, out); }
    }
    let g = gltf::Gltf::open(path).unwrap();
    let dir = std::path::Path::new(path).parent().unwrap();
    let buf: Vec<Vec<u8>> = g.buffers().map(|b| match b.source() { gltf::buffer::Source::Uri(u) => std::fs::read(dir.join(u)).unwrap(), _ => panic!() }).collect();
    let mut out = vec![];
    for n in g.default_scene().unwrap().nodes() { walk(n, Mat4::IDENTITY, &buf, &mut out); }
    out
}
fn main() {
    let inst = wgpu::Instance::new(wgpu::InstanceDescriptor { backends: wgpu::Backends::all().with_env(), ..wgpu::InstanceDescriptor::new_without_display_handle() });
    let ad = pollster::block_on(inst.request_adapter(&wgpu::RequestAdapterOptions { power_preference: wgpu::PowerPreference::HighPerformance, ..Default::default() })).unwrap();
    println!("{} {:?}; ray query reported: {}", ad.get_info().name, ad.get_info().backend, ad.features().contains(wgpu::Features::EXPERIMENTAL_RAY_QUERY));
    // SAFETY: a throw-away probe that looks for bugs of the experimental features.
    let (dev, q) = pollster::block_on(ad.request_device(&wgpu::DeviceDescriptor { required_features: wgpu::Features::EXPERIMENTAL_RAY_QUERY, required_limits: ad.limits(), experimental_features: unsafe { wgpu::ExperimentalFeatures::enabled() }, ..Default::default() })).unwrap();
    let sm = dev.create_shader_module(wgpu::ShaderModuleDescriptor { label: None, source: wgpu::ShaderSource::Wgsl(include_str!("t.wgsl").into()) });
    let p = dev.create_compute_pipeline(&wgpu::ComputePipelineDescriptor { label: None, layout: None, module: &sm, entry_point: Some("main"), compilation_options: Default::default(), cache: None });
    let ob = dev.create_buffer(&wgpu::BufferDescriptor { label: None, size: (W * H * 16) as u64, usage: B::STORAGE | B::COPY_SRC, mapped_at_creation: false });
    let wait = || { dev.poll(wgpu::PollType::wait_indefinitely()).unwrap(); };
    let fl = wgpu::AccelerationStructureFlags::PREFER_FAST_TRACE;
    // Builds the structures in one of three ways and traces. 0: one call. 1: two submissions without waiting. 2: waiting in between.
    let shoot = |pos: &[f32], gflags: wgpu::AccelerationStructureGeometryFlags, how: u32, mode: u32| -> Vec<[f32; 4]> {
        let pb = dev.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: None, contents: bytemuck::cast_slice(pos), usage: B::BLAS_INPUT });
        let size = wgpu::BlasTriangleGeometrySizeDescriptor { vertex_format: wgpu::VertexFormat::Float32x3, vertex_count: (pos.len() / 3) as u32, index_format: None, index_count: None, flags: gflags };
        let blas = dev.create_blas(&wgpu::CreateBlasDescriptor { label: None, flags: fl, update_mode: wgpu::AccelerationStructureUpdateMode::Build }, wgpu::BlasGeometrySizeDescriptors::Triangles { descriptors: vec![size.clone()] });
        let mut tlas = dev.create_tlas(&wgpu::CreateTlasDescriptor { label: None, max_instances: 1, flags: fl, update_mode: wgpu::AccelerationStructureUpdateMode::Build });
        tlas[0] = Some(wgpu::TlasInstance::new(&blas, [1., 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0.], 0, 0xff));
        let entry = wgpu::BlasBuildEntry { blas: &blas, geometry: wgpu::BlasGeometries::TriangleGeometries(vec![wgpu::BlasTriangleGeometry { size: &size, vertex_buffer: &pb, first_vertex: 0, vertex_stride: 12, index_buffer: None, first_index: None, transform_buffer: None, transform_buffer_offset: None }]) };
        let mut e = dev.create_command_encoder(&Default::default());
        if how == 0 { e.build_acceleration_structures([&entry], [&tlas]); q.submit([e.finish()]); }
        else {
            e.build_acceleration_structures([&entry], []); q.submit([e.finish()]);
            if how == 2 { wait(); }
            let mut e = dev.create_command_encoder(&Default::default());
            e.build_acceleration_structures([], [&tlas]); q.submit([e.finish()]);
        }
        let ub = dev.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: None, contents: bytemuck::cast_slice(&[W, H, mode, 0]), usage: B::UNIFORM });
        let bg = dev.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &p.get_bind_group_layout(0), entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: tlas.as_binding() }, wgpu::BindGroupEntry { binding: 1, resource: ub.as_entire_binding() }, wgpu::BindGroupEntry { binding: 2, resource: ob.as_entire_binding() }] });
        let mut e = dev.create_command_encoder(&Default::default());
        { let mut c = e.begin_compute_pass(&Default::default()); c.set_pipeline(&p); c.set_bind_group(0, &bg, &[]); c.dispatch_workgroups(W / 8, H / 8, 1); }
        let m = dev.create_buffer(&wgpu::BufferDescriptor { label: None, size: ob.size(), usage: B::MAP_READ | B::COPY_DST, mapped_at_creation: false });
        e.copy_buffer_to_buffer(&ob, 0, &m, 0, ob.size());
        q.submit([e.finish()]);
        m.slice(..).map_async(wgpu::MapMode::Read, |r| r.unwrap()); wait();
        let v = bytemuck::pod_collect_to_vec(&m.slice(..).get_mapped_range().unwrap()); v
    };
    let hits = |v: &[[f32; 4]]| v.iter().filter(|p| p[0] > 0.5).count();
    let opaque = wgpu::AccelerationStructureGeometryFlags::OPAQUE;

    println!("\n1. Structures built without waiting (wgpu issue 9215)");
    let wall: Vec<f32> = [[-3., -2., 5.], [3., -2., 5.], [3., 2., 5.], [-3., -2., 5.], [3., 2., 5.], [-3., 2., 5.]].concat();
    let scenes: Vec<(&str, Vec<f32>)> = match std::env::args().nth(1) { Some(p) => vec![("wall of 2 triangles", wall.clone()), ("Sponza", sponza(&p))], None => vec![("wall of 2 triangles", wall.clone())] };
    for (name, pos) in &scenes {
        let want = hits(&shoot(pos, opaque, 2, 3));
        for (how, text) in [(0, "one call for both"), (1, "two submissions, no wait"), (2, "two submissions, wait in between")] {
            let ok = (0..20).filter(|_| hits(&shoot(pos, opaque, how, 3)) == want).count();
            println!("  {name}, {text}: {ok} of 20 runs see all {want} pixels");
        }
    }

    println!("\n2. Surfaces with holes: candidates that the shader accepts or rejects");
    // What the CPU expects for the wall: distance and first barycentric of each pixel.
    let expect: Vec<Option<(f32, f32)>> = (0..W * H).map(|i| {
        let uv = (vec2((i % W) as f32, (i / W) as f32) + 0.5) / vec2(W as f32, H as f32) * 2.0 - 1.0;
        let d = vec3(uv.x * 1.2, -uv.y * 0.675, 1.0).normalize();
        wall.chunks(9).find_map(|t| { let (a, b, c) = (vec3(t[0], t[1], t[2]), vec3(t[3], t[4], t[5]), vec3(t[6], t[7], t[8])); let (e1, e2) = (b - a, c - a); let pv = d.cross(e2); let det = e1.dot(pv); let tv = -a; let u = tv.dot(pv) / det; let qv = tv.cross(e1); let v = d.dot(qv) / det; (u >= 0. && v >= 0. && u + v <= 1.).then(|| (e2.dot(qv) / det, u)) })
    }).collect();
    let none = wgpu::AccelerationStructureGeometryFlags::empty();
    for (mode, text) in [(0, "nothing confirmed"), (1, "everything confirmed"), (2, "confirmed where the first barycentric is above 0.5"), (3, "ray forces opaque")] {
        let v = shoot(&wall, none, 2, mode);
        let want = expect.iter().filter(|e| match (mode, e) { (0, _) => false, (2, Some((_, u))) => *u > 0.5, (_, e) => e.is_some() }).count();
        let wrong_t = v.iter().zip(&expect).filter(|(p, e)| p[0] > 0.5 && e.is_some_and(|(t, _)| (p[1] - t).abs() > 1e-3)).count();
        let cand = v.iter().zip(&expect).filter(|(p, e)| mode != 3 && e.is_some_and(|(t, u)| (p[2] - t).abs() > 1e-3 || (p[3] - u).abs() > 1e-3)).count();
        println!("  {text}: {} pixels hit, {want} expected; {wrong_t} with a wrong distance; {cand} with a wrong candidate distance or barycentric", hits(&v));
    }
}
