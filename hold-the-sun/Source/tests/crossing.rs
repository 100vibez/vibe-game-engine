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
    app: App,
    yaw: f32,
    pitch: f32,
}
impl Walk {
    fn new() -> Self {
        let project =
            Project::open(&Path::new(env!("CARGO_MANIFEST_DIR")).join("..")).expect("project");
        let mut app = game(project).into_app();
        let step = app.world().resource::<FixedTime>().step();
        app.insert_resource(Clock::with_frames_of(step));
        let mut walk = Self {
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
        for _ in 0..360 {
            if (self.feet() - target).with_y(0.0).length() < 0.1 {
                break;
            }
            self.wait(1);
        }
        self.key(KeyCode::W, false);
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

fn walkthrough(mut picture: impl FnMut(&mut Walk, &str)) {
    let mut w = Walk::new();
    picture(&mut w, "01-waking-closed");
    w.press(KeyCode::F);
    w.wait(25);
    picture(&mut w, "02-waking-open");
    w.press(KeyCode::E);
    w.walk(-10.0, 1.66);
    w.walk(-1.0, 1.66);
    w.walk(0.0, 1.78);
    w.press(KeyCode::E);
    w.wait(40);
    assert!(w.play().supports(Vec3::new(0.0, 0.0, -3.9)));
    assert!(!w.play().supports(Vec3::new(0.0, 0.0, -4.2)));
    w.walk(1.90, 0.95);
    w.aim(0.88, -0.43);
    picture(&mut w, "03-shadow-short");
    w.walk(0.0, 1.78);
    w.aim(0.0, -0.37);
    w.press(KeyCode::E);
    w.key(KeyCode::S, true);
    w.wait(35);
    w.key(KeyCode::S, false);
    w.wait(40);
    assert!(
        w.play().supports(Vec3::new(0.0, 0.0, -6.1)),
        "light {:?}",
        w.play().light()
    );
    picture(&mut w, "04-shadow-across");
    w.press(KeyCode::F);
    w.walk(0.88, 1.0);
    w.walk(0.87, 0.0);
    w.walk(0.64, -0.65);
    w.walk(0.45, -3.0);
    w.aim(0.0, -0.3);
    picture(&mut w, "05-crossing-ahead");
    w.aim(0.0, -1.35);
    picture(&mut w, "06-crossing-feet");
    w.aim(0.0, -0.22);
    w.walk(0.45, -6.8);
    assert_eq!(w.play().falls(), 0);
    w.walk(0.5, -9.4);
    w.walk(7.0, -9.4);
    w.aim(-1.47, 0.12);
    picture(&mut w, "07-overlook-closed");
    assert!(!w.play().revealed());
    w.press(KeyCode::F);
    w.wait(25);
    picture(&mut w, "08-overlook-open");
    assert!(w.play().revealed());
}

#[test]
#[ignore = "renders eight 1280 by 720 pictures on a GPU"]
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
    walkthrough(|walk, name| {
        sun.set(walk.app.world().resource::<LivingSun>().look());
        // Render the live world, including the actual player camera and procedural footprint.
        std::mem::swap(walk.app.world_mut(), view.world_mut());
        let world = view.world_mut();
        let comparison = name.starts_with("04-");
        if comparison {
            select_chasm_camera(world, true);
        }
        let image = view.render(8).expect("walkthrough frame");
        if comparison {
            select_chasm_camera(view.world_mut(), false);
        }
        assert!(image.pixels().any(|p| p[0] > 25), "{name} is black");
        std::mem::swap(walk.app.world_mut(), view.world_mut());
        image
            .save(folder.join(format!("{name}.png")))
            .expect("write PNG");
    });
}

/// Keep the same authored view at the pedestal for the short and completed footprint.
fn select_chasm_camera(world: &mut World, comparison: bool) {
    for (name, camera) in world.query::<(&Name, &mut Camera)>().iter_mut(world) {
        let active = match name.as_str() {
            "03 Chasm" => comparison,
            "Player view" => !comparison,
            _ => continue,
        };
        camera.into_inner().is_active = active;
    }
}
