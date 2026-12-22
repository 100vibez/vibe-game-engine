use super::{approach, enter_bridge, KeyCode, Walk};
use hold_the_sun::living_sun::LivingSun;
use vibe_engine::prelude::{Name, Sprite, Transform, Vec3};

fn rings(w: &mut Walk) -> Vec<(Vec3, f32, f32)> {
    let world = w.app.world_mut();
    let mut result: Vec<_> = world
        .query::<(&Name, &Transform, &Sprite)>()
        .iter(world)
        .filter(|(n, _, _)| n.as_str() == "Shadow footfall")
        .map(|(_, t, sprite)| {
            let frame = sprite.rect.expect("opacity frame");
            let tick = frame.y / 160 * 8 + frame.x / 160;
            (t.position, t.scale.x, tick as f32)
        })
        .collect();
    result.sort_by(|a, b| a.0.z.total_cmp(&b.0.z));
    result
}

pub(super) fn on_path() -> Walk {
    let mut w = Walk::new();
    approach(&mut w, &mut |w, _| assert!(rings(w).is_empty()));
    w.press(KeyCode::E);
    w.wait(30);
    w.press(KeyCode::F);
    w.press(KeyCode::E);
    enter_bridge(&mut w);
    w.aim(0.0, -1.50);
    w
}

#[test]
fn steps_on_shadow_expand_on_their_support_and_fade_in_fixed_time() {
    let mut w = on_path();
    let first = rings(&mut w);
    assert!(!first.is_empty() && first.len() <= 6);
    let at = first.last().expect("a foot landed").0;
    for (p, r, _) in &first {
        for i in 0..48 {
            let (s, c) = (std::f32::consts::TAU * i as f32 / 48.0).sin_cos();
            let point = *p + Vec3::new(c, 0.0, s) * *r;
            assert!(w.play().supports(point) && (-6.0..0.0).contains(&point.z));
        }
    }
    let mut repeat = on_path();
    assert_eq!(first, rings(&mut repeat));
    let dt = w
        .app
        .world()
        .resource::<vibe_engine::prelude::FixedTime>()
        .step();
    repeat
        .app
        .insert_resource(vibe_engine::core::Clock::with_frames_of(dt * 2));
    w.wait(8);
    repeat.wait(4);
    let later = rings(&mut w);
    assert_eq!(later, rings(&mut repeat));
    assert!(later
        .iter()
        .any(|(p, r, v)| first.iter().any(|(q, s, b)| p == q && r == s && v > b)));
    w.wait(55);
    assert!(rings(&mut w).is_empty(), "last foot at {at:?}");
}

#[test]
fn losing_support_removes_its_footfalls_in_the_same_frame() {
    let mut w = on_path();
    assert!(!rings(&mut w).is_empty());
    w.press(KeyCode::F);
    assert!(rings(&mut w).is_empty());
}

#[test]
#[ignore = "offscreen player-eye sequence for the footfall review"]
fn shadow_footfall_frames() {
    use vibe_engine::{prelude::SceneDocument, render::HeadlessRenderer};
    let mut w = on_path();
    w.wait(60);
    w.key(KeyCode::D, true);
    for _ in 0..100 {
        if rings(&mut w)
            .iter()
            .any(|(_, limit, tick)| *tick == 0.0 && *limit < 0.83 && *limit > 0.22)
        {
            break;
        }
        w.wait(1);
    }
    assert!(
        rings(&mut w).iter().any(|(_, _, tick)| *tick == 0.0),
        "capture begins at actual foot contact"
    );
    w.app
        .world_mut()
        .send_event(vibe_engine::core::WindowReport::Key {
            key: KeyCode::D,
            pressed: false,
        });
    let folder = std::path::PathBuf::from(std::env::var_os("VIBE_SUN_PICTURES").expect("output"));
    std::fs::create_dir_all(&folder).expect("folder");
    let mut view = HeadlessRenderer::new(
        SceneDocument::new("Footfalls"),
        hold_the_sun::gameplay::rendering(w.app.world().resource::<LivingSun>()),
        2560,
        1440,
    )
    .expect("renderer");
    for (i, ticks) in [(0, 0), (4, 4), (10, 6), (20, 10), (36, 16)] {
        w.wait(ticks);
        let world = w.app.world_mut();
        std::mem::swap(world, view.world_mut());
        view.render(8)
            .expect("frame")
            .save(folder.join(format!("step-{i:02}.png")))
            .expect("save");
        std::mem::swap(world, view.world_mut());
    }
}

