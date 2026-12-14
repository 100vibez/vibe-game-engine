//! The dialogs of the shell: the project browser, New Project, the question asked before
//! scenes with unsaved changes are closed, and the one about an autosaved copy. File and folder choices go through a
//! [`FilePicker`].
//!
//! One dialog is drawn at a time. The question about unsaved changes hides the dialog that
//! led to it; that dialog shows again when the question is cancelled or its action fails.

mod confirm;
mod create_project;
mod files;
mod project_browser;
mod recover;

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::time::Instant;

use crate::session::{EditorSession, RecoverableScene, SaveOutcome};

use super::EditorShell;
use confirm::{Answer, Confirm};
use create_project::{CreateAction, CreateForm};
use project_browser::{BrowserAction, BrowserState};

pub use files::{FilePicker, FileRequest};

/// The dialogs that are open, and the picker for file dialogs.
pub(super) struct DialogsState {
    picker: Box<dyn FilePicker>,
    browser: Option<BrowserState>,
    create: Option<CreateForm>,
    confirm: Option<Confirm>,
    /// The opened scene whose autosaved copy is asked about.
    recover: Option<RecoverableScene>,
}

impl Default for DialogsState {
    fn default() -> Self {
        Self {
            picker: files::no_file_picker(),
            browser: None,
            create: None,
            confirm: None,
            recover: None,
        }
    }
}

/// An action that closes the open scenes. It runs once the user has answered for every
/// scene with unsaved changes.
enum Pending {
    /// Open the project in this folder in place of the open scenes.
    OpenProject(PathBuf),
    /// Create a project and open it in place of the open scenes.
    CreateProject { location: PathBuf, name: String },
    /// Close the editor.
    Exit,
    /// Close the scene with this tab id. Only that scene is asked about.
    CloseScene(u64),
}

impl DialogsState {
    /// Whether a dialog is shown.
    pub(super) fn is_open(&self) -> bool {
        self.browser.is_some()
            || self.create.is_some()
            || self.confirm.is_some()
            || self.recover.is_some()
    }
}

impl EditorShell {
    /// Sets what shows the file dialogs. Without one, every file dialog is cancelled.
    pub fn set_file_picker(&mut self, picker: Box<dyn FilePicker>) {
        self.dialogs.picker = picker;
    }

    /// What the editor does when it starts. If the preferences ask to open the last project
    /// at start and it opens, the editor shows it. Otherwise it shows an empty scene and the
    /// project browser, which says why the last project did not open.
    pub fn start(&mut self) {
        let preferences = &self.session.preferences.project;
        let last_project = preferences
            .last_project_path
            .clone()
            .filter(|_| preferences.auto_load_last_project);
        let mut error = None;
        if let Some(path) = last_project {
            match self.session.switch_project(&path) {
                Ok(()) => return,
                Err(e) => error = Some(could_not_open(&path, &e)),
            }
        }
        if self.session.scenes.is_empty() {
            self.session.new_daylight_scene();
        }
        self.show_project_browser();
        if let Some(browser) = &mut self.dialogs.browser {
            browser.error = error;
        }
    }

    /// Shows the project browser with the reason why the project in `path`, which opened in
    /// the background, did not open. Without a scene, an empty one is made, as at start.
    pub(super) fn show_failed_open(&mut self, path: &Path, error: &crate::project::ProjectError) {
        if self.session.scenes.is_empty() {
            self.session.new_daylight_scene();
        }
        self.show_project_browser();
        if let Some(browser) = &mut self.dialogs.browser {
            browser.error = Some(could_not_open(path, error));
        }
    }

    /// Shows the project browser.
    pub fn show_project_browser(&mut self) {
        self.dialogs.create = None;
        self.dialogs.browser = Some(BrowserState::default());
    }

