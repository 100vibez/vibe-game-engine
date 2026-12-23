//! Synthetic GPU verification for the first PR of REQ-RND-027.

use super::*;
use crate::{Material, MeshData, Vertex};
use glam::{DVec3, Mat4, Quat, Vec2, Vec3};

fn device(preference: RayPreference) -> Option<RayDevice> {
    crate::test_gpu::keep_driver_loaded();
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends: wgpu::Backends::all().with_env(),
        ..wgpu::InstanceDescriptor::new_without_display_handle()
    });
    let options = wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        ..Default::default()
    };
    let require_hardware = std::env::var_os("VIBE_REQUIRE_RAY_HARDWARE").is_some();
    let require_gpu = std::env::var_os("VIBE_REQUIRE_GPU").is_some() || require_hardware;
    match pollster::block_on(RayDevice::request(&instance, &options, preference)) {
        Ok((adapter, device)) => {
            eprintln!(
                "REQ-RND-027: {:?} on {:?}",
                device.backend(),
                adapter.get_info()
            );
            if preference == RayPreference::Auto {
                // An advertised feature with sufficient limits must pass the startup check.
                let available = hardware::descriptor(&adapter).is_ok();
                assert_eq!(
                    device.backend() == RayBackend::Hardware,
                    available,
                    "{:?}",
                    device.software_reason()
                );
            }
            Some(device)
        }
        Err(error @ RayError::NoAdapter(_)) if !require_gpu => {
            eprintln!("REQ-RND-027: {preference:?} not run: {error}");
            None
        }
        Err(error @ RayError::UnsupportedHardware(_))
            if preference == RayPreference::Hardware && !require_hardware =>
        {
            eprintln!("REQ-RND-027: {preference:?} not run: {error}");
            None
        }
        Err(error) => panic!("required {preference:?}: {error}"),
    }
}

fn quad() -> MeshData {
    let vertex = |position, uv| Vertex {
        position,
        uv,
        normal: [0., 0., 1.],
        tangent: [1., 0., 0., 1.],
    };
    MeshData {
        vertices: vec![
            vertex([-1., -1., 0.], [0., 0.]),
            vertex([1., -1., 0.], [1., 0.]),
            vertex([1., 1., 0.], [1., 1.]),
            vertex([-1., 1., 0.], [0., 1.]),
        ],
        indices: vec![0, 1, 2, 0, 2, 3],
    }
}

fn read(device: &RayDevice, scene: &RayScene, rays: &[Ray], query: Query) -> Vec<Hit> {
    let mut encoder = device.device.create_command_encoder(&Default::default());
    let buffer =
        readback::encode(&device.device, &mut encoder, scene, rays, query).expect("encode queries");
    let submission = device
        .queue
        .submit([encoder.finish()])
        .expect("submit queries");
    readback::read(&device.device, &buffer, submission).expect("read hits")
}

/// Independent CPU oracle: plane intersection followed by barycentrics from dot products.
fn cpu_triangle(ray: Ray, [a, b, c]: [Vec3; 3]) -> Option<(f32, [f32; 2], u32)> {
    let [a, b, c] = [a, b, c].map(Vec3::as_dvec3);
    let e = b - a;
    let f = c - a;
    let n = e.cross(f);
    let d = DVec3::from_array(ray.direction.map(f64::from));
    let o = DVec3::from_array(ray.origin.map(f64::from));
    let den = n.dot(d);
    if den.abs() < 1e-12 {
        return None;
    }
    let t = n.dot(a - o) / den;
    if t < f64::from(ray.min) || t > f64::from(ray.max) {
        return None;
    }
    let p = o + d * t - a;
    let ee = e.dot(e);
    let ef = e.dot(f);
    let ff = f.dot(f);
    let d = ee * ff - ef * ef;
    let u = (ff * e.dot(p) - ef * f.dot(p)) / d;
    let v = (ee * f.dot(p) - ef * e.dot(p)) / d;
    if u < 0.0 || v < 0.0 || u + v > 1.0 {
        return None;
    }
    Some((t as f32, [u as f32, v as f32], u32::from(den < 0.0)))
}

