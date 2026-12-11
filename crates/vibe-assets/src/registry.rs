//! Asset registry for tracking and managing project assets.
//!
//! The registry maintains metadata about all assets in a project, including:
//! - Persistent GUIDs for stable asset identity
//! - Source file paths and content hashes
//! - Import settings and tool versions
//! - Dependencies between assets
//!
//! The registry can be saved to binary format for fast loading or JSON for debugging.
//!
//! # Examples
//!
//! Creating a registry and adding entries:
//!
//! ```
//! use vibe_assets::{AssetRegistry, AssetRegistryEntry, AssetGuid, AssetTypeId};
//!
//! // Create an empty registry
//! let mut registry = AssetRegistry::new();
//!
//! // Create an asset entry
//! let guid = AssetGuid::from_bytes([1u8; 16]);
//! let entry = AssetRegistryEntry::new(guid, "textures/wood.png", AssetTypeId::Texture2D)
//!     .with_content_hash(0x12345678)
//!     .with_tool_version(1);
//!
//! // Insert into registry
//! registry.insert(entry);
//!
//! // Look up by GUID
//! let retrieved = registry.get(guid).expect("entry should exist");
//! assert_eq!(retrieved.source_path, "textures/wood.png");
//!
//! // Look up by path
//! let by_path = registry.get_by_path("textures/wood.png");
//! assert!(by_path.is_some());
//! ```
//!
//! Working with dependencies:
//!
//! ```
//! use vibe_assets::{AssetRegistry, AssetRegistryEntry, AssetGuid, AssetTypeId};
//!
//! let mut registry = AssetRegistry::new();
//!
//! // Create assets with dependencies: material depends on texture
//! let texture_guid = AssetGuid::from_bytes([1u8; 16]);
//! let material_guid = AssetGuid::from_bytes([2u8; 16]);
//!
//! let texture = AssetRegistryEntry::new(texture_guid, "wood.png", AssetTypeId::Texture2D);
//! let material = AssetRegistryEntry::new(material_guid, "wood.mat", AssetTypeId::Material)
//!     .with_dependencies(vec![texture_guid]);
//!
//! registry.insert(texture);
//! registry.insert(material);
//!
//! // Resolve transitive dependencies
//! let closure = registry.resolve_closure(&[material_guid]);
//! assert!(closure.contains(&texture_guid));
//! assert!(closure.contains(&material_guid));
//! ```

use std::collections::{HashMap, HashSet, VecDeque};
use std::fs;
use std::io::{Read as IoRead, Write as IoWrite};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::guid::AssetGuid;
use crate::path::{AssetType, AssetTypeId};
use crate::vmeta::{load_or_create_vmeta, VMetaError};

/// Magic bytes identifying a registry file: "VIBEREG\0"
pub const REGISTRY_MAGIC: [u8; 8] = *b"VIBEREG\0";

/// Current registry file format version.
pub const REGISTRY_VERSION: u32 = 1;

/// Errors that can occur when working with the asset registry.
#[derive(Debug, Error)]
pub enum RegistryError {
    /// Failed to read or write a file.
    #[error("IO error for path '{path}': {source}")]
    IoError {
        /// Path to the file.
        path: PathBuf,
        /// Underlying IO error.
        #[source]
        source: std::io::Error,
    },

