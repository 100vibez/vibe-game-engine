//! What the person who starts a game is told when its first scene or its first world cannot be
//! loaded (REQ-SCENE-002): a panel over the picture, and a line on the error output.
//!
//! The panel is drawn as a menu is, but it is no entity, so the world of the game stays as it
//! is, and it takes no input.

use std::sync::Arc;

use vibe_core::ecs::World;

use crate::open_worlds::Worlds;
use crate::scene::SceneError;
use crate::scenes::Scenes;
use crate::ui::{Menu, MenuLook};

/// The reason why the initial scene of a game is not in the world.
///
/// The engine inserts this resource when the scene given to [`Game::scene`](crate::Game::scene),
/// [`Game::scene_embedded`](crate::Game::scene_embedded) or
/// [`Game::scene_document`](crate::Game::scene_document) cannot be read or spawned. It tries
/// once, before the first system of the game runs, and writes the error to the log once. The
/// game goes on with a world that has no entity of the scene.
///
/// The person is told too: a panel over the picture has the name of the scene and the error,
/// until a scene or a world is loaded. A game that shows something of its own removes this
/// resource, and the panel goes. Without a logger the error is also on the error output.
///
/// It is also the failure of the world given to [`Game::world`](crate::Game::world) (REQ-SCENE-053). The
/// engine inserts it in the frame in which the request [`Worlds::initial`](crate::Worlds::initial)
/// fails, before the systems of the game run: in the first frame without a pack of scenes,
/// and later with one, once the world was read. Nothing of the world is then in the running
/// world.
///
/// # Example
///
/// ```
/// use vibe_engine::ecs::*;
/// use vibe_engine::InitialSceneError;
///
/// fn stop_without_a_scene(failure: OptionalRes<InitialSceneError>) {
///     if let Some(failure) = failure.get() {
///         eprintln!("no scene: {}", failure.error);
///     }
/// }
/// ```
#[derive(Debug)]
pub struct InitialSceneError {
    /// What went wrong. The state of the request [`Scenes::initial`](crate::Scenes::initial), or of
    /// [`Worlds::initial`](crate::Worlds::initial), has the same error.
    pub error: Arc<SceneError>,
}
vibe_core::resource!(InitialSceneError);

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
