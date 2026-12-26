//! REQ-DEMO-016, criteria 4, 6, 8 and 9. Both pictures of a view use
//! the same camera and the same loaded scene on either side of the switch.

use std::ffi::OsStr;
use std::path::Path;
use std::time::{Duration, Instant};

use vibe_demo::{Door, FixedView, PROJECT_FOLDER};
use vibe_engine::core::Transform;
use vibe_engine::ecs::Entity;
use vibe_engine::math::Vec3;
use vibe_engine::physics::ColliderShape;
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::{Camera, Exposure, IndirectLight, LampShadows};
use vibe_engine::scene::{ComponentData, EntityData, EntityIdMap, SceneDocument, SceneSources};

use super::{check, kept, picture, prepare, render_config, shadows, Picture, View, DRAWN};

/// Both rows of shelves, looking towards the Tower exit.
const ARCHIVE_ROOMS: FixedView = FixedView {
    eye: Vec3::new(0.0, 1.65, -20.3),
    target: Vec3::new(0.0, 1.7, -32.0),
};

/// Both plates and the switch beyond their open gate.
const ARCHIVE_LEVER: FixedView = FixedView {
    eye: Vec3::new(0.0, 2.4, -7.2),
    target: Vec3::new(0.0, 1.1, -13.0),
};

const VIEWS: [View; 2] = [
    archive("archive_rooms", ARCHIVE_ROOMS),
    archive("archive_lever", ARCHIVE_LEVER),
];

const fn archive(name: &'static str, fixed: FixedView) -> View {
    View {
        name,
        scene: "Content/Scenes/Archive.vscene",
        eye: fixed.eye,
        target: fixed.target,
    }
}

/// Both boxes have been set down on their plates. The first door is fully
/// open. Only the powered door and the powered lights change between shots.
fn stage(view: &View) -> SceneDocument {
    let root = Path::new(PROJECT_FOLDER);
    let sources = SceneSources::new(move |name| SceneDocument::load(root.join(name)));
    let mut scene = SceneDocument::load(root.join(view.scene))
        .and_then(|scene| scene.without_instances(&sources))
        .expect("Archive");
    for side in ["Left", "Right"] {
        let plate = scene
            .find_entity_by_name(&format!("Plate{side}"))
            .expect("plate");
        let top = plate.transform.position + Vec3::Y * half_height(plate);
        let name = format!("Box{side}");
        let item = scene
            .entities
            .iter_mut()
            .find(|e| e.name == name)
            .expect("box");
        item.transform.position = top + Vec3::Y * half_height(item);
    }
    let gate = scene
        .entities
        .iter_mut()
        .find(|e| e.name == "Gate")
        .expect("gate");
    let travel = offset(gate);
    gate.transform.position += travel;
    scene
}

fn half_height(entity: &EntityData) -> f32 {
    let shape = entity
        .get_component("Collider")
        .expect("collider")
        .get("shape")
        .expect("shape");
    let shape = ComponentData(shape.clone())
        .to_value::<ColliderShape>()
        .expect("valid shape");
    let ColliderShape::Box { half_extents } = shape else {
        panic!("expected box collider")
    };
    half_extents.y * entity.transform.scale.y
}

fn offset(entity: &EntityData) -> Vec3 {
    entity
        .get_component("Door")
        .expect("door")
        .to_value::<Door>()
        .expect("valid door")
        .open_offset
}

struct Archive {
    renderer: HeadlessRenderer,
    lamps: Vec<Entity>,
    door: Entity,
    travel: Vec3,
    lens: Camera,
}

impl Archive {
    fn new(view: &View, size: (u32, u32)) -> Self {
        let config = render_config();
        assert_eq!(config.exposure, Exposure::Fixed);
        assert_eq!(config.indirect_light, IndirectLight::Probes);
        assert_ne!(config.lamp_shadows, LampShadows::None);

        let scene = stage(view);
        let door = scene
            .find_entity_by_name("PowerDoor")
            .expect("powered door");
        let travel = offset(door);
        let door = door.id;
        let lens = scene
            .find_entity_by_name("Camera")
            .expect("camera")
            .get_component("Camera")
            .expect("lens")
            .to_value::<Camera>()
            .expect("valid camera");
        let powered: Vec<_> = scene
            .entities
            .iter()
            .filter(|e| e.has_component("PoweredLight"))
            .map(|e| e.id)
            .collect();
        let mut renderer = prepare(view, scene, size);
        let world = renderer.world_mut();
        let ids = world.resource::<EntityIdMap>();
        let door = ids.get_entity(door).expect("live door");
        let lamps: Vec<_> = powered
            .into_iter()
            .map(|id| ids.get_entity(id).expect("live lamp"))
            .collect();
        assert!(!lamps.is_empty());
        for &lamp in &lamps {
            assert!(world.start_inactive(lamp));
        }
        Self {
            renderer,
            lamps,
            door,
            travel,
            lens,
        }
    }

    /// The state after the last delay and the full travel of the powered door.
    fn power(&mut self) {
        let world = self.renderer.world_mut();
        world
            .get_mut::<Transform>(self.door)
            .expect("door")
            .position += self.travel;
        for &lamp in &self.lamps {
            assert!(world.set_active(lamp, true));
        }
    }