    /// Failed to work with a .vmeta file.
    #[error("VMeta error: {0}")]
    VMetaError(#[from] VMetaError),

    /// Invalid magic bytes in registry file.
    #[error("Invalid magic bytes in registry file")]
    InvalidMagic,

    /// Unsupported registry file version.
    #[error("Unsupported registry version {found} (expected {expected})")]
    UnsupportedVersion {
        /// Version found in the file.
        found: u32,
        /// Expected version.
        expected: u32,
    },

    /// Failed to serialize or deserialize registry data.
    #[error("Serialization error: {0}")]
    SerializationError(String),
}

/// Metadata entry for a single asset in the registry.
///
/// Each entry tracks import-related metadata for an asset, including its
/// content hash for change detection and dependency relationships.
///
/// # Examples
///
/// ```
/// use vibe_assets::{AssetRegistryEntry, AssetGuid, AssetTypeId};
///
/// let guid = AssetGuid::from_bytes([1u8; 16]);
///
/// // Create an entry with builder pattern
/// let entry = AssetRegistryEntry::new(guid, "audio/music.ogg", AssetTypeId::Audio)
///     .with_content_hash(0xDEADBEEF)
///     .with_import_settings_hash(0xCAFE)
///     .with_import_time(1700000000)
///     .with_tool_version(2);
///
/// assert_eq!(entry.source_path, "audio/music.ogg");
/// assert_eq!(entry.source_content_hash, 0xDEADBEEF);
/// ```
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AssetRegistryEntry {
    /// Persistent GUID for this asset.
    pub guid: AssetGuid,

    /// Path to source asset relative to project root.
    pub source_path: String,

    /// Asset type identifier.
    pub asset_type: AssetTypeId,

    /// Hash of import settings (for dirty checking).
    pub import_settings_hash: u64,

    /// Hash of source file content.
    pub source_content_hash: u64,

    /// GUIDs of assets this asset depends on.
    pub dependencies: Vec<AssetGuid>,

    /// Last import timestamp (Unix epoch seconds).
    pub last_import_time: u64,

    /// Version of import tool used.
    pub tool_version: u32,
}

impl AssetRegistryEntry {
    /// Create a new registry entry with default values.
    #[must_use]
    pub fn new(guid: AssetGuid, source_path: impl Into<String>, asset_type: AssetTypeId) -> Self {
        Self {
            guid,
            source_path: source_path.into(),
            asset_type,
            import_settings_hash: 0,
            source_content_hash: 0,
            dependencies: Vec::new(),
            last_import_time: 0,
            tool_version: 0,
        }
    }

    /// Create an entry with content hash.
    #[must_use]
    pub fn with_content_hash(mut self, hash: u64) -> Self {
        self.source_content_hash = hash;
        self
    }

    /// Create an entry with import settings hash.
    #[must_use]
    pub fn with_import_settings_hash(mut self, hash: u64) -> Self {
        self.import_settings_hash = hash;
        self
    }

    /// Create an entry with dependencies.
    #[must_use]
    pub fn with_dependencies(mut self, deps: Vec<AssetGuid>) -> Self {
        self.dependencies = deps;
        self
    }

    /// Create an entry with import timestamp.
    #[must_use]
    pub fn with_import_time(mut self, time: u64) -> Self {
        self.last_import_time = time;
        self
    }

    /// Create an entry with tool version.
    #[must_use]
    pub fn with_tool_version(mut self, version: u32) -> Self {
        self.tool_version = version;
        self
    }
}

/// Binary format header for the registry file.
#[derive(Debug, Clone, Copy)]
struct RegistryHeader {
    magic: [u8; 8],
    version: u32,
    entry_count: u32,
    reserved: [u8; 16],
}

impl RegistryHeader {
    /// Size of the header in bytes.
    const SIZE: usize = 32;

    /// Create a new header with the given entry count.
    fn new(entry_count: u32) -> Self {
        Self {
            magic: REGISTRY_MAGIC,
            version: REGISTRY_VERSION,
            entry_count,
            reserved: [0u8; 16],
        }
    }

    /// Write the header to a byte vector.
    fn write_to(&self, writer: &mut Vec<u8>) {
        writer.extend_from_slice(&self.magic);
        writer.extend_from_slice(&self.version.to_le_bytes());
        writer.extend_from_slice(&self.entry_count.to_le_bytes());
        writer.extend_from_slice(&self.reserved);
    }

