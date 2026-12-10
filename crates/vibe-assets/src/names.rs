//! The table from the name of an asset to its handle.

use std::collections::HashMap;

use crate::{AssetId, AssetPath, Handle};

/// The names of the assets of a game, each with its handle.
///
/// One name has one handle while the program runs, whoever asks and however the name is
/// spelled (see [`AssetPath`]). The table knows a name from the first time it is asked for;
/// whether the file exists plays no part.
///
/// ```
/// use vibe_assets::{AssetNames, Handle, Texture};
///
/// let mut names = AssetNames::default();
/// let wood: Handle<Texture> = names.handle("textures/wood.png");
/// assert_eq!(names.handle::<Texture>("./textures//wood.png"), wood);
/// assert_ne!(names.handle::<Texture>("textures/stone.png"), wood);
/// assert_eq!(names.name_of(wood.id()).map(|name| name.as_str()), Some("textures/wood.png"));
/// ```
#[derive(Debug, Default)]
pub struct AssetNames {
    ids: HashMap<AssetPath, AssetId>,
    names: HashMap<AssetId, AssetPath>,
}
vibe_core::resource!(AssetNames);

impl AssetNames {
    /// The handle of a name. A name that is new to the table gets a new handle.
    pub fn handle<T>(&mut self, name: &str) -> Handle<T> {
        let name = AssetPath::new(name);
        if let Some(id) = self.ids.get(&name) {
            return Handle::new(*id);
        }
        let id = AssetId::generate();
        self.ids.insert(name.clone(), id);
        self.names.insert(id, name);
        Handle::new(id)
    }

    /// The handle of a name, if the table knows the name.
    #[must_use]
    pub fn find<T>(&self, name: &str) -> Option<Handle<T>> {
        let id = self.ids.get(&AssetPath::new(name))?;
        Some(Handle::new(*id))
    }

    /// The name that a handle was made for.
    #[must_use]
    pub fn name_of(&self, id: AssetId) -> Option<&AssetPath> {
        self.names.get(&id)
    }

    /// The number of names.
    #[must_use]
    pub fn len(&self) -> usize {
        self.ids.len()
    }

    /// Whether the table has no name.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.ids.is_empty()
    }
}
