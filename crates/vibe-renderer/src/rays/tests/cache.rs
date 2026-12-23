//! Cache admission, arena reuse and material changes exercised by actual ray queries.

use std::sync::Arc;

use vibe_core::ecs::World;

use super::*;

fn complete(device: &RayDevice) {
    device
        .device()
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("test GPU work completed");
}

fn submit_queries(
    device: &RayDevice,
    scene: &mut CachedRasterScene,
    transforms: &[Mat4],
    rays: &[Ray],
) -> (wgpu::Buffer, wgpu::SubmissionIndex) {
    let mut encoder = device.device().create_command_encoder(&Default::default());
    scene
        .scene
        .move_instances(device.device(), &mut encoder, transforms)
        .expect("first TLAS and rays in one encoder");
    let buffer = readback::encode(
        device.device(),
        &mut encoder,
        &scene.scene,
        rays,
        Query::Nearest,
    )
    .expect("ray query");
    let submission = device
        .queue()
        .submit([encoder.finish()])
        .expect("frame submission");
    (buffer, submission)
}

fn hit(device: &RayDevice, scene: &mut CachedRasterScene, transforms: &[Mat4], x: f32) -> bool {
    let ray = Ray::new(Vec3::new(x, -0.5, 0.0), Vec3::Z, 0.0, 5.0);
    let (buffer, submission) = submit_queries(device, scene, transforms, &[ray]);
    readback::read(device.device(), &buffer, submission).expect("ray readback")[0].found()
}

fn piece<'a>(
    entity: vibe_core::ecs::Entity,
    mesh: &'a crate::GpuMesh,
    material: &'a Material,
    coverage: Option<CachedRasterCoverage<'a>>,
) -> CachedRasterPiece<'a> {
    CachedRasterPiece {
        entity,
        piece: 0,
        mesh,
        material,
        coverage,
        transform: Mat4::from_translation(Vec3::Z * 2.0),
        mask: 0xff,
    }
}

fn admitted(
    device: &RayDevice,
    cache: &mut RasterRayCache,
    input: &[CachedRasterPiece<'_>],
) -> CachedRasterScene {
    complete(device);
    assert!(cache.admission_ready(device.device()));
    let result = cache
        .update(device, input, None)
        .expect("new mesh admission");
    assert!(!result.pending);
    result
}

fn coverage(view: &Arc<wgpu::TextureView>) -> CachedRasterCoverage<'_> {
    CachedRasterCoverage {
        view,
        size: [3, 2],
        filter: wgpu::FilterMode::Nearest,
        edges: wgpu::AddressMode::Repeat,
    }
}

#[test]
fn req_rnd_027_cache_admits_a_mesh_after_completion_and_reuses_coverage() {
    let Some(device) = device(RayPreference::Hardware) else {
        return;
    };
    let mut cache = RasterRayCache::new(&device).expect("cache");
    let entity = World::new().spawn(());
    let mesh = crate::GpuMesh::from_mesh_data(device.device(), &quad());
    let view = Arc::new(super::edges::alpha_texture(&device));
    let mut material = Material::default().with_alpha_cutoff(0.5);
    let input = [piece(entity, &mesh, &material, Some(coverage(&view)))];
    let mut pending = cache
        .update(&device, &input, None)
        .expect("new mesh upload");
    assert!(pending.pending && pending.pieces.is_empty());
    assert!(!hit(&device, &mut pending, &[], 0.0));
    let mut scene = admitted(&device, &mut cache, &input);
    assert_eq!(scene.pieces, [0]);
    assert!(hit(&device, &mut scene, &[input[0].transform], 0.0));
    let before = cache.stats();
    assert_eq!((before.blas_builds, before.coverage_packs), (1, 1));
    material.alpha_cutoff = Some(2.0);
    let input = [piece(entity, &mesh, &material, Some(coverage(&view)))];
    let mut edited = cache
        .update(&device, &input, Some(&scene.scene))
        .expect("material row update");
    assert!(
        scene.scene.same_cached_tlas(&edited.scene),
        "cutoff edit with unchanged opacity flag must keep TLAS"
    );
    assert!(!hit(&device, &mut edited, &[input[0].transform], 0.0));
    let after = cache.stats();
    assert_eq!(after.blas_builds, before.blas_builds);
    assert_eq!(after.coverage_packs, before.coverage_packs);
    assert_eq!(after.geometry_copy_bytes, before.geometry_copy_bytes);
}

