//! Integration tests for project creation and asset management.
//!
//! These tests verify the end-to-end workflow of:
//! - Creating projects with correct directory structure
//! - Scanning assets and creating `VMeta` sidecar files
//! - Persisting and loading the asset registry
//! - GUID persistence across sessions

use std::fs;
use std::io::Write;
use std::path::Path;

use tempfile::TempDir;
use vibe_assets::{
    project_file_in, project_file_name, vmeta_path_for, AssetRegistry, ProjectDescriptor,
    ResolvedPaths,
};

/// Helper to create a minimal project structure for testing.
fn create_test_project(root: &Path, name: &str) -> ResolvedPaths {
    // Create project descriptor
    let descriptor = ProjectDescriptor::new(name);
    let project_file = root.join(project_file_name(name));
    descriptor
        .save(&project_file)
        .expect("Failed to save project descriptor");

    // Create resolved paths
    let paths = ResolvedPaths::from_project(root, &descriptor.paths);

    // Create all directories
    paths
        .ensure_generated_dirs()
        .expect("Failed to create directories");

    // Create content directory
    if let Some(content_dir) = paths.primary_content_dir() {
        fs::create_dir_all(content_dir).expect("Failed to create content directory");
    }

    paths
}

/// Helper to create a test asset file.
fn create_test_asset(content_dir: &Path, name: &str, content: &[u8]) {
    let path = content_dir.join(name);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("Failed to create asset directory");
    }
    let mut file = fs::File::create(&path).expect("Failed to create asset file");
    file.write_all(content)
        .expect("Failed to write asset content");
}

// =============================================================================
// Project Creation Tests
// =============================================================================

#[test]
fn test_project_creation_creates_correct_structure() {
    let temp_dir = TempDir::new().expect("Failed to create temp dir");
    let project_root = temp_dir.path().join("TestProject");
    fs::create_dir(&project_root).expect("Failed to create project root");

    let paths = create_test_project(&project_root, "TestProject");

    // Verify project file exists
    let project_file = project_file_in(&project_root).expect("the folder is read");
    assert_eq!(
        project_file,
        Some(project_root.join("TestProject.vproject")),
        "the project file should exist"
    );

    // Verify Content directory exists
    assert!(
        paths.primary_content_dir().is_some(),
        "Should have primary content directory"
    );
    assert!(
        paths.primary_content_dir().unwrap().exists(),
        "Content directory should exist"
    );

    // Verify .vibe directories exist
    assert!(paths.vibe_dir.exists(), ".vibe directory should exist");
    assert!(
        paths.asset_db_dir.exists(),
        ".vibe/AssetDb directory should exist"
    );
    assert!(
        paths.cache_dir.exists(),
        ".vibe/Cache directory should exist"
    );
}

#[test]
fn test_project_descriptor_roundtrip() {
    let temp_dir = TempDir::new().expect("Failed to create temp dir");
    let project_file = temp_dir.path().join("RoundtripTest.vproject");

    // Create and save
    let original = ProjectDescriptor::new("RoundtripTest");
    original.save(&project_file).expect("Failed to save");

    // Load and verify
    let loaded = ProjectDescriptor::load(&project_file).expect("Failed to load");
    assert_eq!(loaded.project.name, "RoundtripTest");
    assert_eq!(loaded.project.id, original.project.id);
}

// =============================================================================
// Asset Scanning Tests
// =============================================================================

#[test]
fn test_scanning_creates_vmeta_files() {
    let temp_dir = TempDir::new().expect("Failed to create temp dir");
    let project_root = temp_dir.path().join("AssetTestProject");
    fs::create_dir(&project_root).expect("Failed to create project root");

    let paths = create_test_project(&project_root, "AssetTestProject");
    let content_dir = paths
        .primary_content_dir()
        .expect("Should have content dir");

    // Create test assets
    create_test_asset(content_dir, "texture.png", &[0x89, 0x50, 0x4E, 0x47]); // PNG magic
    create_test_asset(content_dir, "model.glb", &[0x67, 0x6C, 0x54, 0x46]); // glTF magic
    create_test_asset(content_dir, "Scenes/main.vscene", b"{}");

    // Verify no VMeta files exist yet
    assert!(
        !vmeta_path_for(content_dir.join("texture.png")).exists(),
        "VMeta should not exist before scan"
    );

    // Scan the content directory
    let mut registry = AssetRegistry::new();
    registry
        .scan_directory(content_dir, true)
        .expect("Failed to scan directory");

    // Verify VMeta files were created
    assert!(
        vmeta_path_for(content_dir.join("texture.png")).exists(),
        "VMeta should exist for texture.png"
    );
    assert!(
        vmeta_path_for(content_dir.join("model.glb")).exists(),
        "VMeta should exist for model.glb"
    );
    assert!(
        vmeta_path_for(content_dir.join("Scenes/main.vscene")).exists(),
        "VMeta should exist for main.vscene"
    );

    // Verify registry has entries
    assert_eq!(registry.len(), 3, "Registry should have 3 assets");
}

#[test]
fn test_registry_contains_scanned_assets() {
    let temp_dir = TempDir::new().expect("Failed to create temp dir");
    let project_root = temp_dir.path().join("RegistryTestProject");
    fs::create_dir(&project_root).expect("Failed to create project root");

    let paths = create_test_project(&project_root, "RegistryTestProject");
    let content_dir = paths
        .primary_content_dir()
        .expect("Should have content dir");

    // Create test assets
    create_test_asset(content_dir, "asset1.png", &[0x89, 0x50, 0x4E, 0x47]);
    create_test_asset(content_dir, "asset2.glb", &[0x67, 0x6C, 0x54, 0x46]);

    // Scan
    let mut registry = AssetRegistry::new();
    registry
        .scan_directory(content_dir, true)
        .expect("Failed to scan");

    // Verify entries exist
    assert_eq!(registry.len(), 2);

    // Verify we can find assets by relative path (paths are stored relative to scan root)
    let entry1 = registry
        .get_by_path("asset1.png")
        .expect("Should find asset1");
    assert_eq!(entry1.asset_type, vibe_assets::AssetTypeId::Texture2D);

    let entry2 = registry
        .get_by_path("asset2.glb")
        .expect("Should find asset2");
    assert_eq!(entry2.asset_type, vibe_assets::AssetTypeId::Mesh);
}

