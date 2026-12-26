//! The checks of a move, which come before the first change of a file.

use std::fs;
use std::path::{Path, PathBuf};

use vibe_assets::project::{with_startup_scenes, ResolvedPaths};
use vibe_assets::{vmeta_path_for, AssetType, VMeta};

use super::files::Step;
use super::follow::is_same_file;
use super::group::Group;
use super::names::{check_file_name, NameError};
use super::users::{in_folders, in_scene, Named, PathUser};
use super::MovePlan;
use crate::project::ProjectState;
use crate::scene::is_scene_file;
use crate::session::{autosave_path, EditorSession};

/// A path in a content folder of the project.
pub(in crate::session) struct InContent {
    /// The content folder, as the project has it.
    content: PathBuf,
    /// The folder of the file, from the content folder.
    folder: PathBuf,
    name: String,
}

impl InContent {
    /// The place of `path` in the content of a project. Its folder exists; links are followed.
    pub(in crate::session) fn of(paths: &ResolvedPaths, path: &Path) -> Result<Self, String> {
        let name = path.file_name().and_then(|name| name.to_str());
        let name = name.ok_or("Its name is not text")?.to_owned();
        let folder = path.parent().unwrap_or(path);
        let shown = folder.display();
        let real = fs::canonicalize(folder).map_err(|_| format!("There is no folder {shown}"))?;
        let inside = paths.content_dirs.iter().find_map(|content| {
            let inside = real.strip_prefix(fs::canonicalize(content).ok()?).ok()?;
            Some((content.clone(), inside.to_owned()))
        });
        let Some((content, folder)) = inside else {
            return Err(format!("{shown} is outside of the content of the project"));
        };
        let mut parts = folder.iter().map(|part| part.to_string_lossy());
        if let Some(hidden) = parts.find(|part| part.starts_with('.')) {
            return Err(format!(
                "The folder {hidden} is hidden, and a build leaves it out"
            ));
        }
        Ok(Self {
            content,
            folder,
            name,
        })
    }

    pub(super) fn path(&self) -> PathBuf {
        self.content.join(&self.folder).join(&self.name)
    }

    /// The path from `folder`, with `/` between the parts.
    fn path_from(&self, folder: &Path) -> Result<String, String> {
        let path = self.path();
        let inside = path.strip_prefix(folder);
        let inside = inside.map_err(|_| format!("{} is elsewhere", path.display()))?;
        let parts: Option<Vec<_>> = inside.iter().map(|part| part.to_str()).collect();
        Ok(parts.ok_or("Its path is not text")?.join("/"))
    }
}

impl Named {
    /// The paths by which `file`, which is in the content of the project, can be named.
    pub(super) fn of(project: &ProjectState, file: &Path) -> Result<Self, String> {
        let place = InContent::of(&project.paths, file)?;
        Ok(Self {
            file: file.to_owned(),
            in_project: place.path_from(&project.root)?,
            in_content: place.path_from(&place.content)?,
            identity: None,
        })
    }
}

impl EditorSession {
    /// Checks whether `file`, an asset of the open project, can be moved into `folder` with the
    /// name `name`, and looks for what names it by its path. Only reads. `None` when the file
    /// is there already.
    ///
    /// # Errors
    ///
    /// The reason why it cannot move, for the person.
    pub fn plan_move(
        &self,
        file: &Path,
        folder: &Path,
        name: &str,
    ) -> Result<Option<MovePlan>, String> {
        let to = folder.join(name);
        let is_there = file.parent().is_some_and(|now| is_same_file(now, folder));
        if is_there && file.file_name().is_some_and(|now| now == name) {
            return Ok(None);
        }
        let old = file.file_name().unwrap_or_default().to_string_lossy();
        // A file that is only moved keeps its name, also one that breaks a rule for new names.
        if old != name {
            // Checked here too: a name with a `/` would become a folder of the path.
            check_file_name(&old, name).map_err(|error: NameError| error.to_string())?;
        }
        self.plan_of(file, &to).map(Some)
    }

