//! What the person who starts a game is told when its first scene or its first world cannot be
//! loaded (REQ-SCENE-002): a panel over the picture, and a line on the error output.
//!
//! The panel is drawn as a menu is, but it is no entity, so the world of the game stays as it
//! is, and it takes no input.

use std::sync::Arc;

use vibe_core::ecs::World;

use crate::game::InitialSceneError;
use crate::open_worlds::Worlds;
use crate::scene::SceneError;
use crate::scenes::Scenes;
use crate::ui::{Menu, MenuLook};

const TITLE: &str = "The game could not load its first scene";
/// The size of the text, in the units of the window size.
const TEXT_SIZE: f32 = 20.0;

/// The panel that says why the first scene is not there.
struct FirstScenePanel(Arc<Menu>);
vibe_core::resource!(FirstScenePanel);

/// Gives the failure of the first scene or world, `name`, to the game as the resource
/// [`InitialSceneError`], and tells it to the person.
pub(crate) fn failed(world: &mut World, name: &str, error: Arc<SceneError>) {
    // With a logger, the line that the caller wrote to the log is there already.
    if !log::log_enabled!(log::Level::Error) {
        eprintln!("{TITLE}, {name}: {error}");
    }
    let look = MenuLook {
        label_size: TEXT_SIZE,
        ..MenuLook::default()
    };
    let panel = Menu::new()
        .with_look(look)
        .with_order(i32::MAX)
        .label(TITLE)
        .label(name)
        .label(error.to_string());
    world.insert_resource(FirstScenePanel(Arc::new(panel)));
    world.insert_resource(InitialSceneError { error });
}

/// The panel, while it is shown: until a scene or a world is loaded, or the game removes
/// [`InitialSceneError`].
pub(crate) fn panel(world: &mut World) -> Option<Arc<Menu>> {
    let panel = world.get_resource::<FirstScenePanel>()?;
    let panel = Arc::clone(&panel.0);
    let is_shown = world.contains_resource::<InitialSceneError>()
        && !world
            .get_resource::<Scenes>()
            .is_some_and(Scenes::has_loaded)
        && !world.get_resource::<Worlds>().is_some_and(Worlds::has_open);
    if !is_shown {
        // It does not come back when that scene is removed again.
        world.remove_resource::<FirstScenePanel>();
        return None;
    }
    Some(panel)
}

#[cfg(test)]
mod tests;
