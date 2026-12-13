//! A game started by the editor opens the scene that the editor wrote, in place of its
//! start scene (REQ-ASSET-023, ADR-0033).

use std::ffi::OsString;
use std::path::PathBuf;

use super::{Game, SceneSource};

/// The environment variable that names a scene file which the game opens in place of its
/// initial scene: the editor sets it for Play, to the open scene that it wrote into the
/// project's `.vibe/` folder.
pub const START_SCENE: &str = "VIBE_START_SCENE";

impl Game {
    /// Makes the scene file `value` the initial scene, when it is a path that is not empty.
    /// [`Game::into_app`] calls it with [`START_SCENE`], after everything that the game
    /// set, so it wins over [`Game::project`] and [`Game::scene`].
    pub(super) fn start_scene_from(&mut self, value: Option<OsString>) {
        let Some(path) = value.filter(|path| !path.is_empty()) else {
            return;
        };
        let path = PathBuf::from(path);
        log::info!("Starting on the scene {} ({START_SCENE})", path.display());
        self.initial_scene = Some(SceneSource::File(path));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::SceneDocument;

    /// Writes a scene named `name` into `folder`, and gives its path.
    fn scene_file(folder: &std::path::Path, name: &str) -> PathBuf {
        let mut scene = SceneDocument::new(name);
        scene.create_entity(format!("{name} entity"));
        let file = folder.join(format!("{name}.vscene"));
        scene.save(&file).expect("the scene is written");
        file
    }

    /// The name of the scene in the world after the first update of the game.
    fn started_scene(mut game: Game, value: Option<OsString>) -> String {
        game.start_scene_from(value);
        let mut app = game.into_app();
        app.update();
        let world = app.world();
        let scene = world.get_resource::<SceneDocument>().expect("a scene");
        scene.name.clone()
    }

    #[test]
    fn req_asset_023_the_named_scene_is_opened_in_place_of_the_initial_one() {
        let dir = std::env::temp_dir().join(format!("vibe-start-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).expect("a folder");
        let start = scene_file(&dir, "Start");
        let played = scene_file(&dir, "Played");

        let game = || Game::new().scene(&start);
        assert_eq!(started_scene(game(), None), "Start");
        assert_eq!(started_scene(game(), Some(OsString::new())), "Start");
        assert_eq!(
            started_scene(game(), Some(played.clone().into_os_string())),
            "Played"
        );
        // A game with no initial scene of its own starts on it too.
        let value = Some(played.into_os_string());
        assert_eq!(started_scene(Game::new(), value), "Played");
        let _ = std::fs::remove_dir_all(dir);
    }
}