    /// The plan of the move of `from` to `to`, whose name is checked.
    pub(super) fn plan_of(&self, from: &Path, to: &Path) -> Result<MovePlan, String> {
        self.plan_with(from, to, None)
    }

    /// [`Self::plan_of`] with exactly the files `along`, if they are given.
    pub(super) fn plan_with(
        &self,
        from: &Path,
        to: &Path,
        along: Option<&[PathBuf]>,
    ) -> Result<MovePlan, String> {
        self.can_move_assets()?;
        let project = self.project.as_ref().ok_or("No project is open")?;
        check_source(from)?;
        let old = InContent::of(&project.paths, from)?;
        let new = InContent::of(&project.paths, to)?;
        let Group {
            assets,
            mut steps,
            relinked,
            unreadable,
        } = Group::of(&project.paths.content_dirs, (old.path(), new.path()), along)?;
        steps.extend(start_scene_step(project, &old, &new)?);
        let named = assets.iter().map(|(file, _)| Named::of(project, file));
        let named: Result<Vec<_>, _> = named.collect();
        let mut by_path = unreadable;
        by_path.extend(self.users_of(project, &named?));
        by_path.sort();
        by_path.dedup();
        Ok(MovePlan {
            by_path,
            from: from.to_owned(),
            to: to.to_owned(),
            along: assets.into_iter().skip(1).collect(),
            relinked,
            steps,
        })
    }

    /// Whether assets can move now.
    ///
    /// # Errors
    ///
    /// The reason, while something else reads or writes the files of the project.
    pub fn can_move_assets(&self) -> Result<(), String> {
        let reason = if !self.play_state.is_editing() || self.game.is_some() {
            "Stop the game first"
        } else if !self.saves.is_empty() {
            "Wait until the save is done"
        } else if self.importing() {
            "Wait until the import is done"
        } else if self.duplicating() {
            "Wait until the copy is made"
        } else if self.opening.is_some() {
            "Wait until the project is open"
        } else if self.task.is_some() {
            "Wait until the build is done"
        } else {
            return Ok(());
        };
        Err(reason.to_owned())
    }

    /// What names one of the files `named` by its path: files of the content and of the code, and
    /// the open scenes as they are now.
    pub(super) fn users_of(&self, project: &ProjectState, named: &[Named]) -> Vec<PathUser> {
        let mut folders = project.paths.content_dirs.clone();
        folders.push(project.paths.source_dir.clone());
        let mut users = in_folders(&folders, &self.component_types, named);
        for scene in self.scenes.iter().filter(|scene| scene.is_dirty()) {
            // A scene that was never saved is named as its tab is.
            let untitled = || PathBuf::from(scene.display_name());
            let file = scene.path().map_or_else(untitled, Path::to_path_buf);
            let types = &self.component_types;
            users.extend(in_scene(&file, scene.document(), types, named));
        }
        users
    }
}

/// Whether the ending of `file` is that of an asset, which can be renamed and moved.
#[must_use]
pub fn is_asset(file: &Path) -> bool {
    let ending = file.extension().and_then(|ending| ending.to_str());
    ending.is_some_and(|ending| AssetType::from_extension(ending) != AssetType::Unknown)
}

/// Checks that `file` is an asset, and that its `.vmeta` can be read.
pub(in crate::session) fn check_source(file: &Path) -> Result<(), String> {
    let kind = fs::symlink_metadata(file).map_err(|_| "The file is gone".to_owned())?;
    if kind.is_dir() {
        return Err("It is a folder".to_owned());
    }
    if !kind.is_file() {
        return Err("It is a link to a file. Choose the file itself".to_owned());
    }
    if !is_asset(file) {
        return Err("The file is not an asset".to_owned());
    }
    let beside = vmeta_path_for(file);
    if beside.symlink_metadata().is_ok() {
        VMeta::load(&beside).map_err(|error| error.to_string())?;
    }
    Ok(())
}

