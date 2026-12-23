//! REQ-RND-092. Compare the next picture with a fresh redraw of every depth layer.
use crate::common::*;
use vibe_engine::core::Transform;
use vibe_engine::ecs::Entity;
use vibe_engine::math::Vec3;
use vibe_engine::prelude::ExcludeFromLampShadow;
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::work::LampMapRedraw as Why;
use vibe_engine::renderer::{LampShadows, Material, Mesh, PointLight, RenderConfig, SpotLight};
use vibe_engine::scene::EntityRef;

struct Stage {
    renderer: HeadlessRenderer,
    lamp: Entity,
    cube: Entity,
    config: RenderConfig,
}

impl Stage {
    fn new() -> Option<Self> {
        let scene = TestScene::with_floor(Vec3::new(0.0, 3.0, 8.0), Vec3::ZERO);
        let config = scene.with_light(&RenderConfig {
            lamp_shadows: LampShadows::SharedMaps { resolution: 512 },
            ..Default::default()
        });
        let mut renderer = scene.renderer(&config)?;
        let world = renderer.world_mut();
        let lamp = world.spawn((
            Transform::from_xyz(0.0, 4.0, 0.0),
            PointLight::new(Vec3::ONE, 12.0)
                .with_intensity(80.0)
                .with_shadows(true),
        ));
        let cube = world.spawn((
            Transform::from_xyz(0.0, 2.0, 0.0),
            Mesh::cube(),
            matte(0.4, 0.4, 0.4),
        ));
        Some(Self {
            renderer,
            lamp,
            cube,
            config,
        })
    }

    fn fresh_maps(&mut self) {
        let place = *self
            .renderer
            .world_mut()
            .get_mut::<Transform>(self.lamp)
            .expect("lamp");
        self.renderer
            .world_mut()
            .insert(self.lamp, place.with_position(place.position + Vec3::Y));
        self.renderer
            .run(1)
            .expect("reference frame with alternate light projection");
        self.renderer.world_mut().insert(self.lamp, place);
    }

    fn frame(&mut self, reference: &mut Self, reason: Option<Why>) {
        reference.fresh_maps();
        let actual = self.renderer.render(1).expect("retained frame");
        let expected = reference.renderer.render(1).expect("fresh frame");
        assert!(
            actual == expected,
            "different pixels on first frame of {reason:?}"
        );
        let counts = self.renderer.frame_counts().lamp_maps;
        if let Some(reason) = reason {
            assert!(
                counts[reason as usize] > 0,
                "missing {reason:?} in {counts:?}"
            );
        } else {
            assert_eq!(counts, [0; 8], "a still map was cleared");
        }
        assert_eq!(
            reference
                .renderer
                .frame_counts()
                .lamp_maps
                .iter()
                .sum::<u64>(),
            if reference
                .renderer
                .world_mut()
                .get::<SpotLight>(reference.lamp)
                .is_some()
            {
                1
            } else {
                6
            }
        );
    }

    fn move_cube(&mut self) -> vibe_engine::ecs::Mut<'_, Transform> {
        self.renderer
            .world_mut()
            .get_mut::<Transform>(self.cube)
            .expect("caster")
    }

    fn mark(&mut self) {
        let lamp = EntityRef::new(uuid::Uuid::nil(), self.lamp);
        self.renderer
            .world_mut()
            .insert(self.cube, ExcludeFromLampShadow { lamp: Some(lamp) });
    }
}

#[test]
fn req_rnd_092_moved_hidden_replaced_and_removed_casters_match_fresh_maps() {
    let mut actual = require_gpu!(Stage::new());
    let mut reference = require_gpu!(Stage::new());
    actual.frame(&mut reference, Some(Why::NewLayer));
    actual.frame(&mut reference, None);
    actual.renderer.measure_passes().expect("measure each pass");
    actual.frame(&mut reference, None);
    for stage in [&mut actual, &mut reference] {
        stage.move_cube().position.x += 1.0;
    }
    actual.frame(&mut reference, Some(Why::Caster));
    for active in [false, true] {
        for stage in [&mut actual, &mut reference] {
            stage.renderer.world_mut().set_active(stage.cube, active);
        }
        actual.frame(&mut reference, Some(Why::Caster));
    }
    for stage in [&mut actual, &mut reference] {
        stage.renderer.world_mut().insert(stage.cube, Mesh::plane());
    }
    actual.frame(&mut reference, Some(Why::Caster));
    for stage in [&mut actual, &mut reference] {
        let mut material = stage
            .renderer
            .world_mut()
            .get_mut::<Material>(stage.cube)
            .expect("material");
        material.alpha_cutoff = Some(0.9);
        material.base_color.w = 0.5;
    }
    actual.frame(&mut reference, Some(Why::Caster));
    for stage in [&mut actual, &mut reference] {
        stage.renderer.world_mut().despawn(stage.cube);
    }
    actual.frame(&mut reference, Some(Why::Caster));
    for stage in [&mut actual, &mut reference] {
        stage.cube = stage.renderer.world_mut().spawn((
            Transform::from_xyz(-1.0, 2.0, 0.0),
            Mesh::cube(),
            matte(0.5, 0.5, 0.5),
        ));
    }
    actual.frame(&mut reference, Some(Why::Caster));
}