    /// Read a header from bytes.
    fn read_from(bytes: &[u8]) -> Result<Self, RegistryError> {
        if bytes.len() < Self::SIZE {
            return Err(RegistryError::SerializationError(
                "Not enough bytes for header".to_string(),
            ));
        }

        let mut magic = [0u8; 8];
        magic.copy_from_slice(&bytes[0..8]);

        if magic != REGISTRY_MAGIC {
            return Err(RegistryError::InvalidMagic);
        }

        let version = u32::from_le_bytes(bytes[8..12].try_into().map_err(|_| {
            RegistryError::SerializationError("Failed to read version".to_string())
        })?);

        if version != REGISTRY_VERSION {
            return Err(RegistryError::UnsupportedVersion {
                found: version,
                expected: REGISTRY_VERSION,
            });
        }

        let entry_count = u32::from_le_bytes(bytes[12..16].try_into().map_err(|_| {
            RegistryError::SerializationError("Failed to read entry count".to_string())
        })?);

        let mut reserved = [0u8; 16];
        reserved.copy_from_slice(&bytes[16..32]);

        Ok(Self {
            magic,
            version,
            entry_count,
            reserved,
        })
    }
}

/// The asset registry, tracking all assets in a project.
///
/// The registry maps asset GUIDs to their metadata entries and provides
/// efficient lookup by both GUID and source path.
///
/// # Examples
///
/// ```
/// use vibe_assets::{AssetRegistry, AssetRegistryEntry, AssetGuid, AssetTypeId};
///
/// let mut registry = AssetRegistry::new();
///
/// // Add an asset
/// let guid = AssetGuid::from_bytes([1u8; 16]);
/// let entry = AssetRegistryEntry::new(guid, "models/hero.glb", AssetTypeId::Mesh);
/// registry.insert(entry);
///
/// // Query
/// assert!(registry.contains(guid));
/// assert_eq!(registry.len(), 1);
/// ```
#[derive(Debug, Clone, Default)]
pub struct AssetRegistry {
    /// Map from GUID to entry.
    entries: HashMap<AssetGuid, AssetRegistryEntry>,

    /// Map from source path to GUID (for reverse lookup).
    path_to_guid: HashMap<String, AssetGuid>,
}

impl AssetRegistry {
    /// Create an empty registry.
    #[must_use]
    pub fn new() -> Self {
        Self {
            entries: HashMap::new(),
            path_to_guid: HashMap::new(),
        }
    }

    /// Scan a directory for assets and update the registry.
    ///
    /// This will:
    /// - Discover all asset files in the directory
    /// - Create or load .vmeta files for each asset
    /// - Add or update entries in the registry
    ///
    /// # Arguments
    ///
    /// * `path` - The directory to scan
    /// * `recursive` - Whether to scan subdirectories
    ///
    /// # Errors
    ///
    /// Returns an error if directory traversal fails or .vmeta operations fail.
    pub fn scan_directory(
        &mut self,
        path: impl AsRef<Path>,
        recursive: bool,
    ) -> Result<(), RegistryError> {
        let path = path.as_ref();
        self.scan_directory_internal(path, path, recursive)
    }

    fn scan_directory_internal(
        &mut self,
        base_path: &Path,
        current_path: &Path,
        recursive: bool,
    ) -> Result<(), RegistryError> {
        let entries = fs::read_dir(current_path).map_err(|source| RegistryError::IoError {
            path: current_path.to_path_buf(),
            source,
        })?;

        for entry in entries {
            let entry = entry.map_err(|source| RegistryError::IoError {
                path: current_path.to_path_buf(),
                source,
            })?;

            let file_path = entry.path();
            let file_type = entry.file_type().map_err(|source| RegistryError::IoError {
                path: file_path.clone(),
                source,
            })?;

            if file_type.is_dir() && recursive {
                self.scan_directory_internal(base_path, &file_path, recursive)?;
            } else if file_type.is_file() {
                // Skip .vmeta files
                if file_path.extension().is_some_and(|ext| ext == "vmeta") {
                    continue;
                }

                // Determine asset type from extension
                let asset_type = file_path
                    .extension()
                    .and_then(|ext| ext.to_str())
                    .map_or(AssetType::Unknown, AssetType::from_extension);

                // Skip unknown asset types
                if asset_type == AssetType::Unknown {
                    continue;
                }

                let asset_type_id = AssetTypeId::from(asset_type);

                // Load or create .vmeta file
                let vmeta = load_or_create_vmeta(&file_path, asset_type_id)?;

                // Compute relative path from base
                let relative_path = file_path
                    .strip_prefix(base_path)
                    .unwrap_or(&file_path)
                    .to_string_lossy()
                    .replace('\\', "/");

                // Create registry entry
                let entry = AssetRegistryEntry::new(vmeta.guid, relative_path, asset_type_id);
                self.insert(entry);
            }
        }

        Ok(())
    }

