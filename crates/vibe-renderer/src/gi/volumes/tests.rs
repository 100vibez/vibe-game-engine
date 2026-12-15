use super::*;

fn room(center: Vec3, size: Vec3, spacing: f32) -> VolumePlace {
    VolumePlace {
        center,
        half_size: size * 0.5,
        spacing,
    }
}

fn lay_out(places: &[VolumePlace], eye: Vec3) -> VolumeLayout {
    VolumeLayout::lay_out(places, eye, &VolumeLayout::default())
}

/// The corners of the probes of a volume, from its uniform.
fn probe_corners(volume: &ProbeVolumeUniform) -> (Vec3, Vec3) {
    let first = Vec3::from_array(volume.origin);
    let count = IVec3::from_array(volume.count);
    (first, first + (count - 1).as_vec3() * volume.spacing)
}

// REQ-RND-073, criterion 1
#[test]
fn a_volume_has_probes_one_spacing_beyond_its_box() {
    let layout = lay_out(
        &[room(
            Vec3::new(0.0, 1.75, 0.0),
            Vec3::new(10.0, 3.5, 10.0),
            0.75,
        )],
        Vec3::ZERO,
    );
    let volume = layout.uniform()[0];
    assert_eq!(volume.spacing, 0.75);
    let (first, last) = probe_corners(&volume);
    let (low, high) = (Vec3::from_array(volume.low), Vec3::from_array(volume.high));
    assert!(first.abs_diff_eq(low - 0.75, 1e-5), "{first}");
    assert!(
        (last - high).cmpge(Vec3::splat(0.75 - 1e-4)).all(),
        "{last}"
    );
    assert_eq!(volume.count, [17, 8, 17]);
    assert_eq!(layout.probes(), 17 * 8 * 17);
    assert_eq!(volume.first_probe, VOLUME_PROBES_FROM);
}

// REQ-RND-073, criterion 1
#[test]
fn a_volume_that_needs_too_many_probes_gets_a_larger_spacing() {
    let hall = room(Vec3::ZERO, Vec3::new(40.0, 10.0, 40.0), 0.25);
    let layout = lay_out(&[hall], Vec3::ZERO);
    let volume = layout.volumes()[0];
    assert!(volume.spacing > 0.25, "{volume:?}");
    assert!(layout.probes() <= MAX_VOLUME_PROBES);
    // Within the limits, as asked.
    let tiny = room(Vec3::ZERO, Vec3::ONE, 0.01);
    assert_eq!(lay_out(&[tiny], Vec3::ZERO).volumes()[0].spacing, 0.25);
    let coarse = room(Vec3::ZERO, Vec3::ONE, f32::NAN);
    assert_eq!(lay_out(&[coarse], Vec3::ZERO).volumes()[0].spacing, 2.5);
}

// REQ-RND-073, criterion 2
#[test]
fn volumes_are_read_densest_first_then_smallest() {
    let coarse_small = room(Vec3::new(30.0, 0.0, 0.0), Vec3::splat(2.0), 1.0);
    let dense = room(Vec3::ZERO, Vec3::splat(4.0), 0.5);
    let coarse_large = room(Vec3::ZERO, Vec3::splat(10.0), 1.0);
    let layout = lay_out(&[coarse_large, coarse_small, dense], Vec3::ZERO);
    let read: Vec<_> = layout.volumes().iter().map(|volume| volume.place).collect();
    assert_eq!(read, [dense, coarse_small, coarse_large]);
}

