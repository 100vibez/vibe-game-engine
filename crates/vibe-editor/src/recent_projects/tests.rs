//! Tests of the list of recent projects.

use super::*;
use std::fs;
use tempfile::tempdir;

#[test]
fn test_recent_project_new() {
    let project = RecentProject::new(
        "Test Project".to_string(),
        PathBuf::from("/path/to/project"),
    );

    assert_eq!(project.name, "Test Project");
    assert_eq!(project.path, PathBuf::from("/path/to/project"));
    // last_opened should be approximately now
    let elapsed = project
        .last_opened
        .elapsed()
        .expect("time should not go backwards");
    assert!(elapsed.as_secs() < 1);
}

#[test]
fn test_recent_projects_manager_new() {
    let manager = RecentProjectsManager::new(5);
    assert!(manager.is_empty());
    assert_eq!(manager.len(), 0);
    assert_eq!(manager.max_projects(), 5);
}

#[test]
fn test_add_project() {
    let mut manager = RecentProjectsManager::new(10);

    manager.add_project("Project A".to_string(), PathBuf::from("/path/to/a"));
    manager.add_project("Project B".to_string(), PathBuf::from("/path/to/b"));

    assert_eq!(manager.len(), 2);
    // Most recent should be first
    assert_eq!(manager.projects()[0].name, "Project B");
    assert_eq!(manager.projects()[1].name, "Project A");
}

#[test]
fn test_add_duplicate_project_moves_to_front() {
    let mut manager = RecentProjectsManager::new(10);

    manager.add_project("Project A".to_string(), PathBuf::from("/path/to/a"));
    manager.add_project("Project B".to_string(), PathBuf::from("/path/to/b"));
    manager.add_project("Updated A".to_string(), PathBuf::from("/path/to/a"));

    assert_eq!(manager.len(), 2);
    // Re-added project should be first with updated name
    assert_eq!(manager.projects()[0].name, "Updated A");
    assert_eq!(manager.projects()[1].name, "Project B");
}

#[test]
fn test_max_projects_limit() {
    let mut manager = RecentProjectsManager::new(3);

    manager.add_project("Project 1".to_string(), PathBuf::from("/path/to/1"));
    manager.add_project("Project 2".to_string(), PathBuf::from("/path/to/2"));
    manager.add_project("Project 3".to_string(), PathBuf::from("/path/to/3"));
    manager.add_project("Project 4".to_string(), PathBuf::from("/path/to/4"));

    assert_eq!(manager.len(), 3);
    // Oldest should be removed
    assert_eq!(manager.projects()[0].name, "Project 4");
    assert_eq!(manager.projects()[2].name, "Project 2");
}

#[test]
fn test_remove_project() {
    let mut manager = RecentProjectsManager::new(10);

    manager.add_project("Project A".to_string(), PathBuf::from("/path/to/a"));
    manager.add_project("Project B".to_string(), PathBuf::from("/path/to/b"));

    manager.remove_project(Path::new("/path/to/b"));

    assert_eq!(manager.len(), 1);
    assert_eq!(manager.projects()[0].name, "Project A");
}

#[test]
fn test_most_recent() {
    let mut manager = RecentProjectsManager::new(10);

    assert!(manager.most_recent().is_none());

    manager.add_project("Project A".to_string(), PathBuf::from("/path/to/a"));
    assert_eq!(
        manager.most_recent().map(|p| &p.name),
        Some(&"Project A".to_string())
    );

    manager.add_project("Project B".to_string(), PathBuf::from("/path/to/b"));
    assert_eq!(
        manager.most_recent().map(|p| &p.name),
        Some(&"Project B".to_string())
    );
}

#[test]
fn test_save_and_load() {
    let dir = tempdir().expect("failed to create temp dir");
    let path = dir.path().join("recent_projects.json");

    let mut manager = RecentProjectsManager::new(10);
    manager.add_project("Project A".to_string(), PathBuf::from("/path/to/a"));
    manager.add_project("Project B".to_string(), PathBuf::from("/path/to/b"));

    // Save
    manager.save(&path).expect("failed to save");

    // Load
    let loaded = RecentProjectsManager::load(&path).expect("failed to load");

    assert_eq!(loaded.len(), 2);
    assert_eq!(loaded.projects()[0].name, "Project B");
    assert_eq!(loaded.projects()[1].name, "Project A");
}

#[test]
fn test_load_nonexistent_file_returns_error() {
    let result = RecentProjectsManager::load(Path::new("/nonexistent/path/projects.json"));
    assert!(result.is_err());
}

#[test]
fn test_load_invalid_json_returns_error() {
    let dir = tempdir().expect("failed to create temp dir");
    let path = dir.path().join("invalid.json");

    fs::write(&path, "not valid json").expect("failed to write test file");

    let result = RecentProjectsManager::load(&path);
    assert!(result.is_err());
}

#[test]
fn test_set_max_projects_truncates() {
    let mut manager = RecentProjectsManager::new(10);

    manager.add_project("Project 1".to_string(), PathBuf::from("/path/to/1"));
    manager.add_project("Project 2".to_string(), PathBuf::from("/path/to/2"));
    manager.add_project("Project 3".to_string(), PathBuf::from("/path/to/3"));

    assert_eq!(manager.len(), 3);

    manager.set_max_projects(2);

    assert_eq!(manager.len(), 2);
    assert_eq!(manager.max_projects(), 2);
}

#[test]
fn test_clear() {
    let mut manager = RecentProjectsManager::new(10);

    manager.add_project("Project A".to_string(), PathBuf::from("/path/to/a"));
    assert!(!manager.is_empty());

    manager.clear();
    assert!(manager.is_empty());
}

#[test]
fn test_iter() {
    let mut manager = RecentProjectsManager::new(10);

    manager.add_project("Project A".to_string(), PathBuf::from("/path/to/a"));
    manager.add_project("Project B".to_string(), PathBuf::from("/path/to/b"));

    let names: Vec<&str> = manager.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, vec!["Project B", "Project A"]);
}

#[test]
fn test_default() {
    let manager = RecentProjectsManager::default();
    assert!(manager.is_empty());
    assert_eq!(manager.max_projects(), DEFAULT_MAX_PROJECTS);
}
