//! Drive the copper two-seater down Fern Weir: arrow keys or W A S D. C and V change the
//! view, R puts the car back on the road, Backspace takes it to the start, Escape pauses, P
//! lets the program drive, and H takes the speed off the screen. The road is the pack beside
//! this program ([`copper_cut::pack`]); `COPPER_ROUTE=first` opens the old 420 m.

use std::path::Path;

use copper_cut::{film, look, pack, proof, route, scenery};
use vibe_engine::prelude::*;
use vibe_engine::renderer::Smoothing;

/// Chooses the road before anything is read. The measured drive and the film of the first
/// road are of that road, unless another is named.
fn choose_the_road() -> Result<(), String> {
    let named = std::env::var_os(route::FOLDER);
    let of_the_first = named.is_none() && (proof::is_asked() || film::is_asked());
    let named = of_the_first.then(|| pack::FIRST.into()).or(named);
    let kits = scenery::kits_place();
    let road = pack::chosen(named.as_deref(), Path::new(pack::PLACE), &kits)?;
    route::choose(road);
    Ok(())
}

fn main() {
    // The input says which gamepad it found, and the library what went wrong with one.
    let levels = "error,copper_cut=info,vibe_input=info,gilrs=warn";
    let levels = env_logger::Env::default().default_filter_or(levels);
    env_logger::Builder::from_env(levels).init();
    if let Err(line) = choose_the_road() {
        eprintln!("{line}");
        std::process::exit(1);
    }
    let mut scene = SceneDocument::new("The Copper Cut");
    scene
        .spawn_camera()
        .position(0.0, 3.0, -8.0)
        .looking_at(Vec3::ZERO)
        .build();
    // The sun, the sky and the air of the morning.
    look::dress(&mut scene);
    // A film is smaller than the window of a person: its pictures are kept.
    let (width, height) = if film::is_asked() {
        (1280, 720)
    } else {
        (1600, 900)
    };
    let mut config = look::render_config();
    // For a film: another smoothing of edges than that of the look.
    match std::env::var("COPPER_FILM_SMOOTHING").as_deref() {
        Ok("fast") => config.smoothing = Smoothing::Fast(Default::default()),
        Ok("none") => config.smoothing = Smoothing::None,
        _ => {}
    }
    Game::new()
        .title("The Copper Cut")
        .window_size(width, height)
        .scene_document(scene)
        .render_pipeline_config(config)
        .plugin(copper_cut::game::CopperCutPlugin)
        .plugin(copper_cut::sound::CarSoundPlugin)
        .plugin(copper_cut::proof::ProofPlugin)
        .run();
}