    /// Insert or update an entry in the registry.
    ///
    /// If an entry with the same GUID already exists, it will be replaced.
    /// The path index will be updated accordingly.
    pub fn insert(&mut self, entry: AssetRegistryEntry) {
        // Remove old path mapping if exists
        if let Some(old_entry) = self.entries.get(&entry.guid) {
            if old_entry.source_path != entry.source_path {
                self.path_to_guid.remove(&old_entry.source_path);
            }
        }

        // Add new path mapping
        self.path_to_guid
            .insert(entry.source_path.clone(), entry.guid);

        // Add entry
        self.entries.insert(entry.guid, entry);
    }

    /// Get an entry by GUID.
    #[must_use]
    pub fn get(&self, guid: AssetGuid) -> Option<&AssetRegistryEntry> {
        self.entries.get(&guid)
    }

    /// Get a mutable entry by GUID.
    #[must_use]
    pub fn get_mut(&mut self, guid: AssetGuid) -> Option<&mut AssetRegistryEntry> {
        self.entries.get_mut(&guid)
    }

    /// Get an entry by source path.
    #[must_use]
    pub fn get_by_path(&self, path: &str) -> Option<&AssetRegistryEntry> {
        self.path_to_guid
            .get(path)
            .and_then(|guid| self.entries.get(guid))
    }

    /// Check if a GUID exists in the registry.
    #[must_use]
    pub fn contains(&self, guid: AssetGuid) -> bool {
        self.entries.contains_key(&guid)
    }

    /// Remove an entry by GUID.
    ///
    /// Returns the removed entry if it existed.
    pub fn remove(&mut self, guid: AssetGuid) -> Option<AssetRegistryEntry> {
        if let Some(entry) = self.entries.remove(&guid) {
            self.path_to_guid.remove(&entry.source_path);
            Some(entry)
        } else {
            None
        }
    }

    /// Get the number of entries in the registry.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Check if the registry is empty.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Resolve the transitive closure of dependencies for a set of root GUIDs.
    ///
    /// Returns all GUIDs that are directly or transitively referenced by the
    /// given root set, including the roots themselves.
    #[must_use]
    pub fn resolve_closure(&self, root_guids: &[AssetGuid]) -> HashSet<AssetGuid> {
        let mut visited = HashSet::new();
        let mut queue = VecDeque::new();

        // Add all roots to the queue
        for &guid in root_guids {
            if self.contains(guid) && !visited.contains(&guid) {
                visited.insert(guid);
                queue.push_back(guid);
            }
        }

        // BFS through dependencies
        while let Some(current) = queue.pop_front() {
            if let Some(entry) = self.get(current) {
                for &dep in &entry.dependencies {
                    if self.contains(dep) && !visited.contains(&dep) {
                        visited.insert(dep);
                        queue.push_back(dep);
                    }
                }
            }
        }

        visited
    }

    /// Save the registry to a binary file.
    ///
    /// # Errors
    ///
    /// Returns an error if the file cannot be written or serialization fails.
    pub fn save_binary(&self, path: impl AsRef<Path>) -> Result<(), RegistryError> {
        let path = path.as_ref();

        // Collect entries for serialization
        let entries: Vec<&AssetRegistryEntry> = self.entries.values().collect();

        // Serialize entries to JSON (simple serialization format)
        let entries_json = serde_json::to_vec(&entries).map_err(|e| {
            RegistryError::SerializationError(format!("Failed to serialize entries: {e}"))
        })?;

        // Build binary data
        let mut data = Vec::new();

        // Write header
        #[allow(clippy::cast_possible_truncation)]
        let header = RegistryHeader::new(entries.len() as u32);
        header.write_to(&mut data);

        // Write serialized entries length
        #[allow(clippy::cast_possible_truncation)]
        let entries_len = entries_json.len() as u32;
        data.extend_from_slice(&entries_len.to_le_bytes());

        // Write entries
        data.extend_from_slice(&entries_json);

        // Write to file
        let mut file = fs::File::create(path).map_err(|source| RegistryError::IoError {
            path: path.to_path_buf(),
            source,
        })?;

        file.write_all(&data)
            .map_err(|source| RegistryError::IoError {
                path: path.to_path_buf(),
                source,
            })?;

        Ok(())
    }