#[test]
fn req_rnd_027_cache_grows_without_losing_geometry_or_coverage() {
    let Some(device) = device(RayPreference::Hardware) else {
        return;
    };
    let mut cache = RasterRayCache::new(&device).expect("cache");
    let entity = World::new().spawn(());
    let mesh = crate::GpuMesh::from_mesh_data(device.device(), &quad());
    let view = Arc::new(super::edges::alpha_texture(&device));
    let material = Material::default().with_alpha_cutoff(0.5);
    let initial = [piece(entity, &mesh, &material, Some(coverage(&view)))];
    cache.update(&device, &initial, None).expect("upload");
    let mut old = admitted(&device, &mut cache, &initial);
    assert!(hit(&device, &mut old, &[initial[0].transform], 0.0));
    let before = cache.stats();
    let mut inputs: Vec<_> = (0..64)
        .map(|index| {
            let mut input = piece(entity, &mesh, &material, Some(coverage(&view)));
            input.piece = index;
            input.transform.w_axis.x = index as f32 * 3.0;
            input
        })
        .collect();
    let larger = crate::GpuMesh::from_mesh_data(device.device(), &MeshData::cube());
    let mut last = piece(entity, &larger, &material, None);
    last.piece = 64;
    last.transform.w_axis.x = 200.0;
    last.transform.y_axis.y = 2.0;
    inputs.push(last);
    let mut current = cache
        .update(&device, &inputs, Some(&old.scene))
        .expect("grow caches");
    let transforms: Vec<_> = inputs.iter().map(|piece| piece.transform).collect();
    assert_eq!(current.pieces.len(), 64);
    assert!(hit(&device, &mut current, &transforms[..64], 189.0));
    let mut scene = admitted(&device, &mut cache, &inputs);
    assert!(hit(&device, &mut scene, &transforms, 0.0));
    assert!(hit(&device, &mut scene, &transforms, 200.0));
    let after = cache.stats();
    assert_eq!(after.blas_builds, before.blas_builds + 1);
    assert_eq!(after.coverage_packs, before.coverage_packs);
    assert!(after.storage_bytes > before.storage_bytes);
    drop(inputs);
    drop(view);
    cache.update(&device, &[], None).expect("release coverage");
    assert_eq!(cache.stats().coverage_planes, 0);
}

fn unique_mesh(device: &RayDevice, index: usize) -> crate::GpuMesh {
    let mut data = quad();
    for vertex in &mut data.vertices {
        vertex.position[0] += index as f32 * 0.0001;
    }
    crate::GpuMesh::from_mesh_data(device.device(), &data)
}

#[test]
fn req_rnd_027_cache_reclaims_ranges_for_a_thousand_new_meshes() {
    let Some(device) = device(RayPreference::Hardware) else {
        return;
    };
    let mut cache = RasterRayCache::new(&device).expect("cache");
    let entity = World::new().spawn(());
    let material = Material::default();
    let mut max_bytes = 0;
    for index in 0..1000 {
        let mesh = unique_mesh(&device, index);
        let input = [piece(entity, &mesh, &material, None)];
        let pending = cache
            .update(&device, &input, None)
            .expect("new mesh upload");
        assert!(pending.pending && pending.pieces.is_empty());
        let mut scene = admitted(&device, &mut cache, &input);
        assert_eq!(scene.pieces, [0]);
        if index % 100 == 0 || index == 999 {
            assert!(hit(&device, &mut scene, &[input[0].transform], 0.0));
        }
        let stats = cache.stats();
        assert_eq!(stats.meshes, 1, "old mesh cache entry must be freed");
        if index == 0 {
            max_bytes = stats.storage_bytes;
        }
        assert_eq!(
            stats.storage_bytes, max_bytes,
            "arena must reuse the released range"
        );
    }
    let final_stats = cache.stats();
    println!(
        "1,000 unique mesh uploads: {final_stats:?}, persistent arena maximum {max_bytes} bytes"
    );
    assert_eq!(final_stats.blas_builds, 1000);
    cache
        .update(&device, &[], None)
        .expect("release final mesh");
    assert_eq!(cache.stats().meshes, 0);
}