    /// Shows the New Project dialog. Its location is the folder of the last project, or the
    /// user's documents or home folder.
    pub fn show_create_project(&mut self) {
        let last_project = self.session.preferences.project.last_project_path.as_ref();
        let location = last_project
            .and_then(|path| path.parent())
            .map(Path::to_path_buf)
            .or_else(dirs_next::document_dir)
            .or_else(dirs_next::home_dir)
            .unwrap_or_default();
        self.dialogs.browser = None;
        self.dialogs.create = Some(CreateForm::new(&location));
    }

    /// Asks to close the editor. [`EditorShell::exit_requested`] becomes true at once when
    /// no scene has unsaved changes, and otherwise once the user has answered for each.
    pub fn request_exit(&mut self) {
        self.request(Pending::Exit);
    }

    /// Closes the open scene `tab_id`, at once when it has no unsaved changes, and
    /// otherwise once the user has answered the question about them.
    pub fn request_close_scene(&mut self, tab_id: u64) {
        self.request(Pending::CloseScene(tab_id));
    }

    /// Draws the open dialog, if any, and carries out what the user chose in it.
    pub(super) fn dialogs_ui(&mut self, ctx: &egui::Context) {
        if self.dialogs.recover.is_none() {
            self.dialogs.recover = self.session.recoverable_scene();
        }
        if let Some(confirm) = &self.dialogs.confirm {
            if let Some(answer) = confirm::show(ctx, confirm) {
                self.answer(answer);
            }
        } else if let Some(scene) = &self.dialogs.recover {
            if let Some(answer) = recover::show(ctx, scene) {
                let tab_id = scene.tab_id;
                self.dialogs.recover = None;
                match answer {
                    recover::Answer::Recover => self.session.recover_autosave(tab_id),
                    recover::Answer::Discard => self.session.discard_autosave(tab_id),
                };
            }
        } else if let Some(form) = &mut self.dialogs.create {
            if let Some(action) = create_project::show(ctx, form) {
                self.create_action(action);
            }
        } else if let Some(browser) = &mut self.dialogs.browser {
            let projects = self.session.recent_projects.projects();
            if let Some(action) = project_browser::show(ctx, browser, projects) {
                self.browser_action(action);
            }
        }
    }

    fn browser_action(&mut self, action: BrowserAction) {
        match action {
            BrowserAction::Open(path) => self.request(Pending::OpenProject(path)),
            BrowserAction::OpenOther => {
                let last_project = self.session.preferences.project.last_project_path.as_ref();
                let start = last_project.and_then(|p| p.parent()).map(Path::to_path_buf);
                if let Some(path) = self.pick(&FileRequest::ProjectFolder { start }) {
                    self.request(Pending::OpenProject(path));
                }
            }
            BrowserAction::NewProject => self.show_create_project(),
            BrowserAction::Close => self.dialogs.browser = None,
        }
    }

    fn create_action(&mut self, action: CreateAction) {
        let Some(form) = &mut self.dialogs.create else {
            return;
        };
        match action {
            CreateAction::Create => {
                let location = form.location_path();
                let name = form.name.trim().to_string();
                match EditorSession::new_project_folder(&location, &name) {
                    Ok(_) => {
                        form.error = None;
                        self.request(Pending::CreateProject { location, name });
                    }
                    Err(reason) => form.error = Some(reason),
                }
            }
            CreateAction::Browse => {
                let start = Some(form.location_path()).filter(|path| path.is_dir());
                let picked = self.pick(&FileRequest::ProjectLocation { start });
                if let (Some(path), Some(form)) = (picked, &mut self.dialogs.create) {
                    form.location = path.display().to_string();
                }
            }
            CreateAction::Cancel => self.dialogs.create = None,
        }
    }

    /// Runs `action` at once when no scene that it closes has unsaved changes, and otherwise
    /// asks about each such scene first.
    fn request(&mut self, action: Pending) {
        let mut scenes: VecDeque<_> = self.session.unsaved_scenes().into();
        if let Pending::CloseScene(tab_id) = action {
            scenes.retain(|scene| scene.tab_id == tab_id);
        }
        if scenes.is_empty() {
            self.dialogs.confirm = None;
            self.run(action);
        } else {
            self.dialogs.confirm = Some(Confirm {
                action,
                scenes,
                error: None,
            });
        }
    }

