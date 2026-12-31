//! Of the shadow maps of the sun that are due only because the camera has moved, a frame
//! draws one (REQ-RND-176). Read from the counters: nothing in the scene moves by itself, so
//! a map with draw calls is one that is drawn anew.

use crate::common::*;
use vibe_engine::core::Transform;
use vibe_engine::ecs::Entity;
use vibe_engine::math::{Quat, Vec3};
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::csm::CsmConfig;
use vibe_engine::renderer::{
    DebugSettings, DirectionalLight, Mesh, QualityTier, RenderConfig, SunShadows,
};

/// The way of a camera at 28 m/s in a sixtieth of a second.
const STEP: f32 = 28.0 / 60.0;

fn cascades() -> CsmConfig {
    CsmConfig {
        cascade_resolution: 256,
        ..QualityTier::High.csm_config()
    }
}

/// A camera beside a long row of cubes, so that each map has something to draw everywhere.
struct Drive {
    renderer: HeadlessRenderer,
    place: Vec3,
}

impl Drive {
    fn new() -> Option<Self> {
        let place = Vec3::new(0.0, 2.0, 3.0);
        let mut scene = TestScene::new(place, place - Vec3::Z);
        let down = Vec3::new(0.001, -1.0, 0.0).normalize();
        let mut sun = DirectionalLight::new(down, Vec3::ONE).with_shadows(true);
        sun.shadow_distance = f32::MAX;
        scene.sun(sun);
        for i in -10..60 {
            scene.cube(Vec3::X * 4.0 * i as f32, Vec3::ONE, matte(0.5, 0.5, 0.5));
        }
        let config = RenderConfig {
            sun_shadows: SunShadows::Cascades(cascades()),
            debug: DebugSettings {
                uniform_sky: Some(0.0),
                ..Default::default()
            },
            ..Default::default()
        };
        let renderer = scene.renderer(&config)?;
        Some(Self { renderer, place })
    }

    /// Moves the camera along the row, draws a frame and says which maps it drew.
    fn on(&mut self, way: f32) -> Vec<usize> {
        self.place.x += way;
        self.renderer.move_camera(self.place, Quat::IDENTITY);
        self.renderer.run(1).expect("a frame should render");
        let maps = self.renderer.frame_counts().sun_maps;
        (0..maps.len())
            .filter(|&map| maps[map].draw_calls > 0)
            .collect()
    }

    fn cube_at(&mut self, place: Vec3) -> Entity {
        let of = (
            Transform::from_position(place),
            Mesh::cube(),
            matte(0.5, 0.5, 0.5),
        );
        self.renderer.world_mut().spawn(of)
    }
}

/// Criteria 1 and 2: on a way on which two maps fall due in one frame, no frame draws two,
/// and all of them are drawn again. The first frame draws all.
#[test]
fn req_rnd_176_a_camera_that_moves_draws_one_map_a_frame() {
    let mut drive = require_gpu!(Drive::new());
    assert_eq!(drive.on(0.0), [0, 1, 2, 3], "the first frame");
    let mut times = [0; 4];
    for frame in 1..=100 {
        let drawn = drive.on(STEP);
        assert!(drawn.len() <= 1, "frame {frame} draws the maps {drawn:?}");
        for map in drawn {
            times[map] += 1;
        }
    }
    // The way of 47 m is so many tenths of the reach of each map.
    println!("the maps were drawn {times:?} times");
    assert!(times[0] >= 40 && times[1] >= 15 && times[2] >= 6 && times[3] >= 2);
}

/// Criterion 3: when something that stands still vanishes, every map that has it is drawn in
/// that frame, also while the camera moves and other maps wait.
#[test]
fn req_rnd_176_a_change_of_what_stands_still_does_not_wait() {
    let mut drive = require_gpu!(Drive::new());
    let cube = drive.cube_at(Vec3::new(4.0, 0.0, 6.0));
    for _ in 0..9 {
        drive.on(STEP);
    }
    drive.renderer.world_mut().despawn(cube);
    assert_eq!(drive.on(STEP), [0, 1, 2, 3]);
}

/// Criterion 3: a camera that jumps to another place has all its maps there at once.
#[test]
fn req_rnd_176_a_camera_that_jumps_has_its_maps_at_once() {
    let mut drive = require_gpu!(Drive::new());
    drive.on(0.0);
    assert_eq!(drive.on(100.0), [0, 1, 2, 3]);
}

/// Criterion 4: a thing that changes in every frame, far away and in the last map alone, does
/// not keep the first map waiting: the camera never gets further from its middle than three
/// tenths of its reach and one step.
#[test]
fn req_rnd_176_a_change_in_every_frame_shuts_no_map_out() {
    let mut drive = require_gpu!(Drive::new());
    drive.on(0.0);
    let reach = cascades().reaches()[0];
    let (mut far, mut most) = (0.0_f32, 0.0_f32);
    let mut cube = None;
    for frame in 0..40 {
        cube = match cube {
            Some(cube) => {
                drive.renderer.world_mut().despawn(cube);
                None
            }
            None => Some(drive.cube_at(Vec3::new(20.0, 0.0, 120.0))),
        };
        let drawn = drive.on(STEP);
        assert!(drawn.contains(&3), "frame {frame} draws {drawn:?}");
        far = if drawn.contains(&0) { 0.0 } else { far + STEP };
        most = most.max(far);
    }
    println!("the camera was {most} m from the middle of the first map, which reaches {reach}");
    assert!(most <= 0.3 * reach, "{most} m of {reach}");
}
