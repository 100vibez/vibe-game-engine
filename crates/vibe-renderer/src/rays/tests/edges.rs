use super::*;

fn bounds_and_empty(device: &RayDevice) {
    let material = Material::default();
    let materials = [RayMaterial::new(&material, None)];
    let mesh = quad();
    let make = |z| RayInstance::new(0, 0, Mat4::from_translation(Vec3::Z * z));
    let scene = RayScene::new(
        device,
        std::slice::from_ref(&mesh),
        &materials,
        &[make(2.0), make(3.0)],
    )
    .expect("bounded scene");
    let ray = |min, max| Ray::new(Vec3::new(0.1, 0.2, 0.0), Vec3::Z, min, max);
    let mut masked = ray(0.0, 10.0);
    masked.mask = 0;
    let rays = [
        ray(1.9, 2.1),
        ray(2.01, 3.1),
        ray(0.0, 1.99),
        ray(3.01, 10.0),
        masked,
        Ray::new(Vec3::new(0.1, 0.2, 2.0), Vec3::Z, 0.0, 0.5),
        ray(2.001, 3.1),
        Ray::new(Vec3::new(0.1, 0.2, 2.0), Vec3::Z, 0.0, 1.5),
    ];
    let hits = read(device, &scene, &rays, Query::Nearest);
    assert_eq!(
        hits.iter().map(|h| h.found()).collect::<Vec<_>>(),
        [true, true, false, false, false, false, true, true]
    );
    assert_eq!((hits[0].instance, hits[1].instance), (0, 1));
    assert_eq!(hits[7].distance, 1.0);
    assert_eq!(hits[7].instance, 1);
    assert_eq!(hits[6].instance, 1);
    let any = read(device, &scene, &rays, Query::Any);
    assert_eq!(
        any.iter().map(|h| h.found()).collect::<Vec<_>>(),
        [true, true, false, false, false, false, true, true]
    );
    observe_endpoints(device, &scene);
    let empty = RayScene::new(device, &[], &[], &[]).expect("empty scene");
    for query in [Query::Nearest, Query::Any] {
        assert!(read(device, &empty, &rays, query)
            .iter()
            .all(|hit| !hit.found()));
    }
}

fn observe_endpoints(device: &RayDevice, scene: &RayScene) {
    let ray = |min, max| Ray::new(Vec3::new(0.1, 0.2, 0.0), Vec3::Z, min, max);
    let endpoints = [ray(0.0, 2.0), ray(2.0, 2.5), ray(2.0, 2.0)];
    let observed = read(device, scene, &endpoints, Query::Nearest);
    eprintln!(
        "REQ-RND-027: {:?} endpoint observations: {:?}",
        device.backend(),
        observed.iter().map(|h| h.found()).collect::<Vec<_>>()
    );
}

#[test]
fn req_rnd_027_software_respects_ray_bounds_masks_and_empty_scene() {
    if let Some(device) = device(RayPreference::Software) {
        bounds_and_empty(&device);
    }
}

#[test]
fn req_rnd_027_hardware_respects_ray_bounds_masks_and_empty_scene() {
    if let Some(device) = device(RayPreference::Hardware) {
        bounds_and_empty(&device);
    }
}

#[test]
fn req_rnd_027_software_rejects_bad_scene_references_and_missing_mask() {
    let Some(device) = device(RayPreference::Software) else {
        return;
    };
    let material = Material::default();
    let materials = [RayMaterial::new(&material, None)];
    let mesh = quad();
    let bad_instance = RayInstance::new(1, 0, Mat4::IDENTITY);
    assert!(matches!(
        RayScene::new(
            &device,
            std::slice::from_ref(&mesh),
            &materials,
            &[bad_instance]
        ),
        Err(RayError::Scene(_))
    ));
    let invalid = RayInstance::new(0, 0, Mat4::from_scale(Vec3::ZERO));
    assert!(matches!(
        RayScene::new(&device, std::slice::from_ref(&mesh), &materials, &[invalid]),
        Err(RayError::Scene(_))
    ));
    let mut masked = Material::default().with_alpha_cutoff(0.5);
    masked.base_color_texture = Some("cutout.png".into());
    let missing = [RayMaterial::new(&masked, None)];
    assert!(matches!(
        RayScene::new(
            &device,
            &[mesh],
            &missing,
            &[RayInstance::new(0, 0, Mat4::IDENTITY)]
        ),
        Err(RayError::Scene(_))
    ));
}

