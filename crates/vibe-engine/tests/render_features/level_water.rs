//! REQ-RND-093: a real source and its virtual image on opposite sides of the plane.
use crate::common::*;
use vibe_engine::core::Transform;
use vibe_engine::math::Vec3;
use vibe_engine::renderer::{
    DirectionalLight, LevelWater, Material, Mesh, QualityTier, RenderConfig, SunShadows,
};
use vibe_engine::scene::SceneBuilderExt;

fn basin(eye: Vec3, target: Vec3) -> TestScene {
    let mut scene = TestScene::new(eye, target);
    let mut black = matte(0.001, 0.002, 0.003);
    black.roughness = 0.08;
    scene
        .doc
        .spawn_plane()
        .scale(32., 1., 32.)
        .material(black)
        .component("LevelWater", &LevelWater { ripples: 0. })
        .build();
    scene.exposed(0.);
    scene
}

fn glow(color: Vec3) -> Material {
    Material {
        emissive: color,
        emissive_intensity: 24.,
        ..matte(0., 0., 0.)
    }
}

#[test]
fn req_rnd_093_water_sees_an_offscreen_mover_and_clips_a_submerged_object() {
    let scene = basin(Vec3::new(0., 6., 6.), Vec3::new(0., 0., 1.));
    let mut renderer = require_gpu!(scene.renderer(&RenderConfig::default()));
    let position = Vec3::new(0., 5., -4.);
    let mirror = |p: Vec3| p * Vec3::new(1., -1., 1.);
    let world = renderer.world_mut();
    let red = world.spawn((
        Transform::from_position(position),
        Mesh::cube(),
        glow(Vec3::X),
    ));
    // Between the mirrored eye and the surface, on exactly the same line as the red source.
    let below = mirror(scene.eye).lerp(position, 0.35);
    world.spawn((Transform::from_position(below), Mesh::cube(), glow(Vec3::Y)));
    let first = scene.shoot_with(&mut renderer, "level_water_chasm", 3);
    assert!(first.pixel_inside(position).is_none());
    let a = first.color(mirror(position));
    assert!(
        a.x > a.y + 0.25,
        "reflected red source behind clipped green block: {a:?}"
    );
    let next = position + Vec3::X * 2.;
    renderer
        .world_mut()
        .get_mut::<Transform>(red)
        .expect("source")
        .position = next;
    let moved = scene.shoot_with(&mut renderer, "level_water_chasm_moved", 1);
    let b = moved.color(mirror(next));
    assert!(b.x > b.y + 0.25 && moved.color(mirror(position)).x < a.x - 0.25);
}

#[test]
fn req_rnd_093_daylight_wall_reads_the_suns_cascades_in_the_water() {
    let mut scene = basin(Vec3::new(0., 1.6, 6.), Vec3::new(0., 1., -7.));
    scene.sky();
    let sun = DirectionalLight::new(Vec3::new(1., -0.45, -1.).normalize(), Vec3::ONE);
    scene.sun(sun.with_intensity(3.).with_shadows(true));
    scene.cube(
        Vec3::new(0., 2., -7.),
        Vec3::new(16., 4., 0.4),
        matte(0.86, 0.86, 0.86),
    );
    scene.cube(
        Vec3::new(-2., 2., -4.),
        Vec3::new(1.7, 2., 1.),
        matte(0.4, 0.3, 0.2),
    );
    let lit = require_gpu!(scene.shoot("level_water_harbour_lit", &RenderConfig::default(), 3));
    let maps = RenderConfig {
        sun_shadows: SunShadows::of(QualityTier::High),
        ..Default::default()
    };
    let shadow = scene
        .shoot("level_water_harbour_shadows", &maps, 3)
        .expect("same GPU");
    let place = Vec3::new(0.8, 0.74, -6.8);
    for p in [place, place * Vec3::new(1., -1., 1.)] {
        let (before, after) = (lit.luma(p), shadow.luma(p));
        assert!(
            before - after > 0.035,
            "shadow on the wall at {p:?}: {before} -> {after}"
        );
    }
}

#[test]
fn req_rnd_093_out_of_view_records_no_extra_draw_and_leaves_the_picture_alone() {
    let scene = TestScene::with_floor(Vec3::new(0., 2., 6.), Vec3::ZERO);
    let mut renderer = require_gpu!(scene.renderer(&RenderConfig::default()));
    renderer.run(4).expect("warmup");
    let ordinary = scene.shoot_with(&mut renderer, "level_water_absent", 1);
    let count = renderer.frame_counts().draw_calls;
    renderer.world_mut().spawn((
        Transform::from_xyz(0., 0., 100.),
        Mesh::plane(),
        matte(0., 0., 0.),
        LevelWater::default(),
    ));
    let alone = scene.shoot_with(&mut renderer, "level_water_out_of_view", 3);
    assert_eq!(ordinary.image, alone.image);
    assert_eq!(count, renderer.frame_counts().draw_calls);
}