// REQ-RND-073, criterion 4
#[test]
fn the_volumes_nearest_the_camera_are_measured_first_and_kept_within_the_budget() {
    // Each needs 13 × 13 × 13 = 2197 probes, so two do not fit.
    let near = room(Vec3::new(5.0, 0.0, 0.0), Vec3::splat(10.0), 1.0);
    let far = room(Vec3::new(50.0, 0.0, 0.0), Vec3::splat(10.0), 1.0);
    let small = room(Vec3::new(80.0, 0.0, 0.0), Vec3::splat(2.0), 1.0);
    let layout = lay_out(&[far, small, near], Vec3::ZERO);
    let taken: Vec<_> = layout.volumes().iter().map(|volume| volume.place).collect();
    assert_eq!(taken, [small, near]);
    let first = |place| {
        let laid = layout.volumes().iter().find(|volume| volume.place == place);
        laid.expect("taken").first_probe
    };
    assert_eq!(first(near), VOLUME_PROBES_FROM);
    assert_eq!(first(small), VOLUME_PROBES_FROM + 2197);
    // Seen from the other end, the other large one is taken.
    let other = lay_out(&[far, small, near], Vec3::new(90.0, 0.0, 0.0));
    let taken: Vec<_> = other.volumes().iter().map(|volume| volume.place).collect();
    assert_eq!(taken, [small, far]);
}

#[test]
fn at_most_eight_volumes_are_read() {
    let places: Vec<_> = (0..12)
        .map(|i| room(Vec3::new(i as f32 * 3.0, 0.0, 0.0), Vec3::ONE, 1.0))
        .collect();
    let layout = lay_out(&places, Vec3::ZERO);
    assert_eq!(layout.volumes().len(), MAX_VOLUMES);
    let farthest = layout.volumes().iter().map(|volume| volume.place.center.x);
    assert_eq!(farthest.fold(0.0, f32::max), 21.0);
}

// REQ-RND-073, criterion 4
#[test]
fn a_camera_that_moves_keeps_the_layout_while_the_same_volumes_are_taken() {
    let a = room(Vec3::new(5.0, 0.0, 0.0), Vec3::splat(4.0), 1.0);
    let b = room(Vec3::new(-5.0, 0.0, 0.0), Vec3::splat(4.0), 1.0);
    let from_a = lay_out(&[a, b], Vec3::new(5.0, 0.0, 0.0));
    let from_b = VolumeLayout::lay_out(&[a, b], Vec3::new(-5.0, 0.0, 0.0), &from_a);
    assert_eq!(from_b, from_a);
    // A volume that moves is laid out anew.
    let moved = room(Vec3::new(6.0, 0.0, 0.0), Vec3::splat(4.0), 1.0);
    let after = VolumeLayout::lay_out(&[moved, b], Vec3::new(-5.0, 0.0, 0.0), &from_a);
    assert_ne!(after, from_a);
    assert_eq!(after.volumes()[0].first_probe, VOLUME_PROBES_FROM);
    assert_eq!(after.volumes()[0].place, b);
}

#[test]
fn the_place_follows_the_entity() {
    let volume = ProbeVolume::new(4.0, 3.0, 2.0).with_spacing(0.5);
    let transform = Mat4::from_scale_rotation_translation(
        Vec3::new(2.0, -1.0, 1.0),
        glam::Quat::from_rotation_y(0.7),
        Vec3::new(1.0, 2.0, 3.0),
    );
    let place = VolumePlace::of(&volume, &transform);
    assert_eq!(place.center, Vec3::new(1.0, 2.0, 3.0));
    assert!(place.half_size.abs_diff_eq(Vec3::new(4.0, 1.5, 1.0), 1e-5));
    assert_eq!(place.spacing, 0.5);
}

#[test]
fn the_uniform_has_the_layout_of_the_shader() {
    assert_eq!(size_of::<ProbeVolumeUniform>(), 64);
    assert_eq!(std::mem::offset_of!(ProbeVolumeUniform, count), 16);
    assert_eq!(std::mem::offset_of!(ProbeVolumeUniform, first_probe), 28);
    assert_eq!(std::mem::offset_of!(ProbeVolumeUniform, low), 32);
    assert_eq!(std::mem::offset_of!(ProbeVolumeUniform, high), 48);
}
