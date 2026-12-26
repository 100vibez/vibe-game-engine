//! The changes of scene of the demo: Start, the exits, Restart level and Main menu
//! (REQ-DEMO-004, criterion 2; REQ-DEMO-005, criteria 1 to 3).
//!
//! One change runs at a time. While it is pending the demo shows the loading view and
//! ignores every other request, so a second exit contact, a repeated Start or a pause asks
//! for nothing. The change hands over when its scene is loaded; a failed change shows its
//! destination and reason with Retry, Main menu and Quit. Quit during a change drops it.

use std::path::PathBuf;

use vibe_engine::assets::project::Project;
use vibe_engine::assets::{AssetRoot, IdentityName};
use vibe_engine::core::EndRequest;
use vibe_engine::prelude::*;
use vibe_engine::scene::SceneDocument;
use vibe_engine::START_SCENE;

use crate::mode::Mode;

/// What the player is told of the title while it loads.
pub const TITLE: &str = "Menu";

/// The first level, which Start enters.
pub const FIRST_LEVEL: &str = "Scenes/Courtyard.vscene";

/// A scene that the demo changes to.
#[derive(Clone)]
pub struct Destination {
    /// What the player is told: the name of the scene.
    pub name: String,
    /// Where it comes from.
    pub source: SceneSource,
    /// Whether it is the title rather than a level.
    pub title: bool,
}

impl Destination {
    /// The scene of a project by its key in the content folder, such as
    /// `Scenes/Room.vscene`, or the path itself without a project.
    #[must_use]
    pub fn of_key(project: Option<&Project>, key: &str) -> Self {
        let file = project.and_then(|project| project.scene_file(key));
        let file = file.unwrap_or_else(|| PathBuf::from(key));
        let name = file.file_stem().map_or_else(
            || key.to_owned(),
            |stem| stem.to_string_lossy().into_owned(),
        );
        Self {
            name,
            source: SceneSource::File(file),
            title: false,
        }
    }

    /// The scene that a component names as an asset: by its identity, which the engine finds
    /// also after its file moved, or by its path under `root`, such as
    /// `Content/Scenes/Room.vscene`.
    #[must_use]
    pub fn of_asset(root: &AssetRoot, scene: &str) -> Self {
        let path = root.path_of(scene);
        let shown = path.as_ref().map_or(scene, |path| path.as_str());
        let name = std::path::Path::new(shown).file_stem();
        let name = name.map(|stem| stem.to_string_lossy().into_owned());
        let file = match IdentityName::parse(scene) {
            Some(_) => PathBuf::from(scene),
            None => root.file_of(scene).into(),
        };
        Self {
            name: name.unwrap_or_else(|| scene.to_owned()),
            source: SceneSource::File(file),
            title: false,
        }
    }

    /// The title: the start scene of the project, the Courtyard, which the title shows
    /// without its player and exits ([`crate::title`]).
    #[must_use]
    pub fn title(project: Option<&Project>) -> Self {
        let file = project.and_then(Project::start_scene);
        Self {
            name: TITLE.to_owned(),
            source: SceneSource::File(file.unwrap_or_else(|| PathBuf::from(FIRST_LEVEL))),
            title: true,
        }
    }
}

/// A change that did not load: where it went and why.
#[derive(Clone)]
pub struct Failure {
    /// The destination, which Retry asks for again.
    pub destination: Destination,
    /// The reason, as the engine gave it.
    pub reason: String,
}

/// The change of scene under way, the level being played and the last failure. A resource.
#[derive(Default)]
pub struct SceneChanges {
    pending: Option<(SceneRequest, Destination)>,
    level: Option<Destination>,
    failure: Option<Failure>,
    on_title: bool,
}
vibe_engine::resource!(SceneChanges);

impl SceneChanges {
    /// The changes of a game whose first level, for a direct start, is `level`. Without a
    /// level the game starts on its title.
    #[must_use]
    pub fn starting_in(level: Option<Destination>) -> Self {
        Self {
            on_title: level.is_none(),
            level,
            ..Self::default()
        }
    }

    /// Whether the start scene is shown as the title rather than played.
    #[must_use]
    pub fn starts_on_title(&self) -> bool {
        self.on_title
    }

