//! Draws the road from the fixed eyes of the manifest, without a window, and says what a
//! frame costs.
//!
//! `cargo run --release -p copper-cut --bin stills -- <folder> [A B C]` writes one picture
//! for each eye to the folder.

use std::path::Path;
use std::time::Instant;

use copper_cut::scenery::{self, CarView, Eye, Kits};
use vibe_engine::ecs::Entity;
use vibe_engine::prelude::*;
use vibe_engine::render::HeadlessRenderer;
use vibe_engine::renderer::{QualityTier, SunShadows};

/// The size of a picture.
const SIZE: (u32, u32) = (1920, 1080);
/// The frames before a picture is kept, for what gathers over several frames.
const BEFORE: u32 = 90;
/// The frames that are timed.
const TIMED: u32 = 120;

fn main() -> Result<(), String> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn")).init();
    let mut asked = std::env::args().skip(1);
    let folder = asked.next().ok_or("name a folder for the pictures")?;
    let asked: Vec<String> = asked.collect();
    let kits = Kits::find().ok_or("there is no folder of kits: see unpack-kits.py")?;
    let (mut renderer, car) = scene(&kits)?;
    println!("{}, {} x {}", renderer.gpu(), SIZE.0, SIZE.1);
    for (name, eye) in scenery::eyes(&kits)? {
        if asked.is_empty() || asked.contains(&name) {
            // The eye B is the one of the driver.
            let view = if name == "B" {
                CarView::Seat
            } else {
                CarView::Outside
            };
            scenery::show_view(renderer.world_mut(), view);
            draw(&mut renderer, car, &eye, &Path::new(&folder).join(&name))?;
        }
    }
    Ok(())
}

/// The road with its scenery and the car, ready to be drawn.
fn scene(kits: &Kits) -> Result<(HeadlessRenderer, Entity), String> {
    let mut scene = SceneDocument::new("Stills");
    scene.spawn_camera().build();
    let (high, aside) = (16.0_f32.to_radians(), 28.0_f32.to_radians());
    let to_the_sun = Vec3::new(
        high.cos() * aside.sin(),
        high.sin(),
        high.cos() * aside.cos(),
    );
    let sun = DirectionalLight::new(-to_the_sun, Vec3::new(1.0, 0.95, 0.88))
        .with_intensity(2.4)
        .with_shadows(true);
    scene
        .spawn("Sun")
        .component("DirectionalLight", &sun)
        .build();
    let config = RenderConfig {
        sun_shadows: SunShadows::of(QualityTier::Medium),
        ..Default::default()
    };
    let mut renderer = HeadlessRenderer::new(scene, config, SIZE.0, SIZE.1)?;
    let world = renderer.world_mut();
    world.insert_resource(kits.root());
    scenery::place(world, scenery::pieces(kits)?);
    scenery::place_lamp(world, kits)?;
    let car = scenery::place_car(world, kits)?;
    Ok((renderer, car))
}

/// Draws the picture of one eye and prints what its frame costs.
fn draw(renderer: &mut HeadlessRenderer, car: Entity, eye: &Eye, to: &Path) -> Result<(), String> {
    let world = renderer.world_mut();
    if let Some(mut place) = world.get_mut::<Transform>(car) {
        *place = eye.car;
    }
    let mut cameras = world.query::<&mut Camera>();
    for mut camera in cameras.iter_mut(world) {
        *camera = Camera::perspective(eye.view, 0.05, 4000.0);
    }
    renderer.move_camera(eye.camera.position, eye.camera.rotation);
    let file = to.with_extension("png");
    let picture = renderer.render(BEFORE)?;
    picture.save(&file).map_err(|error| error.to_string())?;
    let start = Instant::now();
    renderer.run(TIMED)?;
    let frame = start.elapsed().as_secs_f64() * 1000.0 / f64::from(TIMED);
    let counts = renderer.frame_counts();
    println!(
        "{}: {frame:.2} ms a frame, {} draws, {} triangles",
        file.display(),
        counts.draw_calls,
        counts.triangles
    );
    Ok(())
}