fn cpu_hit(
    ray: Ray,
    meshes: &[MeshData],
    instances: &[RayInstance],
    id: u32,
    primitive: u32,
) -> Option<Hit> {
    let instance = instances.get(id as usize)?;
    if u32::from(instance.mask) & ray.mask == 0 {
        return None;
    }
    let mesh = &meshes[instance.mesh];
    let triangle = mesh.indices.as_chunks::<3>().0.get(primitive as usize)?;
    let corners = triangle.map(|index| {
        instance
            .transform
            .transform_point3(Vec3::from_array(mesh.vertices[index as usize].position))
    });
    let (distance, barycentrics, front_face) = cpu_triangle(ray, corners)?;
    Some(Hit {
        distance,
        instance: id,
        primitive,
        material: instance.material as u32,
        barycentrics,
        front_face,
        _padding: 0,
    })
}

fn cpu_nearest(ray: Ray, meshes: &[MeshData], instances: &[RayInstance]) -> Option<Hit> {
    let mut best: Option<Hit> = None;
    for (i, instance) in instances.iter().enumerate() {
        for primitive in 0..meshes[instance.mesh].indices.len() / 3 {
            let Some(hit) = cpu_hit(ray, meshes, instances, i as u32, primitive as u32) else {
                continue;
            };
            if best.is_none_or(|old| old.distance > hit.distance) {
                best = Some(hit);
            }
        }
    }
    best
}

fn synthetic() -> ([MeshData; 2], [RayInstance; 3]) {
    let meshes = [quad(), MeshData::cube()];
    let transform = Mat4::from_scale_rotation_translation(
        Vec3::new(-1.3, 0.8, 1.1),
        Quat::from_rotation_y(0.37),
        Vec3::new(0.8, 0.1, 2.1),
    );
    let mut masked = RayInstance::new(1, 1, Mat4::from_translation(Vec3::new(-1.2, 0.4, 1.7)));
    masked.mask = 0x02;
    (
        meshes,
        [
            RayInstance::new(0, 0, Mat4::from_translation(Vec3::new(0.1, -0.3, 4.0))),
            RayInstance::new(1, 1, transform),
            masked,
        ],
    )
}

fn synthetic_rays() -> Vec<Ray> {
    let mut seed = 134_368_u32;
    let mut random = || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 8) as f32 / 16_777_216.0
    };
    (0..1600)
        .map(|i| {
            let mut ray = Ray::new(
                Vec3::new(random() * 4.0 - 2.0, random() * 2.5 - 1.25, -1.0),
                Vec3::new(random() * 0.5 - 0.25, random() * 0.5 - 0.25, 1.0).normalize(),
                0.001,
                8.0,
            );
            if i % 2 == 0 {
                ray.mask = 1;
            }
            ray
        })
        .collect()
}

fn compare_cpu(device: &RayDevice) {
    let (meshes, instances) = synthetic();
    let material = Material::default();
    let materials = [RayMaterial::new(&material, None); 2];
    let scene = RayScene::new(device, &meshes, &materials, &instances).expect("scene");
    let rays = synthetic_rays();
    let nearest = read(device, &scene, &rays, Query::Nearest);
    let any = read(device, &scene, &rays, Query::Any);
    let mut found = 0;
    for (i, ray) in rays.into_iter().enumerate() {
        match cpu_nearest(ray, &meshes, &instances) {
            None => {
                assert!(!nearest[i].found(), "ray {i}: {:?}", nearest[i]);
                assert!(!any[i].found());
            }
            Some(expected) => {
                found += 1;
                compare_hit(nearest[i], expected, i);
                assert!(any[i].found(), "any hit {i}");
                let expected_any =
                    cpu_hit(ray, &meshes, &instances, any[i].instance, any[i].primitive)
                        .unwrap_or_else(|| {
                            panic!(
                                "any hit {i} names an invalid or nonintersected triangle: {:?}",
                                any[i]
                            )
                        });
                compare_hit(any[i], expected_any, i);
            }
        }
    }
    assert!(found > 100 && found < 1500);
    eprintln!(
        "REQ-RND-027 {:?}: all 1600 rays agree with CPU ({found} hits)",
        device.backend()
    );
}

