//! The file dialogs of the shell, and the scene actions that use them.
//!
//! The shell cannot show a native file dialog itself: it has no window, and a native dialog
//! would block a test. It asks a [`FilePicker`] instead. The window installs one that shows
//! the dialogs of the platform; a test installs one that answers with prepared paths.

use std::path::PathBuf;
use std::time::Instant;

use crate::scene::{scene_file_path, OpenScene, SCENE_FILE_ENDING};
use crate::session::SaveOutcome;

use crate::shell::EditorShell;

/// What the shell asks the user to choose in a file dialog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FileRequest {
    /// A folder that holds a project, to open it.
    ProjectFolder {
        /// The folder the dialog starts in, if any.
        start: Option<PathBuf>,
    },
    /// The folder in which to create a project.
    ProjectLocation {
        /// The folder the dialog starts in, if any.
        start: Option<PathBuf>,
    },
    /// A scene file to open.
    OpenScene {
        /// The folder the dialog starts in, if any.
        start: Option<PathBuf>,
    },
    /// Files to copy into the folder that the Assets pane shows (Import).
    ImportAssets {
        /// The folder the dialog starts in, if any.
        start: Option<PathBuf>,
    },
    /// The file to save a scene to.
    SaveScene {
        /// The folder the dialog starts in, if any.
        start: Option<PathBuf>,
        /// The file name the dialog suggests.
        file_name: String,
    },
}

/// Shows the file dialogs the shell asks for.
///
/// Any `FnMut(&FileRequest) -> Option<PathBuf>` is a picker.
pub trait FilePicker {
    /// Asks the user for the file or folder described by `request`. Returns `None` when the
    /// user cancels.
    fn pick(&mut self, request: &FileRequest) -> Option<PathBuf>;

    /// Asks the user for one or more files, as for Import. Returns none when the user
    /// cancels. A picker that shows no dialog for several files answers with [`Self::pick`].
    fn pick_many(&mut self, request: &FileRequest) -> Vec<PathBuf> {
        self.pick(request).into_iter().collect()
    }
}

impl<F: FnMut(&FileRequest) -> Option<PathBuf>> FilePicker for F {
    fn pick(&mut self, request: &FileRequest) -> Option<PathBuf> {
        self(request)
    }
}

/// The picker of a shell that no window has given one: it cancels every request.
pub(super) fn no_file_picker() -> Box<dyn FilePicker> {
    Box::new(|request: &FileRequest| {
        log::warn!("No file dialog is available for {request:?}");
        None
    })
}

impl EditorShell {
    /// Asks the picker for a file or folder.
    pub(super) fn pick(&mut self, request: &FileRequest) -> Option<PathBuf> {
        self.dialogs.picker.pick(request)
    }

    /// Asks the picker for one or more files.
    pub(in crate::shell) fn pick_many(&mut self, request: &FileRequest) -> Vec<PathBuf> {
        self.dialogs.picker.pick_many(request)
    }

    /// File > Open Scene: asks for a scene file and opens it, or makes it the active scene
    /// if it is open already. The open scenes stay open.
    pub(in crate::shell) fn open_scene_file(&mut self) {
        let start = self.session.scene_folder();
        if let Some(path) = self.pick(&FileRequest::OpenScene { start }) {
            self.session.open_scene(&path);
        }
    }

    /// File > Save Scene: saves the active scene to its file, or asks for one when it has
    /// none.
    pub(in crate::shell) fn save_active_scene(&mut self) {
        if self.session.save_active_scene(Instant::now()) == SaveOutcome::NeedsPath {
            self.save_active_scene_as();
        }
    }

    /// File > Save Scene As: asks for a file and saves the active scene to it.
    pub(in crate::shell) fn save_active_scene_as(&mut self) {
        let Some(tab_id) = self.session.scenes.active_scene().map(OpenScene::tab_id) else {
            return;
        };
        if let Some(path) = self.pick_scene_file(tab_id) {
            self.session.save_active_scene_as(&path, Instant::now());
        }
    }

    /// File > Save Project: asks for a file for each open scene that has unsaved changes and
    /// no file, saves it there, then saves the project. A scene whose dialog is cancelled
    /// keeps its changes; the other scenes are saved all the same.
    pub(in crate::shell) fn save_project(&mut self) {
        let needs_file: Vec<u64> = self
            .session
            .unsaved_scenes()
            .into_iter()
            .filter(|scene| !scene.has_file)
            .map(|scene| scene.tab_id)
            .collect();
        for tab_id in needs_file {
            if let Some(path) = self.pick_scene_file(tab_id) {
                self.session.save_scene_as(tab_id, &path, Instant::now());
            }
        }
        self.session.save_project();
    }

    /// Asks for the file to save the open scene `tab_id` to. The answer is the path that is
    /// written: the chosen one, with the ending of a scene file when it does not have it.
    pub(super) fn pick_scene_file(&mut self, tab_id: u64) -> Option<PathBuf> {
        let request = self.save_request(tab_id);
        self.pick(&request).map(|chosen| scene_file_path(&chosen))
    }

    /// The request for the file of the open scene `tab_id`: it starts in the scene's own
    /// folder, or in the project's scene folder, and suggests `<name>.vscene`.
    fn save_request(&self, tab_id: u64) -> FileRequest {
        let scene = self
            .session
            .scenes
            .find_by_tab_id(tab_id)
            .and_then(|index| self.session.scenes.get(index));
        let own_folder = scene
            .and_then(OpenScene::path)
            .and_then(|path| path.parent())
            .map(std::path::Path::to_path_buf);
        let name = scene.map_or("Untitled Scene", OpenScene::display_name);
        FileRequest::SaveScene {
            start: own_folder.or_else(|| self.session.scene_folder()),
            file_name: format!("{name}{SCENE_FILE_ENDING}"),
        }
    }
}