    /// Asks for a change to `destination`, unless one is pending. Gives the request of the
    /// change, or `None` when it was ignored.
    pub fn request(
        &mut self,
        destination: Destination,
        scenes: &mut Scenes,
        mode: &mut Mode,
    ) -> Option<SceneRequest> {
        if self.pending.is_some() {
            return None;
        }
        log::info!("Changing to {}", destination.name);
        let request = scenes.change_to_in_background(destination.source.clone());
        self.pending = Some((request, destination));
        self.failure = None;
        *mode = Mode::Loading;
        Some(request)
    }

    /// Asks again for the level being played, as it was when it was entered.
    pub fn restart(&mut self, scenes: &mut Scenes, mode: &mut Mode) -> Option<SceneRequest> {
        let level = self.level.clone()?;
        self.request(level, scenes, mode)
    }

    /// Drops the pending change: what of it is in the world is removed, and a late result
    /// changes nothing.
    pub fn cancel(&mut self, scenes: &mut Scenes) {
        if let Some((request, _)) = self.pending.take() {
            scenes.remove(request);
        }
    }

    /// The pending change, if there is one.
    #[must_use]
    pub fn pending(&self) -> Option<&Destination> {
        self.pending.as_ref().map(|(_, destination)| destination)
    }

    /// The request of the pending change, if there is one.
    pub(crate) fn pending_request(&self) -> Option<SceneRequest> {
        self.pending.as_ref().map(|(request, _)| *request)
    }

    /// The level being played, which Restart level asks for again.
    #[must_use]
    pub fn level(&self) -> Option<&Destination> {
        self.level.as_ref()
    }

    /// The change that failed last, while its message is shown.
    #[must_use]
    pub fn failure(&self) -> Option<&Failure> {
        self.failure.as_ref()
    }

    /// Notes what became of the pending change: the mode of its scene when it is loaded,
    /// [`Mode::Failed`] when it failed.
    fn follow(&mut self, scenes: &Scenes, mode: &mut Mode) {
        let Some((request, destination)) = &self.pending else {
            return;
        };
        match scenes.state(*request) {
            SceneState::Loaded(_) => {
                *mode = if destination.title {
                    Mode::Title
                } else {
                    self.level = Some(destination.clone());
                    Mode::Playing
                };
                self.pending = None;
            }
            SceneState::Failed(error) => {
                let destination = destination.clone();
                let reason = error.to_string();
                log::error!("Cannot change to {}: {reason}", destination.name);
                self.failure = Some(Failure {
                    destination,
                    reason,
                });
                self.pending = None;
                *mode = Mode::Failed;
            }
            SceneState::Removed => {
                self.pending = None;
            }
            SceneState::Waiting | SceneState::Loading | SceneState::Removing(_) => {}
        }
    }
}

/// The level of a direct start: the scene of `VIBE_START_SCENE` as it was at launch. Without
/// it the demo starts on its title.
#[must_use]
pub fn direct_start() -> Option<Destination> {
    start_scene(std::env::var_os(START_SCENE))
}

/// The level of a direct start from the path that `VIBE_START_SCENE` gives, if it gives
/// one: the scene is read now, so that Restart level gives it as it was at launch.
#[must_use]
pub fn start_scene(path: Option<std::ffi::OsString>) -> Option<Destination> {
    let path = PathBuf::from(path.filter(|path| !path.is_empty())?);
    let name = path
        .file_stem()
        .map_or_else(String::new, |stem| stem.to_string_lossy().into_owned());
    let source = match SceneDocument::load(&path) {
        Ok(document) => SceneSource::Document(document),
        Err(_) => SceneSource::File(path),
    };
    Some(Destination {
        name,
        source,
        title: false,
    })
}

/// Follows the pending change, first in the frame's `Update`.
pub(crate) fn follow_changes(
    scenes: Res<Scenes>,
    mut changes: ResMut<SceneChanges>,
    mut mode: ResMut<Mode>,
) {
    let mut next = *mode;
    changes.follow(&scenes, &mut next);
    if next != *mode {
        *mode = next;
    }
}

/// Ends the game: drops a pending change first, so a stalled read does not hold it up.
pub(crate) fn quit(changes: &mut SceneChanges, scenes: &mut Scenes, end: &mut EndRequest) {
    changes.cancel(scenes);
    end.ask();
}
