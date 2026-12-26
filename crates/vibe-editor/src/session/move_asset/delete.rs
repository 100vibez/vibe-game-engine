//! Deletes an asset of the project to the trash of the system (REQ-EDITOR-302, ADR-0209).
//!
//! [`EditorSession::plan_delete`] checks a deletion, and says what goes and what uses it; it only
//! reads. [`EditorSession::delete_asset`] carries the plan out. When a file cannot go, those
//! that went come back.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use vibe_assets::{vmeta_path_for, VMeta};

use super::follow::is_same_file;
use super::group::own_files;
use super::models::{is_model, models_in, Model};
use super::plan::{check_source, InContent};
use super::undo::FileStep;
use super::users::{Named, PathUser, UserPlace};
use crate::project::ProjectState;
use crate::scene::is_scene_file;
use crate::session::jobs::io_reason;
use crate::session::toasts::{Toast, ToastLevel, ToastLink};
use crate::session::{autosave_path, EditorSession, NoticeLevel};
use crate::trash::{self, Trash, Trashed};

/// A deletion that passed its checks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeletePlan {
    pub(super) file: PathBuf,
    pub(super) along: Vec<PathBuf>,
    pub(super) users: Vec<PathUser>,
}

impl DeletePlan {
    /// The asset.
    #[must_use]
    pub fn file(&self) -> &Path {
        &self.file
    }

    /// The buffers and pictures of a model that go too, since nothing else uses them.
    #[must_use]
    pub fn along(&self) -> &[PathBuf] {
        &self.along
    }

    /// What uses the asset, by its identity or by its path, and does not find it afterwards.
    #[must_use]
    pub fn users(&self) -> &[PathUser] {
        &self.users
    }

    /// Every file that goes: each asset with the files that belong to it.
    pub(super) fn files(&self) -> Vec<PathBuf> {
        let assets = std::iter::once(&self.file).chain(&self.along);
        let files = assets.flat_map(|asset| {
            let recovery = is_scene_file(asset).then(|| autosave_path(asset));
            let settings = Some(vmeta_path_for(asset));
            let beside = settings.into_iter().chain(recovery);
            let beside = beside.filter(|file| file.symlink_metadata().is_ok());
            std::iter::once(asset.clone()).chain(beside)
        });
        files.collect()
    }
}

impl EditorSession {
    /// Lets deleted files go to `trash`: for a test, which leaves the real one alone.
    pub fn set_trash(&mut self, trash: Arc<dyn Trash>) {
        self.disks.trash = trash;
    }

    /// Checks whether `file`, an asset of the open project, can be deleted, and looks for what
    /// uses it. Only reads.
    ///
    /// # Errors
    ///
    /// The reason why it cannot be deleted, for the person.
    pub fn plan_delete(&self, file: &Path) -> Result<DeletePlan, String> {
        if !trash::IS_SUPPORTED {
            return Err("The editor cannot use the Recycle Bin yet".to_owned());
        }
        self.can_move_assets()?;
        let project = self.project.as_ref().ok_or("No project is open")?;
        check_source(file)?;
        let is_it = |path: &Path| is_same_file(path, file);
        if (self.scenes.iter()).any(|scene| scene.path().is_some_and(is_it)) {
            return Err("The scene is open. Close it first".to_owned());
        }
        let place = InContent::of(&project.paths, file)?;
        let (models, unreadable) = models_in(&project.paths.content_dirs, &place.path());
        let mut assets = vec![place.path()];
        if is_model(file) {
            assets.extend(own_files(&models, &assets[0]));
        }
        let named: Result<Vec<_>, _> = assets.iter().map(|file| named(project, file)).collect();
        let mut users = self.users_of(project, &named?);
        users.extend(links_to(&models, &assets));
        users.extend(self.starts_with(file).then(|| PathUser {
            file: project.file.clone(),
            named: assets[0].clone(),
            place: UserPlace::StartScene,
        }));
        // A file of the model that something else uses stays, and is no loss to its user.
        let is_known = |user: &&PathUser| !matches!(user.place, UserPlace::Unreadable(_));
        let used: Vec<_> = (users.iter().filter(is_known))
            .map(|user| user.named.clone())
            .collect();
        let along = assets.split_off(1);
        let along = along.into_iter().filter(|file| !used.contains(file));
        users.retain(|user| user.named == assets[0]);
        users.extend(unreadable);
        // What it says about itself is lost with it.
        users.retain(|user| !is_same_file(&user.file, file));
        users.sort();
        users.dedup();
        Ok(DeletePlan {
            file: file.to_owned(),
            along: along.collect(),
            users,
        })
    }

