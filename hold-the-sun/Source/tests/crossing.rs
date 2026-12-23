//! Play the scene using window reports, the normal controller and fixed physics steps.
use hold_the_sun::gameplay::{game, Play};
use hold_the_sun::living_sun::LivingSun;
use std::path::Path;
use vibe_engine::{
    assets::project::Project,
    core::{Clock, WindowReport},
    prelude::*,
};

struct Walk {
    recording: Option<audio::Recording>,
    check_lid: bool,
    lid_samples: usize,
    app: App,
    yaw: f32,
    pitch: f32,
}
impl Walk {
    fn new() -> Self {
        Self::with_audio(vibe_engine::audio::AudioOutputKind::Off)
    }
    fn with_audio(output: vibe_engine::audio::AudioOutputKind) -> Self {
        let project =
            Project::open(&Path::new(env!("CARGO_MANIFEST_DIR")).join("..")).expect("project");
        let mut app = game(project).into_app();
        app.insert_resource(vibe_engine::audio::AudioSettings {
            output,
            ..Default::default()
        });
        let step = app.world().resource::<FixedTime>().step();
        app.insert_resource(Clock::with_frames_of(step));
        let mut walk = Self {
            recording: matches!(output, vibe_engine::audio::AudioOutputKind::Offline { .. })
                .then(audio::Recording::default),
            check_lid: false,
            lid_samples: 0,
            app,
            pitch: -0.22,
            yaw: -std::f32::consts::FRAC_PI_2,
        };
        walk.wait(20);
        walk
    }
    fn wait(&mut self, frames: u32) {
        for _ in 0..frames {
            self.app.update();
            if let Some(recording) = &mut self.recording {
                recording.frame(self.app.world_mut());
            }
            if self.check_lid {
                visibility::check(self);
            }
        }
    }
    fn play(&self) -> &Play {
        self.app.world().resource::<Play>()
    }
    fn feet(&self) -> Vec3 {
        self.play().feet(self.app.world())
    }
    fn key(&mut self, key: KeyCode, pressed: bool) {
        self.app
            .world_mut()
            .send_event(WindowReport::Key { key, pressed });
        self.wait(1);
    }
    fn press(&mut self, key: KeyCode) {
        self.key(key, true);
        self.key(key, false);
    }
    fn look(&mut self, yaw: f32) {
        self.aim(yaw, self.pitch);
    }
    fn aim(&mut self, yaw: f32, pitch: f32) {
        self.app.world_mut().send_event(WindowReport::RawMotion {
            x: -(yaw - self.yaw) / 0.002,
            y: -(pitch - self.pitch) / 0.002,
        });
        self.pitch = pitch;
        self.yaw = yaw;
        self.wait(1);
    }
    fn walk(&mut self, x: f32, z: f32) {
        let at = self.feet();
        let target = Vec3::new(x, 0.0, z);
        let direction = (target - at).with_y(0.0);
        self.look((-direction.x).atan2(-direction.z));
        self.key(KeyCode::W, true);
        for _ in 0..480 {
            let remaining = (target - self.feet()).with_y(0.0);
            if remaining.length() < 0.105 {
                break;
            }
            let bearing = (-remaining.x).atan2(-remaining.z);
            let error = (bearing - self.yaw).sin().atan2((bearing - self.yaw).cos());
            if error.abs() > 0.06 {
                self.look(self.yaw + error);
            } else {
                self.wait(1);
            }
        }
        self.key(KeyCode::W, false);
        self.wait(8);
        assert!(
            (self.feet() - target).with_y(0.0).length() < 0.18,
            "walking from {at:?} to {target:?} ended at {:?}",
            self.feet()
        );
    }
}

#[test]
fn req_demo_022_cross_from_the_waking_chamber_by_normal_inputs() {
    walkthrough(|_, _| {});
}

fn approach(w: &mut Walk, picture: &mut impl FnMut(&mut Walk, &str)) {
    picture(w, "01-waking-closed");
    w.press(KeyCode::F);
    w.wait(110);
    picture(w, "02-waking-open");
    w.press(KeyCode::E);
    w.walk(-10.0, 1.66);
    w.walk(-5.3, 1.66);
    picture(w, "stair");
    w.walk(-1.0, 1.66);
    w.walk(0.0, 2.65);
    w.aim(0.0, -0.43);
}

fn enter_bridge(w: &mut Walk) {
    w.walk(0.85, 2.55);
    w.walk(0.87, 0.1);
    // Cross both seams obliquely.
    w.walk(0.44, -0.8);
    w.walk(0.32, -3.0);
}

fn arrive_at_overlook(mut picture: impl FnMut(&mut Walk, &str)) -> Walk {
    let mut w = Walk::new();
    approach(&mut w, &mut picture);
    picture(&mut w, "placement-before");
    w.press(KeyCode::E);
    w.wait(45);
    assert!(w.play().supports(Vec3::new(0.0, 0.0, -6.2)));
    picture(&mut w, "placement-after");
    w.walk(1.90, 0.95);
    w.aim(0.88, -0.43);
    picture(&mut w, "03-pedestal-reaches");
    w.walk(0.0, 2.65);
    w.aim(0.0, -0.37);
    w.press(KeyCode::F);
    w.press(KeyCode::E);
    picture(&mut w, "04-shadow-across");
    enter_bridge(&mut w);
    w.aim(0.0, -0.30);
    picture(&mut w, "05-crossing-ahead");
    w.aim(0.0, -1.35);
    picture(&mut w, "06-crossing-feet");
    w.aim(0.0, -0.22);
    w.walk(-0.15, -6.8);
    assert_eq!(w.play().falls(), 0);
    w.walk(0.5, -9.4);
    w.walk(7.0, -9.4);
    w.aim(-1.47, 0.12);
    picture(&mut w, "07-overlook-closed");
    assert!(!w.play().revealed());
    w
}

