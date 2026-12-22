//! REQ-RND-090. Two identical opaque meshes share a batch. Each light has its own colour.
use crate::common::*;
use vibe_engine::math::Vec3;
use vibe_engine::prelude::{DirectionalLight, ExcludeFromLampShadow, PointLight, SpotLight};
use vibe_engine::renderer::{LampShadows, QualityTier, RenderConfig, SunShadows};
use vibe_engine::scene::{EntityIdMap, EntityRef, SceneBuilderExt};

const MARKED_SHADOW: Vec3 = Vec3::new(-1.7, 0.0, 0.0);
const OTHER_SHADOW: Vec3 = Vec3::new(1.7, 0.0, 0.0);

fn two_copies() -> (TestScene, [uuid::Uuid; 3]) {
    let mut scene = TestScene::with_floor(Vec3::new(0.0, 4.5, 10.0), Vec3::ZERO);
    let lamp = PointLight::new(Vec3::X, 24.0)
        .with_intensity(120.0)
        .with_shadows(true);
    let red = scene
        .doc
        .spawn("Red point")
        .position(0.0, 8.0, 0.0)
        .component("PointLight", &lamp)
        .build();
    let spot = SpotLight::new(Vec3::NEG_Y, Vec3::Y, 24.0, 1.0)
        .with_intensity(120.0)
        .with_shadows(true);
    let green = scene
        .doc
        .spawn("Green spot")
        .position(0.0, 8.0, 0.0)
        .component("SpotLight", &spot)
        .build();
    scene.sun(
        DirectionalLight::new(Vec3::new(0.001, -1.0, 0.0), Vec3::Z)
            .with_intensity(2.0)
            .with_shadows(true),
    );
    let root = scene
        .doc
        .spawn("Marked branch")
        .component("ExcludeFromLampShadow", &serde_json::json!({"lamp": red}))
        .build();
    scene
        .doc
        .spawn("Left")
        .parent(root)
        .position(-1.5, 1.5, 0.0)
        .mesh_cube()
        .material(matte(0.7, 0.7, 0.7))
        .build();
    scene.cube(Vec3::new(1.5, 1.5, 0.0), Vec3::ONE, matte(0.7, 0.7, 0.7));
    (scene, [root, red, green])
}

#[test]
fn req_rnd_090_one_instance_skips_one_lamp_and_stays_lit() {
    let (scene, [root, red, green]) = two_copies();
    let config = RenderConfig {
        lamp_shadows: LampShadows::SharedMaps { resolution: 512 },
        sun_shadows: SunShadows::of(QualityTier::Medium),
        ..Default::default()
    };
    let mut view = require_gpu!(scene.renderer(&config));

    let ids = view.world_mut().resource::<EntityIdMap>().clone();
    let branch = ids.get_entity(root).expect("marked branch");
    let from_file = scene.shoot_with(&mut view, "caster_from_scene", 3);
    view.world_mut().remove::<ExcludeFromLampShadow>(branch);
    let before = scene.shoot_with(&mut view, "caster_all", 1);
    assert!(
        from_file.color(MARKED_SHADOW).x > before.color(MARKED_SHADOW).x + 0.1,
        "scene mark must exclude the red point"
    );
    for (id, channel) in [(red, 0), (green, 1)] {
        let lamp = EntityRef::new(id, ids.get_entity(id).expect("lamp"));
        view.world_mut()
            .insert(branch, ExcludeFromLampShadow { lamp: Some(lamp) });
        let after = scene.shoot_with(&mut view, &format!("caster_skip_{channel}"), 1);
        check_light(&before, &after, channel);
    }
    view.world_mut().remove::<ExcludeFromLampShadow>(branch);
    let restored = scene.shoot_with(&mut view, "caster_restored", 1);
    assert!(restored
        .color(MARKED_SHADOW)
        .abs_diff_eq(before.color(MARKED_SHADOW), 0.025));
    assert!(
        before.color(OTHER_SHADOW).max_element()
            < before.color(Vec3::new(3.0, 0.0, 0.0)).min_element(),
        "unmarked copy must shadow all three lights"
    );
}

fn check_light(before: &Shot, after: &Shot, channel: usize) {
    let lit_face = Vec3::new(-1.5, 2.0, 0.0);
    let change = after.color(MARKED_SHADOW) - before.color(MARKED_SHADOW);
    assert!(change[channel] > 0.1, "floor under marked copy: {change:?}");
    assert!(
        change[1 - channel].abs() < 0.025 && change.z.abs() < 0.025,
        "other lamp and sun: {change:?}"
    );
    assert!(
        after
            .color(OTHER_SHADOW)
            .abs_diff_eq(before.color(OTHER_SHADOW), 0.025),
        "other copy lost its shadow"
    );
    assert!(
        after.color(lit_face)[channel] > 0.1
            && after
                .color(lit_face)
                .abs_diff_eq(before.color(lit_face), 0.025),
        "marked copy must still receive its lamp"
    );
}
