//! The editor's state and its operations, with no window and no GPU device.
//!
//! [`EditorSession`] owns everything the editor knows: the open scenes with their selection
//! and undo history, the viewport camera, the play state with the program of the game, the
//! loaded project and the preferences. Every user action that changes that state is a method here.
//!
//! The interface ([`crate::shell`]) calls these methods and draws the state in its next frame.
//! It reads [`EditorSession::take_notices`] to show messages in the console,
//! [`EditorSession::tasks`] for the long work in the status bar and
//! [`EditorSession::open_toasts`] for the toasts.

mod activity;
mod asset_root;
mod autosave;
mod autosave_round;
mod background_build;
mod build;
mod clipboard;
mod collider_preview;
mod component_types;
mod components;
mod content_watch;
mod duplicate;
mod entities;
mod environment;
mod game;
mod game_notices;
mod game_outline;
mod game_sight;
mod game_start;
mod import;
mod jobs;
mod live_edits;
pub mod move_asset;
mod new_folder;
mod no_game;
mod open_scenes;
mod opening;
mod outline;
mod picture;
pub(crate) use collider_preview::WireStatus;
mod play;
mod play_camera;
mod project;
mod rendering;
mod save;
mod saving;
mod scene_views;
mod scenes;
mod shared_identity;
mod surface;
mod task_toasts;
mod tasks;
mod toasts;
mod two_d;
mod types_record;
mod values;
mod view_flags;
mod view_mode;
pub(crate) use surface::Alignment;
mod viewport;
mod viewport_game;
mod work;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use vibe_assets::AssetRegistry;
use vibe_scene::ComponentTypes;

use crate::preferences::EditorPreferences;
use crate::project::ProjectState;
use crate::recent_projects::RecentProjectsManager;
use crate::scene::SceneManager;
use crate::shapes::Shapes;
use crate::viewport::OrbitCamera;

pub use crate::gizmo::{GizmoMode, GizmoSpace, Snapping};
pub use activity::{Outcome, Progress, Stage, Task, TaskEnd, Units};
pub(crate) use asset_root::guid_of;
pub use autosave::{autosave_path, RecoverableScene};
pub use autosave_round::{autosave_writing_path, AutosaveDisk};
pub use background_build::{BuildWaker, BACKGROUND_BUILD, BUILD_QUIET_TIME};
pub(crate) use component_types::engine_registry;
pub use components::NewComponent;
pub use entities::NewEntity;
pub use environment::{
    angles_of_direction, direction_from_angles, world_rotation, SceneEnvironment, SceneSetting,
    ENVIRONMENT_ENTITY, NEW_FOG_DENSITY,
};
pub use game::PLAY_FOLDER;
pub use import::Imported;
pub use live_edits::UNDO_PLAY_CHANGES;
pub use open_scenes::{open_scenes_file, OPEN_SCENES_FILE};
pub(crate) use picture::{Lineage, Look, Visible};
pub use picture::{PictureReport, UnreadableFile};
pub use play::{PlayState, SavedPlayState};
pub use project::{ProjectTemplate, NEW_PROJECT_START_SCENE};
pub use rendering::{viewport_config, RenderSource};
pub(crate) use saving::replace_text;
pub use scenes::{SaveOutcome, UnsavedScene};
pub(crate) use tasks::clock;
pub use tasks::{Share, TaskId, TaskStatus, QUIET_TIME};
pub use toasts::{PostedToast, Toast, ToastId, ToastLevel, ToastLink, TOAST_LIFE};
pub use two_d::{VIEW_2D, VIEW_KEY};
pub use view_mode::ViewMode;

/// How important a [`Notice`] is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoticeLevel {
    /// Something happened as asked.
    Info,
    /// The action was not carried out, or only in part.
    Warn,
    /// The action failed.
    Error,
}

/// A message for the user produced by an operation of the session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    /// How important the message is.
    pub level: NoticeLevel,
    /// The text to show.
    pub message: String,
}