#[test]
fn req_rnd_027_existing_probe_trace_shader_compiles() {
    let Some(device) = device(RayPreference::Software) else {
        return;
    };
    // The existing probe consumer still has its original bindings and acceptance policy.
    let _probes = crate::gi::Probes::new(&device.device);
}

#[test]
fn req_rnd_027_auto_selects_checked_backend() {
    let Some(device) = device(RayPreference::Auto) else {
        return;
    };
    if std::env::var_os("VIBE_REQUIRE_RAY_HARDWARE").is_some() {
        assert_eq!(device.backend(), RayBackend::Hardware);
    }
    assert_eq!(
        device.software_reason().is_none(),
        device.backend() == RayBackend::Hardware
    );
}

fn box_coverage(device: &RayDevice) {
    let mut material = Material::default().with_alpha_cutoff(0.5);
    material.texture_mapping = crate::TextureMapping::Box;
    let mut mesh = quad();
    // Deliberately irrelevant mesh UVs: the box mapping must use metres on the face.
    for vertex in &mut mesh.vertices {
        vertex.uv = [0.0, 0.0];
    }
    let coverage = Coverage {
        size: [2, 1],
        alpha: &[0, 255],
        filter: wgpu::FilterMode::Nearest,
        edges: wgpu::AddressMode::MirrorRepeat,
    };
    let meshes = [mesh];
    let instances = [RayInstance::new(
        0,
        0,
        Mat4::from_scale_rotation_translation(
            Vec3::new(2.0, 1.0, 1.0),
            Quat::IDENTITY,
            Vec3::Z * 2.0,
        ),
    )];
    let scene = RayScene::new(
        device,
        &meshes,
        &[RayMaterial::new(&material, Some(coverage))],
        &instances,
    )
    .expect("box cut-out scene");
    let rays = [-1.75, -1.25, -0.75, -0.25, 0.25, 0.75, 1.25, 1.75]
        .map(|x| Ray::new(Vec3::new(x, 0.21, 0.0), Vec3::Z, 0.0, 5.0));
    let accepted = [false, true, true, false, false, true, true, false];
    for query in [Query::Nearest, Query::Any] {
        let hits = read(device, &scene, &rays, query);
        assert_eq!(hits.iter().map(|h| h.found()).collect::<Vec<_>>(), accepted);
        for (i, hit) in hits.into_iter().enumerate().filter(|(_, h)| h.found()) {
            let expected = cpu_nearest(rays[i], &meshes, &instances).expect("valid box triangle");
            compare_hit(hit, expected, i);
        }
    }
}

#[test]
fn req_rnd_027_software_box_coverage_in_metres_and_mirrored_edges() {
    if let Some(device) = device(RayPreference::Software) {
        box_coverage(&device);
    }
}

#[test]
fn req_rnd_027_hardware_box_coverage_in_metres_and_mirrored_edges() {
    if let Some(device) = device(RayPreference::Hardware) {
        box_coverage(&device);
    }
}