#[test]
fn the_distant_lamp_never_supports_a_step_and_owns_no_maps_while_off() {
    walkthrough_at_overlook(|w| {
        let lamp = |w: &mut Walk| {
            let world = w.app.world_mut();
            world
                .query::<(&Name, &vibe_engine::prelude::PointLight)>()
                .iter(world)
                .find(|(n, _)| n.as_str() == "Great bowl glow")
                .map(|(_, l)| (l.intensity, l.cast_shadows))
        };
        assert_eq!(lamp(w), None);
        w.wait(185);
        assert!(lamp(w).is_some_and(|(cd, shadow)| cd > 5700.0 && shadow));
        assert!(!w.play().supports(Vec3::new(0.0, 0.0, -3.0)));
        w.press(KeyCode::F);
        w.wait(90);
        assert!(lamp(w).is_some_and(|(cd, _)| cd > 0.0 && cd < 3200.0));
        w.wait(95);
        assert_eq!(lamp(w), None);
    });
}

pub(super) fn walkthrough_at_overlook(mut f: impl FnMut(&mut Walk)) {
    super::walkthrough(|w, n| {
        if n == "08-overlook-open" {
            f(w);
        }
    });
}

#[test]
#[ignore = "offscreen pixel comparison on the current shared map path"]
fn shared_maps_with_the_physical_radius_match_the_zero_radius_picture() {
    use vibe_engine::{
        prelude::{Entity, PointLight, SceneDocument},
        render::HeadlessRenderer,
    };
    let mut w = Walk::new();
    let mut view = HeadlessRenderer::new(
        SceneDocument::new("Emitter radius"),
        hold_the_sun::gameplay::rendering(w.app.world().resource::<LivingSun>()),
        1280,
        720,
    )
    .expect("renderer");
    for ticks in [0, 5, 20] {
        if ticks == 5 {
            w.press(KeyCode::F);
        }
        w.wait(ticks);
        let world = w.app.world_mut();
        let sun = world
            .query::<(Entity, &Name)>()
            .iter(world)
            .find(|(_, n)| n.as_str() == "Sunlight")
            .expect("sun")
            .0;
        let radius = world.get::<PointLight>(sun).expect("lamp").radius;
        assert!(radius > 0.0);
        std::mem::swap(world, view.world_mut());
        view.run(15).expect("warmup");
        let physical = view.render(1).expect("measured radius");
        view.world_mut()
            .get_mut::<PointLight>(sun)
            .expect("lamp")
            .radius = 0.0;
        let zero = view.render(1).expect("zero radius");
        let different = physical
            .pixels()
            .zip(zero.pixels())
            .filter(|(a, b)| a != b)
            .count();
        println!("RADIUS {radius:.6} m: {different} different pixels");
        assert_eq!(different, 0);
        std::mem::swap(world, view.world_mut());
    }
}

#[test]
fn rapid_steps_keep_only_six_contacts_alive() {
    let mut w = on_path();
    let world = w.app.world_mut();
    let mut gait = world.query::<&mut vibe_engine::Footsteps>();
    gait.iter_mut(world)
        .next()
        .expect("walking character")
        .stride = 0.1;
    w.key(KeyCode::W, true);
    let mut peak = 0;
    for _ in 0..52 {
        w.wait(1);
        let count = rings(&mut w).len();
        assert!(count <= 6);
        peak = peak.max(count);
    }
    assert_eq!(peak, 6);
}

#[test]
fn the_hand_and_lamp_ease_aside_together_to_reveal_the_great_bowl() {
    fn anchors(w: &mut Walk) -> (Vec3, Vec3) {
        let world = w.app.world_mut();
        let mut poses = world.query::<(&Name, &Transform)>();
        let mut at = |name| {
            poses
                .iter(world)
                .find(|(n, _)| n.as_str() == name)
                .expect("scene anchor")
                .1
                .position
        };
        (at("Bowl"), at("Sunlight"))
    }
    let mut origin = Vec3::ZERO;
    super::walkthrough(|w, view| {
        if view == "07-overlook-closed" {
            origin = anchors(w).0;
        }
        if view != "08-overlook-open" {
            return;
        }
        let (mut last, lamp) = anchors(w);
        let offset = lamp - last;
        for _ in 27..125 {
            w.wait(1);
            let (now, lamp) = anchors(w);
            assert!(now.distance(last) < 0.0025);
            assert!((lamp - now).distance(offset) < 0.00001);
            last = now;
        }
        let motion = last - origin;
        assert!((motion.y + 0.15).abs() < 0.001);
        assert!(motion.z > 0.099 && (motion.with_y(0.0).length() - 0.10).abs() < 0.001);
        let feet = w.feet();
        w.look(0.0);
        let turned = anchors(w).0;
        assert!((turned - w.feet()).distance(last - feet) < 0.0001);
        w.press(KeyCode::F);
        for _ in 0..125 {
            w.wait(1);
            let now = anchors(w).0;
            assert!(now.distance(last) < 0.0025);
            last = now;
        }
        assert!(last.distance(origin) < 0.001);
    });
}
