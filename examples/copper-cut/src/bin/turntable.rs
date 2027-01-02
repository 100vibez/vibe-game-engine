//! The car alone, to be turned by hand and looked at from near: the whole of it, a wheel nut
//! or a joint of the door, in the light of the island or under bright bars that show the
//! bumps of a body.
//!
//! `cargo run --release -p copper-cut --no-default-features --bin turntable` opens the
//! window. It reads no gamepad and is built without the library that does. Files of bodies
//! can follow, which a key changes between: `... --bin turntable -- <a.glb> <b.glb>`. They
//! stand on the wheels of the kits (`COPPER_KITS`), or, with `<a.glb>,<folder>`, on those of
//! another folder, which has them by the same names.
//!
//! `... --bin turntable -- frames <folder> [<a.glb> ...]` writes pictures of the same
//! from a list of eyes, without a window. `COPPER_SIZE=1280x720` gives them another size.

use std::path::{Path, PathBuf};

use copper_cut::scenery::{self, Kits};
use vibe_engine::render::HeadlessRenderer;

// Beside this file a module would be taken for a program of its own.
#[path = "turntable/eyes.rs"]
mod eyes;
#[path = "turntable/hand.rs"]
mod hand;
#[path = "turntable/orbit.rs"]
mod orbit;
#[path = "turntable/skin.rs"]
mod skin;
#[path = "turntable/solid.rs"]
mod solid;
#[path = "turntable/stage.rs"]
mod stage;
#[path = "turntable/wheels.rs"]
mod wheels;

use stage::{Body, Stage};

/// The size of a picture, when `COPPER_SIZE` does not give another.
const SIZE: (u32, u32) = (1920, 1080);
/// The frames before a picture is kept, for what gathers over several frames.
const BEFORE: u32 = 60;

fn main() -> Result<(), String> {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn")).init();
    let mut asked: Vec<String> = std::env::args().skip(1).collect();
    let folder = if asked.first().is_some_and(|word| word == "frames") {
        let words: Vec<String> = asked.drain(..asked.len().min(2)).collect();
        let folder = words.get(1).ok_or("name a folder for the pictures")?;
        Some(PathBuf::from(folder))
    } else {
        None
    };
    let kits = Kits::find().ok_or("there is no folder of kits: see unpack-kits.py")?;
    let kits = kits.with_tier("high");
    if asked.is_empty() {
        let own = kits.folder().join(scenery::body_file(&kits));
        asked.push(own.to_string_lossy().into_owned());
    }
    let bodies = asked.iter().map(|one| Body::read(one));
    let bodies = bodies.collect::<Result<Vec<Body>, String>>()?;
    match folder {
        Some(folder) => write_frames(&folder, &kits, bodies),
        None => {
            println!("{}", hand::KEYS);
            hand::open(kits, bodies)
        }
    }
}

/// Writes the frames of the list of eyes.
fn write_frames(folder: &Path, kits: &Kits, bodies: Vec<Body>) -> Result<(), String> {
    std::fs::create_dir_all(folder).map_err(|error| error.to_string())?;
    let (width, height) = size();
    let mut renderer = HeadlessRenderer::new(Stage::scene()?, Stage::config(), width, height)?;
    println!("{}, {width} x {height}", renderer.gpu());
    let mut stage = Stage::build(renderer.world_mut(), kits, bodies)?;
    for frame in eyes::frames(stage.count()) {
        stage.show(renderer.world_mut(), frame.shown);
        let mut view = frame.view;
        view.keep(stage.solid());
        hand::look_from(renderer.world_mut(), &view);
        let picture = renderer.render(BEFORE)?;
        let file = folder.join(&frame.name).with_extension("png");
        picture.save(&file).map_err(|error| error.to_string())?;
        let (eye, counts) = (view.eye(), renderer.frame_counts());
        println!(
            "{}: eye {eye:.2}, {:.2} m from {:.2}, {} triangles",
            frame.name, view.far, view.aim, counts.triangles
        );
    }
    Ok(())
}

/// The size of the pictures.
fn size() -> (u32, u32) {
    let asked = std::env::var("COPPER_SIZE").ok();
    let sides = asked.as_deref().and_then(|text| text.split_once('x'));
    let sides = sides.and_then(|(wide, high)| Some((wide.parse().ok()?, high.parse().ok()?)));
    sides.unwrap_or(SIZE)
}
