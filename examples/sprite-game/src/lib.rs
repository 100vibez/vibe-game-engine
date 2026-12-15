//! Fallen Stars, a small 2D game: a character walks through a meadow and collects stars.
//!
//! The guide `docs/getting-started/a-small-2d-game.md` explains how the parts fit.
//!
//! - The scene, `assets/meadow.vscene`, has what is there once: the camera, the character, the
//!   ground and the two texts. The ground is a layer of a tile map, `assets/meadow.vtiles`.
//! - The map in [`field`] has what stands on the ground: the trees, the bushes and the stars.
//! - [`mode`] is what the game does: the title screen, the meadow, the pause or the end after
//!   the last star. [`menus`] shows the menus of each, with the look of [`pixel_look`].
//! - [`sound`] plays the effects and the music, which `make_sounds.py` made.
//!
//! All systems run in the phase `Update`, one after the other ([`GamePlugin`]).

use vibe_engine::prelude::*;

pub mod camera;
pub mod field;
pub mod hero;
pub mod menus;
pub mod mode;
pub mod pixel_look;
pub mod sound;
pub mod stars;

/// The folder of the scene, the sheets and the pictures, where the crate was built.
pub const ASSETS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/assets");

/// The name of the action that walks.
pub const WALK: &str = "Walk";

/// The whole game.
#[must_use]
pub fn game() -> Game {
    Game::new()
        .title("Fallen Stars")
        .resource(AssetRoot::new(ASSETS))
        .scene(format!("{ASSETS}/meadow.vscene"))
        .render_pipeline_config(render_config())
        .register_component::<hero::Hero>("Hero")
        .plugin(GamePlugin)
}

/// The size of the picture that the game draws, in pixels of its pictures: 20 × 11.25 squares
/// of the field.
pub const VIEW: (u32, u32) = (320, 180);

/// A frame without 3D objects, in which the pictures keep their colours. It is drawn at the
/// size [`VIEW`] and shown as large as whole pixels allow, so that each pixel of the pictures is
/// a square of the same size in any window, with black around it.
#[must_use]
pub fn render_config() -> RenderConfig {
    RenderConfig {
        smoothing: Smoothing::FixedView(FixedView::new(VIEW.0, VIEW.1)),
        ..RenderConfig::for_2d()
    }
}

/// The systems of the game.
pub struct GamePlugin;

impl Plugin for GamePlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(stars::Score::default());
        app.insert_resource(mode::Mode::default());
        app.insert_resource(mode::Round::default());
        app.insert_resource(camera::Drift::default());
        app.insert_resource(pixel_look::PixelSize::default());
        app.insert_resource(menus::QuitAsked::default());
        app.add_startup_system(bind_keys);
        app.add_startup_system(field::grow_field);
        app.add_startup_system(stars::drop_stars);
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
        let meadow = (
            hero::walk,
            hero::hear_the_feet,
            stars::take_stars,
            stars::remove_sparks,
            stars::show_score,
        );
        let after = (
            camera::follow_hero,
            camera::drift_over_the_meadow,
            mode::count_time,
            menus::focus_with_w_and_s,
            menus::hear_the_focus,
            sound::end_effects,
        );
        app.add_system((menus.chain(), meadow.chain(), after.chain()).chain());
    }
}

/// Ends the program when the player pressed Quit on the title screen. `main` adds it; the
/// tests leave it out, and read [`menus::QuitAsked`].
///
/// The engine has no way yet for a game to close its window (issue #945), so this ends the
/// process.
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

/// Binds the keys. Two keys at right angles give a direction of length 1, as one key does.
fn bind_keys(mut actions: ResMut<InputActions>) {
    use vibe_engine::input::ActionBindings;
    use KeyCode::{ArrowDown, ArrowLeft, ArrowRight, ArrowUp, A, D, S, W};

    let walk = ActionBindings::new()
        .with_vector(ArrowUp, ArrowDown, ArrowLeft, ArrowRight)
        .with_vector(W, S, A, D);
    actions.add_action(WALK, walk);
}
