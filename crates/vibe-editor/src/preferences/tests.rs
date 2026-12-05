//! Tests of the editor preferences.

use super::*;
use std::fs;
use tempfile::tempdir;

#[test]
fn test_default_preferences() {
    let prefs = EditorPreferences::default();

    assert_eq!(prefs.window_width, 1280);
    assert_eq!(prefs.window_height, 720);
    assert!(prefs.recent_files.is_empty());
    assert_eq!(prefs.last_project_path, None);
    assert!(!prefs.auto_save);
    assert_eq!(prefs.auto_save_interval_secs, 300);
}

#[test]
fn test_save_and_load() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("test_prefs.json");

    let mut prefs = EditorPreferences::default();
    prefs.window_width = 1920;
    prefs.window_height = 1080;
    prefs.auto_save = true;
    prefs.auto_save_interval_secs = 60;

    // Save
    prefs.save_to(&path).unwrap();

    // Load
    let loaded = EditorPreferences::load_from(&path);

    assert_eq!(loaded.window_width, 1920);
    assert_eq!(loaded.window_height, 1080);
    assert!(loaded.auto_save);
    assert_eq!(loaded.auto_save_interval_secs, 60);
}

#[test]
fn test_load_missing_file_returns_default() {
    let path = PathBuf::from("/nonexistent/path/prefs.json");
    let prefs = EditorPreferences::load_from(&path);

    assert_eq!(prefs.window_width, 1280);
    assert_eq!(prefs.window_height, 720);
}

#[test]
fn test_load_invalid_json_returns_default() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("invalid.json");

    fs::write(&path, "not valid json").unwrap();

    let prefs = EditorPreferences::load_from(&path);
    assert_eq!(prefs.window_width, 1280);
}

#[test]
fn test_add_recent_file() {
    let mut prefs = EditorPreferences::default();

    prefs.add_recent_file(PathBuf::from("/path/to/file1.vibe"));
    prefs.add_recent_file(PathBuf::from("/path/to/file2.vibe"));
    prefs.add_recent_file(PathBuf::from("/path/to/file3.vibe"));

    let recent = prefs.get_recent_files();
    assert_eq!(recent.len(), 3);
    assert_eq!(recent[0], PathBuf::from("/path/to/file3.vibe"));
    assert_eq!(recent[1], PathBuf::from("/path/to/file2.vibe"));
    assert_eq!(recent[2], PathBuf::from("/path/to/file1.vibe"));
}

#[test]
fn test_add_duplicate_recent_file_moves_to_front() {
    let mut prefs = EditorPreferences::default();

    prefs.add_recent_file(PathBuf::from("/path/to/file1.vibe"));
    prefs.add_recent_file(PathBuf::from("/path/to/file2.vibe"));
    prefs.add_recent_file(PathBuf::from("/path/to/file1.vibe")); // Re-add file1

    let recent = prefs.get_recent_files();
    assert_eq!(recent.len(), 2);
    assert_eq!(recent[0], PathBuf::from("/path/to/file1.vibe"));
    assert_eq!(recent[1], PathBuf::from("/path/to/file2.vibe"));
}

#[test]
fn test_recent_files_capped_at_10() {
    let mut prefs = EditorPreferences::default();

    for i in 0..15 {
        prefs.add_recent_file(PathBuf::from(format!("/path/to/file{}.vibe", i)));
    }

    let recent = prefs.get_recent_files();
    assert_eq!(recent.len(), 10);
    // Most recent should be at front
    assert_eq!(recent[0], PathBuf::from("/path/to/file14.vibe"));
}

#[test]
fn test_clear_recent_files() {
    let mut prefs = EditorPreferences::default();
    prefs.add_recent_file(PathBuf::from("/path/to/file.vibe"));

    assert!(!prefs.get_recent_files().is_empty());

    prefs.clear_recent_files();
    assert!(prefs.get_recent_files().is_empty());
}

// Tests for RecentFilesManager
#[test]
fn test_recent_files_manager_new() {
    let manager = RecentFilesManager::new();
    assert!(manager.is_empty());
    assert_eq!(manager.len(), 0);
    assert_eq!(manager.max_entries(), MAX_RECENT_FILES);
}

#[test]
fn test_recent_files_manager_with_max_entries() {
    let manager = RecentFilesManager::with_max_entries(5);
    assert_eq!(manager.max_entries(), 5);
}

#[test]
fn test_recent_files_manager_add_and_get() {
    let mut manager = RecentFilesManager::new();
    manager.add("/path/to/file1.vibe");
    manager.add("/path/to/file2.vibe");

    let recent = manager.get_recent();
    assert_eq!(recent.len(), 2);
    assert_eq!(recent[0], PathBuf::from("/path/to/file2.vibe"));
    assert_eq!(recent[1], PathBuf::from("/path/to/file1.vibe"));
}

#[test]
fn test_recent_files_manager_most_recent() {
    let mut manager = RecentFilesManager::new();
    assert!(manager.most_recent().is_none());

    manager.add("/path/to/file1.vibe");
    assert_eq!(
        manager.most_recent(),
        Some(&PathBuf::from("/path/to/file1.vibe"))
    );

    manager.add("/path/to/file2.vibe");
    assert_eq!(
        manager.most_recent(),
        Some(&PathBuf::from("/path/to/file2.vibe"))
    );
}

#[test]
fn test_recent_files_manager_remove() {
    let mut manager = RecentFilesManager::new();
    manager.add("/path/to/file1.vibe");
    manager.add("/path/to/file2.vibe");

    manager.remove("/path/to/file2.vibe");
    assert_eq!(manager.len(), 1);
    assert_eq!(
        manager.get_recent()[0],
        PathBuf::from("/path/to/file1.vibe")
    );
}

#[test]
fn test_recent_files_manager_from_vec() {
    let files = vec![
        PathBuf::from("/path/to/file1.vibe"),
        PathBuf::from("/path/to/file2.vibe"),
    ];
    let manager = RecentFilesManager::from_vec(files);
    assert_eq!(manager.len(), 2);
}

#[test]
fn test_update_window_size() {
    let mut prefs = EditorPreferences::default();

    prefs.update_window_size(1600, 900);

    assert_eq!(prefs.window_width, 1600);
    assert_eq!(prefs.window_height, 900);
}

#[test]
fn test_preferences_path_not_empty() {
    let path = EditorPreferences::preferences_path();
    assert!(!path.as_os_str().is_empty());
    assert!(path.ends_with("preferences.json"));
}