    /// Load a registry from a binary file.
    ///
    /// # Errors
    ///
    /// Returns an error if the file cannot be read, has invalid format, or deserialization fails.
    pub fn load_binary(path: impl AsRef<Path>) -> Result<Self, RegistryError> {
        let path = path.as_ref();

        // Read file contents
        let mut file = fs::File::open(path).map_err(|source| RegistryError::IoError {
            path: path.to_path_buf(),
            source,
        })?;

        let mut data = Vec::new();
        file.read_to_end(&mut data)
            .map_err(|source| RegistryError::IoError {
                path: path.to_path_buf(),
                source,
            })?;

        // Parse header
        let _header = RegistryHeader::read_from(&data)?;

        // Read entries length
        if data.len() < RegistryHeader::SIZE + 4 {
            return Err(RegistryError::SerializationError(
                "Not enough bytes for entries length".to_string(),
            ));
        }

        let entries_len = u32::from_le_bytes(
            data[RegistryHeader::SIZE..RegistryHeader::SIZE + 4]
                .try_into()
                .map_err(|_| {
                    RegistryError::SerializationError("Failed to read entries length".to_string())
                })?,
        ) as usize;

        // Read entries data
        let entries_start = RegistryHeader::SIZE + 4;
        let entries_end = entries_start + entries_len;

        if data.len() < entries_end {
            return Err(RegistryError::SerializationError(
                "Not enough bytes for entries data".to_string(),
            ));
        }

        let entries_data = &data[entries_start..entries_end];

        // Deserialize entries
        let entries: Vec<AssetRegistryEntry> =
            serde_json::from_slice(entries_data).map_err(|e| {
                RegistryError::SerializationError(format!("Failed to deserialize entries: {e}"))
            })?;

        // Build registry
        let mut registry = Self::new();
        for entry in entries {
            registry.insert(entry);
        }

        Ok(registry)
    }

    /// Save the registry to a JSON file for debugging.
    ///
    /// # Errors
    ///
    /// Returns an error if the file cannot be written or serialization fails.
    pub fn save_json(&self, path: impl AsRef<Path>) -> Result<(), RegistryError> {
        let path = path.as_ref();

        // Collect entries sorted by path for stable output
        let mut entries: Vec<&AssetRegistryEntry> = self.entries.values().collect();
        entries.sort_by(|a, b| a.source_path.cmp(&b.source_path));

        // Serialize to pretty JSON
        let json = serde_json::to_string_pretty(&entries).map_err(|e| {
            RegistryError::SerializationError(format!("Failed to serialize entries: {e}"))
        })?;

        // Write to file
        fs::write(path, json).map_err(|source| RegistryError::IoError {
            path: path.to_path_buf(),
            source,
        })?;

        Ok(())
    }

    /// Iterate over all entries in the registry.
    pub fn iter(&self) -> impl Iterator<Item = &AssetRegistryEntry> {
        self.entries.values()
    }

    /// Iterate over all GUID-entry pairs in the registry.
    pub fn iter_with_guids(&self) -> impl Iterator<Item = (AssetGuid, &AssetRegistryEntry)> {
        self.entries.iter().map(|(&guid, entry)| (guid, entry))
    }