/// 1440p completed-frame cost with the same harbour and frame pacing in both modes.
#[test]
#[ignore = "compares mirror on and off on a quiet GPU at 1440p"]
fn measure_req_rnd_093_harbour() {
    use std::time::{Duration, Instant};
    let on = std::env::var("VIBE_WATER").as_deref() != Ok("off");
    let mut scene = basin(Vec3::new(0., 1.6, 6.), Vec3::new(0., 0.9, -8.));
    if !on {
        for entity in &mut scene.doc.entities {
            entity.components.remove("LevelWater");
        }
    }
    scene.sky();
    let sun = DirectionalLight::new(Vec3::new(1., -0.65, -0.5).normalize(), Vec3::ONE);
    scene.sun(sun.with_intensity(3.).with_shadows(true));
    for n in 0..320 {
        let p = Vec3::new(
            (n % 40) as f32 - 20.,
            1. + (n / 40 % 4) as f32,
            -24. - (n / 160) as f32 * 4.,
        );
        scene.cube(p, Vec3::new(0.7, 1., 1.), matte(0.8, 0.8, 0.75));
    }
    let config = RenderConfig {
        sun_shadows: SunShadows::of(QualityTier::High),
        ..Default::default()
    };
    let mut r = require_gpu!(scene.renderer(&config));
    r.resize(2560, 1440);
    r.run(48).expect("warmup");
    for i in 0..144 {
        let start = Instant::now();
        r.run(1).expect("completed frame");
        let cost = start.elapsed();
        if i >= 24 {
            println!("WATER,{on},{i},{:.6}", cost.as_secs_f64() * 1000.);
        }
        std::thread::sleep(Duration::from_secs_f64(1. / 60.).saturating_sub(start.elapsed()));
    }
}

#[test]
fn req_rnd_093_raised_water_reflects_about_its_own_height() {
    let level = 2.;
    let shift = Vec3::Y * level;
    let eye = shift + Vec3::new(0., 2., 6.);
    let mut scene = TestScene::new(eye, shift);
    scene.exposed(0.);
    scene
        .doc
        .spawn_plane()
        .position_vec(shift)
        .scale(30., 1., 30.)
        .material(matte(0., 0., 0.))
        .component("LevelWater", &LevelWater { ripples: 0. })
        .build();
    let source = shift + Vec3::new(0., 1.5, -4.);
    scene.cube(source, Vec3::splat(1.0), glow(Vec3::X));
    let image = require_gpu!(scene.shoot("level_water_raised", &RenderConfig::default(), 3));
    let a = image.color(source - 3. * Vec3::Y);
    let b = image.color(source - 4.8 * Vec3::Y);
    assert!(
        a.x > a.y + 0.25 && a.x > b.x + 0.25,
        "raised reflection {a:?}, below {b:?}"
    );
}

#[test]
fn req_rnd_093_ripples_move_the_reflected_edge_behind_an_opaque_quay() {
    use std::time::Duration;
    use vibe_engine::core::{FixedTime, WorldClock};
    let mut scene = basin(Vec3::new(0., 1.6, 6.), Vec3::new(0., 0.6, -6.));
    scene.cube(
        Vec3::new(0., 2., -12.),
        Vec3::new(0.7, 4., 1.),
        glow(Vec3::ONE),
    );
    let quay = Vec3::new(2., 0.35, 1.);
    scene.cube(quay, Vec3::new(2., 1., 3.), glow(Vec3::Y));
    let mut r = require_gpu!(scene.renderer(&RenderConfig::default()));
    let flat = scene.shoot_with(&mut r, "level_water_flat", 4);
    let world = r.world_mut();
    for mut body in world.query::<&mut LevelWater>().iter_mut(world) {
        body.ripples = 1.;
    }
    world.insert_resource(WorldClock::default());
    world.insert_resource(FixedTime::default());
    let first = scene.shoot_with(&mut r, "level_water_ripple", 1);
    let later = Duration::from_millis(300);
    r.world_mut().resource_mut::<WorldClock>().set(later);
    let later = scene.shoot_with(&mut r, "level_water_ripple_later", 18);
    assert!(flat.changed_pixels(&first) > 12 && first.changed_pixels(&later) > 12);
    let top = quay + Vec3::Y * 0.5;
    assert!(flat.color(top).y > flat.color(top).x + 0.25);
    assert_eq!(flat.color(top), later.color(top));
}

