//! The files that move together: the asset, and what only a moving glTF model uses.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use vibe_assets::AssetType;

use super::files::Step;
use super::models::{is_model, models_in, Model};
use super::plan::{check_free, moving};
use super::users::PathUser;

/// What moves with an asset, and the changes on the disk for it.
pub(super) struct Group {
    /// The asset, and the pictures and buffers that come along, each with its new path.
    pub(super) assets: Vec<(PathBuf, PathBuf)>,
    pub(super) steps: Vec<Step>,
    /// The models that stay and get new links.
    pub(super) relinked: Vec<PathBuf>,
    /// The models that cannot be read, which may name what moves.
    pub(super) unreadable: Vec<PathUser>,
}

impl Group {
    /// The group of the move of an asset in one of the folders `contents`. The files `along` come
    /// along, or without them those that only the model uses.
    pub(super) fn of(
        contents: &[PathBuf],
        asset: (PathBuf, PathBuf),
        along: Option<&[PathBuf]>,
    ) -> Result<Self, String> {
        let (from, to) = asset.clone();
        let mut group = Self {
            assets: vec![asset],
            steps: Vec::new(),
            relinked: Vec::new(),
            unreadable: Vec::new(),
        };
        let mut models = Vec::new();
        if is_model(&from) || is_picture(&from) {
            (models, group.unreadable) = models_in(contents, &from);
        }
        if is_model(&from) && from.parent() != to.parent() {
            group.add_companions(&models, (&from, &to), along)?;
        }
        group.add_renames()?;
        group.add_links(&models)?;
        Ok(group)
    }

    /// Adds the files under the folder of the model `from` that no other model uses, or those of
    /// `along`. They keep their places beside it.
    fn add_companions(
        &mut self,
        models: &[Model],
        (from, to): (&Path, &Path),
        along: Option<&[PathBuf]>,
    ) -> Result<(), String> {
        if !models.iter().any(|model| model.file == from) {
            // It would lose its files without a word.
            return Err("The links of the model cannot be read".to_owned());
        }
        let (old, new) = (folder_of(from), folder_of(to));
        let files = along.map_or_else(|| own_files(models, from), <[PathBuf]>::to_vec);
        for file in files {
            let new = file.strip_prefix(old).map(|inside| new.join(inside));
            self.assets.extend(new.ok().map(|new| (file, new)));
        }
        Ok(())
    }

    fn add_renames(&mut self) -> Result<(), String> {
        let mut made = BTreeSet::new();
        let mut renames = Vec::new();
        for (from, to) in &self.assets {
            let folders = to.ancestors().skip(1);
            made.extend(folders.take_while(|f| !f.exists()).map(Path::to_owned));
            for (from, to) in moving(from, to)? {
                check_free(&from, &to)?;
                renames.push(Step::Rename { from, to });
            }
        }
        // Sorted, so a folder comes before those in it.
        self.steps.extend(made.into_iter().map(Step::MakeFolder));
        self.steps.extend(renames);
        Ok(())
    }

    /// Adds the new links of the models that move or name what moves.
    fn add_links(&mut self, models: &[Model]) -> Result<(), String> {
        let real = |file: &Path| fs::canonicalize(file).unwrap_or_else(|_| file.to_owned());
        let moves: Vec<_> = (self.assets.iter())
            .map(|(from, to)| (real(from), to.clone()))
            .collect();
        let place_of = |file: &Path| {
            let file_now = real(file);
            let moved = moves.iter().find(|(from, _)| *from == file_now);
            moved.map_or_else(|| file.to_owned(), |(_, to)| to.clone())
        };
        for model in models {
            let path = place_of(&model.file);
            if let Some(text) = model.text_in(folder_of(&path), &place_of)? {
                let stays = path == model.file;
                self.relinked.extend(stays.then(|| path.clone()));
                self.steps.push(Step::Write {
                    before: model.text().as_bytes().to_vec(),
                    after: text.into_bytes(),
                    path,
                });
            }
        }
        Ok(())
    }
}

/// The files under the folder of the model `file` that no other of `models` names.
pub(super) fn own_files(models: &[Model], file: &Path) -> Vec<PathBuf> {
    let (its, others): (Vec<_>, Vec<_>) = models.iter().partition(|model| model.file == file);
    let others = others.into_iter().flat_map(Model::files);
    let shared: BTreeSet<_> = others
        .filter_map(|file| fs::canonicalize(file).ok())
        .collect();
    let is_shared = |file: &Path| fs::canonicalize(file).is_ok_and(|real| shared.contains(&real));
    let files = its.into_iter().flat_map(Model::files);
    files
        .filter(|one| one.starts_with(folder_of(file)) && !is_shared(one))
        .map(Path::to_owned)
        .collect()
}

fn is_picture(file: &Path) -> bool {
    let ending = file.extension().and_then(|ending| ending.to_str());
    ending.is_some_and(|ending| AssetType::from_extension(ending) == AssetType::Texture)
}

fn folder_of(file: &Path) -> &Path {
    file.parent().unwrap_or(file)
}
