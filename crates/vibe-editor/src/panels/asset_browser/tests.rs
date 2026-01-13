//! Unit tests for the asset browser module.

use std::path::{Path, PathBuf};

use super::browser::AssetBrowser;
use super::types::{AssetBrowserEvent, AssetEntry, AssetFilter, AssetType};

// =========================================================================
// AssetType tests
// =========================================================================

#[test]
fn test_asset_type_from_extension() {
    assert_eq!(AssetType::from_extension("gltf"), AssetType::Gltf);
    assert_eq!(AssetType::from_extension("GLTF"), AssetType::Gltf);
    assert_eq!(AssetType::from_extension("glb"), AssetType::Glb);
    assert_eq!(AssetType::from_extension("png"), AssetType::Png);
    assert_eq!(AssetType::from_extension("jpg"), AssetType::Jpg);
    assert_eq!(AssetType::from_extension("jpeg"), AssetType::Jpg);
    assert_eq!(AssetType::from_extension("vibe"), AssetType::VibeScene);
    assert_eq!(AssetType::from_extension("json"), AssetType::VibeScene);
    assert_eq!(AssetType::from_extension("txt"), AssetType::Unknown);
    assert_eq!(AssetType::from_extension(""), AssetType::Unknown);
}

#[test]
fn test_asset_type_is_asset() {
    assert!(AssetType::Gltf.is_asset());
    assert!(AssetType::Glb.is_asset());
    assert!(AssetType::Png.is_asset());
    assert!(AssetType::Jpg.is_asset());
    assert!(AssetType::VibeScene.is_asset());
    assert!(!AssetType::Folder.is_asset());
    assert!(!AssetType::Unknown.is_asset());
}

#[test]
fn test_asset_type_icon() {
    assert!(!AssetType::Folder.icon().is_empty());
    assert!(!AssetType::Gltf.icon().is_empty());
    assert!(!AssetType::Glb.icon().is_empty());
    assert!(!AssetType::Png.icon().is_empty());
    assert!(!AssetType::Jpg.icon().is_empty());
    assert!(!AssetType::VibeScene.icon().is_empty());
    assert!(!AssetType::Unknown.icon().is_empty());
}

#[test]
fn test_asset_type_display_name() {
    assert_eq!(AssetType::Folder.display_name(), "Folder");
    assert_eq!(AssetType::Gltf.display_name(), "GLTF Model");
    assert_eq!(AssetType::Glb.display_name(), "GLB Model");
    assert_eq!(AssetType::Png.display_name(), "PNG Image");
    assert_eq!(AssetType::Jpg.display_name(), "JPEG Image");
    assert_eq!(AssetType::VibeScene.display_name(), "Scene");
    assert_eq!(AssetType::Unknown.display_name(), "File");
}

#[test]
fn test_asset_type_equality() {
    assert_eq!(AssetType::Gltf, AssetType::Gltf);
    assert_ne!(AssetType::Gltf, AssetType::Glb);
}

#[test]
fn test_asset_type_hash() {
    use std::collections::HashMap;
    let mut map: HashMap<AssetType, &str> = HashMap::new();
    map.insert(AssetType::Gltf, "gltf");
    map.insert(AssetType::Png, "png");
    assert_eq!(map.get(&AssetType::Gltf), Some(&"gltf"));
}

// =========================================================================
// AssetFilter tests
// =========================================================================

#[test]
fn test_asset_filter_default() {
    let filter = AssetFilter::default();
    assert_eq!(filter, AssetFilter::All);
}

#[test]
fn test_asset_filter_labels() {
    assert_eq!(AssetFilter::All.label(), "All");
    assert_eq!(AssetFilter::Meshes.label(), "Meshes");
    assert_eq!(AssetFilter::Textures.label(), "Textures");
    assert_eq!(AssetFilter::Scenes.label(), "Scenes");
    assert_eq!(AssetFilter::Other.label(), "Other");
}

#[test]
fn test_asset_filter_matches() {
    assert!(AssetFilter::All.matches(AssetType::Gltf));
    assert!(AssetFilter::All.matches(AssetType::Png));
    assert!(AssetFilter::All.matches(AssetType::VibeScene));
    assert!(AssetFilter::All.matches(AssetType::Unknown));

    assert!(AssetFilter::Meshes.matches(AssetType::Gltf));
    assert!(AssetFilter::Meshes.matches(AssetType::Glb));
    assert!(!AssetFilter::Meshes.matches(AssetType::Png));
    assert!(!AssetFilter::Meshes.matches(AssetType::VibeScene));

    assert!(AssetFilter::Textures.matches(AssetType::Png));
    assert!(AssetFilter::Textures.matches(AssetType::Jpg));
    assert!(!AssetFilter::Textures.matches(AssetType::Gltf));
    assert!(!AssetFilter::Textures.matches(AssetType::VibeScene));

    assert!(AssetFilter::Scenes.matches(AssetType::VibeScene));
    assert!(!AssetFilter::Scenes.matches(AssetType::Gltf));
    assert!(!AssetFilter::Scenes.matches(AssetType::Png));

    assert!(AssetFilter::Other.matches(AssetType::Unknown));
    assert!(!AssetFilter::Other.matches(AssetType::Gltf));
    assert!(!AssetFilter::Other.matches(AssetType::Png));
}