#[test]
fn req_rnd_092_excluded_motion_and_lamp_projection_match_fresh_maps() {
    let mut actual = require_gpu!(Stage::new());
    let mut reference = require_gpu!(Stage::new());
    actual.frame(&mut reference, Some(Why::NewLayer));
    for stage in [&mut actual, &mut reference] {
        stage.mark();
    }
    actual.frame(&mut reference, Some(Why::Exclusions));
    for stage in [&mut actual, &mut reference] {
        stage.move_cube().position.x += 0.75;
    }
    actual.frame(&mut reference, None);
    for stage in [&mut actual, &mut reference] {
        stage
            .renderer
            .world_mut()
            .remove::<ExcludeFromLampShadow>(stage.cube);
    }
    actual.frame(&mut reference, Some(Why::Exclusions));
    for stage in [&mut actual, &mut reference] {
        stage
            .renderer
            .world_mut()
            .get_mut::<PointLight>(stage.lamp)
            .expect("lamp")
            .radius = 0.02;
    }
    actual.frame(&mut reference, Some(Why::Projection));
    for stage in [&mut actual, &mut reference] {
        stage
            .renderer
            .world_mut()
            .get_mut::<Transform>(stage.lamp)
            .expect("lamp")
            .position
            .z += 0.4;
    }
    actual.frame(&mut reference, Some(Why::Projection));
    check_reassignment_and_resize(&mut actual, &mut reference);
}

fn check_reassignment_and_resize(actual: &mut Stage, reference: &mut Stage) {
    for stage in [&mut *actual, &mut *reference] {
        stage.renderer.world_mut().despawn(stage.lamp);
        stage.lamp = stage.renderer.world_mut().spawn((
            Transform::from_xyz(0.0, 4.0, 0.4),
            PointLight::new(Vec3::ONE, 12.0)
                .with_intensity(80.0)
                .with_radius(0.02)
                .with_shadows(true),
        ));
    }
    actual.frame(reference, Some(Why::Owner));
    for stage in [&mut *actual, &mut *reference] {
        stage.config.lamp_shadows = LampShadows::SharedMaps { resolution: 1024 };
        stage.renderer.set_config(stage.config.clone());
    }
    actual.frame(reference, Some(Why::NewLayer));
}

#[test]
fn req_rnd_092_spot_and_caster_leaving_reach_update_on_first_frame() {
    let mut actual = require_gpu!(Stage::new());
    let mut reference = require_gpu!(Stage::new());
    for stage in [&mut actual, &mut reference] {
        let world = stage.renderer.world_mut();
        world.remove::<PointLight>(stage.lamp);
        world.insert(
            stage.lamp,
            SpotLight::new(Vec3::NEG_Y, Vec3::ONE, 12.0, 0.65)
                .with_intensity(80.0)
                .with_shadows(true),
        );
    }
    actual.frame(&mut reference, Some(Why::NewLayer));
    actual.frame(&mut reference, None);
    for stage in [&mut actual, &mut reference] {
        stage
            .renderer
            .world_mut()
            .get_mut::<SpotLight>(stage.lamp)
            .expect("spot")
            .outer_angle = 0.8;
    }
    actual.frame(&mut reference, Some(Why::Projection));
    for stage in [&mut actual, &mut reference] {
        stage
            .renderer
            .world_mut()
            .get_mut::<SpotLight>(stage.lamp)
            .expect("spot")
            .range = 9.0;
    }
    actual.frame(&mut reference, Some(Why::Projection));
    for (x, why) in [
        (25., Some(Why::Caster)),
        (26., None),
        (0., Some(Why::Caster)),
    ] {
        for stage in [&mut actual, &mut reference] {
            stage.move_cube().position.x = x;
        }
        actual.frame(&mut reference, why);
    }
}

#[test]
fn req_rnd_092_face_counts_with_one_or_many_movers() {
    let (mut renderer, cubes) = require_gpu!(super::lamp_map_cost::stage());
    renderer.run(1).expect("allocate all faces");
    assert_eq!(
        renderer.frame_counts().lamp_maps[Why::NewLayer as usize],
        24
    );
    for count in [0, 1, 512] {
        for entity in cubes.iter().take(count) {
            renderer
                .world_mut()
                .get_mut::<Transform>(*entity)
                .expect("cube")
                .position
                .x += 0.03;
        }
        renderer.run(1).expect("draw changed faces");
        let drawn = renderer.frame_counts().lamp_maps[Why::Caster as usize];
        eprintln!("{count} movers redraw {drawn} of 24 faces");
        match count {
            0 => assert_eq!(drawn, 0),
            1 => assert!((1..24).contains(&drawn)),
            _ => assert_eq!(drawn, 24),
        }
    }
}

#[test]
fn req_rnd_092_stationary_cutout_changes_only_its_cutoff() {
    let mut actual = require_gpu!(Stage::new());
    let mut reference = require_gpu!(Stage::new());
    for stage in [&mut actual, &mut reference] {
        let mut material = stage
            .renderer
            .world_mut()
            .get_mut::<Material>(stage.cube)
            .expect("cutout");
        material.base_color.w = 0.5;
        material.alpha_cutoff = Some(0.25);
    }
    actual.frame(&mut reference, Some(Why::NewLayer));
    actual.frame(&mut reference, None);
    let solid = actual.renderer.render(1).expect("solid cast");
    for stage in [&mut actual, &mut reference] {
        stage
            .renderer
            .world_mut()
            .get_mut::<Material>(stage.cube)
            .expect("same cutout")
            .alpha_cutoff = Some(0.75);
    }
    actual.frame(&mut reference, Some(Why::Caster));
    assert!(
        solid != actual.renderer.render(1).expect("cut out"),
        "the changed cutoff must change the picture"
    );
}
