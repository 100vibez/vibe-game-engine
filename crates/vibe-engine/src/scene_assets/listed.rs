//! The list of the game: the assets that no scene names, which the code of the game names
//! for a build (REQ-ASSET-012, criteria 2 and 4).

use std::collections::{BTreeMap, BTreeSet};

use vibe_assets::{AssetPath, AssetReader, AssetRoot, AssetType};

use super::{files_of_model, picture_of_sheet, SceneAssetsError};

/// The list of the game, read and checked: nothing is written for it yet.
pub(crate) struct ListOfTheGame {
    /// The names of the list, each in its one spelling and against the asset root.
    names: BTreeSet<String>,
    /// Each file that a model or a sheet of the list shows and that the list does not name
    /// itself, with that model or sheet.
    shown_by: BTreeMap<String, String>,
}

impl ListOfTheGame {
    /// Reads the list `more`: each name against the asset root, a model with the picture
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

/// The name of a file of the list against the asset root, in its one spelling.
///
/// A name that is absolute, or that leaves the root and comes back, names a file in the
/// folder of the root: it is brought to the path against that folder, as the reader of a
/// pack and the pictures of a model are (a game finds an asset of a pack by that path
/// only). Only the text is looked at, never the file system.
///
/// # Errors
///
/// [`SceneAssetsError::OutsideTheRoot`] for a name that is not a file under the root: the
/// game of a build, in another folder, would not find it.
fn name_under(root: &AssetRoot, given: &str) -> Result<String, SceneAssetsError> {
    let file = AssetPath::new(root.file_of(given));
    let folder = AssetPath::new(root.folder().to_string_lossy());
    let folder = folder.as_str();
    let name = if folder.is_empty() {
        Some(file.as_str())
    } else {
        let rest = file.as_str().strip_prefix(folder);
        // Only the root of the file system ends in the separator.
        let whole_part = folder.ends_with('/');
        rest.and_then(|rest| {
            if whole_part {
                Some(rest)
            } else {
                rest.strip_prefix('/')
            }
        })
    };
    let name = name.map(AssetPath::new);
    let inside = |name: &AssetPath| {
        let text = name.as_str();
        !(text.is_empty() || name.is_absolute() || text == ".." || text.starts_with("../"))
    };
    match name.filter(inside) {
        Some(name) => Ok(name.as_str().to_owned()),
        None => Err(SceneAssetsError::OutsideTheRoot {
            name: given.to_owned(),
            root: root.folder().to_owned(),
        }),
    }
}

/// Whether the ending of a name is that of a sheet file (`.vsheet`).
fn is_sheet_ending(ending: &str) -> bool {
    ending.eq_ignore_ascii_case("vsheet")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn under(root: &str, given: &str) -> Option<String> {
        name_under(&AssetRoot::new(root), given).ok()
    }

    /// REQ-ASSET-012, criterion 2: a name of the list is the path of the file against the
    /// asset root, however the file is spelled.
    #[test]
    fn req_asset_012_a_name_of_the_list_is_read_against_the_root() {
        let inside = Some("textures/wood.png".to_owned());
        for root in [
            "/games/chess",
            "/games/chess/",
            "/games/./chess",
            "games/chess",
        ] {
            assert_eq!(under(root, "textures//wood.png"), inside, "{root}");
            assert_eq!(under(root, "../chess/textures/wood.png"), inside, "{root}");
        }
        assert_eq!(
            under("/games/chess", "/games/chess/textures/wood.png"),
            inside
        );
        assert_eq!(
            under("/games/chess", "/games/x/../chess/textures/wood.png"),
            inside
        );
        assert_eq!(under("/", "/textures/wood.png"), inside);
        assert_eq!(under("", "./textures/wood.png"), inside);
    }

    /// REQ-ASSET-012, criterion 4: a name that is not a file under the asset root is told.
    #[test]
    fn req_asset_012_a_name_of_the_list_outside_the_root_is_told() {
        for outside in [
            "/games/chessboard/wood.png",
            "/games/wood.png",
            "../wood.png",
        ] {
            assert_eq!(under("/games/chess", outside), None, "{outside}");
        }
        assert_eq!(under("/games/chess", "/games/chess"), None);
        assert_eq!(under("/games/chess", "textures/../.."), None);
        assert_eq!(under("games/chess", "/games/chess/wood.png"), None);
        for outside in [
            "/games/chess/wood.png",
            "../wood.png",
            "a/../../wood.png",
            "",
            "..",
        ] {
            assert_eq!(under("", outside), None, "{outside}");
        }
    }
}