fn submit_old_mesh_query(
    device: &RayDevice,
    cache: &mut RasterRayCache,
    entity: vibe_core::ecs::Entity,
    material: &Material,
) -> (wgpu::Buffer, wgpu::SubmissionIndex, RasterInstanceKey, u64) {
    let mesh = crate::GpuMesh::from_mesh_data(device.device(), &quad());
    let view = Arc::new(super::edges::alpha_texture(device));
    let input = [piece(entity, &mesh, material, Some(coverage(&view)))];
    cache.update(device, &input, None).expect("first upload");
    let mut scene = admitted(device, cache, &input);
    let rays = vec![Ray::new(Vec3::new(0.0, -0.5, 0.0), Vec3::Z, 0.0, 5.0); 262_144];
    let (buffer, submission) = submit_queries(device, &mut scene, &[input[0].transform], &rays);
    // Drop the scene and both source owners before reading the submitted query.
    (
        buffer,
        submission,
        scene.keys[0],
        cache.stats().storage_bytes,
    )
}

#[test]
fn req_rnd_027_reclaims_in_flight_geometry_and_coverage_in_queue_order() {
    let Some(device) = device(RayPreference::Hardware) else {
        return;
    };
    let mut cache = RasterRayCache::new(&device).expect("cache");
    let entity = World::new().spawn(());
    let material = Material::default().with_alpha_cutoff(0.5);
    let (old_buffer, old_submit, old_key, old_bytes) =
        submit_old_mesh_query(&device, &mut cache, entity, &material);
    let mut data = quad();
    for vertex in &mut data.vertices {
        vertex.position[0] += 3.0;
    }
    let mesh = crate::GpuMesh::from_mesh_data(device.device(), &data);
    let view = Arc::new(super::edges::alpha_texture_pattern(
        &device,
        [255, 0, 255, 0, 255, 0],
    ));
    let input = [piece(entity, &mesh, &material, Some(coverage(&view)))];
    // Same raster identity, genuinely different mesh and coverage. No wait was inserted
    // between the old query's submission and the arena range reuse here.
    cache
        .update(&device, &input, None)
        .expect("replacement upload");
    let mut scene = admitted(&device, &mut cache, &input);
    assert_ne!(scene.keys[0].mesh_version, old_key.mesh_version);
    assert_eq!(cache.stats().storage_bytes, old_bytes);
    assert_eq!(cache.stats().meshes, 1);
    assert_eq!(cache.stats().coverage_planes, 1);
    assert!(!hit(&device, &mut scene, &[input[0].transform], 0.0));
    assert!(!hit(&device, &mut scene, &[input[0].transform], 3.0));
    assert!(hit(&device, &mut scene, &[input[0].transform], 3.67));
    let old_hits =
        readback::read(device.device(), &old_buffer, old_submit).expect("earlier ray result");
    assert_eq!(old_hits.len(), 262_144);
    assert!(old_hits.iter().all(|hit| hit.found()));
}

#[test]
fn req_rnd_027_retries_a_refused_material_when_coverage_space_returns() {
    let Some(device) = device(RayPreference::Hardware) else {
        return;
    };
    let mut cache = RasterRayCache::new(&device).expect("cache");
    // Six texels use two words after a 16-word reservation for one material.
    cache.coverage_limit_for_test(18);
    let entity = World::new().spawn(());
    let mesh = crate::GpuMesh::from_mesh_data(device.device(), &quad());
    let material = Material::default().with_alpha_cutoff(0.5);
    let old_view = Arc::new(super::edges::alpha_texture(&device));
    let first = [piece(entity, &mesh, &material, Some(coverage(&old_view)))];
    cache.update(&device, &first, None).expect("upload");
    let mut old = admitted(&device, &mut cache, &first);
    assert!(hit(&device, &mut old, &[first[0].transform], 0.0));
    let new_view = Arc::new(super::edges::alpha_texture(&device));
    let next = [piece(entity, &mesh, &material, Some(coverage(&new_view)))];
    let refused = cache
        .update(&device, &next, Some(&old.scene))
        .expect("capacity refusal is per piece");
    assert!(refused.pieces.is_empty());
    assert!(
        !cache.admission_ready(device.device()),
        "no retry until room is freed"
    );
    drop(old_view);
    assert!(
        cache.admission_ready(device.device()),
        "retry without a raster table change"
    );
    let mut recovered = cache
        .update(&device, &next, Some(&refused.scene))
        .expect("retry material row");
    assert_eq!(recovered.pieces, [0]);
    assert!(hit(&device, &mut recovered, &[next[0].transform], 0.0));
    assert_eq!(cache.stats().coverage_packs, 2);
    assert_eq!(cache.stats().blas_builds, 1);
}