    /// Clear all entries from the registry.
    pub fn clear(&mut self) {
        self.entries.clear();
        self.path_to_guid.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn create_test_entry(id: u8, path: &str) -> AssetRegistryEntry {
        let guid = AssetGuid::from_bytes([id; 16]);
        AssetRegistryEntry::new(guid, path, AssetTypeId::Texture2D)
    }

    #[test]
    fn test_empty_registry_creation() {
        let registry = AssetRegistry::new();
        assert!(registry.is_empty());
        assert_eq!(registry.len(), 0);
    }

    #[test]
    fn test_insert_and_get_entries() {
        let mut registry = AssetRegistry::new();

        let entry1 = create_test_entry(1, "textures/wood.png");
        let entry2 = create_test_entry(2, "textures/stone.png");

        registry.insert(entry1.clone());
        registry.insert(entry2.clone());

        assert_eq!(registry.len(), 2);
        assert!(!registry.is_empty());

        // Get by GUID
        let retrieved = registry.get(entry1.guid).expect("Entry should exist");
        assert_eq!(retrieved.source_path, "textures/wood.png");

        // Get by GUID (entry 2)
        let retrieved = registry.get(entry2.guid).expect("Entry should exist");
        assert_eq!(retrieved.source_path, "textures/stone.png");
    }

    #[test]
    fn test_path_to_guid_lookup() {
        let mut registry = AssetRegistry::new();

        let entry = create_test_entry(1, "models/player.glb");
        registry.insert(entry.clone());

        // Lookup by path
        let retrieved = registry
            .get_by_path("models/player.glb")
            .expect("Entry should exist");
        assert_eq!(retrieved.guid, entry.guid);

        // Non-existent path
        assert!(registry.get_by_path("nonexistent.png").is_none());
    }

    #[test]
    fn test_contains() {
        let mut registry = AssetRegistry::new();

        let entry = create_test_entry(1, "audio/music.ogg");
        let other_guid = AssetGuid::from_bytes([99; 16]);

        registry.insert(entry.clone());

        assert!(registry.contains(entry.guid));
        assert!(!registry.contains(other_guid));
    }

    #[test]
    fn test_remove() {
        let mut registry = AssetRegistry::new();

        let entry = create_test_entry(1, "scenes/main.vscene");
        registry.insert(entry.clone());

        assert_eq!(registry.len(), 1);

        let removed = registry.remove(entry.guid);
        assert!(removed.is_some());
        assert_eq!(removed.unwrap().source_path, "scenes/main.vscene");

        assert_eq!(registry.len(), 0);
        assert!(!registry.contains(entry.guid));
        assert!(registry.get_by_path("scenes/main.vscene").is_none());
    }

    #[test]
    fn test_update_existing_entry() {
        let mut registry = AssetRegistry::new();

        let guid = AssetGuid::from_bytes([1; 16]);
        let entry1 = AssetRegistryEntry::new(guid, "old/path.png", AssetTypeId::Texture2D);
        let entry2 = AssetRegistryEntry::new(guid, "new/path.png", AssetTypeId::Texture2D);

        registry.insert(entry1);
        assert!(registry.get_by_path("old/path.png").is_some());

        registry.insert(entry2);
        assert_eq!(registry.len(), 1);
        assert!(registry.get_by_path("old/path.png").is_none());
        assert!(registry.get_by_path("new/path.png").is_some());
    }

    #[test]
    fn test_resolve_dependency_closure() {
        let mut registry = AssetRegistry::new();

        // Create a dependency graph:
        // A -> B -> D
        // A -> C -> D
        let guid_a = AssetGuid::from_bytes([1; 16]);
        let guid_b = AssetGuid::from_bytes([2; 16]);
        let guid_c = AssetGuid::from_bytes([3; 16]);
        let guid_d = AssetGuid::from_bytes([4; 16]);

        let entry_a = AssetRegistryEntry::new(guid_a, "a.png", AssetTypeId::Texture2D)
            .with_dependencies(vec![guid_b, guid_c]);
        let entry_b = AssetRegistryEntry::new(guid_b, "b.png", AssetTypeId::Texture2D)
            .with_dependencies(vec![guid_d]);
        let entry_c = AssetRegistryEntry::new(guid_c, "c.png", AssetTypeId::Texture2D)
            .with_dependencies(vec![guid_d]);
        let entry_d = AssetRegistryEntry::new(guid_d, "d.png", AssetTypeId::Texture2D);

        registry.insert(entry_a);
        registry.insert(entry_b);
        registry.insert(entry_c);
        registry.insert(entry_d);

        // Resolve from A
        let closure = registry.resolve_closure(&[guid_a]);
        assert_eq!(closure.len(), 4);
        assert!(closure.contains(&guid_a));
        assert!(closure.contains(&guid_b));
        assert!(closure.contains(&guid_c));
        assert!(closure.contains(&guid_d));

        // Resolve from B
        let closure = registry.resolve_closure(&[guid_b]);
        assert_eq!(closure.len(), 2);
        assert!(closure.contains(&guid_b));
        assert!(closure.contains(&guid_d));

        // Resolve from D (no dependencies)
        let closure = registry.resolve_closure(&[guid_d]);
        assert_eq!(closure.len(), 1);
        assert!(closure.contains(&guid_d));
    }

    #[test]
    fn test_resolve_closure_with_missing_deps() {
        let mut registry = AssetRegistry::new();

        let guid_a = AssetGuid::from_bytes([1; 16]);
        let guid_missing = AssetGuid::from_bytes([99; 16]);

        let entry_a = AssetRegistryEntry::new(guid_a, "a.png", AssetTypeId::Texture2D)
            .with_dependencies(vec![guid_missing]);

        registry.insert(entry_a);

        // Missing dependencies should be skipped
        let closure = registry.resolve_closure(&[guid_a]);
        assert_eq!(closure.len(), 1);
        assert!(closure.contains(&guid_a));
        assert!(!closure.contains(&guid_missing));
    }

    #[test]
    fn test_resolve_closure_empty_roots() {
        let registry = AssetRegistry::new();
        let closure = registry.resolve_closure(&[]);
        assert!(closure.is_empty());
    }

    #[test]
    fn test_binary_save_load_roundtrip() {
        let temp_dir = TempDir::new().expect("Failed to create temp dir");
        let registry_path = temp_dir.path().join("test.registry");

        let mut registry = AssetRegistry::new();

        let entry1 = create_test_entry(1, "textures/wood.png")
            .with_content_hash(12345)
            .with_import_settings_hash(67890)
            .with_import_time(1_234_567_890)
            .with_tool_version(1);

        let entry2 = create_test_entry(2, "models/player.glb").with_dependencies(vec![entry1.guid]);

        registry.insert(entry1.clone());
        registry.insert(entry2.clone());

        // Save
        registry
            .save_binary(&registry_path)
            .expect("Failed to save");

        // Load
        let loaded = AssetRegistry::load_binary(&registry_path).expect("Failed to load");

        assert_eq!(loaded.len(), 2);

        let loaded_entry1 = loaded.get(entry1.guid).expect("Entry 1 should exist");
        assert_eq!(loaded_entry1.source_path, "textures/wood.png");
        assert_eq!(loaded_entry1.source_content_hash, 12345);
        assert_eq!(loaded_entry1.import_settings_hash, 67890);
        assert_eq!(loaded_entry1.last_import_time, 1_234_567_890);
        assert_eq!(loaded_entry1.tool_version, 1);

        let loaded_entry2 = loaded.get(entry2.guid).expect("Entry 2 should exist");
        assert_eq!(loaded_entry2.source_path, "models/player.glb");
        assert_eq!(loaded_entry2.dependencies.len(), 1);
        assert_eq!(loaded_entry2.dependencies[0], entry1.guid);
    }

    #[test]
    fn test_json_output() {
        let temp_dir = TempDir::new().expect("Failed to create temp dir");
        let json_path = temp_dir.path().join("test.json");

        let mut registry = AssetRegistry::new();

        let entry = create_test_entry(1, "textures/wood.png");
        registry.insert(entry);

        // Save as JSON
        registry.save_json(&json_path).expect("Failed to save JSON");

        // Read and verify it's valid JSON
        let content = fs::read_to_string(&json_path).expect("Failed to read JSON");
        let parsed: serde_json::Value =
            serde_json::from_str(&content).expect("Failed to parse JSON");

        assert!(parsed.is_array());
        let array = parsed.as_array().unwrap();
        assert_eq!(array.len(), 1);
    }

    #[test]
    fn test_iter() {
        let mut registry = AssetRegistry::new();

        registry.insert(create_test_entry(1, "a.png"));
        registry.insert(create_test_entry(2, "b.png"));
        registry.insert(create_test_entry(3, "c.png"));

        let paths: Vec<&str> = registry.iter().map(|e| e.source_path.as_str()).collect();
        assert_eq!(paths.len(), 3);
        assert!(paths.contains(&"a.png"));
        assert!(paths.contains(&"b.png"));
        assert!(paths.contains(&"c.png"));
    }

    #[test]
    fn test_iter_with_guids() {
        let mut registry = AssetRegistry::new();

        let entry = create_test_entry(1, "test.png");
        registry.insert(entry.clone());

        let items: Vec<_> = registry.iter_with_guids().collect();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].0, entry.guid);
        assert_eq!(items[0].1.source_path, "test.png");
    }

