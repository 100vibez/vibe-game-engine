//! The Vibe Editor on egui. It replaces `vibe-editor` when the last panel is ported.

use vibe_editor::window::{run, RunOptions};

fn main() {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info"))
        .format_timestamp(None)
        .init();
    log::info!("Starting Vibe Editor (egui)");

    if let Err(e) = run(RunOptions::default()) {
        log::error!("Editor error: {e}");
        std::process::exit(1);
    }
}
