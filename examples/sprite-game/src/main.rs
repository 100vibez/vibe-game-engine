//! Runs the game: `cargo run -p sprite-game`.

fn main() {
    env_logger::init();
    sprite_game::game().plugin(sprite_game::EndOnQuit).run();
}
