//! Tests of the registry.

use super::*;
use serde::{Deserialize, Serialize};
use vibe_core::ecs::World;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
struct TestComponent {
    value: i32,
}
vibe_core::component!(TestComponent);

#[test]
fn test_register_component() {
    let mut registry = ComponentRegistry::new();
    registry.register::<TestComponent>("TestComponent");

    assert!(registry.is_registered("TestComponent"));
    assert!(!registry.is_registered("Unknown"));
    assert_eq!(registry.name_of::<TestComponent>(), Some("TestComponent"));
}

#[test]
fn test_spawn_component() {
    let mut registry = ComponentRegistry::new();
    registry.register::<TestComponent>("TestComponent");

    let mut world = World::new();
    let entity = world.spawn_empty();

    let value = serde_json::json!({"value": 42});

    // Spawn the component
    registry
        .spawn("TestComponent", &mut world, entity, &value)
        .unwrap();

    // Verify it was added
    let component = world.get::<TestComponent>(entity).unwrap();
    assert_eq!(component.value, 42);
}

#[test]
fn test_spawn_unknown_component() {
    let registry = ComponentRegistry::new();
    let mut world = World::new();
    let entity = world.spawn_empty();

    let value = serde_json::json!({"value": 42});

    let result = registry.spawn("Unknown", &mut world, entity, &value);
    assert!(result.is_err());
    assert!(result.unwrap_err().contains("Unknown component type"));
}

#[test]
fn test_builtin_registration() {
    let registry = ComponentRegistry::with_builtins();

    assert!(registry.is_registered("Camera"));
    assert!(registry.is_registered("Material"));
    assert!(registry.is_registered("Mesh"));
}

#[test]
fn test_registered_names() {
    let mut registry = ComponentRegistry::new();
    registry.register::<TestComponent>("A");

    let names: Vec<_> = registry.registered_names().collect();
    assert_eq!(names.len(), 1);
    assert!(names.contains(&"A"));
}
