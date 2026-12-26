//! Two assets with one identity, as when a file was copied together with its `.vmeta`: one keeps
//! the identity, and the others get new ones (REQ-ASSET-014, the amendment to ADR-0189).
//!
//! The editor does this when it reads the content. A game and the program that packs a project
//! write nothing: for them such an identity stays an error.

use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use vibe_assets::{
    vmeta_path_for, AssetGuid, AssetPath, AssetRegistry, IdentityError, IdentityName,
    RegistryError, VMeta,
};

use super::move_asset::{each_file, each_text};
use super::{EditorSession, NoticeLevel};
use crate::scene::is_scene_file;

/// The paths of the assets in their content folder, by their identities.
type Known = BTreeMap<AssetGuid, String>;

/// What a reading of the content came upon.
#[derive(Default)]
pub(super) struct Found {
    /// What is wrong.
    problems: Vec<RegistryError>,
    /// The files that got a new identity, a line for each, or why one did not.
    repairs: Vec<Result<String, String>>,
}

/// Has `registry` hold the assets under `folders`, which are in the project at `root`. When
/// several have one identity, the one that `known` has at its path keeps it, or else the one
/// whose path the scenes name.
pub(super) fn read_content(
    registry: &mut AssetRegistry,
    root: &Path,
    folders: &[PathBuf],
    known: &Known,
) -> Found {
    let mut problems = registry.scan_folders(root, folders);
    let content = Content {
        root,
        folders,
        known,
        named: OnceCell::new(),
    };
    let mut repairs = Vec::new();
    for (guid, files) in sharing(&problems) {
        if let Some((keeper, why)) = content.keeper(guid, &files) {
            let copies = files.iter().filter(|file| *file != keeper);
            repairs.extend(copies.map(|copy| content.renew(copy, guid, (keeper, why))));
        }
    }
    if repairs.iter().any(Result::is_ok) {
        problems = registry.scan_folders(root, folders);
    }
    Found { problems, repairs }
}

/// The files that have an identity together, by that identity.
fn sharing(problems: &[RegistryError]) -> BTreeMap<AssetGuid, BTreeSet<PathBuf>> {
    let mut sharing: BTreeMap<_, BTreeSet<_>> = BTreeMap::new();
    for problem in problems {
        if let RegistryError::SharedGuid {
            guid,
            first,
            second,
        } = problem
        {
            let files = [first, second].map(PathBuf::from);
            sharing.entry(*guid).or_default().extend(files);
        }
    }
    sharing
}

struct Content<'a> {
    root: &'a Path,
    folders: &'a [PathBuf],
    known: &'a Known,
    /// The paths that the scenes give for each identity, read when they are asked for.
    named: OnceCell<BTreeMap<AssetGuid, HashSet<AssetPath>>>,
}

impl Content<'_> {
    /// Which of `files` keeps the identity that they share, and why. `None` when nothing says so.
    fn keeper<'f>(
        &self,
        guid: AssetGuid,
        files: &'f BTreeSet<PathBuf>,
    ) -> Option<(&'f PathBuf, &'static str)> {
        let is_known = |file: &Path| {
            let known = self.known.get(&guid);
            known.is_some_and(|known| path_from(self.root, file).as_ref() == Some(known))
        };
        if let Some(keeper) = only(files, is_known) {
            return Some((keeper, "the project had it there before"));
        }
        let named = self.named.get_or_init(|| names_in_scenes(self.folders));
        let named = named.get(&guid)?;
        let is_named = |file: &Path| {
            path_from(self.root, file).is_some_and(|path| named.contains(&AssetPath::new(path)))
        };
        Some((only(files, is_named)?, "scenes name it by this path"))
    }

    /// Gives `copy` an identity of its own in place of `shared`. Returns the line for the
    /// Console.
    fn renew(
        &self,
        copy: &Path,
        shared: AssetGuid,
        (keeper, why): (&Path, &str),
    ) -> Result<String, String> {
        let shown = |file: &Path| {
            let inside = file.strip_prefix(self.root).unwrap_or(file);
            inside.display().to_string()
        };
        let (copy_shown, keeper) = (shown(copy), shown(keeper));
        write_new(copy, shared)
            .map(|()| {
                format!(
                    "'{keeper}' and '{copy_shown}' had one identity. '{keeper}' keeps it: {why}. \
                     '{copy_shown}' has a new one"
                )
            })
            .map_err(|error| format!("'{copy_shown}' gets no identity of its own: {error}"))
    }
}

