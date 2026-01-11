//! Asset browser types and data structures.
//!
//! This module contains the core types used by the asset browser:
//! - Asset type classification
//! - Filter categories
//! - Asset entry structures
//! - Events

use std::path::{Path, PathBuf};

use glam::Vec2;
use vibe_assets::{AssetGuid, AssetTypeId};
use vibe_ui::widgets::tree::TreeNode;

/// Supported asset types.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AssetType {
    /// Folder (directory).
    Folder,
    /// GLTF 3D model (.gltf).
    Gltf,
    /// GLB 3D model (.glb).
    Glb,
    /// PNG image (.png).
    Png,
    /// JPEG image (.jpg, .jpeg).
    Jpg,
    /// Vibe scene file (.vibe).
    VibeScene,
    /// Unknown or unsupported file type.
    Unknown,
}

impl AssetType {
    /// Returns the asset type based on file extension.
    pub fn from_extension(ext: &str) -> Self {
        match ext.to_lowercase().as_str() {
            "gltf" => AssetType::Gltf,
            "glb" => AssetType::Glb,
            "png" => AssetType::Png,
            "jpg" | "jpeg" => AssetType::Jpg,
            "vibe" | "json" => AssetType::VibeScene,
            _ => AssetType::Unknown,
        }
    }

    /// Returns the icon character for this asset type.
    pub fn icon(&self) -> &'static str {
        match self {
            AssetType::Folder => "\u{1F4C1}",                // Folder icon
            AssetType::Gltf | AssetType::Glb => "\u{1F4E6}", // Package/3D model
            AssetType::Png | AssetType::Jpg => "\u{1F5BC}",  // Image/picture
            AssetType::VibeScene => "\u{1F3AC}",             // Scene/clapper
            AssetType::Unknown => "\u{1F4C4}",               // Generic file
        }
    }

    /// Returns the display name for this asset type.
    #[allow(dead_code)] // Public API for UI display
    pub fn display_name(&self) -> &'static str {
        match self {
            AssetType::Folder => "Folder",
            AssetType::Gltf => "GLTF Model",
            AssetType::Glb => "GLB Model",
            AssetType::Png => "PNG Image",
            AssetType::Jpg => "JPEG Image",
            AssetType::VibeScene => "Scene",
            AssetType::Unknown => "File",
        }
    }

    /// Returns true if this is a supported asset type (not Unknown or Folder).
    pub fn is_asset(&self) -> bool {
        !matches!(self, AssetType::Folder | AssetType::Unknown)
    }

    /// Returns true if this asset type supports thumbnail generation.
    #[allow(dead_code)] // Public API for thumbnail generation decisions
    pub fn supports_thumbnail(&self) -> bool {
        matches!(
            self,
            AssetType::Png | AssetType::Jpg | AssetType::Gltf | AssetType::Glb
        )
    }

    /// Returns true if this is a 3D mesh asset type.
    #[allow(dead_code)] // Public API for asset type queries
    pub fn is_mesh(&self) -> bool {
        matches!(self, AssetType::Gltf | AssetType::Glb)
    }

    /// Converts from the vibe-assets `AssetTypeId` to the browser's `AssetType`.
    ///
    /// This is used when populating the browser from the asset registry.
    pub fn from_asset_type_id(type_id: AssetTypeId) -> Self {
        match type_id {
            AssetTypeId::Mesh => AssetType::Gltf, // Registry doesn't distinguish Gltf/Glb
            AssetTypeId::Texture2D | AssetTypeId::TextureCube => AssetType::Png, // Registry doesn't distinguish Png/Jpg
            AssetTypeId::Scene | AssetTypeId::Prefab => AssetType::VibeScene,
            AssetTypeId::Material
            | AssetTypeId::Shader
            | AssetTypeId::Audio
            | AssetTypeId::Animation
            | AssetTypeId::BufferBlob
            | AssetTypeId::Unknown => AssetType::Unknown,
        }
    }
}

