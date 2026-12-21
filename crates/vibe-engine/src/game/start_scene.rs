//! A game started by the editor opens the scene that the editor wrote, in place of its
//! start scene (REQ-ASSET-023, ADR-0033).

use std::ffi::OsString;
use std::path::PathBuf;

use super::{Game, SceneSource, Start};
use crate::scene::SceneDocument;

/// The environment variable that names a scene file which the game opens in place of its
/// initial scene: the editor sets it for Play, to the open scene that it wrote into the
/// project's `.vibe/` folder.
///
/// Every game made with [`Game`] honours it, in every build, as it does
/// [`WRITE_COMPONENT_TYPES`](super::WRITE_COMPONENT_TYPES). The file is read from the disk,
/// also by a game that reads its scenes from a pack ([`Game::scene_pack`]). A program that
/// the game starts inherits the variable; a game that starts another game removes it from
/// that program's environment.
pub const START_SCENE: &str = "VIBE_START_SCENE";

impl Game {
    /// Makes the scene file `value` the initial scene, when it is a path that is not empty.
    /// [`Game::into_app`] calls it with [`START_SCENE`], after everything that the game
    /// set, so it wins over [`Game::project`] and [`Game::scene`].
    ///
    /// The file is read here, so that a pack of scenes does not take its place. A file
    /// that cannot be read is left to the initial scene to report, as
    /// [`InitialSceneError`](super::InitialSceneError).
    pub(super) fn start_scene_from(&mut self, value: Option<OsString>) {
        let Some(path) = value.filter(|path| !path.is_empty()) else {
            return;
        };
        let path = PathBuf::from(path);
        log::info!("Starting on the scene {} ({START_SCENE})", path.display());
        let source = match SceneDocument::load(&path) {
            Ok(document) => SceneSource::Document(document),
            Err(_) => SceneSource::File(path),
        };
        self.start = Some(Start::Scene(source));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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

    #[test]
    fn req_asset_023_the_named_scene_is_read_from_the_disk_with_a_pack_of_scenes() {
        let dir = std::env::temp_dir().join(format!("vibe-start-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).expect("a folder");
        let played = scene_file(&dir, "Played");
        // A pack that cannot be opened: every scene named by a path would fail.
        let game = Game::new().scene_pack(dir.join("none.vpack"), dir.join("none.vidx"));
        let value = Some(played.into_os_string());
        assert_eq!(started_scene(game, value), "Played");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// REQ-SCENE-053, criterion 7: with the scene of the editor, a game that names a world
    /// starts on that scene and opens no world.
    #[test]
    fn req_scene_053_the_scene_of_the_editor_opens_no_world() {
        let dir = std::env::temp_dir().join(format!("vibe-start-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).expect("a folder");
        let played = scene_file(&dir, "Played");
        let mut game = Game::new().world("worlds/town.vscene");
        game.start_scene_from(Some(played.into_os_string()));
        let mut app = game.into_app();
        app.update();

        let worlds = app.world().resource::<crate::Worlds>();
        assert_eq!(worlds.initial(), None);
        let scene = app
            .world()
            .get_resource::<SceneDocument>()
            .expect("a scene");
        assert_eq!(scene.name, "Played");
        let _ = std::fs::remove_dir_all(dir);
    }
}