impl Notice {
    /// Whether the notice is a line that a program of the game wrote, such as Cargo's
    /// `Compiling` lines, rather than a message of the editor.
    #[must_use]
    pub fn is_program_output(&self) -> bool {
        self.message.starts_with(game_notices::PROGRAM_OUTPUT)
    }
}

/// The editor's state and its operations.
pub struct EditorSession {
    /// The open scenes, each with its selection and undo history.
    pub scenes: SceneManager,
    /// The camera of the viewport, that of the mode of the active scene (REQ-EDITOR-148).
    pub camera: OrbitCamera,
    /// The saved views of the current project.
    scene_views: scene_views::SceneViews,
    /// The active transform tool.
    pub gizmo_mode: GizmoMode,
    pub(crate) alignment: Alignment,
    /// Whether the handles of the gizmo follow the world or the entity.
    pub gizmo_space: GizmoSpace,
    /// Whether the viewport draws the grid. It is not saved.
    pub show_grid: bool,
    /// Whether the transform tools snap, and their steps (REQ-EDITOR-141). Not saved.
    pub snapping: Snapping,
    /// What the picture of the viewport shows (REQ-EDITOR-145). Not saved.
    pub view_mode: ViewMode,
    /// Whether the viewport shows its statistics (REQ-EDITOR-146). Not saved.
    pub show_stats: bool,
    /// The preferences, saved to [`EditorSession::preferences_path`].
    pub preferences: EditorPreferences,
    /// The loaded project, if any.
    pub project: Option<ProjectState>,
    /// Where the assets of the scenes are found, see [`EditorSession::asset_root`].
    asset_root: asset_root::SessionRoot,
    /// The assets of the loaded project.
    pub asset_registry: Option<AssetRegistry>,
    /// The recently opened projects.
    pub recent_projects: RecentProjectsManager,
    /// The asset selected in the asset browser. Selecting entities clears it, and
    /// [`EditorSession::select_asset`] clears the entity selection.
    pub selected_asset_path: Option<PathBuf>,
    /// A completed scene save can change any scene picture through nested scenes.
    pub(crate) scene_saves: u64,
    pub(crate) project_generation: u64,
    /// The component types that the editor knows, see [`EditorSession::component_types`].
    component_types: ComponentTypes,
    play_state: PlayState,
    saved_play_state: Option<SavedPlayState>,
    /// The edits of the scene during a Play in the Viewport, and those that Stop kept.
    live_edits: live_edits::LiveEdits,
    /// The program of the game that runs, for Play or for the component types.
    game: Option<game::GameRun>,
    /// The game that Play shows in the Viewport (ADR-0076).
    viewport_game: Option<viewport_game::ViewportGame>,
    /// The build of the game in the background when its sources change (ADR-0114).
    background_build: background_build::BackgroundBuild,
    /// The GPU that shows the frames of a game in the Viewport (ADR-0137).
    game_gpu: Option<vibe_engine::editor_channel::FrameGpu>,
    /// What Play, Build or another task does until the game runs or the work is done.
    task: Option<activity::Activity>,
    /// How the last task ended, for the interface to say.
    task_end: Option<TaskEnd>,
    /// The work in the background that the status bar lists with the task.
    task_list: tasks::TaskList,
    /// The toasts of the session.
    toasts: toasts::Toasts,
    /// The imports and the copies of assets that run, and what those that ended made
    /// (REQ-EDITOR-190, REQ-EDITOR-301).
    imports: import::Imports,
    /// The saves that go on in the background (REQ-EDITOR-191).
    saves: Vec<save::SaveRun>,
    /// The project that opens in the background (REQ-EDITOR-192).
    opening: Option<opening::OpenRun>,
    /// The project that failed to open in the background, for the shell to say.
    failed_open: Option<(PathBuf, crate::project::ProjectError)>,
    transform_drag: Option<viewport::TransformDrag>,
    picture: picture::PictureState,
    /// The render settings of the open project.
    rendering: rendering::ProjectRendering,
    shapes: Shapes,
    clipboard: clipboard::Clipboard,
    last_autosave: Option<Instant>,
    /// Whether a save that went on in the background ended since the last check of the
    /// autosave, which then restarts the interval.
    autosave_restart: bool,
    /// The round of autosave that writes its copies (REQ-EDITOR-285).
    autosave_round: Option<autosave_round::Round>,
    disks: Disks,
    /// What was done to files in the Assets pane, for Undo.
    file_history: move_asset::FileHistory,
    /// The tab ids of the open scenes whose autosaved copy waits for the user's answer.
    autosave_offers: Vec<u64>,
    /// The open scenes last written for the loaded project.
    remembered_scenes: Option<open_scenes::OpenScenes>,
    notices: Vec<Notice>,
    /// How the Console writes the shortcut of Stop (REQ-EDITOR-277).
    stop_shortcut: String,
    preferences_path: PathBuf,
}