    /// Carries out `plan`: the files go to the trash. The checks are made again first, since
    /// files can have changed. How it went is in the Console, and a failure in a toast too.
    ///
    /// Gives what went, in this order, or `None` when nothing was deleted.
    pub fn delete_asset(&mut self, plan: &DeletePlan) -> Option<Vec<Trashed>> {
        // A copy that is still being written would come back to the content.
        self.wait_for_autosave();
        let gone = match self.plan_delete(&plan.file) {
            Ok(now) if now == *plan => self.put_in_trash(&plan.files()),
            Ok(_) => Err("What uses it has changed. Try again".to_owned()),
            Err(reason) => Err(reason),
        };
        match gone {
            Ok(gone) => {
                self.forget_deleted(&plan.file);
                self.tell_deleted(plan);
                self.note_file_step(FileStep::Delete {
                    plan: plan.clone(),
                    gone: gone.clone(),
                });
                Some(gone)
            }
            Err(reason) => {
                self.tell_not_deleted(&plan.file, &reason);
                None
            }
        }
    }

    /// Says that `file` was not deleted for `reason`, in the Console and as a toast.
    pub fn tell_not_deleted(&mut self, file: &Path, reason: &str) {
        let shown = self.shown_path(file);
        let message = format!("{shown} was not deleted: {reason}");
        self.notify(NoticeLevel::Error, message.clone());
        let name = file.file_name().unwrap_or_default().to_string_lossy();
        let title = format!("{name} was not deleted");
        let toast = Toast::new(ToastLevel::Error, title, reason);
        self.push_toast(toast.with_link(ToastLink::Console(Some(message))));
    }

    /// Puts `files` in the trash: all of them, or none.
    pub(super) fn put_in_trash(&mut self, files: &[PathBuf]) -> Result<Vec<Trashed>, String> {
        let trash = Arc::clone(&self.disks.trash);
        let mut gone = Vec::new();
        for file in files {
            match trash.put(file) {
                Ok(trashed) => gone.push(trashed),
                Err(error) => {
                    let reason = format!("{}: {}", self.shown_path(file), io_reason(&error));
                    let lost = self.take_back(&*trash, &gone);
                    self.read_identities_now();
                    return Err(reason + &lost);
                }
            }
        }
        Ok(gone)
    }

    /// Takes the files `gone` back out of `trash`, the last one first. Gives a sentence for each
    /// that stays there.
    fn take_back(&self, trash: &dyn Trash, gone: &[Trashed]) -> String {
        let mut lost = String::new();
        for trashed in gone.iter().rev() {
            if let Err(error) = trash.take_back(trashed) {
                let (was, is) = (self.shown_path(&trashed.was), trashed.is.display());
                let why = io_reason(&error);
                lost.push_str(&format!(". {was} is at {is} now: {why}"));
            }
        }
        lost
    }

    /// Has the editor know that `file` is gone.
    pub(super) fn forget_deleted(&mut self, file: &Path) {
        if self.selected_asset_path.as_deref() == Some(file) {
            self.selected_asset_path = None;
        }
        self.read_moved_content();
        self.picture.collider_previews.invalidate();
    }

    fn tell_deleted(&mut self, plan: &DeletePlan) {
        let mut message = format!("Moved {} to the trash", self.shown_path(&plan.file));
        if !plan.along.is_empty() {
            let along: Vec<_> = plan
                .along
                .iter()
                .map(|file| self.shown_path(file))
                .collect();
            message.push_str(&format!(", and with it {}", along.join(", ")));
        }
        self.notify(NoticeLevel::Info, message);
    }

    /// Whether the project starts with the scene `file`, in a game or in the editor.
    fn starts_with(&self, file: &Path) -> bool {
        self.project.as_ref().is_some_and(|project| {
            let startup = &project.descriptor.startup;
            let scenes = [&startup.default_scene, &startup.editor_startup_map];
            let mut files = scenes
                .into_iter()
                .flatten()
                .filter_map(|scene| project.paths.content_file(scene));
            files.any(|start| is_same_file(&start, file))
        })
    }
}

/// How `file` can be named: by its paths and its identity.
fn named(project: &ProjectState, file: &Path) -> Result<Named, String> {
    let mut named = Named::of(project, file)?;
    named.identity = VMeta::load(vmeta_path_for(file)).ok().map(|meta| meta.guid);
    Ok(named)
}

/// The links of `models` to the files `assets`. Those of a model that is deleted do not count.
fn links_to(models: &[Model], assets: &[PathBuf]) -> Vec<PathUser> {
    let real = |file: &Path| fs::canonicalize(file).ok();
    let assets: Vec<_> = assets.iter().map(|file| (file, real(file))).collect();
    let mut links = Vec::new();
    for model in models.iter().filter(|model| model.file != *assets[0].0) {
        for link in model.files() {
            let link = real(link);
            let linked = assets
                .iter()
                .find(|(_, file)| link.is_some() && *file == link);
            links.extend(linked.map(|(file, _)| PathUser {
                file: model.file.clone(),
                named: (*file).clone(),
                place: UserPlace::Link,
            }));
        }
    }
    links
}
