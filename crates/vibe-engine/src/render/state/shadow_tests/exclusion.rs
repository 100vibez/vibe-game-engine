//! REQ-RND-090: the traced lamp ignores its own marked bowl, as do the ordinary maps.

use glam::Vec3;
use vibe_core::{ecs::Entity, Transform};
use vibe_renderer::{
    rays::{RayPreference, RayShadowDenoiser},
    AmbientLight, Camera, LampShadows, RenderConfig,
};
use vibe_scene::EntityRef;

use super::{context, Harness};
use crate::render::ExcludeFromLampShadow;

const SIZE: (u32, u32) = (192, 192);
const CENTER: u32 = 96;
const NEIGHBOR: u32 = 160;

fn stage(h: &mut Harness) -> (Entity, ExcludeFromLampShadow) {
    h.world.insert_resource(AmbientLight::new(Vec3::ZERO, 0.0));
    h.world.spawn((
        Transform::from_xyz(0.0, 0.0, -2.0),
        Camera::orthographic(6.0, 0.01, 100.0),
    ));
    h.cube(Vec3::new(0.0, 0.0, -4.05), Vec3::new(8.0, 8.0, 0.1));
    let bowl = h.world.spawn(Transform::default());
    let lamp = h.light(Vec3::ZERO, 0.005);
    h.world.set_parent(lamp, bowl).expect("lamp inside bowl");
    let bottom = h.cube(Vec3::new(0.0, 0.0, -0.3), Vec3::new(0.24, 0.24, 0.02));
    h.world.set_parent(bottom, bowl).expect("bowl bottom");
    for axis in [Vec3::X, Vec3::Y] {
        let scale = if axis == Vec3::X {
            Vec3::new(0.02, 0.24, 0.32)
        } else {
            Vec3::new(0.24, 0.02, 0.32)
        };
        for sign in [-1.0, 1.0] {
            let wall = h.cube(axis * (sign * 0.12) - Vec3::Z * 0.15, scale);
            h.world.set_parent(wall, bowl).expect("bowl side");
        }
    }
    // Same cube mesh as the bowl, but outside its marked subtree.
    h.cube(Vec3::new(0.6, 0.0, -1.2), Vec3::new(0.24, 0.24, 0.02));
    let mark = ExcludeFromLampShadow {
        lamp: Some(EntityRef::new(uuid::Uuid::new_v4(), lamp)),
    };
    (bowl, mark)
}

fn region(image: &image::Rgba32FImage, x: u32) -> f32 {
    let sum: f32 = (CENTER - 2..=CENTER + 2)
        .flat_map(|y| (x - 2..=x + 2).map(move |x| image.get_pixel(x, y).0[0]))
        .sum();
    sum / 25.0
}

fn toggle(preference: RayPreference) -> Option<[image::Rgba32FImage; 3]> {
    let context = context(SIZE, Some(preference))?;
    let config = RenderConfig {
        lamp_shadows: LampShadows::SharedMaps { resolution: 1024 },
        ray_shadows: Some(preference),
        ray_shadow_denoiser: RayShadowDenoiser::AdaptiveFour,
        ..Default::default()
    };
    let mut h = Harness::with_context(SIZE, context, config);
    let (bowl, mark) = stage(&mut h);
    // Initial state has a mark, then it is removed and restored in consecutive drawn frames.
    h.world.insert(bowl, mark);
    h.warm();
    let stats = h.state.rays.stats();
    let marked = capture(&h, preference, true, "marked");
    h.world.remove::<ExcludeFromLampShadow>(bowl);
    h.draw();
    let closed = capture(&h, preference, false, "closed");
    h.world.insert(bowl, mark);
    h.draw();
    let restored = capture(&h, preference, true, "restored");
    let after = h.state.rays.stats();
    if preference == RayPreference::Hardware {
        assert!(stats.blas_builds > 0);
    }
    assert_eq!(after.blas_builds, stats.blas_builds);
    assert_eq!(after.geometry_copy_bytes, stats.geometry_copy_bytes);
    assert_eq!(after.coverage_packs, stats.coverage_packs);
    let lit = region(&marked, CENTER);
    println!("REQ-RND-090 {preference:?} center marked/closed/restored {:.5}/{:.5}/{:.5}, BLAS builds {} -> {}", lit, region(&closed,CENTER), region(&restored,CENTER), stats.blas_builds, after.blas_builds);
    assert!(lit > 0.01, "marked bowl still blocks its lamp: {lit}");
    assert!(
        region(&closed, CENTER) < lit * 0.05,
        "removed mark left the floor lit"
    );
    assert!(
        (region(&restored, CENTER) - lit).abs() < lit * 0.05,
        "restored mark left old shadow"
    );
    for image in [&marked, &closed, &restored] {
        assert!(
            region(image, NEIGHBOR) < lit * 0.05,
            "unmarked mesh stopped blocking"
        );
    }
    Some([marked, closed, restored])
}

fn capture(
    h: &Harness,
    preference: RayPreference,
    marked: bool,
    stage: &str,
) -> image::Rgba32FImage {
    if preference == RayPreference::Hardware {
        let visibility = h.visibility().expect("active ray visibility");
        let p = |x| visibility[(CENTER * SIZE.0 + x) as usize];
        assert!(
            p(CENTER) > 0.95 && marked || p(CENTER) < 0.05 && !marked,
            "bowl visibility on first frame: {}",
            p(CENTER)
        );
        assert!(p(NEIGHBOR) < 0.05, "neighbour lost its ray shadow");
    } else {
        assert!(h.visibility().is_none(), "software path uses maps");
    }
    if std::env::var_os("VIBE_RAY_SHADOW_EVIDENCE").is_some() {
        super::compare::light_picture(
            h,
            &super::compare::directory().join(format!("exclusion-{preference:?}-{stage}.png")),
        );
    }
    h.hdr()
}

#[test]
fn req_rnd_090_sized_lamp_exclusion_matches_maps_and_never_rebuilds_blas() {
    let Some(maps) = toggle(RayPreference::Software) else {
        return;
    };
    let Some(rays) = toggle(RayPreference::Hardware) else {
        return;
    };
    // The closed bowl makes the entire receiver black. Normalize every shot by the
    // same lit reference, also checking the absolute error of the all-black frame.
    let scale = maps[0].pixels().map(|p| p.0[0]).fold(0.0, f32::max);
    assert!(scale.is_finite() && scale > 0.0);
    for (m, r) in maps.iter().zip(&rays) {
        let error = m
            .pixels()
            .zip(r.pixels())
            .map(|(a, b)| (a.0[0] - b.0[0]).abs())
            .sum::<f32>()
            / (SIZE.0 * SIZE.1) as f32
            / scale;
        println!("REQ-RND-090 normalized mean HDR difference {error:.5}");
        assert!(error < 0.03, "maps and rays disagree: {error}");
    }
}