#[test]
fn req_rnd_093_grazing_water_covers_its_undercoat_on_transformed_meshes() {
    for rotation in [0., 23.] {
        let mut scene = TestScene::new(Vec3::new(0., 1.6, 4.), Vec3::new(0., 0.7, -8.));
        scene.exposed(0.);
        scene
            .doc
            .spawn_plane()
            .position(0., 0., -90.)
            .scale(200., 1., 600.)
            .rotation_degrees(0., rotation, 0.)
            .material(glow(Vec3::Y))
            .component("LevelWater", &LevelWater { ripples: 0. })
            .build();
        scene.cube(
            Vec3::new(0., 60., -400.),
            Vec3::new(1200., 120., 1.),
            glow(Vec3::X + Vec3::Z),
        );
        let shot = require_gpu!(scene.shoot("level_water_grazing", &RenderConfig::default(), 3));
        let (_, far) = shot.pixel(Vec3::new(0., 0., -120.));
        let (_, near) = shot.pixel(Vec3::new(0., 0., -16.));
        assert!(near - far > 10);
        for y in far..=near {
            for x in WIDTH / 3..2 * WIDTH / 3 {
                let [r, g, b, _] = shot.image.get_pixel(x, y).0;
                assert!(
                    r > g && b > g,
                    "undercoat at {x},{y}, rotation {rotation}: {r}/{g}/{b}"
                );
            }
        }
    }
}

#[test]
fn req_rnd_093_far_water_and_ground_meet_in_the_same_fog() {
    use vibe_engine::renderer::fog::{FogMode, FogSettings};
    let mut scene = TestScene::new(Vec3::new(0., 4., 5.), Vec3::new(0., 0., -50.));
    scene.exposed(0.);
    scene
        .doc
        .spawn_plane()
        .position(-30., 0., -45.)
        .scale(60., 1., 200.)
        .material(matte(0., 0., 0.))
        .component("LevelWater", &LevelWater { ripples: 0. })
        .build();
    scene
        .doc
        .spawn_plane()
        .position(30., 0., -45.)
        .scale(60., 1., 200.)
        .material(glow(Vec3::X))
        .build();
    let mut r = require_gpu!(scene.renderer(&RenderConfig::default()));
    let clear = r.render_hdr(3).expect("clear frame");
    r.world_mut().insert_resource(FogSettings {
        enabled: true,
        mode: FogMode::Exponential,
        density: 0.12,
        height_falloff: 0.,
        lit: false,
        color: [0.08, 0.7, 0.16],
        ..Default::default()
    });
    let mist = r.render_hdr(3).expect("fog frame");
    for x in [-3., 3.] {
        let (u, v) = scene.pixel(Vec3::new(x, 0., -80.), WIDTH, HEIGHT);
        let sample = |pic: &image::Rgba32FImage| Vec3::from_slice(&pic.get_pixel(u, v).0[..3]);
        let fog = sample(&mist);
        assert!(
            fog.y > 0.65 && fog.y > fog.x + 0.5 && fog.distance(sample(&clear)) > 0.5,
            "at {x}: clear {:?}, fog {fog}",
            sample(&clear)
        );
    }
}

#[test]
fn req_rnd_093_recorded_ripple_time_survives_resize() {
    use std::time::Duration;
    use vibe_engine::core::{FixedTime, WorldClock};
    let mut scene = basin(Vec3::new(0., 1.6, 6.), Vec3::new(0., 0.6, -6.));
    scene.cube(
        Vec3::new(0., 2., -12.),
        Vec3::new(0.7, 4., 1.),
        glow(Vec3::ONE),
    );
    let mut r = require_gpu!(scene.renderer(&RenderConfig::default()));
    let world = r.world_mut();
    for mut body in world.query::<&mut LevelWater>().iter_mut(world) {
        body.ripples = 1.;
    }
    let mut clock = WorldClock::default();
    clock.set(Duration::from_secs(8));
    world.insert_resource(clock);
    world.insert_resource(FixedTime::default());
    let first = r.render(3).expect("water before resize");
    r.resize(WIDTH / 2, HEIGHT / 2);
    r.run(2).expect("smaller view");
    r.resize(WIDTH, HEIGHT);
    assert!(
        first == r.render(3).expect("restored view"),
        "resize changed the recorded ripple phase"
    );
    r.world_mut()
        .resource_mut::<WorldClock>()
        .set(Duration::from_millis(8450));
    assert!(
        first != r.render(1).expect("later phase"),
        "a later time of the world kept the ripples still"
    );
}