/// Filter category for the asset browser.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum AssetFilter {
    /// Show all assets (no filtering by type).
    #[default]
    All,
    /// Show only mesh/3D model assets (GLTF, GLB).
    Meshes,
    /// Show only texture/image assets (PNG, JPG).
    Textures,
    /// Show only scene assets (.vibe).
    Scenes,
    /// Show other/unknown asset types.
    Other,
}

impl AssetFilter {
    /// Returns the display label for this filter.
    pub fn label(&self) -> &'static str {
        match self {
            AssetFilter::All => "All",
            AssetFilter::Meshes => "Meshes",
            AssetFilter::Textures => "Textures",
            AssetFilter::Scenes => "Scenes",
            AssetFilter::Other => "Other",
        }
    }

    /// Returns all filter variants in order.
    pub fn all_filters() -> &'static [AssetFilter] {
        &[
            AssetFilter::All,
            AssetFilter::Meshes,
            AssetFilter::Textures,
            AssetFilter::Scenes,
            AssetFilter::Other,
        ]
    }

    /// Checks if an asset type matches this filter.
    pub fn matches(&self, asset_type: AssetType) -> bool {
        match self {
            AssetFilter::All => true,
            AssetFilter::Meshes => matches!(asset_type, AssetType::Gltf | AssetType::Glb),
            AssetFilter::Textures => matches!(asset_type, AssetType::Png | AssetType::Jpg),
            AssetFilter::Scenes => matches!(asset_type, AssetType::VibeScene),
            AssetFilter::Other => matches!(asset_type, AssetType::Unknown),
        }
    }
}

/// Represents a single asset entry in the browser.
#[derive(Debug, Clone)]
pub struct AssetEntry {
    /// Unique identifier for this entry.
    pub id: u64,
    /// Full path to the asset.
    pub path: PathBuf,
    /// Display name (filename without extension for files, directory name for folders).
    pub name: String,
    /// Asset type.
    pub asset_type: AssetType,
    /// Whether this entry is expanded (for folders).
    pub expanded: bool,
    /// Child entries (for folders).
    pub children: Vec<AssetEntry>,
    /// Persistent GUID from the asset registry (if available).
    ///
    /// This is `Some` when the asset has been registered in the asset registry
    /// (has a .vmeta file with a valid GUID). `None` for folders or unregistered assets.
    pub guid: Option<AssetGuid>,
}

impl AssetEntry {
    /// Creates a new asset entry from a path.
    pub fn new(id: u64, path: PathBuf) -> Self {
        let is_dir = path.is_dir();
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("Unknown")
            .to_string();

        let asset_type = if is_dir {
            AssetType::Folder
        } else {
            path.extension()
                .and_then(|e| e.to_str())
                .map_or(AssetType::Unknown, AssetType::from_extension)
        };

        Self {
            id,
            path,
            name,
            asset_type,
            expanded: false,
            children: Vec::new(),
            guid: None,
        }
    }

    /// Creates a new asset entry from an asset registry entry.
    ///
    /// This is used when populating the browser from the asset registry.
    pub fn from_registry_entry(
        id: u64,
        guid: AssetGuid,
        source_path: &str,
        type_id: AssetTypeId,
        base_path: &Path,
    ) -> Self {
        let path = base_path.join(source_path);
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("Unknown")
            .to_string();

        // Try to get more specific asset type from file extension if available
        let asset_type = path
            .extension()
            .and_then(|e| e.to_str())
            .map(AssetType::from_extension)
            .filter(|t| *t != AssetType::Unknown)
            .unwrap_or_else(|| AssetType::from_asset_type_id(type_id));

        Self {
            id,
            path,
            name,
            asset_type,
            expanded: false,
            children: Vec::new(),
            guid: Some(guid),
        }
    }

    /// Returns true if this entry is a folder.
    pub fn is_folder(&self) -> bool {
        self.asset_type == AssetType::Folder
    }

    /// Returns true if this entry has children.
    pub fn has_children(&self) -> bool {
        !self.children.is_empty()
    }