#[test]
fn req_rnd_027_raster_buffers_and_movers_share_ray_pipeline() {
    let Some(device) = device(RayPreference::Hardware) else {
        return;
    };
    let meshes = [quad()];
    let raster = [crate::GpuMesh::from_mesh_data(device.device(), &meshes[0])];
    let material = Material::default();
    let materials = [RayMaterial::new(&material, None)];
    let initial = [RayInstance::new(
        0,
        0,
        Mat4::from_translation(Vec3::Z * 2.0),
    )];
    let standalone = RayScene::new(&device, &meshes, &materials, &initial).expect("standalone");
    let mut scene = RayScene::from_raster(
        &device,
        &raster,
        &[RasterRayMaterial::new(&material, None)],
        &initial,
    )
    .expect("raster snapshot");
    assert!(
        std::ptr::eq(scene.layout(), standalone.layout()),
        "one pipeline layout per checked device"
    );
    let rays = [0.25, 3.25].map(|x| Ray::new(Vec3::new(x, 0.1, 0.0), Vec3::Z, 0.0, 5.0));
    let before = read(&device, &scene, &rays, Query::Nearest);
    let expected = read(&device, &standalone, &rays, Query::Nearest);
    compare_hit(before[0], expected[0], 0);
    assert!(!expected[1].found());
    assert!(before[0].found() && !before[1].found());
    let mut encoder = device.device().create_command_encoder(&Default::default());
    scene
        .move_instances(
            device.device(),
            &mut encoder,
            &[Mat4::from_translation(Vec3::new(3.0, 0.0, 2.0))],
        )
        .expect("move raster instance");
    let buffer = readback::encode(device.device(), &mut encoder, &scene, &rays, Query::Nearest)
        .expect("queries after move");
    let submission = device
        .queue()
        .submit([encoder.finish()])
        .expect("submit update and queries together");
    let after = readback::read(device.device(), &buffer, submission).expect("moved hits");
    assert!(!after[0].found() && after[1].found());
    assert_eq!(
        (after[1].instance, after[1].primitive, after[1].distance),
        (before[0].instance, before[0].primitive, before[0].distance)
    );
}

#[test]
fn req_rnd_027_raster_collapsed_surfaces_keep_other_occluders() {
    let Some(device) = device(RayPreference::Hardware) else {
        return;
    };
    let mesh = MeshData::cube();
    let raster = [crate::GpuMesh::from_mesh_data(device.device(), &mesh)];
    let material = Material::default();
    let materials = [RasterRayMaterial::new(&material, None)];
    let mut transforms = flat_transforms();
    transforms.push(Mat4::from_translation(Vec3::new(16., 0., 2.)));
    transforms.push(Mat4::from_scale_rotation_translation(
        Vec3::X,
        Quat::IDENTITY,
        Vec3::new(20., 0., 2.),
    ));
    transforms.push(Mat4::from_scale_rotation_translation(
        Vec3::ZERO,
        Quat::IDENTITY,
        Vec3::new(24., 0., 2.),
    ));
    let instances = transforms
        .iter()
        .map(|&m| RayInstance::new(0, 0, m))
        .collect::<Vec<_>>();
    let scene = RayScene::from_raster(&device, &raster, &materials, &instances)
        .expect("mixed raster ranks");
    let rays = flattened_rays();
    let hits = read(&device, &scene, &rays, Query::Any);
    for (i, (&hit, &ray)) in hits.iter().zip(&rays).enumerate() {
        let expected = cpu_nearest(ray, std::slice::from_ref(&mesh), &instances);
        assert_eq!(
            hit.found(),
            expected.is_some(),
            "visibility ray {i}: {hit:?} vs {expected:?}"
        );
        if let Some(expected) = expected {
            assert_eq!(hit.instance, expected.instance, "occluder ray {i}");
            // A collapsed plane has duplicate triangles; their visibility is the same.
            assert!(
                (hit.distance - expected.distance).abs() <= 0.00011,
                "distance ray {i}"
            );
        }
    }
}

fn flat_transforms() -> Vec<Mat4> {
    let mut transforms = Vec::new();
    for axis in 0..3 {
        let mut scale = Vec3::ONE;
        scale[axis] = 0.0;
        transforms.push(Mat4::from_scale_rotation_translation(
            scale,
            Quat::IDENTITY,
            Vec3::new(axis as f32 * 4.0, 0., 2.),
        ));
    }
    // Third column is in the plane of the first two; the null direction is not an axis.
    transforms.push(Mat4::from_cols(
        Vec3::X.extend(0.0),
        Vec3::Y.extend(0.0),
        Vec3::new(0.5, 0.25, 0.).extend(0.0),
        Vec3::new(12., 0., 2.).extend(1.0),
    ));
    transforms
}

fn flattened_rays() -> Vec<Ray> {
    let mut rays = Vec::new();
    for (index, direction) in [
        Vec3::X,
        Vec3::Y,
        Vec3::Z,
        Vec3::Z,
        Vec3::Z,
        Vec3::Z,
        Vec3::Z,
    ]
    .into_iter()
    .enumerate()
    {
        let center = Vec3::new(index as f32 * 4., 0., 2.);
        let across = if direction == Vec3::X {
            Vec3::Y
        } else {
            Vec3::X
        };
        for offset in [0.13, 1.5] {
            rays.push(Ray::new(
                center - direction + across * offset,
                direction,
                0.01,
                2.0,
            ));
        }
    }
    rays
}