/// The one of `files` for which `is_it` holds. `None` when it holds for several.
fn only(files: &BTreeSet<PathBuf>, is_it: impl Fn(&Path) -> bool) -> Option<&PathBuf> {
    let mut found = files.iter().filter(|file| is_it(file));
    found.next().filter(|_| found.next().is_none())
}

/// The path of `file` from `folder`, as the registry and the scenes write it.
fn path_from(folder: &Path, file: &Path) -> Option<String> {
    let inside = file.strip_prefix(folder).ok()?;
    Some(inside.to_string_lossy().replace('\\', "/"))
}

/// The paths that the scenes under `folders` give beside the identities.
fn names_in_scenes(folders: &[PathBuf]) -> BTreeMap<AssetGuid, HashSet<AssetPath>> {
    let mut named: BTreeMap<_, HashSet<_>> = BTreeMap::new();
    each_file(folders, &mut |file| {
        if !is_scene_file(file) {
            return;
        }
        let text = fs::read_to_string(file).unwrap_or_default();
        let Ok(scene) = serde_json::from_str(&text) else {
            log::warn!("{}: not read for the names of assets", file.display());
            return;
        };
        each_text(&scene, &mut |text| {
            if let Some(Ok(name)) = IdentityName::parse(text) {
                let path = name.hint.map(AssetPath::new);
                named.entry(name.guid).or_default().extend(path);
            }
        });
    });
    named
}

/// Writes a new identity into the `.vmeta` of `file` in place of `shared`. Every other byte
/// stays, so its import settings do.
fn write_new(file: &Path, shared: AssetGuid) -> Result<(), String> {
    let beside = vmeta_path_for(file);
    // Writing goes through a link, and would take the identity from the file that keeps it.
    if beside.is_symlink() {
        return Err("its .vmeta is a link to another one".to_owned());
    }
    let text = fs::read_to_string(&beside).map_err(|error| error.to_string())?;
    let new = AssetGuid::new();
    let text = text.replacen(&shared.to_string(), &new.to_string(), 1);
    let has_new = VMeta::from_json(&text).is_ok_and(|metadata| metadata.guid == new);
    if !has_new {
        return Err("its .vmeta is not written as the editor writes it".to_owned());
    }
    fs::write(&beside, text).map_err(|error| error.to_string())
}

impl EditorSession {
    /// Has the registry hold the files that are in the content folders now.
    pub(super) fn rescan_content(&mut self) {
        let (Some(project), Some(registry)) = (&self.project, &mut self.asset_registry) else {
            return;
        };
        // An identity that nobody could decide on says nothing about the file that has it.
        let entries = registry.iter();
        let known = entries.filter(|entry| !self.asset_root.undecided.contains(&entry.guid));
        let known = known.map(|entry| (entry.guid, entry.source_path.clone()));
        let known: Known = known.collect();
        let folders = &project.paths.content_dirs;
        let found = read_content(registry, &project.root, folders, &known);
        self.tell_found(&found);
        self.read_identities_again();
    }

    /// Writes what a reading of the content came upon into the Console, a line for each.
    pub(super) fn tell_found(&mut self, found: &Found) {
        self.asset_root.undecided = sharing(&found.problems).into_keys().collect();
        for repair in &found.repairs {
            let (level, line) = match repair {
                Ok(line) => (NoticeLevel::Warn, line),
                Err(line) => (NoticeLevel::Error, line),
            };
            self.notify(level, format!("Asset identities: {line}"));
        }
        for problem in &found.problems {
            self.notify(NoticeLevel::Error, format!("Asset identities: {problem}"));
        }
    }

    /// Reads the content again when the identities that the disk has now give an asset of the
    /// project to several files. An import reads it at its end.
    pub(super) fn repair_shared_identities(&mut self) {
        if !self.importing() && self.has_new_shared_identity() {
            self.rescan_content();
        }
    }

    /// Whether several files have the identity of an asset of the project, but for those of
    /// which it is known that nothing decides.
    fn has_new_shared_identity(&self) -> bool {
        let is_shared = |guid: AssetGuid| {
            let path = self
                .asset_root()
                .path_of(&IdentityName::new(guid).to_string());
            matches!(path, Err(IdentityError::Several { .. }))
        };
        let entries = self.asset_registry.iter().flat_map(AssetRegistry::iter);
        let mut guids = entries.map(|entry| entry.guid);
        guids.any(|guid| !self.asset_root.undecided.contains(&guid) && is_shared(guid))
    }
}

#[cfg(test)]
mod tests;
