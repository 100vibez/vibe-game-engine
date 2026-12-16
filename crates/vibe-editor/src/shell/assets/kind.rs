//! The kinds of file the Assets pane tells apart, and the filter by kind.
//!
//! A kind has a name, an icon and a colour (`docs/editor/design.md`, "Colour"); the icon's
//! shape carries the meaning and the colour helps a glance, so no kind is told by colour alone.

use std::path::Path;

use crate::scene::is_scene_file;
use crate::shell::icons;
use crate::shell::theme::tokens;

/// What kind of file an entry is, by its extension.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum AssetKind {
    /// A directory.
    Folder,
    /// A 3D model: `.gltf` or `.glb`.
    Model,
    /// An image: `.png`, `.jpg` or `.jpeg`.
    Texture,
    /// An image of high dynamic range for a sky: `.hdr` or `.exr`.
    Sky,
    /// A sound: `.ogg`, `.wav`, `.mp3` or `.flac`, or a `.vsound` file that describes a sound
    /// that the engine computes.
    Sound,
    /// A scene: a file whose name ends in `.vscene`.
    Scene,
    /// Any other file.
    Other,
}

impl AssetKind {
    /// The kind of a file, from the ending of its name; case is ignored.
    pub(super) fn of_file(path: &Path) -> Self {
        if is_scene_file(path) {
            return Self::Scene;
        }
        match extension(path).as_deref() {
            Some("gltf" | "glb") => Self::Model,
            Some("png" | "jpg" | "jpeg") => Self::Texture,
            Some("hdr" | "exr") => Self::Sky,
            Some("ogg" | "wav" | "mp3" | "flac" | "vsound") => Self::Sound,
            _ => Self::Other,
        }
    }

    /// The name of the kind, as the tile and the list show it.
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Folder => "Folder",
            Self::Model => "Model",
            Self::Texture => "Texture",
            Self::Sky => "Sky",
            Self::Sound => "Sound",
            Self::Scene => "Scene",
            Self::Other => "File",
        }
    }

    /// The icon of the kind.
    pub(super) fn icon(self) -> char {
        match self {
            Self::Folder => icons::FOLDER,
            Self::Model => icons::MESH,
            Self::Texture => icons::TEXTURE,
            Self::Sky => icons::SKY,
            Self::Sound => icons::SOUND,
            Self::Scene => icons::SCENE,
            Self::Other => icons::FILE,
        }
    }

    /// The colour of the kind's icon and of the strip under its thumbnail.
    pub(super) fn colour(self) -> egui::Color32 {
        match self {
            Self::Folder => tokens::KIND_FOLDER,
            Self::Model => tokens::KIND_MESH,
            Self::Texture => tokens::KIND_TEXTURE,
            Self::Sky => tokens::KIND_SKY,
            Self::Sound => tokens::KIND_SOUND,
            Self::Scene => tokens::KIND_SCENE,
            Self::Other => tokens::KIND_OTHER,
        }
    }

    /// Whether the pane shows a file of this kind by its name without the extension: the
    /// kind, shown beside it, says what the extension would.
    pub(super) fn hides_extension(self) -> bool {
        !matches!(self, Self::Folder | Self::Other)
    }
}

/// The extension of `path` in lower case, if it has one.
pub(super) fn extension(path: &Path) -> Option<String> {
    path.extension()
        .and_then(|extension| extension.to_str())
        .map(str::to_lowercase)
}

/// The words for the kind of a file in the pane: the kind's name, or for a file of no known
/// kind its extension, as "TXT file".
pub(super) fn describe(path: &Path, kind: AssetKind) -> String {
    if kind != AssetKind::Other {
        return kind.label().to_string();
    }
    match extension(path) {
        Some(extension) if !extension.is_empty() => {
            format!("{} file", extension.to_uppercase())
        }
        _ => kind.label().to_string(),
    }
}

/// The filter by kind of the pane.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum KindFilter {
    /// Every file.
    #[default]
    All,
    /// Files of one kind only.
    Only(AssetKind),
}

impl KindFilter {
    /// Every filter, in the order of the menu.
    pub(super) const ALL: [Self; 7] = [
        Self::All,
        Self::Only(AssetKind::Model),
        Self::Only(AssetKind::Texture),
        Self::Only(AssetKind::Sky),
        Self::Only(AssetKind::Sound),
        Self::Only(AssetKind::Scene),
        Self::Only(AssetKind::Other),
    ];

    /// The name of the filter, in the menu and on the pill of the toolbar.
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::All => "All kinds",
            Self::Only(AssetKind::Folder) => "Folders",
            Self::Only(AssetKind::Model) => "Models",
            Self::Only(AssetKind::Texture) => "Textures",
            Self::Only(AssetKind::Sky) => "Skies",
            Self::Only(AssetKind::Sound) => "Sounds",
            Self::Only(AssetKind::Scene) => "Scenes",
            Self::Only(AssetKind::Other) => "Other",
        }
    }

    /// Whether a file of `kind` passes the filter.
    pub(super) fn matches(self, kind: AssetKind) -> bool {
        match self {
            Self::All => true,
            Self::Only(only) => kind == only,
        }
    }
}
