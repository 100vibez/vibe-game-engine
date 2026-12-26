//! The dialogs of the shell: the project browser with its page of a new project, the question asked before
//! scenes with unsaved changes are closed, and the one about an autosaved copy. File and folder choices go through a
//! [`FilePicker`].
//!
//! One dialog is drawn at a time. The question about unsaved changes hides the dialog that
//! led to it; that dialog shows again when the question is cancelled or its action fails.

mod browser;
mod confirm;
mod delete_asset;
mod files;
mod move_asset;
mod name_field;
mod new_folder;
mod recover;

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::time::Instant;

use crate::session::{EditorSession, ProjectTemplate, RecoverableScene, SaveOutcome};

use super::EditorShell;
use browser::{BrowserAction, BrowserState, Page};
use confirm::{Answer, Confirm};

pub use files::{FilePicker, FileRequest};

/// The dialogs that are open, and the picker for file dialogs.
pub(super) struct DialogsState {
    picker: Box<dyn FilePicker>,
    /// The project browser, as the welcome window or as a dialog.
    browser: Option<BrowserState>,
    confirm: Option<Confirm>,
    /// The opened scene whose autosaved copy is asked about.
    recover: Option<RecoverableScene>,
    /// The file of the Assets pane that is renamed or moved.
    moving: Option<move_asset::MoveDialog>,
    /// The folder that is made in the Assets pane.
    new_folder: Option<new_folder::FolderDialog>,
    /// The file of the Assets pane that is deleted once the person says so.
    deleting: Option<crate::session::move_asset::DeletePlan>,
}

impl Default for DialogsState {
    fn default() -> Self {
        Self {
            picker: files::no_file_picker(),
            browser: None,
            confirm: None,
            recover: None,
            moving: None,
            new_folder: None,
            deleting: None,
        }
    }
}

/// An action that closes the open scenes. It runs once the user has answered for every
/// scene with unsaved changes.
enum Pending {
    /// Open the project in this folder in place of the open scenes.
    OpenProject(PathBuf),
    /// Create a project and open it in place of the open scenes.
    CreateProject {
        location: PathBuf,
        name: String,
        template: ProjectTemplate,
    },
    /// Close the editor.
    Exit,
    /// Close the scene with this tab id. Only that scene is asked about.
    CloseScene(u64),
}

impl DialogsState {
    /// Whether a dialog is shown.
    pub(super) fn is_open(&self) -> bool {
        let asks = self.confirm.is_some() || self.recover.is_some();
        let of_file = self.moving.is_some() || self.new_folder.is_some() || self.deleting.is_some();
        self.browser.is_some() || asks || of_file
    }

    /// Whether the welcome window fills the editor's window (REQ-EDITOR-200).
    pub(super) fn welcome_shown(&self) -> bool {
        self.browser.as_ref().is_some_and(|browser| browser.welcome)
    }
}

impl EditorShell {
    /// Sets what shows the file dialogs. Without one, every file dialog is cancelled.
    pub fn set_file_picker(&mut self, picker: Box<dyn FilePicker>) {
        self.dialogs.picker = picker;
    }