    /// Converts this entry to a `TreeNode` for display.
    #[allow(dead_code)] // Used by to_tree_nodes() public API
    pub fn to_tree_node(&self) -> TreeNode {
        let label = format!("{} {}", self.asset_type.icon(), self.name);
        let mut node = TreeNode::new(self.id, label).with_expanded(self.expanded);

        if !self.children.is_empty() {
            let children: Vec<TreeNode> = self.children.iter().map(Self::to_tree_node).collect();
            node = node.with_children(children);
        }

        node
    }

    /// Returns the relative path from root for display in flat filtered mode.
    pub fn relative_path(&self, root: &Path) -> String {
        self.path
            .strip_prefix(root)
            .map_or_else(|_| self.name.clone(), |p| p.to_string_lossy().to_string())
    }

    /// Returns true if this entry has a valid GUID from the asset registry.
    #[allow(dead_code)] // Public API for GUID status checks
    pub fn has_guid(&self) -> bool {
        self.guid.is_some()
    }
}

/// A flattened asset entry used for search results.
#[derive(Debug, Clone)]
pub struct FlatAssetEntry {
    /// The asset entry reference (by ID).
    pub id: u64,
    /// Full path to the asset.
    pub path: PathBuf,
    /// Display name (filename).
    pub name: String,
    /// Relative path from root for display.
    pub relative_path: String,
    /// Asset type.
    pub asset_type: AssetType,
    /// Persistent GUID from the asset registry (if available).
    pub guid: Option<AssetGuid>,
}

impl FlatAssetEntry {
    /// Returns true if this entry has a valid GUID from the asset registry.
    #[allow(dead_code)] // Public API for GUID status checks
    pub fn has_guid(&self) -> bool {
        self.guid.is_some()
    }
}

/// Events emitted by the asset browser.
#[derive(Debug, Clone)]
pub enum AssetBrowserEvent {
    /// An asset was selected (single click).
    Selected(PathBuf, AssetType),
    /// An asset was opened (double click).
    Opened(PathBuf, AssetType),
    /// A folder was expanded.
    FolderExpanded(PathBuf),
    /// A folder was collapsed.
    FolderCollapsed(PathBuf),
    /// Search query changed.
    SearchChanged(String),
    /// Filter type changed.
    FilterChanged(AssetFilter),
    /// Drag started on an asset.
    DragStart {
        /// Path to the asset being dragged.
        path: PathBuf,
        /// Type of the asset being dragged.
        asset_type: AssetType,
    },
    /// Asset is being dragged (position updated).
    DragMove {
        /// Path to the asset being dragged.
        path: PathBuf,
        /// Type of the asset being dragged.
        asset_type: AssetType,
        /// Current mouse position.
        position: Vec2,
    },
    /// Drag ended (mouse released).
    DragEnd {
        /// Path to the asset that was dragged.
        path: PathBuf,
        /// Type of the asset being dragged.
        asset_type: AssetType,
        /// Final mouse position.
        position: Vec2,
    },
    /// Drag was cancelled (e.g., focus lost).
    DragCancelled,
    /// Context menu requested (right-click on asset).
    ContextMenu {
        /// Path to the asset.
        path: PathBuf,
        /// Type of the asset.
        asset_type: AssetType,
        /// Screen position where context menu should appear.
        position: Vec2,
    },
}

/// State for an active drag operation from the asset browser.
#[derive(Debug, Clone)]
pub struct AssetDragState {
    /// Path to the asset being dragged.
    pub path: PathBuf,
    /// Type of the asset being dragged.
    pub asset_type: AssetType,
    /// Display name of the asset (for drag preview).
    pub name: String,
    /// Position where drag started.
    #[allow(dead_code)] // Reserved for drag delta calculations
    pub start_position: Vec2,
    /// Current mouse position.
    pub current_position: Vec2,
    /// Whether drag threshold has been exceeded.
    pub drag_active: bool,
}
