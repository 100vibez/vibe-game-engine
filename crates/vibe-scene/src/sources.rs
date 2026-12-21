//! Where the spawner gets the scene that an instance names (REQ-SCENE-018).

use std::sync::Arc;

use crate::{SceneDocument, SceneError};

/// The function behind [`SceneSources`].
type Read = dyn Fn(&str) -> Result<SceneDocument, SceneError> + Send + Sync;

/// Gives the scene of a path, for the instances of a scene.
///
/// The spawner uses the one that is a resource of the world, and [`SceneSources::files`]
/// when the world has none. A test, or a game that has its scenes as text in the program,
/// inserts its own:
///
/// ```
/// use vibe_scene::{SceneDocument, SceneError, SceneSources};
///
/// const TREE: &str = r#"{ "format_version": 3, "id": "00000000-0000-0000-0000-000000000001", "name": "Tree" }"#;
///
/// let sources = SceneSources::new(|path| match path {
///     "tree.vscene" => SceneDocument::from_json(TREE),
///     _ => Err(SceneError::Io(std::io::ErrorKind::NotFound.into())),
/// });
/// assert_eq!(sources.read("tree.vscene").expect("the scene").name, "Tree");
/// ```
#[derive(Clone)]
pub struct SceneSources(Arc<Read>);
vibe_core::resource!(SceneSources);

impl SceneSources {
    /// Sources that come from the given function. It gets the path as the instance names
    /// it, with `.` and `..` taken out.
    pub fn new(
        read: impl Fn(&str) -> Result<SceneDocument, SceneError> + Send + Sync + 'static,
    ) -> Self {
        Self(Arc::new(read))
    }

    /// Sources that are scene files. A path is relative to the working directory, as the
    /// path of a mesh is.
    #[must_use]
    pub fn files() -> Self {
        Self::new(|path| SceneDocument::load(path))
    }

    /// Reads the scene of a path.
    ///
    /// # Errors
    ///
    /// What the function of these sources returns; for [`SceneSources::files`], a file
    /// that cannot be read or is not a scene.
    pub fn read(&self, path: &str) -> Result<SceneDocument, SceneError> {
        (self.0)(path)
    }
}

impl Default for SceneSources {
    fn default() -> Self {
        Self::files()
    }
}
