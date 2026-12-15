//! Fallen Stars, a small 2D game: a character walks through a meadow and collects stars.
//!
//! The guide `docs/getting-started/a-small-2d-game.md` explains how the parts fit.
//!
//! - The scene, `assets/meadow.vscene`, has what is there once: the camera, the character, the
//!   ground and the two texts. The ground is a layer of a tile map, `assets/meadow.vtiles`.
//! - The map in [`field`] has what stands on the ground: the trees, the bushes and the stars.
//!
//! All systems run in the phase `Update`, one after the other ([`GamePlugin`]).

use vibe_engine::prelude::*;

pub mod camera;
pub mod field;
pub mod hero;
pub mod stars;

/// The folder of the scene, the sheets and the pictures, where the crate was built.
pub const ASSETS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/assets");

/// The name of the action that walks.
pub const WALK: &str = "Walk";

/// The name of the action that starts the game again.
pub const START_AGAIN: &str = "Start again";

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
        app.add_startup_system(bind_keys);
        app.add_startup_system(field::grow_field);
        app.add_startup_system(stars::drop_stars);
        app.add_system(
            (
                stars::start_again,
                hero::walk,
                stars::take_stars,
                stars::remove_sparks,
                stars::show_score,
                camera::follow_hero,
            )
                .chain(),
        );
    }
}

/// Binds the keys. Two keys at right angles give a direction of length 1, as one key does.
fn bind_keys(mut actions: ResMut<InputActions>) {
    use vibe_engine::input::ActionBindings;
    use KeyCode::{ArrowDown, ArrowLeft, ArrowRight, ArrowUp, Enter, NumpadEnter, A, D, S, W};

    let walk = ActionBindings::new()
        .with_vector(ArrowUp, ArrowDown, ArrowLeft, ArrowRight)
        .with_vector(W, S, A, D);
    actions.add_action(WALK, walk);
    let start_again = ActionBindings::new().with_key(Enter).with_key(NumpadEnter);
    actions.add_action(START_AGAIN, start_again);
}
