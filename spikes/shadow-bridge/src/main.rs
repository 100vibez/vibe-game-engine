//! Spike #1263: is it clear and pleasant to make a shadow with a light that you carry, and to
//! walk on it? `cargo run --release -p shadow-bridge`. Throwaway code.

mod bot;
mod capture;
mod play;
mod rooms;
mod shade;
mod shadow;
#[cfg(test)]
mod tests;
mod tuning;

use std::process::ExitCode;

use vibe_engine::core::App;
use vibe_engine::prelude::*;
use vibe_engine::renderer::{Exposure, IndirectLight, LampShadows};

struct ShadowBridge;

impl Plugin for ShadowBridge {
    fn build(&self, app: &mut App) {
        play::start(app.world_mut());
        app.add_system(play::update);
    }
}

fn render_config() -> RenderConfig {
    let mut config = RenderConfig {
        exposure: Exposure::Fixed,
        smoothing: Smoothing::None,
        indirect_light: IndirectLight::SkyOnly,
        lamp_shadows: LampShadows::SharedMaps { resolution: 1024 },
        ..Default::default()
    };
    config.debug.uniform_sky = Some(0.25);
    config
}

fn game() -> Game {
    Game::new()
        .title("Shadow bridge (spike)")
        .window_size(1280, 720)
        .render_pipeline_config(render_config())
        .plugin(ShadowBridge)
}

fn main() -> ExitCode {
    env_logger::init();
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [command, room, file] = &arguments[..] else {
        game().run();
        return ExitCode::SUCCESS;
    };
    let room = room
        .parse::<usize>()
        .ok()
        .filter(|room| (1..=3).contains(room));
    let (true, Some(room)) = (command == "--capture", room) else {
        eprintln!("usage: shadow-bridge [--capture <room 1 to 3> <file.mp4>]");
        return ExitCode::FAILURE;
    };
    match capture::record(room - 1, file) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