    /// What the editor does when it starts. If the preferences ask to open the last project
    /// at start and it opens, the editor shows it. Otherwise it shows the welcome window,
    /// which says why the last project did not open (REQ-EDITOR-200).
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
        let mut welcome = BrowserState::new(true, Page::Projects, &self.new_project_location());
        welcome.error = error;
        self.dialogs.browser = Some(welcome);
    }

    /// Shows the project browser with the reason why the project in `path`, which opened in
    /// the background, did not open: as the welcome window while the editor has neither a
    /// project nor a scene, and otherwise as a dialog.
    pub(super) fn show_failed_open(&mut self, path: &Path, error: &crate::project::ProjectError) {
        let welcome = self.session.project.is_none() && self.session.scenes.is_empty();
        let location = self.new_project_location();
        let browser = self
            .dialogs
            .browser
            .get_or_insert_with(|| BrowserState::new(welcome, Page::Projects, &location));
        browser.show_page(Page::Projects);
        browser.opening = None;
        browser.error = Some(could_not_open(path, error));
    }

    /// The size, in points, that the window of the editor takes while the welcome window is
    /// shown: that of its card (REQ-EDITOR-200). `None` while the editor is shown, whose
    /// window has the size the user gave it.
    #[must_use]
    pub fn window_size_wanted(&self) -> Option<egui::Vec2> {
        self.dialogs
            .welcome_shown()
            .then_some(browser::WELCOME_SIZE)
    }

    /// Opens the project in `path`, after the question about unsaved changes, as the project
    /// browser opens a recent project (File > Open Recent Project).
    pub(in crate::shell) fn open_recent_project(&mut self, path: PathBuf) {
        self.request(Pending::OpenProject(path));
    }

    /// Shows the project browser at its recent projects.
    pub fn show_project_browser(&mut self) {
        self.show_browser_page(Page::Projects);
    }

    /// Shows the project browser at its page of a new project, with a name suggested and, as
    /// the location, the folder of the last project, or else the user's documents or home
    /// folder.
    pub fn show_create_project(&mut self) {
        self.show_browser_page(Page::Create);
        let location = self.new_project_location();
        if let Some(browser) = &mut self.dialogs.browser {
            browser.form = browser::CreateForm::new(&location);
        }
    }

    /// Shows the browser at `page`: the open one, or a new dialog.
    fn show_browser_page(&mut self, page: Page) {
        let location = self.new_project_location();
        let browser = self
            .dialogs
            .browser
            .get_or_insert_with(|| BrowserState::new(false, page, &location));
        browser.show_page(page);
    }

    /// Where a new project is made (REQ-EDITOR-032): the folder in which the user last created
    /// one; else the folder that holds the last project, when it is a folder of projects; or
    /// else the user's documents or home folder.
    fn new_project_location(&self) -> PathBuf {
        let preferences = &self.session.preferences.project;
        let created_in = preferences.projects_folder.clone().filter(|f| f.is_dir());
        let last_project = preferences.last_project_path.as_deref();
        let beside_last = last_project
            .and_then(Path::parent)
            .filter(|folder| is_folder_of_projects(folder))
            .map(Path::to_path_buf);
        created_in
            .or(beside_last)
            .or_else(dirs_next::document_dir)
            .or_else(dirs_next::home_dir)
            .unwrap_or_default()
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
        self.close_browser_when_opened();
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
        } else if let Some(browser) = &mut self.dialogs.browser {
            if browser.welcome {
                return;
            }
            let projects = self.session.recent_projects.projects();
            if let Some(action) = browser::show_dialog(ctx, browser, projects) {
                self.browser_action(action);
            }
        } else {
            self.move_dialog_ui(ctx);
            self.new_folder_ui(ctx);
            self.delete_dialog_ui(ctx);
        }
    }

    /// Draws the welcome window over the whole of `ui`, and the toasts over it.
    pub(super) fn welcome_ui(&mut self, ui: &mut egui::Ui) {
        self.close_browser_when_opened();
        let projects = self.session.recent_projects.projects();
        let Some(browser) = &mut self.dialogs.browser else {
            return;
        };
        let frame = egui::Frame::new().fill(super::theme::tokens::BG_BASE);
        let action = egui::CentralPanel::default()
            .frame(frame)
            .show(ui, |ui| browser::show_welcome(ui, browser, projects))
            .inner;
        if let Some(action) = action {
            self.browser_action(action);
        }
        let ctx = ui.ctx().clone();
        let bottom = ctx.content_rect().bottom();
        self.toasts_ui(&ctx, bottom);
    }

    /// Closes the browser once the project it waited for has opened in the background. The
    /// welcome window stays while no project is open, for example when the opening was
    /// cancelled.
    fn close_browser_when_opened(&mut self) {
        let opening = self.session.opening_project();
        let has_project = self.session.project.is_some();
        let Some(browser) = &mut self.dialogs.browser else {
            return;
        };
        if browser.opening.is_none() || opening {
            return;
        }
        browser.opening = None;
        if has_project || !browser.welcome {
            self.close_project_dialogs();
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
            BrowserAction::Forget(path) => self.session.forget_recent_project(&path),
            BrowserAction::Create => self.create_from_form(),
            BrowserAction::Browse => {
                let Some(browser) = &self.dialogs.browser else {
                    return;
                };
                let start = Some(browser.form.location_path()).filter(|path| path.is_dir());
                let picked = self.pick(&FileRequest::ProjectLocation { start });
                if let (Some(path), Some(browser)) = (picked, &mut self.dialogs.browser) {
                    browser.form.location = path.display().to_string();
                }
            }
            BrowserAction::Close => self.dialogs.browser = None,
        }
    }

    /// Creates the project of the browser's form, or says in the form why it cannot.
    fn create_from_form(&mut self) {
        let Some(browser) = &mut self.dialogs.browser else {
            return;
        };
        let form = &mut browser.form;
        let location = form.location_path();
        let name = form.name.trim().to_string();
        match EditorSession::new_project_folder(&location, &name) {
            Ok(_) => {
                form.error = None;
                let template = form.template;
                self.request(Pending::CreateProject {
                    location,
                    name,
                    template,
                });
            }
            Err(reason) => form.error = Some(reason),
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
                Ok(()) if self.session.opening_project() => {
                    let location = self.new_project_location();
                    let browser = self
                        .dialogs
                        .browser
                        .get_or_insert_with(|| BrowserState::new(false, Page::Projects, &location));
                    browser.error = None;
                    browser.opening = Some(path);
                }
                Ok(()) => self.close_project_dialogs(),
                Err(e) => self.show_failed_open(&path, &e),
            },
            Pending::CreateProject {
                location,
                name,
                template,
            } => {
                let created = self.session.create_project_from(&location, &name, template);
                let Err(e) = created else {
                    self.close_project_dialogs();
                    return;
                };
                if let Some(browser) = &mut self.dialogs.browser {
                    browser.form.error = Some(e.to_string());
                }
            }
        }
    }

    fn close_project_dialogs(&mut self) {
        self.dialogs.browser = None;
    }
}

/// Whether `folder` is a folder that holds projects: a folder that is not part of a
/// repository of source code, such as the demo project inside the engine's repository.
fn is_folder_of_projects(folder: &Path) -> bool {
    folder.is_dir() && !folder.ancestors().any(|above| above.join(".git").exists())
}

/// The text shown when the project at `path` cannot be opened.
fn could_not_open(path: &Path, error: &crate::project::ProjectError) -> String {
    format!("Could not open {}: {error}", path.display())
}