fn walkthrough(mut picture: impl FnMut(&mut Walk, &str)) {
    let mut w = arrive_at_overlook(&mut picture);
    w.press(KeyCode::F);
    w.wait(25);
    picture(&mut w, "08-overlook-open");
    assert!(w.play().revealed());
}

#[path = "crossing/bridge_inputs.rs"]
mod bridge_inputs;

#[test]
#[ignore = "renders the input walkthrough at 1280 by 720 on a GPU"]
fn req_demo_022_first_minute_pictures() {
    use vibe_engine::render::HeadlessRenderer;
    let _ = env_logger::try_init();
    let folder = std::env::var_os("VIBE_SUN_PICTURES")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/sun-pictures"));
    std::fs::create_dir_all(&folder).expect("picture directory");
    let sun = LivingSun::default();
    let mut view = HeadlessRenderer::new(
        SceneDocument::new("Walkthrough"),
        hold_the_sun::gameplay::rendering(&sun),
        1280,
        720,
    )
    .expect("offscreen renderer");
    let mut capture = |walk: &mut Walk, name: &str| {
        sun.set(walk.app.world().resource::<LivingSun>().look());
        // Render the live world, including the actual player camera and procedural footprint.
        std::mem::swap(walk.app.world_mut(), view.world_mut());
        let image = view.render(8).expect("player view");
        assert!(image.pixels().any(|p| p[0] > 25), "{name} is black");
        std::mem::swap(walk.app.world_mut(), view.world_mut());
        image
            .save(folder.join(format!("{name}.png")))
            .expect("write PNG");
    };
    walkthrough(&mut capture);
    capture(&mut bridge_inputs::short_open(), "short-carried-preview");
}

/// Read the authored hinge socket through the actual rendered bowl transform.
fn hinge_in_world(walk: &mut Walk) -> (Vec3, Vec3, Vec3) {
    let world = walk.app.world_mut();
    let mut transforms = world.query::<(&Name, &Transform)>();
    let mut get = |name| {
        transforms
            .iter(world)
            .find(|(n, _)| n.as_str() == name)
            .map(|(_, t)| *t)
            .expect("named transform")
    };
    let bowl = get("Bowl");
    let sun = get("Sunlight").position;
    let hinge = bowl.to_matrix().transform_point3(get("Lid hinge").position);
    let side = (hinge - sun).with_y(0.0).normalize();
    (sun, side, get("Marked bronze post").position)
}

#[test]
fn taking_and_setting_down_keep_the_bearing_through_the_entire_arc() {
    let mut w = Walk::new();
    w.press(KeyCode::F);
    w.wait(110);
    for _ in 0..2 {
        let before = hinge_in_world(&mut w).1;
        w.press(KeyCode::E);
        for _ in 0..26 {
            let side = hinge_in_world(&mut w).1;
            assert!(
                before.distance(side) < 0.001,
                "bearing changed from {before:?} to {side:?}"
            );
            w.wait(1);
        }
        w.look(0.8);
        assert!(before.distance(hinge_in_world(&mut w).1) < 0.001);
    }
    let resting = hinge_in_world(&mut w).1;
    w.walk(-10.0, 1.66);
    assert!(resting.distance(hinge_in_world(&mut w).1) < 0.001);
}

#[path = "crossing/footfalls.rs"]
mod footfalls;

#[path = "crossing/cost.rs"]
mod cost;

#[path = "crossing/grip.rs"]
mod grip;

#[path = "crossing/visibility.rs"]
mod visibility;

#[path = "crossing/audio.rs"]
mod audio;

#[test]
fn the_lid_grazes_the_wheel_before_the_great_lamp_wakes() {
    fn spots(w: &mut Walk) -> usize {
        let world = w.app.world_mut();
        let count = world
            .query::<(&Name, &Sprite)>()
            .iter(world)
            .filter(|(n, s)| n.as_str().ends_with("rim hole spot") && s.visible)
            .count();
        let lamp = world
            .query::<(Entity, &Name)>()
            .iter(world)
            .find(|(_, n)| n.as_str() == "Great bowl glow")
            .expect("glow")
            .0;
        assert!(world.get::<PointLight>(lamp).is_none());
        count
    }
    let mut w = arrive_at_overlook(|_, _| {});
    w.walk(2.5, -9.4);
    w.aim(-std::f32::consts::FRAC_PI_2, 0.0);
    w.key(KeyCode::W, true);
    let mut most = 0;
    for _ in 0..145 {
        w.wait(1);
        most = most.max(spots(&mut w));
    }
    assert!(
        most >= 2,
        "only {most} of the three apertures reached bronze"
    );
}