/// Where the session writes: the disk, or stand-ins of a test.
struct Disks {
    autosave: Arc<dyn AutosaveDisk>,
    moves: Arc<dyn move_asset::MoveDisk>,
    trash: Arc<dyn crate::trash::Trash>,
}

impl Default for Disks {
    fn default() -> Self {
        Self {
            autosave: Arc::new(autosave_round::Disk),
            moves: Arc::new(move_asset::Disk),
            trash: Arc::new(crate::trash::SystemTrash),
        }
    }
}

impl EditorSession {
    /// Creates a session from the preferences in the user's configuration directory.
    #[must_use]
    pub fn load() -> Self {
        Self::with_preferences_path(EditorPreferences::preferences_path())
    }

    /// Creates a session whose preferences are read from and saved to `preferences_path`.
    ///
    /// The list of recent projects is kept next to that file. A missing file gives the
    /// default preferences.
    #[must_use]
    pub fn with_preferences_path(preferences_path: PathBuf) -> Self {
        let preferences = EditorPreferences::load_from(&preferences_path);
        let recent_projects =
            load_recent_projects(&recent_projects_path(&preferences_path, &preferences));
        Self::with_preferences(preferences_path, preferences, recent_projects)
    }

    fn with_preferences(
        preferences_path: PathBuf,
        preferences: EditorPreferences,
        recent_projects: RecentProjectsManager,
    ) -> Self {
        Self {
            scenes: SceneManager::new(),
            camera: OrbitCamera::default(),
            scene_views: scene_views::SceneViews::default(),
            gizmo_mode: GizmoMode::Translate,
            alignment: Alignment::default(),
            gizmo_space: GizmoSpace::World,
            show_grid: true,
            snapping: Snapping::default(),
            view_mode: ViewMode::default(),
            show_stats: false,
            preferences,
            project: None,
            asset_registry: None,
            asset_root: asset_root::SessionRoot::default(),
            recent_projects,
            selected_asset_path: None,
            scene_saves: 0,
            project_generation: 0,
            component_types: component_types::engine_types(),
            play_state: PlayState::default(),
            saved_play_state: None,
            live_edits: live_edits::LiveEdits::default(),
            game: None,
            viewport_game: None,
            background_build: background_build::BackgroundBuild::default(),
            game_gpu: None,
            task: None,
            task_end: None,
            task_list: tasks::TaskList::default(),
            toasts: toasts::Toasts::default(),
            imports: import::Imports::default(),
            saves: Vec::new(),
            opening: None,
            failed_open: None,
            transform_drag: None,
            picture: picture::PictureState::default(),
            rendering: rendering::ProjectRendering::default(),
            shapes: Shapes::default(),
            clipboard: clipboard::Clipboard::default(),
            last_autosave: None,
            autosave_restart: false,
            autosave_round: None,
            disks: Disks::default(),
            file_history: move_asset::FileHistory::default(),
            autosave_offers: Vec::new(),
            remembered_scenes: None,
            notices: Vec::new(),
            stop_shortcut: no_game::STOP_SHORTCUT.to_owned(),
            preferences_path,
        }
    }