fn compare_hit(actual: Hit, expected: Hit, i: usize) {
    assert!(actual.found(), "ray {i}: missed {expected:?}");
    assert_eq!(
        (
            actual.instance,
            actual.primitive,
            actual.material,
            actual.front_face
        ),
        (
            expected.instance,
            expected.primitive,
            expected.material,
            expected.front_face
        ),
        "ray {i}: {actual:?} vs {expected:?}"
    );
    assert!(
        (actual.distance - expected.distance).abs() < 2e-4,
        "ray {i}: {actual:?} vs {expected:?}"
    );
    assert!(
        (Vec2::from_array(actual.barycentrics) - Vec2::from_array(expected.barycentrics)).length()
            < 2e-4,
        "ray {i}"
    );
}

#[test]
fn req_rnd_027_software_matches_cpu_nearest_and_any_hit() {
    if let Some(device) = device(RayPreference::Software) {
        compare_cpu(&device);
    }
}

#[test]
fn req_rnd_027_hardware_matches_cpu_nearest_and_any_hit() {
    if let Some(device) = device(RayPreference::Hardware) {
        compare_cpu(&device);
    }
}

fn cutout(device: &RayDevice) {
    let mut masked = Material::default().with_alpha_cutoff(0.5);
    masked.base_color.w = 0.8;
    let opaque = Material::default();
    let coverage = Coverage {
        size: [2, 2],
        alpha: &[0, 255, 255, 0],
        filter: wgpu::FilterMode::Nearest,
        edges: wgpu::AddressMode::Repeat,
    };
    let materials = [
        RayMaterial::new(&masked, Some(coverage)),
        RayMaterial::new(&opaque, None),
    ];
    let instances = [
        RayInstance::new(0, 0, Mat4::from_translation(Vec3::Z * 2.0)),
        RayInstance::new(0, 1, Mat4::from_translation(Vec3::Z * 3.0)),
    ];
    let scene = RayScene::new(device, &[quad()], &materials, &instances).expect("cutout scene");
    let rays = [(-0.45, -0.6), (0.45, -0.6), (-0.45, 0.6), (0.45, 0.6)]
        .map(|(x, y)| Ray::new(Vec3::new(x, y, 0.0), Vec3::Z, 0.0, 5.0));
    let hits = read(device, &scene, &rays, Query::Nearest);
    assert_eq!(
        hits.iter().map(|h| h.instance).collect::<Vec<_>>(),
        [1, 0, 0, 1],
        "hole must return farther surface"
    );
    let shorter = rays.map(|mut r| {
        r.max = 2.5;
        r
    });
    let any = read(device, &scene, &shorter, Query::Any);
    assert_eq!(
        any.iter().map(|h| h.found()).collect::<Vec<_>>(),
        [false, true, true, false]
    );
    for index in [1, 2] {
        compare_hit(any[index], hits[index], index);
    }
}

#[test]
fn req_rnd_027_software_cutouts_pass_through_to_next_triangle() {
    if let Some(device) = device(RayPreference::Software) {
        cutout(&device);
    }
}

#[test]
fn req_rnd_027_hardware_cutouts_pass_through_to_next_triangle() {
    if let Some(device) = device(RayPreference::Hardware) {
        cutout(&device);
    }
}

fn filtered_coverage(device: &RayDevice) {
    let mut masked = Material::default().with_alpha_cutoff(0.5);
    masked.base_color.w = 0.8;
    masked.uv_scale = Vec2::new(2.0, 1.0);
    let mesh = quad();
    let rays =
        [-0.25, 0.25, 0.75, 0.0].map(|x| Ray::new(Vec3::new(x, 0.13, 0.0), Vec3::Z, 0.0, 5.0));
    let instance = RayInstance::new(0, 0, Mat4::from_translation(Vec3::Z * 2.0));
    for (edges, expected) in [
        (wgpu::AddressMode::Repeat, [true, false, true, false]),
        (wgpu::AddressMode::ClampToEdge, [true, true, true, true]),
        (wgpu::AddressMode::MirrorRepeat, [true, true, false, true]),
    ] {
        let coverage = Coverage {
            size: [2, 1],
            alpha: &[0, 255],
            filter: wgpu::FilterMode::Linear,
            edges,
        };
        let scene = RayScene::new(
            device,
            std::slice::from_ref(&mesh),
            &[RayMaterial::new(&masked, Some(coverage))],
            &[instance],
        )
        .expect("filtered coverage");
        let hits = read(device, &scene, &rays, Query::Nearest);
        assert_eq!(
            hits.iter().map(|h| h.found()).collect::<Vec<_>>(),
            expected,
            "{edges:?}"
        );
    }
}