#[test]
fn test_asset_filter_all_filters() {
    let filters = AssetFilter::all_filters();
    assert_eq!(filters.len(), 5);
    assert_eq!(filters[0], AssetFilter::All);
    assert_eq!(filters[1], AssetFilter::Meshes);
    assert_eq!(filters[2], AssetFilter::Textures);
    assert_eq!(filters[3], AssetFilter::Scenes);
    assert_eq!(filters[4], AssetFilter::Other);
}

// =========================================================================
// AssetEntry tests
// =========================================================================

#[test]
fn test_asset_entry_creation() {
    let entry = AssetEntry::new(1, PathBuf::from("/test/model.gltf"));
    assert_eq!(entry.id, 1);
    assert_eq!(entry.name, "model.gltf");
    assert_eq!(entry.asset_type, AssetType::Gltf);
    assert!(!entry.is_folder());
    assert!(!entry.expanded);
    assert!(entry.children.is_empty());
}

#[test]
fn test_asset_entry_folder() {
    let entry = AssetEntry {
        id: 1,
        path: PathBuf::from("/test/folder"),
        name: "folder".to_string(),
        asset_type: AssetType::Folder,
        expanded: false,
        children: Vec::new(),
        guid: None,
    };
    assert!(entry.is_folder());
    assert!(!entry.has_children());
}

#[test]
fn test_asset_entry_with_children() {
    let child = AssetEntry::new(2, PathBuf::from("/test/folder/model.gltf"));
    let mut parent = AssetEntry {
        id: 1,
        path: PathBuf::from("/test/folder"),
        name: "folder".to_string(),
        asset_type: AssetType::Folder,
        expanded: false,
        children: Vec::new(),
        guid: None,
    };
    parent.children.push(child);

    assert!(parent.is_folder());
    assert!(parent.has_children());
}

#[test]
fn test_asset_entry_clone() {
    let entry = AssetEntry::new(1, PathBuf::from("/test/model.gltf"));
    let cloned = entry.clone();
    assert_eq!(cloned.id, entry.id);
    assert_eq!(cloned.name, entry.name);
}

#[test]
fn test_asset_entry_unknown_name() {
    let entry = AssetEntry::new(1, PathBuf::from("/"));
    assert!(!entry.name.is_empty() || entry.name == "Unknown");
}

#[test]
fn test_asset_entry_relative_path() {
    let entry = AssetEntry::new(1, PathBuf::from("/root/models/player.gltf"));
    let relative = entry.relative_path(Path::new("/root"));
    assert_eq!(relative, "models/player.gltf");
}

// =========================================================================
// AssetBrowser tests
// =========================================================================

#[test]
fn test_asset_browser_new() {
    let browser = AssetBrowser::new("my_assets");
    assert_eq!(browser.root_path(), Path::new("my_assets"));
}

#[test]
fn test_asset_browser_default() {
    let browser = AssetBrowser::default();
    assert_eq!(browser.root_path(), Path::new("assets"));
    assert!(browser.selected().is_none());
    assert!(browser.search_query().is_empty());
    assert_eq!(browser.active_filter(), AssetFilter::All);
}

#[test]
fn test_asset_browser_with_row_height() {
    let browser = AssetBrowser::new("assets").with_row_height(30.0);
    assert_eq!(browser.row_height, 30.0);
}

#[test]
fn test_asset_browser_with_indent() {
    let browser = AssetBrowser::new("assets").with_indent(25.0);
    assert_eq!(browser.indent, 25.0);
}

#[test]
fn test_asset_browser_search() {
    let mut browser = AssetBrowser::new("test_assets");
    browser.set_search("model");
    assert_eq!(browser.search_query(), "model");
    browser.clear_search();
    assert!(browser.search_query().is_empty());
}

#[test]
fn test_asset_browser_filter() {
    let mut browser = AssetBrowser::new("test_assets");
    assert_eq!(browser.active_filter(), AssetFilter::All);

    browser.set_asset_filter(AssetFilter::Meshes);
    assert_eq!(browser.active_filter(), AssetFilter::Meshes);

    browser.set_asset_filter(AssetFilter::Textures);
    assert_eq!(browser.active_filter(), AssetFilter::Textures);
}

