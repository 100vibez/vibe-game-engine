use super::{approach, enter_bridge, KeyCode, Walk};
use hold_the_sun::living_sun::LivingSun;
use vibe_engine::prelude::{Entity, PointLight};
use vibe_engine::prelude::{Name, Transform, Vec3};

fn rings(w: &mut Walk) -> Vec<(Vec3, f32, f32)> {
    let world = w.app.world_mut();
    let mut result: Vec<_> = world
        .query::<(
            &Name,
            &Transform,
            &vibe_engine::prelude::Mesh,
            &vibe_engine::prelude::Material,
        )>()
        .iter(world)
        .filter(|(n, _, _, _)| n.as_str() == "Shadow footfall")
        .map(|(_, t, _, mat)| {
            assert_eq!(mat.emissive, Vec3::ZERO);
            (t.position, t.scale.x, t.scale.y / t.scale.x)
        })
        .collect();
    result.sort_by(|a, b| a.0.z.total_cmp(&b.0.z));
    result
}

pub(super) fn on_path() -> Walk {
    let mut w = Walk::new();
    approach(&mut w, &mut |w, _| assert!(rings(w).is_empty()));
    w.press(KeyCode::E);
    w.wait(45);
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
        .any(|(p, r, v)| first.iter().any(|(q, s, b)| p == q && r > s && v < b)));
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
            .any(|(_, limit, tick)| *tick == 1.0 && *limit <= 0.0251)
        {
            break;
        }
        w.wait(1);
    }
    assert!(
        rings(&mut w).iter().any(|(_, _, tick)| *tick == 1.0),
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
#[ignore = "offscreen shared lamp map comparison on a GPU"]
fn shared_maps_shade_the_plate_when_closed_and_keep_the_open_bowl_lit() {
    use vibe_engine::{prelude::SceneDocument, render::HeadlessRenderer};
    let mut w = Walk::new();
    let mut view = HeadlessRenderer::new(
        SceneDocument::new("Emitter radius"),
        hold_the_sun::gameplay::rendering(w.app.world().resource::<LivingSun>()),
        1280,
        720,
    )
    .expect("renderer");
    let mut closed_mean = 0.0;
    for open in [false, true] {
        if open {
            w.press(KeyCode::F);
            w.wait(110);
        }
        let world = w.app.world_mut();
        let sun = world
            .query::<(Entity, &Name)>()
            .iter(world)
            .find(|(_, n)| n.as_str() == "Sunlight")
            .expect("sun")
            .0;
        let light = world.get::<PointLight>(sun).expect("lamp").clone();
        assert!(light.radius > 0.0 && light.intensity > 0.0);
        std::mem::swap(world, view.world_mut());
        let mean = check_plate(&mut view, sun, open);
        if open {
            assert!(
                mean > 3.0 * closed_mean && mean > 10.0,
                "open plate mean {mean}, closed {closed_mean}"
            );
        } else {
            closed_mean = mean;
        }
        println!("Plate mean (open {open}): {mean}");
        *view.world_mut().get_mut::<PointLight>(sun).expect("lamp") = light;
        std::mem::swap(world, view.world_mut());
    }
}

fn check_plate(view: &mut vibe_engine::render::HeadlessRenderer, sun: Entity, open: bool) -> f32 {
    view.run(32).expect("asset and temporal warmup");
    let physical = view.render(1).expect("physical radius");
    let mut sum = 0.0;
    for y in 449..457 {
        for x in 400..464 {
            let [r, g, b, _] = physical.get_pixel(x, y).0.map(f32::from);
            sum += 0.2126 * r + 0.7152 * g + 0.0722 * b;
        }
    }
    let mean = sum / (64.0 * 8.0);
    if open {
        return mean;
    }
    view.world_mut()
        .get_mut::<PointLight>(sun)
        .expect("lamp")
        .radius = 0.0;
    let zero = view.render(24).expect("zero radius control");
    view.world_mut()
        .get_mut::<PointLight>(sun)
        .expect("lamp")
        .intensity = 0.0;
    let off = view.render(24).expect("no emitter control");

    // The narrow strip of pedestal top immediately below the dish in the waking view.
    // Radius zero clips the nearby dish and lights these pixels in the control image.
    let mut leaked = 0;
    for y in 449..457 {
        for x in 400..464 {
            assert_eq!(
                physical.get_pixel(x, y),
                off.get_pixel(x, y),
                "ember reached the plate at ({x},{y})"
            );
            leaked +=
                usize::from(zero.get_pixel(x, y)[0] > off.get_pixel(x, y)[0].saturating_add(32));
        }
    }
    assert!(
        leaked > 200,
        "zero-radius control must illuminate the plate"
    );
    mean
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

fn lamp_socket(w: &mut Walk) -> Vec3 {
    let world = w.app.world_mut();
    let mut poses = world.query::<(&Name, &Transform)>();
    let mut transform = |name| {
        *poses
            .iter(world)
            .find(|(n, _)| n.as_str() == name)
            .expect("scene anchor")
            .1
    };
    let bowl = transform("Bowl");
    let socket = transform("Living sun").position;
    let lamp = transform("Sunlight").position;
    assert!(bowl.to_matrix().transform_point3(socket).distance(lamp) < 0.00001);
    lamp
}

fn assert_in_view(w: &mut Walk) {
    use vibe_engine::{
        prelude::{Camera, Vec2},
        renderer::CameraView,
    };
    let size = Vec2::new(1920.0, 1080.0);
    let lamp = lamp_socket(w);
    let (_, side, _) = super::hinge_in_world(w);
    let world = w.app.world_mut();
    let (lens, eye) = world
        .query::<(&Name, &Camera, &Transform)>()
        .iter(world)
        .find_map(|(name, lens, eye)| (name.as_str() == "Player view").then_some((lens, eye)))
        .expect("live camera");
    let camera = CameraView::new(lens, eye.to_matrix(), size);
    let centre = camera.point_of(lamp).expect("sun before eye") / size;
    let outer = camera
        .point_of(lamp + side * 0.08)
        .expect("hinge before eye")
        / size;
    assert!(
        outer.x > centre.x,
        "hinge must open outward at the overlook"
    );
    assert!(
        (0.65..0.75).contains(&centre.x) && (0.65..0.96).contains(&centre.y),
        "small sun during the great bowl's awakening: {centre:?}"
    );
}

#[test]
fn the_hand_and_lamp_ease_aside_together_to_reveal_the_great_bowl() {
    let run = |turn: bool| {
        let mut w = super::arrive_at_overlook(|_, _| {});
        let origin = w.play().light();
        w.press(KeyCode::F);
        let mut last = w.play().light();
        for _ in 2..180 {
            w.wait(1);
            let now = w.play().light();
            assert!(now.distance(last) < 0.0025);
            assert_in_view(&mut w);
            last = now;
        }
        let settled = lamp_socket(&mut w).to_array().map(f32::to_bits);
        for _ in 0..40 {
            w.wait(1);
            assert_eq!(
                lamp_socket(&mut w).to_array().map(f32::to_bits),
                settled,
                "a resting lamp changed bits over its settled shadow map"
            );
        }
        let before = lamp_socket(&mut w);
        let feet = w.feet();
        if turn {
            w.look(0.0);
        } else {
            w.wait(1);
        }
        let lamp = lamp_socket(&mut w);
        let next_feet = w.feet();
        assert!(
            lamp.distance(before) < 0.0001,
            "feet {:?}, lamp {:?}",
            next_feet - feet,
            lamp - before
        );
        w.press(KeyCode::F);
        w.wait(125);
        assert!(w.play().light().distance(origin) < 0.001);
        (lamp - next_feet, lamp - before, next_feet - feet)
    };
    let still = run(false);
    let turned = run(true);
    assert!(turned.0.distance(still.0) < 0.0001 && turned.1.distance(still.1) < 0.0001,
        "grip, lamp motion, feet motion at the same fixed tick: turned {turned:?}, control {still:?}");
}
