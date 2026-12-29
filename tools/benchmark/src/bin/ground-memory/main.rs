//! Measures what the colliders of a terrain cost in memory, and compares its finest posts
//! with every second one of them: the heights, and a kart that coasts over both
//! (REQ-PHYS-046).
//!
//! `ground-memory <folder of the terrain> [--drive=<x>,<z>,<to x>,<to z>,<m/s>]`
//!
//! Every figure goes to the standard output. The bytes are those that the program has
//! taken and not given back, counted by its allocator.

#[path = "../../../../../crates/vibe-engine/tests/world_memory/counted.rs"]
mod counted;
mod drive;
mod posts;

use std::path::Path;
use std::process::ExitCode;
use std::time::Instant;

use vibe_engine::assets::terrain::Terrain as TerrainFiles;
use vibe_engine::core::{App, CorePlugin, Transform};
use vibe_engine::ecs::Entity;
use vibe_engine::physics::prelude::Collider;
use vibe_engine::{Terrain, TerrainPlugin};

#[global_allocator]
static COUNTED: counted::Counted = counted::Counted;

fn megabytes(bytes: usize) -> f64 {
    bytes as f64 / 1e6
}

/// The colliders that the engine makes of the terrain: what they hold, by taking them away.
fn of_the_engine(folder: &str) {
    let mut app = App::new();
    app.add_plugin(CorePlugin);
    app.add_plugin(TerrainPlugin);
    app.update();
    let before = counted::in_use();
    counted::count_the_most_from_now();
    let start = Instant::now();
    app.world_mut()
        .spawn((Transform::IDENTITY, Terrain::new(folder)));
    app.update();
    let read = start.elapsed();
    let (with, most) = (counted::in_use(), counted::most());
    let world = app.world_mut();
    let mut query = world.query::<(Entity, &Collider)>();
    let grounds: Vec<Entity> = query.iter(world).map(|(entity, _)| entity).collect();
    for ground in &grounds {
        world.despawn(*ground);
    }
    let without = counted::in_use();
    println!(
        "the engine: read and made in {:.0} ms; {} colliders hold {:.1} MB; the terrain without them {:.1} MB; at most {:.1} MB while it was made",
        read.as_secs_f64() * 1000.0,
        grounds.len(),
        megabytes(with - without),
        megabytes(without - before),
        megabytes(most - before),
    );
}

fn run(arguments: &[String]) -> Result<(), String> {
    let [folder, options @ ..] = arguments else {
        return Err("usage: ground-memory <terrain folder> [--drive=x,z,to x,to z,m/s]".into());
    };
    of_the_engine(folder);
    let files = TerrainFiles::read(Path::new(folder)).map_err(|err| err.to_string())?;
    let fine = posts::Posts::finest(&files).ok_or("the terrain has no tiles")?;
    drop(files);
    let thin = fine.every_second();
    println!(
        "the finest level: {} by {} posts {} m apart; with every second post {} by {}",
        fine.count[0], fine.count[1], fine.spacing, thin.count[0], thin.count[1]
    );
    println!("{}", fine.left_out());
    for option in options {
        let text = option
            .strip_prefix("--drive=")
            .ok_or_else(|| format!("unknown option {option}"))?;
        let route = drive::Route::read(text)?;
        let driven = [drive::over(&fine, &route), drive::over(&thin, &route)];
        drive::compare(&driven);
    }
    Ok(())
}

fn main() -> ExitCode {
    match run(&std::env::args().skip(1).collect::<Vec<_>>()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("error: {err}");
            ExitCode::FAILURE
        }
    }
}