#[test]
fn req_rnd_027_retries_rows_when_header_reservation_reaches_limit() {
    let Some(device) = device(RayPreference::Hardware) else {
        return;
    };
    let mut cache = RasterRayCache::new(&device).expect("cache");
    cache.coverage_limit_for_test(18);
    let entity = World::new().spawn(());
    let mesh = crate::GpuMesh::from_mesh_data(device.device(), &quad());
    let view = Arc::new(super::edges::alpha_texture(&device));
    let mask = Material::default().with_alpha_cutoff(0.5);
    let first = [piece(entity, &mesh, &mask, Some(coverage(&view)))];
    cache.update(&device, &first, None).expect("upload");
    let mut old = admitted(&device, &mut cache, &first);
    assert!(hit(&device, &mut old, &[first[0].transform], 0.0));
    let opaque = Material::default();
    let mut next = [
        piece(entity, &mesh, &opaque, None),
        piece(entity, &mesh, &opaque, None),
    ];
    next[1].piece = 1;
    next[1].transform.w_axis.x = 3.0;
    let mut refused = cache
        .update(&device, &next, Some(&old.scene))
        .expect("header refusal is per piece");
    assert_eq!(refused.pieces, [0]);
    assert!(hit(&device, &mut refused, &[next[0].transform], 0.0));
    assert!(!hit(&device, &mut refused, &[next[0].transform], 3.0));
    drop(view);
    assert!(cache.admission_ready(device.device()));
    let mut recovered = cache
        .update(&device, &next, Some(&refused.scene))
        .expect("rows now fit");
    assert_eq!(recovered.pieces, [0, 1]);
    let transforms = [next[0].transform, next[1].transform];
    assert!(hit(&device, &mut recovered, &transforms, 3.0));
    assert_eq!(cache.stats().blas_builds, 1);
}

#[test]
fn req_rnd_090_material_edit_reuses_tlas_with_lamp_excluded() {
    let Some(device) = device(RayPreference::Hardware) else {
        return;
    };
    let mut cache = RasterRayCache::new(&device).expect("cache");
    let entity = World::new().spawn(());
    let mesh = crate::GpuMesh::from_mesh_data(device.device(), &quad());
    let mut material = Material::default().with_alpha_cutoff(0.5);
    let first = [piece_with_exclusion(entity, &mesh, &material)];
    cache.update(&device, &first, None).expect("mesh upload");
    let mut current = admitted(&device, &mut cache, &first);
    let mut lamp_ray = Ray::new(Vec3::new(0.0, -0.5, 0.0), Vec3::Z, 0.0, 5.0);
    lamp_ray.mask = u32::from(LAMP_SHADOW_MASK);
    let (buffer, submission) =
        submit_queries(&device, &mut current, &[first[0].transform], &[lamp_ray]);
    assert!(
        !readback::read(device.device(), &buffer, submission).expect("excluded lamp")[0].found()
    );
    assert!(hit(&device, &mut current, &[first[0].transform], 0.0));
    material.alpha_cutoff = Some(0.6);
    let input = [piece_with_exclusion(entity, &mesh, &material)];
    let edited = cache
        .update(&device, &input, Some(&current.scene))
        .expect("material rows");
    assert!(current.scene.same_cached_tlas(&edited.scene));
    assert_eq!(cache.stats().blas_builds, 1);
}

fn piece_with_exclusion<'a>(
    entity: vibe_core::ecs::Entity,
    mesh: &'a crate::GpuMesh,
    material: &'a Material,
) -> CachedRasterPiece<'a> {
    CachedRasterPiece {
        mask: !LAMP_SHADOW_MASK,
        ..piece(entity, mesh, material, None)
    }
}