    #[test]
    fn test_clear() {
        let mut registry = AssetRegistry::new();

        registry.insert(create_test_entry(1, "a.png"));
        registry.insert(create_test_entry(2, "b.png"));

        assert_eq!(registry.len(), 2);

        registry.clear();

        assert!(registry.is_empty());
        assert_eq!(registry.len(), 0);
    }

    #[test]
    fn test_invalid_magic() {
        let temp_dir = TempDir::new().expect("Failed to create temp dir");
        let path = temp_dir.path().join("bad.registry");

        // Write invalid magic with enough bytes for full header (32 bytes)
        let mut data = Vec::new();
        data.extend_from_slice(b"BADMAGIC"); // 8 bytes - invalid magic
        data.extend_from_slice(&1u32.to_le_bytes()); // 4 bytes - version
        data.extend_from_slice(&0u32.to_le_bytes()); // 4 bytes - entry count
        data.extend_from_slice(&[0u8; 16]); // 16 bytes - reserved

        fs::write(&path, &data).expect("Failed to write");

        let result = AssetRegistry::load_binary(&path);
        assert!(matches!(result, Err(RegistryError::InvalidMagic)));
    }

    #[test]
    fn test_unsupported_version() {
        let temp_dir = TempDir::new().expect("Failed to create temp dir");
        let path = temp_dir.path().join("version.registry");

        // Write valid magic but wrong version
        let mut data = Vec::new();
        data.extend_from_slice(b"VIBEREG\0");
        data.extend_from_slice(&999u32.to_le_bytes()); // Bad version
        data.extend_from_slice(&0u32.to_le_bytes()); // Entry count
        data.extend_from_slice(&[0u8; 16]); // Reserved

        fs::write(&path, &data).expect("Failed to write");

        let result = AssetRegistry::load_binary(&path);
        assert!(matches!(
            result,
            Err(RegistryError::UnsupportedVersion {
                found: 999,
                expected: 1
            })
        ));
    }

