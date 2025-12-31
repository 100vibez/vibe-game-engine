//! Vibe Editor - Visual scene editor for Vibe Game Engine.

mod app;
mod entity_renderer;
mod grid;
mod picking;
mod state;
mod viewport;

use app::EditorApp;

fn main() {
    // Initialize logging
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info"))
        .format_timestamp(None)
        .init();

    log::info!("Starting Vibe Editor");

    // Run the editor
    if let Err(e) = EditorApp::run() {
        log::error!("Editor error: {}", e);
        std::process::exit(1);
    }
}
