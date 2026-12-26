//! The list of the game: the assets that no scene names, which the code of the game names
//! for a build (REQ-ASSET-012, criteria 2 and 4).

use std::collections::{BTreeMap, BTreeSet};

use vibe_assets::{AssetPath, AssetReader, AssetRoot, AssetType, IdentityName};

use super::{files_of_model, picture_of_sheet, SceneAssetsError};

/// The list of the game, read and checked: nothing is written for it yet.
pub(crate) struct ListOfTheGame {
    /// The names of the list, each in its one spelling: a path under the asset root.
    names: BTreeSet<String>,
    /// Each file that a model or a sheet of the list shows and that the list does not name
    /// itself, with that model or sheet.
    shown_by: BTreeMap<String, String>,
}

impl ListOfTheGame {
    /// Reads the list `more`: each name in its one spelling, a model with the picture
    /// files that its materials show, and a sheet with its picture. The kind of a name is
    /// told by its ending only.
    ///
    /// # Errors
    ///
    /// [`SceneAssetsError::OutsideTheRoot`] and [`SceneAssetsError::ListedScene`] for a
    /// name that a build cannot take, and [`SceneAssetsError::Listed`] for a model or a
    /// sheet that cannot be read.
    pub(crate) fn read<N: AsRef<str>>(
        more: &[N],
        root: &AssetRoot,
        reader: &AssetReader,
    ) -> Result<Self, SceneAssetsError> {
        let mut names = BTreeSet::new();
        let mut shown_by = BTreeMap::new();
        for given in more {
            let given = given.as_ref();
            let path = root.path_of(given);
            let path = path.map_err(|problem| unread(given, given, problem.to_string()))?;
            // An error shows a path as the list has it.
            let is_identity = IdentityName::parse(given).is_some();
            let given = if is_identity { path.as_str() } else { given };
            // A scene is told first, wherever its file is.
            if AssetType::from_path(&AssetPath::new(given)) == AssetType::Scene {
                return Err(SceneAssetsError::ListedScene {
                    name: given.to_owned(),
                });
            }
            let listed = name_under(root, given)?;
            let path = AssetPath::new(listed.as_str());
            let shown = if AssetType::from_path(&path) == AssetType::Mesh {
                files_of_model(&listed, root, reader)
            } else if path.extension().is_some_and(is_sheet_ending) {
                picture_of_sheet(&listed, root, reader).map(|picture| vec![picture])
            } else {
                Ok(Vec::new())
            };
            for file in shown.map_err(|error| unread(&listed, &listed, error))? {
                let file = AssetPath::new(file).as_str().to_owned();
                shown_by.entry(file).or_insert_with(|| listed.clone());
            }
            names.insert(listed);
        }
        shown_by.retain(|file, _| !names.contains(file));
        Ok(Self { names, shown_by })
    }

    /// Every asset that the list brings: its names and the files that they show.
    pub(crate) fn names(&self) -> impl Iterator<Item = &str> {
        let shown = self.shown_by.keys();
        self.names.iter().chain(shown).map(String::as_str)
    }

    /// The error for the file `name` of the list that cannot be read. `asset` is `name`, or
    /// the asset whose settings `name` is.
    pub(crate) fn unread(&self, name: &str, asset: &str, error: String) -> SceneAssetsError {
        let shown_by = self.shown_by.get(name).or_else(|| self.shown_by.get(asset));
        // A file that no model and no sheet of the list shows is a name of the list.
        unread(name, shown_by.map_or(asset, String::as_str), error)
    }
}

fn unread(name: &str, from: &str, error: String) -> SceneAssetsError {
    SceneAssetsError::Listed {
        name: name.to_owned(),
        from: from.to_owned(),
        error,
    }
}

/// The name of the list in its one spelling, which is a path against the asset root that
/// stays under it.
///
/// # Errors
///
/// [`SceneAssetsError::OutsideTheRoot`] for a name that is absolute, that begins with a drive
/// of Windows, or that leaves the root, also when it comes back and names a file under the root. A pack finds an asset by
/// the text of its name. Under the root every spelling of a path is one name; such a name
/// is another one, also for the same file, so the game would find the asset only when its
/// code asks with the very same text, which a build cannot check.
fn name_under(root: &AssetRoot, given: &str) -> Result<String, SceneAssetsError> {
    let name = AssetPath::new(given);
    let text = name.as_str();
    let leaves = text == ".." || text.starts_with("../");
    if text.is_empty() || name.is_absolute() || begins_with_a_drive(text) || leaves {
        return Err(SceneAssetsError::OutsideTheRoot {
            name: given.to_owned(),
            root: root.folder().to_owned(),
        });
    }
    Ok(text.to_owned())
}

/// Whether a name begins with a drive of Windows, such as `C:coin.gltf` or `C:/coin.gltf`.
/// Windows reads such a name from the drive and not from the asset root, also without a `/`
/// after the colon. The text tells it, so a list is refused on every system or on none.
fn begins_with_a_drive(name: &str) -> bool {
    matches!(name.as_bytes(), [letter, b':', ..] if letter.is_ascii_alphabetic())
}

/// Whether the ending of a name is that of a sheet file (`.vsheet`).
pub(super) fn is_sheet_ending(ending: &str) -> bool {
    ending.eq_ignore_ascii_case("vsheet")
}