#[test]
fn test_asset_browser_is_filtering() {
    let mut browser = AssetBrowser::new("test_assets");
    assert!(!browser.is_filtering());

    browser.set_search("test");
    assert!(browser.is_filtering());

    browser.clear_search();
    assert!(!browser.is_filtering());

    browser.set_asset_filter(AssetFilter::Meshes);
    assert!(browser.is_filtering());

    browser.set_asset_filter(AssetFilter::All);
    assert!(!browser.is_filtering());
}

#[test]
fn test_asset_browser_take_events() {
    let mut browser = AssetBrowser::new("assets");
    let events = browser.take_events();
    assert!(events.is_empty());
}

#[test]
fn test_asset_browser_refresh() {
    let mut browser = AssetBrowser::new("assets");
    browser.refresh();
}

#[test]
fn test_asset_browser_search_events() {
    let mut browser = AssetBrowser::new("test_assets");
    browser.set_search("player");

    let events = browser.take_events();
    assert_eq!(events.len(), 1);
    match &events[0] {
        AssetBrowserEvent::SearchChanged(query) => {
            assert_eq!(query, "player");
        }
        _ => panic!("Expected SearchChanged event"),
    }
}

#[test]
fn test_asset_browser_filter_events() {
    let mut browser = AssetBrowser::new("test_assets");
    browser.set_asset_filter(AssetFilter::Textures);

    let events = browser.take_events();
    assert_eq!(events.len(), 1);
    match &events[0] {
        AssetBrowserEvent::FilterChanged(filter) => {
            assert_eq!(*filter, AssetFilter::Textures);
        }
        _ => panic!("Expected FilterChanged event"),
    }
}

#[test]
fn test_find_match_ranges() {
    let ranges = AssetBrowser::find_match_ranges("hello world", "xyz");
    assert!(ranges.is_empty());

    let ranges = AssetBrowser::find_match_ranges("hello world", "world");
    assert_eq!(ranges.len(), 1);
    assert_eq!(ranges[0], (6, 11));

    let ranges = AssetBrowser::find_match_ranges("test_test_test", "test");
    assert_eq!(ranges.len(), 3);
    assert_eq!(ranges[0], (0, 4));
    assert_eq!(ranges[1], (5, 9));
    assert_eq!(ranges[2], (10, 14));

    let ranges = AssetBrowser::find_match_ranges("Hello World", "hello");
    assert_eq!(ranges.len(), 1);
    assert_eq!(ranges[0], (0, 5));

    let ranges = AssetBrowser::find_match_ranges("hello", "");
    assert!(ranges.is_empty());
}

// =========================================================================
// AssetBrowserEvent tests
// =========================================================================

#[test]
fn test_asset_browser_event_selected() {
    let event = AssetBrowserEvent::Selected(PathBuf::from("/test/model.gltf"), AssetType::Gltf);
    match event {
        AssetBrowserEvent::Selected(path, asset_type) => {
            assert_eq!(path, PathBuf::from("/test/model.gltf"));
            assert_eq!(asset_type, AssetType::Gltf);
        }
        _ => panic!("Expected Selected event"),
    }
}

#[test]
fn test_asset_browser_event_opened() {
    let event = AssetBrowserEvent::Opened(PathBuf::from("/test/scene.vibe"), AssetType::VibeScene);
    match event {
        AssetBrowserEvent::Opened(path, asset_type) => {
            assert_eq!(path, PathBuf::from("/test/scene.vibe"));
            assert_eq!(asset_type, AssetType::VibeScene);
        }
        _ => panic!("Expected Opened event"),
    }
}

#[test]
fn test_asset_browser_event_folder_expanded() {
    let event = AssetBrowserEvent::FolderExpanded(PathBuf::from("/test/folder"));
    match event {
        AssetBrowserEvent::FolderExpanded(path) => {
            assert_eq!(path, PathBuf::from("/test/folder"));
        }
        _ => panic!("Expected FolderExpanded event"),
    }
}

#[test]
fn test_asset_browser_event_search_changed() {
    let event = AssetBrowserEvent::SearchChanged("player".to_string());
    match event {
        AssetBrowserEvent::SearchChanged(query) => {
            assert_eq!(query, "player");
        }
        _ => panic!("Expected SearchChanged event"),
    }
}

#[test]
fn test_asset_browser_event_filter_changed() {
    let event = AssetBrowserEvent::FilterChanged(AssetFilter::Meshes);
    match event {
        AssetBrowserEvent::FilterChanged(filter) => {
            assert_eq!(filter, AssetFilter::Meshes);
        }
        _ => panic!("Expected FilterChanged event"),
    }
}

#[test]
fn test_asset_browser_event_clone() {
    let event = AssetBrowserEvent::Selected(PathBuf::from("/test/model.gltf"), AssetType::Gltf);
    let cloned = event.clone();
    match cloned {
        AssetBrowserEvent::Selected(path, _) => {
            assert_eq!(path, PathBuf::from("/test/model.gltf"));
        }
        _ => panic!("Expected Selected event"),
    }
}