    fn check_maps(&mut self, view: &View, on: bool) {
        let world = self.renderer.world_mut();
        assert!(self
            .lamps
            .iter()
            .all(|&entity| world.is_active(entity) == on));
        let owners = shadows::owners(world, view.eye);
        let powered: Vec<_> = self
            .lamps
            .iter()
            .filter(|lamp| owners.contains(lamp))
            .collect();
        if on {
            assert!(!powered.is_empty() && powered.len() < self.lamps.len());
        } else {
            assert!(powered.is_empty());
        }
        eprintln!("{} powered={on} shadow owners {owners:?}", view.name);
    }

    /// With fixed exposure the temporal history lasts 32 frames. Wait for
    /// the probes to rest, then give that final light the full history.
    fn settle(&mut self, name: &str) {
        let start = Instant::now();
        let renderer = &mut self.renderer;
        let first = renderer.frame_index();
        renderer.run(1).expect("start the view");
        while renderer.probes_rest() != Some(true) {
            assert!(
                renderer.frame_index() - first < 4096,
                "{name} did not settle"
            );
            renderer.run(1).expect("measure indirect light");
        }
        renderer.run(32).expect("settle temporal smoothing");
        assert_eq!(renderer.probes_rest(), Some(true));
        eprintln!(
            "{name} settled in {} frames ({:?})",
            renderer.frame_index() - first,
            start.elapsed()
        );
    }
}

fn names(view: &View) -> [String; 2] {
    ["before", "after"].map(|phase| format!("{}_{phase}", view.name))
}

fn pair(view: &View) -> [Picture; 2] {
    let [before, after] = names(view);
    let mut level = Archive::new(view, DRAWN);
    level.settle(&before);
    level.check_maps(view, false);
    let dark = picture(&mut level.renderer, &before, 1);
    level.power();
    level.settle(&after);
    level.check_maps(view, true);
    let lit = picture(&mut level.renderer, &after, 1);
    if view.name == "archive_rooms" {
        for z in [-23.0, -32.0] {
            let at = Vec3::new(0.0, 0.0, z);
            let before = brightness(view, &level.lens, at, &dark);
            let after = brightness(view, &level.lens, at, &lit);
            assert!(
                after > before + 1.0 / 255.0,
                "floor at {z} changed from {before} to {after}"
            );
        }
    }
    [dark, lit]
}

/// Mean brightness in a patch of the floor at each room centre.
fn brightness(view: &View, camera: &Camera, at: Vec3, image: &Picture) -> f32 {
    let local = super::looking(view.eye, view.target).inverse() * (at - view.eye);
    let projection = camera.projection_matrix(image.width as f32 / image.height as f32);
    let point = projection.project_point3(local);
    let x = (f32::midpoint(1.0, point.x) * image.width as f32) as u32;
    let y = ((1.0 - point.y) * 0.5 * image.height as f32) as u32;
    assert!(x >= 4 && x + 4 < image.width && y >= 2 && y + 2 < image.height);
    let mut total = 0.0;
    for column in (x - 4)..=(x + 4) {
        for row in (y - 2)..=(y + 2) {
            total += image.color(column, row).iter().sum::<f32>();
        }
    }
    total / (9.0 * 5.0 * 3.0)
}

pub(super) fn check_views() -> Vec<String> {
    let mut drawn = Vec::new();
    for view in &VIEWS {
        for (name, image) in names(view).iter().zip(pair(view)) {
            check(name, &image);
            drawn.push(name.clone());
        }
    }
    drawn
}

/// Like the other levels, replace only an explicitly selected reference.
pub(super) fn update(name: &OsStr) -> bool {
    for view in &VIEWS {
        let names = names(view);
        if let Some(index) = names.iter().position(|n| name == OsStr::new(n)) {
            let pictures = pair(view);
            std::fs::write(kept(&names[index]), pictures[index].ppm())
                .expect("write selected reference");
            return true;
        }
    }
    false
}

/// Opt in separately so comparing or updating the reference pictures never
/// starts a timing run: a run that did not ask for the times fails, because a measurement that
/// measured nothing must not pass. The clock includes GPU completion for each frame.
#[test]
#[ignore = "release measurement on an Apple M5 with fetched content"]
fn req_demo_016_measure_archive_frames() -> Result<(), &'static str> {
    if std::env::var("VIBE_MEASURE_ARCHIVE").as_deref() != Ok("1") {
        return Err("nothing was measured: set VIBE_MEASURE_ARCHIVE=1");
    }
    if cfg!(debug_assertions) {
        return Err("use --release");
    }
    for view in &VIEWS {
        let mut level = Archive::new(view, (2560, 1440));
        let gpu = level.renderer.gpu();
        assert!(gpu.contains("Apple M5"), "expected Apple M5, got {gpu}");
        for (i, name) in names(view).iter().enumerate() {
            if i == 1 {
                level.power();
            }
            level.settle(name);
            level.check_maps(view, i == 1);
            let mut times = Vec::with_capacity(300);
            for _ in 0..300 {
                let start = Instant::now();
                level.renderer.run(1).expect("one complete frame");
                times.push(start.elapsed());
            }
            times.sort_unstable();
            let median: Duration = (times[149] + times[150]) / 2;
            eprintln!(
                "{gpu}, {name}, 2560x1440, n=300, median {median:?}, p99 {:?}",
                times[296]
            );
        }
    }
    Ok(())
}