// REQ-RND-093, criterion 1: the ripples are at the time of the world (REQ-CORE-035), which
// a game stops and sets.
#[test]
fn req_rnd_093_ripples_are_at_the_time_of_the_world() {
    use std::time::Duration;
    use vibe_engine::core::{FixedTime, Time, WorldClock};
    use vibe_engine::render::HeadlessRenderer;
    let mut scene = basin(Vec3::new(0., 1.6, 6.), Vec3::new(0., 0.6, -6.));
    scene.cube(
        Vec3::new(0., 2., -12.),
        Vec3::new(0.7, 4., 1.),
        glow(Vec3::ONE),
    );
    let mut r = require_gpu!(scene.renderer(&RenderConfig::default()));
    let world = r.world_mut();
    for mut body in world.query::<&mut LevelWater>().iter_mut(world) {
        body.ripples = 1.;
    }
    let mut clock = WorldClock::default();
    clock.set(Duration::from_secs(8));
    clock.pause();
    world.insert_resource(clock);
    world.insert_resource(FixedTime::default());
    let mut time = Time::new();
    time.update(Duration::from_secs(8));
    world.insert_resource(time);
    let stopped = r.render(3).expect("water at eight seconds");
    // The program goes on, and the world does not.
    let later = Duration::from_millis(450);
    r.world_mut().resource_mut::<Time>().update(later);
    assert!(
        stopped == r.render(1).expect("the program is later"),
        "the ripples moved while the clock of the world was stopped"
    );
    // A world that is set to another time has other water, and set back the same again, as
    // a replay needs it.
    let set = |r: &mut HeadlessRenderer, now: Duration| {
        r.world_mut().resource_mut::<WorldClock>().set(now);
        r.render(1).expect("the world at another time")
    };
    assert!(
        stopped != set(&mut r, Duration::from_secs(8) + later),
        "the ripples stood still when the world was set to a later time"
    );
    assert!(
        stopped == set(&mut r, Duration::from_secs(8)),
        "the same time of the world gave other water"
    );
}

#[test]
fn req_rnd_093_reflected_object_receives_each_fog_segment_once() {
    use vibe_engine::renderer::fog::{FogMode, FogSettings};
    let eye = Vec3::new(0., 3., 5.);
    let mut scene = basin(eye, Vec3::new(0., 0., -4.));
    let source = Vec3::new(0., 2., -10.);
    scene.cube(source, Vec3::new(3., 1., 0.04), glow(Vec3::X));
    let virtual_source = source * Vec3::new(1., -1., 1.);
    let (u, v) = scene.pixel(virtual_source, WIDTH, HEIGHT);
    let mut r = require_gpu!(scene.renderer(&RenderConfig::default()));
    let light = |p: &image::Rgba32FImage| p.get_pixel(u, v).0[0];
    let clear = light(&r.render_hdr(3).expect("clear reflection"));
    let density = 0.075;
    r.world_mut().insert_resource(FogSettings {
        enabled: true,
        mode: FogMode::Exponential,
        density,
        height_falloff: 0.,
        lit: false,
        color: [0.; 3],
        ..Default::default()
    });
    let fog = light(&r.render_hdr(3).expect("hazy reflection"));
    let expected = (-density * eye.distance(virtual_source)).exp();
    assert!(
        clear > 0.1 && (fog / clear - expected).abs() < 0.025,
        "clear {clear}, fog {fog}, expected transmission {expected}"
    );
}

// REQ-RND-093, criterion 1: without the clock of the world, or without the fixed step that
// says where between two steps the picture is, the ripples stand, whatever time passes for
// the renderer.
#[test]
fn req_rnd_093_ripples_stand_in_a_world_without_its_clock() {
    use std::time::Duration;
    use vibe_engine::core::{FixedTime, WorldClock};
    let mut scene = basin(Vec3::new(0., 1.6, 6.), Vec3::new(0., 0.6, -6.));
    scene.cube(
        Vec3::new(0., 2., -12.),
        Vec3::new(0.7, 4., 1.),
        glow(Vec3::ONE),
    );
    let mut r = require_gpu!(scene.renderer(&RenderConfig::default()));
    let world = r.world_mut();
    for mut body in world.query::<&mut LevelWater>().iter_mut(world) {
        body.ripples = 1.;
    }
    // Each frame is a sixtieth of a second to the renderer: 18 of them move ripples that
    // follow a clock by more than a few pixels.
    let neither = r.render(3).expect("water without a clock");
    let later = r.render(18).expect("eighteen frames later");
    assert!(neither == later, "without a clock the ripples moved");
    r.world_mut().insert_resource(FixedTime::default());
    let only_the_step = r.render(18).expect("with the fixed step only");
    assert!(
        neither == only_the_step,
        "the ripples moved without a clock"
    );
    r.world_mut().remove_resource::<FixedTime>();
    let mut clock = WorldClock::default();
    clock.set(Duration::from_millis(8450));
    r.world_mut().insert_resource(clock);
    let only_the_clock = r.render(18).expect("with the clock only");
    assert!(
        neither == only_the_clock,
        "the ripples moved without the step"
    );
    // With both, the water is at the time of that clock.
    r.world_mut().insert_resource(FixedTime::default());
    let both = r.render(1).expect("with the clock and the step");
    assert!(neither != both, "the clock of the world moved no ripple");
}