#[test]
fn req_rnd_027_raster_cutoffs_match_comparison_outside_unit_interval() {
    let Some(device) = device(RayPreference::Hardware) else {
        return;
    };
    let raster = [crate::GpuMesh::from_mesh_data(device.device(), &quad())];
    let transparent_cutoff = Material::default().with_alpha_cutoff(1.5);
    let negative_cutoff = Material::default().with_alpha_cutoff(-0.2);
    let materials = [
        RasterRayMaterial::new(&transparent_cutoff, None),
        RasterRayMaterial::new(&negative_cutoff, None),
    ];
    let instances = [
        RayInstance::new(0, 0, Mat4::from_translation(Vec3::Z * 2.)),
        RayInstance::new(0, 1, Mat4::from_translation(Vec3::Z * 3.)),
    ];
    let scene =
        RayScene::from_raster(&device, &raster, &materials, &instances).expect("raster cutoffs");
    let rays = [Ray::new(Vec3::new(0.1, 0.2, 0.), Vec3::Z, 0., 5.)];
    let hits = read(&device, &scene, &rays, Query::Nearest);
    assert_eq!(
        hits[0].instance, 1,
        "positive cutoff beyond alpha must reject the first surface"
    );
}

pub(super) fn alpha_texture(device: &RayDevice) -> wgpu::TextureView {
    alpha_texture_pattern(device, [0, 255, 0, 255, 0, 255])
}

pub(super) fn alpha_texture_pattern(device: &RayDevice, alpha: [u8; 6]) -> wgpu::TextureView {
    use crate::work::{CountedDevice, CountedQueue};
    let size = wgpu::Extent3d {
        width: 3,
        height: 2,
        depth_or_array_layers: 1,
    };
    let texture = device.device().make_texture(&wgpu::TextureDescriptor {
        label: Some("Raster cutout texture"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        texture_binding_view_dimension: Some(wgpu::TextureViewDimension::D2),
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let rgba = alpha.map(|a| [255, 255, 255, a]);
    device.queue().upload_texture(
        texture.as_image_copy(),
        bytemuck::cast_slice(&rgba),
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(12),
            rows_per_image: Some(2),
        },
        size,
    );
    texture.create_view(&Default::default())
}

#[test]
fn req_rnd_027_raster_cutout_reads_the_bound_texture_view() {
    let Some(device) = device(RayPreference::Hardware) else {
        return;
    };
    let view = alpha_texture(&device);
    let coverage = RasterCoverage {
        view: &view,
        size: [3, 2],
        filter: wgpu::FilterMode::Nearest,
        edges: wgpu::AddressMode::Repeat,
    };
    let material = Material::default().with_alpha_cutoff(0.5);
    let materials = [RasterRayMaterial::new(&material, Some(coverage)); 2];
    let raster = [crate::GpuMesh::from_mesh_data(device.device(), &quad())];
    let instances = [
        RayInstance::new(0, 0, Mat4::from_translation(Vec3::Z * 2.0)),
        RayInstance::new(0, 1, Mat4::from_translation(Vec3::new(3.0, 0.0, 2.0))),
    ];
    let scene =
        RayScene::from_raster(&device, &raster, &materials, &instances).expect("GPU packed alpha");
    let rays = [0.0, 3.0]
        .into_iter()
        .flat_map(|shift| {
            [-0.5, 0.5].into_iter().flat_map(move |y| {
                [-0.67, 0.0, 0.67]
                    .map(move |x| Ray::new(Vec3::new(shift + x, y, 0.0), Vec3::Z, 0.0, 4.0))
            })
        })
        .collect::<Vec<_>>();
    for query in [Query::Nearest, Query::Any] {
        let hits = read(&device, &scene, &rays, query);
        assert_eq!(
            hits.iter().map(|h| h.found()).collect::<Vec<_>>(),
            [false, true, false, true, false, true].repeat(2)
        );
        for (index, hit) in hits.iter().enumerate().filter(|(_, h)| h.found()) {
            assert_eq!(hit.instance, (index / 6) as u32);
        }
    }
}
