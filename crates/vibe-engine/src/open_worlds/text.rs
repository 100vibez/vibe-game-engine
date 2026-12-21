//! A text scene read and built on the reader thread, for a change or a load in the
//! background without a pack (ADR-0166, decision 1).

use std::path::PathBuf;

use vibe_assets::AssetReader;

use super::reading::{in_units, ReadScene};
use crate::scene::{ComponentRegistry, RuntimeScene, SceneDocument, SceneError, SceneSources};
use crate::SceneSource;

/// Everything the thread needs to read a text scene: the source, and copies of what the
/// world has for it in the frame of the request.
pub(crate) struct TextRead {
    source: TextSource,
    registry: ComponentRegistry,
    sources: SceneSources,
    files: AssetReader,
}

/// Where the text of the scene is.
enum TextSource {
    File(PathBuf),
    Embedded(&'static str),
    Document(Box<SceneDocument>),
}

impl TextRead {
    /// The read of `source` with the registry, the sources of instances and the reader of
    /// files of the world.
    pub(crate) fn new(
        source: SceneSource,
        registry: ComponentRegistry,
        sources: SceneSources,
        files: AssetReader,
    ) -> Self {
        let source = match source {
            SceneSource::File(path) => TextSource::File(path),
            SceneSource::Embedded(json) => TextSource::Embedded(json),
            SceneSource::Document(document) => TextSource::Document(Box::new(document)),
        };
        Self {
            source,
            registry,
            sources,
            files,
        }
    }

    /// Reads the text, builds the runtime scene, checks it and divides it into units.
    pub(super) fn read(&self) -> Result<ReadScene, SceneError> {
        let document = match &self.source {
            TextSource::File(path) => {
                log::info!("Loading scene from {path:?} in the background");
                let bytes = self.files.read(path)?;
                let text = String::from_utf8(bytes).map_err(|error| {
                    SceneError::Io(std::io::Error::new(std::io::ErrorKind::InvalidData, error))
                })?;
                SceneDocument::from_json(&text)?
            }
            TextSource::Embedded(json) => SceneDocument::from_json(json)?,
            TextSource::Document(document) => (**document).clone(),
        };
        let built = RuntimeScene::build(&document, &self.sources, &self.registry)?;
        let mut read = in_units(built.scene)?;
        read.document = Some(Box::new(document));
        read.warnings = built.warnings;
        Ok(read)
    }
}