fn shown_name(file: &Path) -> String {
    let name = file.file_name().unwrap_or_default();
    name.to_string_lossy().into_owned()
}

/// The files that belong to one asset, each with its new path.
pub(super) fn moving(from: &Path, to: &Path) -> Result<Vec<(PathBuf, PathBuf)>, String> {
    let mut files = vec![(from.to_owned(), to.to_owned())];
    let mut beside = vec![(vmeta_path_for(from), vmeta_path_for(to))];
    if is_scene_file(from) {
        beside.push((autosave_path(from), autosave_path(to)));
    }
    for (from, to) in beside {
        if from.symlink_metadata().is_ok() {
            files.push((from, to));
        } else if to.symlink_metadata().is_ok() {
            // It would become the settings or the recovery copy of the asset that comes.
            return Err(format!("{} is in the way", shown_name(&to)));
        }
    }
    Ok(files)
}

/// Checks that no file has the new name, on this system or on one that takes capital and small
/// letters for the same.
pub(super) fn check_free(from: &Path, to: &Path) -> Result<(), String> {
    // A folder that the move makes is empty.
    if !to.parent().is_some_and(Path::exists) {
        return Ok(());
    }
    // The file itself has the name when only capital and small letters change.
    match taken_beside(to, Some(from))? {
        None => Ok(()),
        Some(same) => Err(format!("{} exists already", shown_name(&same))),
    }
}

/// What has the name of `to` in its folder already, also in other capital and small letters.
///
/// # Errors
///
/// When the folder cannot be read.
pub(in crate::session) fn taken(to: &Path) -> Result<Option<PathBuf>, String> {
    taken_beside(to, None)
}

/// [`taken`] by something else than `itself`.
fn taken_beside(to: &Path, itself: Option<&Path>) -> Result<Option<PathBuf>, String> {
    let is_other = |path: &Path| itself.is_none_or(|itself| !is_same_file(path, itself));
    let name = |path: &Path| shown_name(path).to_lowercase();
    let folder = to.parent().unwrap_or(to);
    let entries = fs::read_dir(folder);
    let entries = entries.map_err(|error| format!("{}: {error}", folder.display()))?;
    let new = name(to);
    let same = entries
        .flatten()
        .map(|entry| entry.path())
        .find(|path| name(path) == new && is_other(path));
    // The disk can take two other spellings for one name as well.
    let is_there = to.symlink_metadata().is_ok() && is_other(to);
    Ok(same.or_else(|| is_there.then(|| to.to_owned())))
}

/// The change of the project file, when the project starts with the scene that moves.
fn start_scene_step(
    project: &ProjectState,
    old: &InContent,
    new: &InContent,
) -> Result<Option<Step>, String> {
    let from = old.path();
    let names_it = |scene: &str| {
        let file = project.paths.content_file(scene);
        file.is_some_and(|file| is_same_file(&file, &from))
    };
    let shown = project.file.display();
    let before = fs::read(&project.file).map_err(|error| format!("{shown}: {error}"))?;
    let text = std::str::from_utf8(&before).map_err(|error| format!("{shown}: {error}"))?;
    // The paths of the project file are from the first content folder.
    let content = project.paths.primary_content_dir();
    let new = content.and_then(|content| new.path_from(content).ok());
    let after = with_startup_scenes(text, |scene| {
        names_it(scene).then(|| new.clone().unwrap_or_default())
    });
    let after = after.map_err(|error| format!("{shown}: {error}"))?;
    if after == text {
        return Ok(None);
    }
    if new.is_none() {
        return Err(
            "The project starts with this scene, which has to stay in the first content folder"
                .to_owned(),
        );
    }
    Ok(Some(Step::Write {
        path: project.file.clone(),
        after: after.into_bytes(),
        before,
    }))
}
