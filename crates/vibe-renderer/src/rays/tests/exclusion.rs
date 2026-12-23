//! REQ-RND-090: mask changes retain the same mesh and keep other ray consumers independent.

use super::*;

fn toggle_masks(device: &RayDevice) {
    let material = Material::default();
    let transforms = [
        Mat4::from_translation(Vec3::Z * 2.0),
        Mat4::from_translation(Vec3::new(3.0, 0.0, 2.0)),
    ];
    let instances = transforms.map(|model| RayInstance::new(0, 0, model));
    let mut scene = RayScene::new(
        device,
        &[quad()],
        &[RayMaterial::new(&material, None)],
        &instances,
    )
    .expect("shared mesh");
    let rays = [LAMP_SHADOW_MASK, LAMP_SHADOW_MASK, 2, 2]
        .into_iter()
        .zip([0.1, 3.1, 0.1, 3.1])
        .map(|(mask, x)| {
            let mut ray = Ray::new(Vec3::new(x, 0.2, 0.0), Vec3::Z, 0.0, 10.0);
            ray.mask = u32::from(mask);
            ray
        })
        .collect::<Vec<_>>();
    for query in [Query::Nearest, Query::Any] {
        let mut encoder = device.device().create_command_encoder(&Default::default());
        let masks = [[0xff, 0xff], [!LAMP_SHADOW_MASK, 0xff], [0xff, 0xff]];
        let snapshots: Vec<_> = masks
            .iter()
            .map(|mask| {
                scene
                    .update_instances(device.device(), &mut encoder, &transforms, mask)
                    .expect("update mask without moving the mesh");
                readback::encode(device.device(), &mut encoder, &scene, &rays, query)
                    .expect("record this mask snapshot")
            })
            .collect();
        let submission = device
            .queue()
            .submit([encoder.finish()])
            .expect("submit all snapshots");
        for (index, snapshot) in snapshots.iter().enumerate() {
            let hits = readback::read(device.device(), snapshot, submission.clone())
                .expect("read matching snapshot");
            let expected = [if index == 1 { u32::MAX } else { 0 }, 1, 0, 1];
            assert_eq!(
                hits.iter().map(|hit| hit.instance).collect::<Vec<_>>(),
                expected
            );
        }
    }
}

#[test]
fn req_rnd_090_software_ray_masks_change_without_rebuilding_the_tree() {
    if let Some(device) = device(RayPreference::Software) {
        toggle_masks(&device);
    }
}

#[test]
fn req_rnd_090_hardware_ray_masks_change_without_moving_the_mesh() {
    if let Some(device) = device(RayPreference::Hardware) {
        toggle_masks(&device);
    }
}
