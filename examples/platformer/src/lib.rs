//! A small platformer in pixel art: a character runs and jumps over a level of tiles, with
//! physics in 2D.
//!
//! - The scene, `assets/level.vscene`, has the four layers of the tile map: the clouds, the
//!   ground, the planks and the plants, from the files in `assets/level/`. The ground and the
//!   planks have `TileColliders`, so the engine makes their colliders; those of the planks
//!   are solid only from above.
//! - [`level`] lets the character in when the tiles of the ground are loaded.
//! - [`player`] is the character: a character of `vibe-physics-2d` that runs, jumps and drops
//!   through the planks, and a sprite that plays the list of frames of what it does.
//! - [`camera`] follows the character, and stops at the edges of the level.
//! - [`mode`] is what the game does: the title screen, the level, the pause or the end after
//!   the flag. [`menus`] shows the menus of each, with the look of [`pixel_look`].
//! - [`sound`] plays the effects and the music, which `make_sounds.py` made.
//!
//! All systems of the game run in the phase `Update`, one after the other ([`GamePlugin`]).
//! The physics runs before them, in the phase `FixedStep`.

use vibe_engine::prelude::*;
use vibe_engine::TileCollidersPlugin;
use vibe_physics_2d as physics;

pub mod camera;
pub mod level;
pub mod menus;
pub mod mode;
pub mod pixel_look;
pub mod player;
pub mod sound;

/// The folder of the scene, the sheets, the pictures and the tiles, where the crate was built.
pub const ASSETS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/assets");

/// The name of the action that runs: -1 to the left, 1 to the right.
pub const RUN: &str = "Run";

/// The name of the action that jumps.
pub const JUMP: &str = "Jump";

/// The name of the action that, held while the character jumps, drops it through the planks.
pub const DOWN: &str = "Down";

/// The size of the picture that the game draws, in pixels of its pictures: 30 × 16.875 tiles.
/// A window of 1920 × 1080 shows each of its pixels as a square of 4 × 4 pixels.
pub const VIEW: (u32, u32) = (480, 270);

/// Pixels of the pictures in a unit of the world. A tile is one unit.
pub const PIXELS_PER_UNIT: f32 = 16.0;

/// How fast things fall faster, in units of the world in a second squared. It is three times
/// that on the earth, so that a jump is short and sharp.
pub const GRAVITY: f32 = 30.0;

/// The colour of the sky, behind everything.
const SKY: [u8; 3] = [0x73, 0xbe, 0xff];

/// The whole game.
#[must_use]
pub fn game() -> Game {
    let gravity = physics::PhysicsConfig::default().with_gravity(Vec2::new(0.0, -GRAVITY));
    Game::new()
        .title("Platformer")
        .resource(AssetRoot::new(ASSETS))
        .register_physics_2d()
        .scene(format!("{ASSETS}/level.vscene"))
        .render_pipeline_config(render_config())
        .plugin(physics::PhysicsPluginWithConfig::new(gravity))
        .plugin(TileCollidersPlugin)
        .plugin(GamePlugin)
}

/// A frame without 3D objects, in which the pictures keep their colours. It is drawn at the
/// size [`VIEW`] and shown as large as whole pixels allow, so that each pixel of the pictures
/// is a square of the same size in any window, with black around it.
#[must_use]
pub fn render_config() -> RenderConfig {
    let mut config = RenderConfig {
        smoothing: Smoothing::FixedView(FixedView::new(VIEW.0, VIEW.1)),
        ..RenderConfig::for_2d()
    };
    config.background = SKY;
    config
}

/// The systems of the game.
pub struct GamePlugin;

impl Plugin for GamePlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(mode::Mode::default());
        app.insert_resource(mode::Round::default());
        app.insert_resource(camera::Drift::default());
        app.insert_resource(pixel_look::PixelSize::default());
        app.insert_resource(menus::QuitAsked::default());
        app.add_startup_system(bind_keys);
        app.add_startup_system(camera::spawn_camera);
        app.add_startup_system(menus::spawn_menus);
        app.add_startup_system(sound::hold_sounds);
        let menus = (
            pixel_look::fit_to_screen,
            menus::act_on_buttons,
            menus::pause_on_escape,
            menus::show_menus,
            mode::hold_still,
            sound::play_music,
        );
        let level = (
            level::let_player_in,
            player::run_and_jump,
            player::start_again_after_a_fall,
            player::reach_the_flag,
            player::sounds_of_the_feet,
            player::choose_frames,
        );
        let after = (
            camera::follow_player,
            camera::drift_over_the_level,
            mode::count_time,
            menus::focus_with_w_and_s,
            menus::hear_the_focus,
            sound::end_effects,
        );
        app.add_system((menus.chain(), level.chain(), after.chain()).chain());
    }
}

/// Ends the program when the player pressed Quit on the title screen. `main` adds it; the
/// tests leave it out, and read [`menus::QuitAsked`].
///
/// The engine has no way yet for a game to close its window, so this ends the process.
pub struct EndOnQuit;

impl Plugin for EndOnQuit {
    fn build(&self, app: &mut App) {
        app.add_system(end_on_quit.after(sound::end_effects));
    }
}

fn end_on_quit(quit: Res<menus::QuitAsked>) {
    if quit.0 {
        std::process::exit(0);
    }
}

/// Binds the keys: the arrows, or A, D, W and S, or the space bar to jump.
fn bind_keys(mut actions: ResMut<InputActions>) {
    use vibe_engine::input::ActionBindings;
    use KeyCode::{ArrowDown, ArrowLeft, ArrowRight, ArrowUp, Space, A, D, S, W};

    let run = ActionBindings::new()
        .with_axis(ArrowLeft, ArrowRight)
        .with_axis(A, D);
    actions.add_action(RUN, run);
    let jump = ActionBindings::new()
        .with_key(Space)
        .with_key(ArrowUp)
        .with_key(W);
    actions.add_action(JUMP, jump);
    let down = ActionBindings::new().with_key(ArrowDown).with_key(S);
    actions.add_action(DOWN, down);
}