// =============================================================================
// GUID Persistence Tests
// =============================================================================

#[test]
fn test_guid_persistence_across_sessions() {
    let temp_dir = TempDir::new().expect("Failed to create temp dir");
    let project_root = temp_dir.path().join("GuidPersistenceProject");
    fs::create_dir(&project_root).expect("Failed to create project root");

    let paths = create_test_project(&project_root, "GuidPersistenceProject");
    let content_dir = paths
        .primary_content_dir()
        .expect("Should have content dir");

    // Create test asset
    create_test_asset(content_dir, "persistent.png", &[0x89, 0x50, 0x4E, 0x47]);

    // First scan - creates VMeta with GUID
    let mut registry1 = AssetRegistry::new();
    registry1
        .scan_directory(content_dir, true)
        .expect("Failed to scan");

    // Paths are stored relative to scan root
    let guid1 = registry1
        .get_by_path("persistent.png")
        .expect("Should find asset")
        .guid;

    // Second scan - should use existing VMeta and preserve GUID
    let mut registry2 = AssetRegistry::new();
    registry2
        .scan_directory(content_dir, true)
        .expect("Failed to scan again");

    let guid2 = registry2
        .get_by_path("persistent.png")
        .expect("Should find asset again")
        .guid;

    // GUIDs should be identical
    assert_eq!(
        guid1, guid2,
        "GUID should be preserved across scanning sessions"
    );
}

// =============================================================================
// Registry Persistence Tests
// =============================================================================

#[test]
fn test_registry_save_and_load_roundtrip() {
    let temp_dir = TempDir::new().expect("Failed to create temp dir");
    let project_root = temp_dir.path().join("RegistryPersistenceProject");
    fs::create_dir(&project_root).expect("Failed to create project root");

    let paths = create_test_project(&project_root, "RegistryPersistenceProject");
    let content_dir = paths
        .primary_content_dir()
        .expect("Should have content dir");

    // Create test assets
    create_test_asset(content_dir, "asset1.png", &[0x89, 0x50, 0x4E, 0x47]);
    create_test_asset(content_dir, "asset2.glb", &[0x67, 0x6C, 0x54, 0x46]);
    create_test_asset(content_dir, "sub/asset3.jpg", &[0xFF, 0xD8, 0xFF]);

    // Scan and populate registry
    let mut registry = AssetRegistry::new();
    registry
        .scan_directory(content_dir, true)
        .expect("Failed to scan");
    assert_eq!(registry.len(), 3);

    // Save to binary
    let registry_path = paths.asset_db_dir.join("registry.bin");
    registry
        .save_binary(&registry_path)
        .expect("Failed to save registry");

    // Load from binary
    let loaded = AssetRegistry::load_binary(&registry_path).expect("Failed to load registry");

    // Verify loaded registry matches original
    assert_eq!(loaded.len(), registry.len());

    // Verify all entries are present with same GUIDs
    for (guid, entry) in registry.iter_with_guids() {
        let loaded_entry = loaded
            .get(guid)
            .expect("Should find entry in loaded registry");
        assert_eq!(loaded_entry.source_path, entry.source_path);
        assert_eq!(loaded_entry.asset_type, entry.asset_type);
    }
}

#[test]
fn test_registry_incremental_scan_after_load() {
    let temp_dir = TempDir::new().expect("Failed to create temp dir");
    let project_root = temp_dir.path().join("IncrementalProject");
    fs::create_dir(&project_root).expect("Failed to create project root");

    let paths = create_test_project(&project_root, "IncrementalProject");
    let content_dir = paths
        .primary_content_dir()
        .expect("Should have content dir");

    // Create initial assets
    create_test_asset(content_dir, "initial.png", &[0x89, 0x50, 0x4E, 0x47]);

    // First scan
    let mut registry = AssetRegistry::new();
    registry
        .scan_directory(content_dir, true)
        .expect("Failed to scan");
    assert_eq!(registry.len(), 1);

    // Save registry
    let registry_path = paths.asset_db_dir.join("registry.bin");
    registry
        .save_binary(&registry_path)
        .expect("Failed to save");

    // Add a new asset
    create_test_asset(content_dir, "new_asset.glb", &[0x67, 0x6C, 0x54, 0x46]);

    // Load cached registry
    let mut loaded = AssetRegistry::load_binary(&registry_path).expect("Failed to load");
    assert_eq!(loaded.len(), 1, "Loaded registry should have 1 entry");

    // Rescan - should find the new asset
    loaded
        .scan_directory(content_dir, true)
        .expect("Failed to rescan");
    assert_eq!(
        loaded.len(),
        2,
        "Registry should have 2 entries after rescan"
    );

    // Verify original GUID is preserved (paths are relative)
    let original_guid = registry
        .get_by_path("initial.png")
        .expect("Should find initial asset")
        .guid;
    let loaded_guid = loaded
        .get_by_path("initial.png")
        .expect("Should find initial asset in loaded")
        .guid;
    assert_eq!(original_guid, loaded_guid, "GUID should be preserved");
}