#[test]
fn req_rnd_027_software_uses_material_uv_and_filter() {
    if let Some(device) = device(RayPreference::Software) {
        filtered_coverage(&device);
    }
}

#[test]
fn req_rnd_027_hardware_uses_material_uv_and_filter() {
    if let Some(device) = device(RayPreference::Hardware) {
        filtered_coverage(&device);
    }
}

#[test]
fn req_rnd_027_hardware_moves_instance_before_same_submission_query() {
    let Some(device) = device(RayPreference::Hardware) else {
        return;
    };
    let material = Material::default();
    let instance = RayInstance::new(0, 0, Mat4::from_translation(Vec3::Z * 2.0));
    let mut scene = RayScene::new(
        &device,
        &[quad()],
        &[RayMaterial::new(&material, None)],
        &[instance],
    )
    .expect("scene");
    let rays = [
        Ray::new(Vec3::new(0.1, 0.2, 0.0), Vec3::Z, 0., 10.),
        Ray::new(Vec3::new(3.1, 0.2, 0.0), Vec3::Z, 0., 10.),
    ];
    let mut encoder = device.device.create_command_encoder(&Default::default());
    let before = readback::encode(&device.device, &mut encoder, &scene, &rays, Query::Nearest)
        .expect("first snapshot");
    scene
        .move_instances(
            &device.device,
            &mut encoder,
            &[Mat4::from_translation(Vec3::new(3., 0., 4.))],
        )
        .expect("move");
    let after = readback::encode(&device.device, &mut encoder, &scene, &rays, Query::Nearest)
        .expect("second snapshot");
    let submission = device
        .queue
        .submit([encoder.finish()])
        .expect("submit both");
    let before = readback::read(&device.device, &before, submission.clone()).expect("first hits");
    let after = readback::read(&device.device, &after, submission).expect("second hits");
    assert!(before[0].found() && (before[0].distance - 2.0).abs() < 1e-5 && !before[1].found());
    assert!(!after[0].found() && after[1].found() && (after[1].distance - 4.0).abs() < 1e-5);
}

#[test]
fn req_rnd_027_hardware_repeated_builds_find_known_triangle() {
    let Some(device) = device(RayPreference::Hardware) else {
        return;
    };
    for repeat in 0..20 {
        hardware::probe(&device.device, &device.queue)
            .unwrap_or_else(|e| panic!("build repeat {repeat}: {e}"));
    }
    eprintln!(
        "REQ-RND-027: 20/20 independent BLAS/TLAS builds, opaque, cut-out, miss and move controls passed"
    );
}

#[test]
fn req_rnd_027_forcing_hardware_on_software_device_names_reason() {
    let Some(device) = device(RayPreference::Software) else {
        return;
    };
    assert_eq!(device.backend(), RayBackend::Software);
    let auto = pollster::block_on(RayDevice::select(
        device.device.clone(),
        device.queue.clone(),
        RayPreference::Auto,
    ))
    .expect("fallback");
    assert_eq!(auto.backend(), RayBackend::Software);
    assert!(auto
        .software_reason()
        .expect("fallback reason")
        .contains("does not have ray queries"));
    let error = pollster::block_on(RayDevice::select(
        device.device,
        device.queue,
        RayPreference::Hardware,
    ))
    .expect_err("forced backend must fail");
    assert!(
        error.to_string().contains("does not have ray queries"),
        "{error}"
    );
}

mod edges;

mod cache;

mod exclusion;