    /// The file the preferences are saved to.
    #[must_use]
    pub fn preferences_path(&self) -> &Path {
        &self.preferences_path
    }

    /// Returns the messages produced since the last call and clears them.
    pub fn take_notices(&mut self) -> Vec<Notice> {
        std::mem::take(&mut self.notices)
    }

    /// The latest message not yet taken by [`EditorSession::take_notices`].
    #[must_use]
    pub fn latest_notice(&self) -> Option<&Notice> {
        self.notices.last()
    }

    /// Moves the progress of the work in the background (imports, copies, saves, the opening of a
    /// project) to its tasks, ends the work that is done, and notices the end of each copy
    /// of a round of autosave. The shell calls it every frame, and also when it draws none.
    pub fn update_background_work(&mut self) {
        self.update_autosave();
        self.update_imports();
        self.update_duplicates();
        self.update_saves();
        self.update_opening();
        self.update_identities();
    }

    /// Whether an import, a copy, a save, the opening of a project, a round of autosave or the reading
    /// of the identities of the assets runs in the background.
    #[must_use]
    pub fn background_work_runs(&self) -> bool {
        let saving = !self.saves.is_empty() || self.autosave_round.is_some();
        let copying = self.importing() || self.duplicating();
        copying || saving || self.opening.is_some() || self.reads_identities()
    }

    /// Saves the preferences to disk.
    ///
    /// # Errors
    ///
    /// Returns the reason when the file cannot be written.
    pub fn save_preferences(&self) -> Result<(), String> {
        self.preferences.save_to(&self.preferences_path)
    }

    /// Adds a file to the recent files and saves the preferences.
    pub fn add_recent_file(&mut self, path: &str) {
        self.preferences.add_recent_file(path);
        // Save immediately so recent files persist even if the editor crashes.
        if let Err(e) = self.save_preferences() {
            log::warn!("Failed to save preferences after adding recent file: {e}");
        }
    }

    /// Removes the project in `path` from the recent projects and saves the list. The
    /// project's folder is not touched.
    pub fn forget_recent_project(&mut self, path: &Path) {
        self.recent_projects.remove_project(path);
        self.save_recent_projects();
    }

    /// Saves the list of recent projects to disk.
    pub fn save_recent_projects(&self) {
        let path = recent_projects_path(&self.preferences_path, &self.preferences);
        if let Err(e) = self.recent_projects.save(&path) {
            log::warn!("Failed to save recent projects: {e}");
        }
    }

    /// Records a message for the user and writes it to the log.
    fn notify(&mut self, level: NoticeLevel, message: impl Into<String>) {
        let message = message.into();
        match level {
            NoticeLevel::Info => log::info!("{message}"),
            NoticeLevel::Warn => log::warn!("{message}"),
            NoticeLevel::Error => log::error!("{message}"),
        }
        self.notices.push(Notice { level, message });
    }
}

/// The file that holds the recent projects: next to the preferences file.
fn recent_projects_path(preferences_path: &Path, preferences: &EditorPreferences) -> PathBuf {
    preferences_path
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_default()
        .join(&preferences.project.recent_projects_path)
}

/// Loads the recent projects. Those whose folder is gone stay: the project browser shows
/// them as missing, and the user removes them (REQ-EDITOR-202).
fn load_recent_projects(path: &Path) -> RecentProjectsManager {
    match RecentProjectsManager::load(path) {
        Ok(manager) => manager,
        Err(e) => {
            log::debug!("Could not load recent projects: {e}");
            RecentProjectsManager::default()
        }
    }
}
