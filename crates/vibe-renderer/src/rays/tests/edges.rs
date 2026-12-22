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
