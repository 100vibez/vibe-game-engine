//! Runs the game: `cargo run -p platformer`.

fn main() {
    env_logger::init();
    platformer::game().run();
}