    /// Carries out the user's answer for the scene asked about.
    fn answer(&mut self, answer: Answer) {
        let Some(confirm) = &mut self.dialogs.confirm else {
            return;
        };
        match answer {
            Answer::Cancel => self.dialogs.confirm = None,
            Answer::DontSave => {
                confirm.scenes.pop_front();
                self.next_question();
            }
            Answer::Save => {
                let Some(tab_id) = confirm.scenes.front().map(|scene| scene.tab_id) else {
                    return;
                };
                if !self.save_for_question(tab_id) {
                    return;
                }
                if let Some(confirm) = &mut self.dialogs.confirm {
                    confirm.scenes.pop_front();
                }
                self.next_question();
            }
        }
    }

    /// Saves the scene `tab_id`, asking for a file when it has none. Returns `true` when it
    /// is saved; otherwise the question stays, with the reason when the save failed.
    fn save_for_question(&mut self, tab_id: u64) -> bool {
        let mut outcome = self.session.save_scene(tab_id, Instant::now());
        if outcome == SaveOutcome::NeedsPath {
            let Some(path) = self.pick_scene_file(tab_id) else {
                return false;
            };
            outcome = self.session.save_scene_as(tab_id, &path, Instant::now());
        }
        if outcome == SaveOutcome::Saving {
            // What follows needs the file: the save is waited for.
            self.session.wait_for_saves();
            let unsaved = self.session.unsaved_scenes();
            outcome = if unsaved.iter().any(|scene| scene.tab_id == tab_id) {
                SaveOutcome::Failed
            } else {
                SaveOutcome::Saved
            };
        }
        match outcome {
            SaveOutcome::Saved | SaveOutcome::NoScene | SaveOutcome::Saving => true,
            SaveOutcome::NeedsPath | SaveOutcome::Failed => {
                let reason = self.session.latest_notice().map(|n| n.message.clone());
                if let Some(confirm) = &mut self.dialogs.confirm {
                    confirm.error = reason;
                }
                false
            }
        }
    }

    /// Asks about the next scene, or runs the action when every scene is answered for.
    fn next_question(&mut self) {
        let Some(confirm) = &mut self.dialogs.confirm else {
            return;
        };
        confirm.error = None;
        if confirm.scenes.is_empty() {
            if let Some(confirm) = self.dialogs.confirm.take() {
                self.run(confirm.action);
            }
        }
    }

    /// Carries out an action whose scenes are answered for. A failure shows again the
    /// dialog the action came from, with the reason.
    fn run(&mut self, action: Pending) {
        match action {
            Pending::Exit => {
                // Every scene is saved or given up: no copy is needed after this run.
                self.session.remove_autosaves();
                self.exit_requested = true;
            }
            Pending::CloseScene(tab_id) => {
                self.session.close_scene(tab_id);
            }
            Pending::OpenProject(path) => match self.session.switch_project(&path) {
                Ok(()) => self.close_project_dialogs(),
                Err(e) => {
                    let browser = self.dialogs.browser.get_or_insert_with(Default::default);
                    browser.error = Some(could_not_open(&path, &e));
                }
            },
            Pending::CreateProject { location, name } => {
                let Err(e) = self.session.create_project(&location, &name) else {
                    self.close_project_dialogs();
                    return;
                };
                if let Some(form) = &mut self.dialogs.create {
                    form.error = Some(e.to_string());
                }
            }
        }
    }

    fn close_project_dialogs(&mut self) {
        self.dialogs.browser = None;
        self.dialogs.create = None;
    }
}

/// The text shown when the project at `path` cannot be opened.
fn could_not_open(path: &Path, error: &crate::project::ProjectError) -> String {
    format!("Could not open {}: {error}", path.display())
}
