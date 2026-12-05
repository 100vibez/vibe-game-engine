//! Tests of the scene manager.

use super::*;
use tempfile::TempDir;

#[test]
fn test_new_manager() {
    let manager = SceneManager::new();
    assert!(manager.is_empty());
    assert!(manager.active_scene().is_none());
    assert_eq!(manager.active_index(), None);
}

#[test]
fn test_create_new_scene() {
    let mut manager = SceneManager::new();

    let scene = manager.new_scene();
    assert_eq!(scene.display_name(), "Untitled Scene");

    assert_eq!(manager.len(), 1);
    assert_eq!(manager.active_index(), Some(0));
}

#[test]
fn test_multiple_untitled_scenes() {
    let mut manager = SceneManager::new();

    manager.new_scene();
    assert_eq!(
        manager.active_scene().unwrap().display_name(),
        "Untitled Scene"
    );

    manager.new_scene();
    assert_eq!(
        manager.active_scene().unwrap().display_name(),
        "Untitled Scene 2"
    );

    manager.new_scene();
    assert_eq!(
        manager.active_scene().unwrap().display_name(),
        "Untitled Scene 3"
    );

    assert_eq!(manager.len(), 3);
    assert_eq!(manager.active_index(), Some(2)); // Last created is active
}

#[test]
fn test_switch_scenes() {
    let mut manager = SceneManager::new();

    manager.new_scene(); // index 0
    manager.new_scene(); // index 1
    manager.new_scene(); // index 2

    assert_eq!(manager.active_index(), Some(2));

    manager.set_active(0);
    assert_eq!(manager.active_index(), Some(0));
    assert_eq!(
        manager.active_scene().unwrap().display_name(),
        "Untitled Scene"
    );

    manager.set_active(1);
    assert_eq!(manager.active_index(), Some(1));
    assert_eq!(
        manager.active_scene().unwrap().display_name(),
        "Untitled Scene 2"
    );
}

#[test]
fn test_close_scene() {
    let mut manager = SceneManager::new();

    manager.new_scene(); // 0: Untitled Scene
    manager.new_scene(); // 1: Untitled Scene 2
    manager.new_scene(); // 2: Untitled Scene 3

    // Close middle scene (index 1)
    let closed = manager.close_scene(1);
    assert!(closed.is_some());
    assert_eq!(closed.unwrap().display_name(), "Untitled Scene 2");

    assert_eq!(manager.len(), 2);
    // Active was 2, now shifted to 1
    assert_eq!(manager.active_index(), Some(1));
}

#[test]
fn test_close_active_scene() {
    let mut manager = SceneManager::new();

    manager.new_scene(); // 0
    manager.new_scene(); // 1 (active)

    manager.close_active();

    assert_eq!(manager.len(), 1);
    assert_eq!(manager.active_index(), Some(0));
}

#[test]
fn test_close_all() {
    let mut manager = SceneManager::new();

    manager.new_scene();
    manager.new_scene();
    manager.new_scene();

    let closed = manager.close_all();

    assert_eq!(closed.len(), 3);
    assert!(manager.is_empty());
    assert!(manager.active_index().is_none());
}

#[test]
fn test_activate_next_previous() {
    let mut manager = SceneManager::new();

    manager.new_scene(); // 0
    manager.new_scene(); // 1
    manager.new_scene(); // 2 (active)

    manager.activate_previous();
    assert_eq!(manager.active_index(), Some(1));

    manager.activate_previous();
    assert_eq!(manager.active_index(), Some(0));

    manager.activate_previous(); // Wraps to end
    assert_eq!(manager.active_index(), Some(2));

    manager.activate_next(); // Wraps to start
    assert_eq!(manager.active_index(), Some(0));
}

#[test]
fn test_has_unsaved_changes() {
    let mut manager = SceneManager::new();

    manager.new_scene(); // New scenes are dirty by default
    assert!(manager.has_unsaved_changes());

    manager.active_scene_mut().unwrap().mark_clean();
    assert!(!manager.has_unsaved_changes());

    manager.new_scene(); // Add another dirty scene
    assert!(manager.has_unsaved_changes());
}

#[test]
fn test_dirty_scenes() {
    let mut manager = SceneManager::new();

    manager.new_scene();
    manager.active_scene_mut().unwrap().mark_clean();

    manager.new_scene(); // dirty

    manager.new_scene();
    manager.active_scene_mut().unwrap().mark_clean();

    let dirty = manager.dirty_scenes();
    assert_eq!(dirty.len(), 1);
    assert_eq!(dirty[0].0, 1); // Index 1 is dirty
}

#[test]
fn test_tab_info() {
    let mut manager = SceneManager::new();

    manager.new_scene();
    manager.active_scene_mut().unwrap().mark_clean();
    manager.new_scene(); // dirty

    let tabs = manager.tab_info();

    assert_eq!(tabs.len(), 2);
    assert_eq!(tabs[0].name, "Untitled Scene");
    assert!(!tabs[0].dirty);
    assert!(!tabs[0].active);

    assert_eq!(tabs[1].name, "Untitled Scene 2");
    assert!(tabs[1].dirty);
    assert!(tabs[1].active);
}

#[test]
fn test_find_by_tab_id() {
    let mut manager = SceneManager::new();

    manager.new_scene();
    let tab_id = manager.active_scene().unwrap().tab_id();
    manager.new_scene();

    assert_eq!(manager.find_by_tab_id(tab_id), Some(0));
    assert!(manager.set_active_by_tab_id(tab_id));
    assert_eq!(manager.active_index(), Some(0));
}

#[test]
fn test_open_scene_from_file() {
    let temp_dir = TempDir::new().unwrap();
    let scene_path = temp_dir.path().join("test.scene.json");

    // Create a test scene file
    let scene = vibe_scene::SceneDocument::new("Test Scene");
    let content = serde_json::to_string_pretty(&scene).unwrap();
    std::fs::write(&scene_path, content).unwrap();

    let mut manager = SceneManager::new();
    let result = manager.open_scene(&scene_path);

    assert!(result.is_ok());
    let (index, open_scene) = result.unwrap();
    assert_eq!(index, 0);
    assert_eq!(open_scene.display_name(), "test");
    assert!(!open_scene.is_dirty()); // Loaded scenes are clean
}

#[test]
fn test_open_same_scene_twice() {
    let temp_dir = TempDir::new().unwrap();
    let scene_path = temp_dir.path().join("test.scene.json");

    // Create a test scene file
    let scene = vibe_scene::SceneDocument::new("Test Scene");
    let content = serde_json::to_string_pretty(&scene).unwrap();
    std::fs::write(&scene_path, content).unwrap();

    let mut manager = SceneManager::new();

    // Open once
    manager.open_scene(&scene_path).unwrap();
    assert_eq!(manager.len(), 1);

    // Create another scene
    manager.new_scene();
    assert_eq!(manager.len(), 2);
    assert_eq!(manager.active_index(), Some(1));

    // "Open" the first scene again - should just switch to it
    manager.open_scene(&scene_path).unwrap();
    assert_eq!(manager.len(), 2); // Still 2 scenes
    assert_eq!(manager.active_index(), Some(0)); // Switched back to first
}