    #[test]
    fn test_get_mut() {
        let mut registry = AssetRegistry::new();

        let entry = create_test_entry(1, "test.png");
        registry.insert(entry.clone());

        // Modify through get_mut
        if let Some(entry) = registry.get_mut(entry.guid) {
            entry.source_content_hash = 99999;
        }

        let retrieved = registry.get(entry.guid).expect("Entry should exist");
        assert_eq!(retrieved.source_content_hash, 99999);
    }

    #[test]
    fn test_entry_builder_methods() {
        let guid = AssetGuid::from_bytes([1; 16]);
        let entry = AssetRegistryEntry::new(guid, "test.png", AssetTypeId::Texture2D)
            .with_content_hash(111)
            .with_import_settings_hash(222)
            .with_dependencies(vec![AssetGuid::from_bytes([2; 16])])
            .with_import_time(333)
            .with_tool_version(444);

        assert_eq!(entry.source_content_hash, 111);
        assert_eq!(entry.import_settings_hash, 222);
        assert_eq!(entry.dependencies.len(), 1);
        assert_eq!(entry.last_import_time, 333);
        assert_eq!(entry.tool_version, 444);
    }

    #[test]
    fn test_vmeta_path_for_helper() {
        use crate::vmeta::vmeta_path_for;

        // Test that vmeta_path_for works as expected
        let vmeta_path = vmeta_path_for("Content/Textures/wood.png");
        assert_eq!(
            vmeta_path.to_str().unwrap(),
            "Content/Textures/wood.png.vmeta"
        );
    }
}
