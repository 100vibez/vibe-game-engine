use super::*;
use std::io::Write;
use tempfile::TempDir;

fn create_test_project_toml() -> String {
    r#"
schema_version = 1

[project]
id = "550e8400-e29b-41d4-a716-446655440000"
name = "Test Project"
version = "1.0.0"
description = "A test project"
authors = ["Test Author <test@example.com>"]

[engine]
min_version = "0.1.0"

[paths]
content_roots = ["Content", "DLC"]
config_root = "Config"
source_root = "Source"
plugins_root = "Plugins"

[startup]
default_scene = "Levels/MainMenu.vscene"

[targets.windows]
enabled = true

[editor]
layout = "default"
"#
    .to_string()
}

#[test]
fn test_load_valid_project() {
    let temp_dir = TempDir::new().expect("failed to create temp dir");
    let project_path = temp_dir.path().join("test.vproject");

    let mut file = fs::File::create(&project_path).expect("failed to create file");
    file.write_all(create_test_project_toml().as_bytes())
        .expect("failed to write file");

    let descriptor = ProjectDescriptor::load(&project_path).expect("failed to load project");

    assert_eq!(descriptor.schema_version, 1);
    assert_eq!(descriptor.project.name, "Test Project");
    assert_eq!(descriptor.project.version, "1.0.0");
    assert_eq!(
        descriptor.project.description,
        Some("A test project".to_string())
    );
    assert_eq!(descriptor.paths.content_roots.len(), 2);
    assert_eq!(
        descriptor.startup.default_scene,
        Some("Levels/MainMenu.vscene".to_string())
    );
}

#[test]
fn test_load_missing_project() {
    let result = ProjectDescriptor::load(Path::new("/nonexistent/test.vproject"));
    assert!(matches!(result, Err(ProjectError::NotFound(_))));
}

#[test]
fn test_load_invalid_toml() {
    let temp_dir = TempDir::new().expect("failed to create temp dir");
    let project_path = temp_dir.path().join("test.vproject");

    fs::write(&project_path, "this is not valid { toml").expect("failed to write file");

    let result = ProjectDescriptor::load(&project_path);
    assert!(matches!(result, Err(ProjectError::TomlParse(_))));
}

#[test]
fn test_save_and_reload() {
    let temp_dir = TempDir::new().expect("failed to create temp dir");
    let project_path = temp_dir.path().join("test.vproject");

    let original = ProjectDescriptor::new("My Game");
    original
        .save(&project_path)
        .expect("failed to save project");

    let loaded = ProjectDescriptor::load(&project_path).expect("failed to load project");

    assert_eq!(loaded.project.name, "My Game");
    assert_eq!(loaded.schema_version, CURRENT_SCHEMA_VERSION);
}

#[test]
fn test_find_in_directory() {
    let temp_dir = TempDir::new().expect("failed to create temp dir");
    let project_path = temp_dir.path().join("test.vproject");

    let mut file = fs::File::create(&project_path).expect("failed to create file");
    file.write_all(create_test_project_toml().as_bytes())
        .expect("failed to write file");

    // Create a subdirectory
    let sub_dir = temp_dir.path().join("Content").join("Levels");
    fs::create_dir_all(&sub_dir).expect("failed to create subdirs");

    // Search from subdirectory
    let (found_path, descriptor) =
        ProjectDescriptor::find_in_directory(&sub_dir).expect("failed to find project");

    assert_eq!(found_path, project_path);
    assert_eq!(descriptor.project.name, "Test Project");
}

#[test]
fn test_find_in_directory_not_found() {
    let temp_dir = TempDir::new().expect("failed to create temp dir");
    let result = ProjectDescriptor::find_in_directory(temp_dir.path());
    assert!(matches!(result, Err(ProjectError::NotFound(_))));
}

#[test]
fn test_default_paths() {
    let paths = ProjectPathsConfig::default();
    assert_eq!(paths.content_roots, vec!["Content"]);
    assert_eq!(paths.config_root, "Config");
    assert_eq!(paths.source_root, "Source");
    assert_eq!(paths.plugins_root, "Plugins");
}

#[test]
fn test_new_project_descriptor() {
    let descriptor = ProjectDescriptor::new("New Game");
    assert_eq!(descriptor.project.name, "New Game");
    assert_eq!(descriptor.schema_version, CURRENT_SCHEMA_VERSION);
    assert_eq!(descriptor.project.version, "0.1.0");
    assert!(!descriptor.project.id.is_nil());
}

#[test]
fn test_unsupported_schema_version() {
    let temp_dir = TempDir::new().expect("failed to create temp dir");
    let project_path = temp_dir.path().join("test.vproject");

    let toml_content = r#"
schema_version = 999

[project]
id = "550e8400-e29b-41d4-a716-446655440000"
name = "Future Project"
version = "1.0.0"

[engine]
min_version = "0.1.0"

[startup]
"#;

    fs::write(&project_path, toml_content).expect("failed to write file");

    let result = ProjectDescriptor::load(&project_path);
    assert!(matches!(result, Err(ProjectError::InvalidFormat(_))));
}

#[test]
fn test_minimal_project_file() {
    let temp_dir = TempDir::new().expect("failed to create temp dir");
    let project_path = temp_dir.path().join("test.vproject");

    // Minimal valid project file
    let toml_content = r#"
schema_version = 1

[project]
id = "550e8400-e29b-41d4-a716-446655440000"
name = "Minimal"

[engine]
min_version = "0.1.0"

[startup]
"#;

    fs::write(&project_path, toml_content).expect("failed to write file");

    let descriptor = ProjectDescriptor::load(&project_path).expect("failed to load");
    assert_eq!(descriptor.project.name, "Minimal");
    // Should use defaults for missing optional fields
    assert_eq!(descriptor.project.version, "0.1.0");
    assert!(descriptor.project.description.is_none());
    assert!(descriptor.project.authors.is_empty());
}

#[test]
fn a_parse_error_says_its_place_and_reason_once_in_one_line() {
    let dir = TempDir::new().expect("temp dir");
    let path = dir.path().join("Broken.vproject");
    fs::write(&path, "schema_version = 1\n[project\nname = \"Broken\"\n").expect("file");
    let error = ProjectDescriptor::load(&path).expect_err("broken");
    let text = error.to_string();
    assert_eq!(
        text,
        "TOML parse error at line 2, column 9: unclosed table, expected `]`"
    );
    assert!(!text.contains('\n'));
}
