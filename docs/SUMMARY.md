# Summary

[Introduction](introduction.md)

---

# Getting Started

- [Quick Start](getting-started/quick-start.md)
- [Features](getting-started/features.md)
- [Technical Specifications](getting-started/specs.md)

---

# Editor

- [Overview](editor/overview.md)
- [Getting Started](editor/getting-started.md)
- [User Interface](editor/user-interface.md)
- [Keyboard Shortcuts](editor/keyboard-shortcuts.md)
- [Scene Management](editor/scene-management.md)
- [Entity Operations](editor/entity-operations.md)
- [Transform Tools](editor/transform-tools.md)
- [Asset Browser](editor/asset-browser.md)

---

# Architecture

- [Overview](architecture/overview.md)
- [Entity Component System](architecture/ecs.md)
- [Scene Format](architecture/scene-format.md)
- [Scene-Driven Games](architecture/scene-driven-games.md)

---

# Rendering

- [Overview](rendering/overview.md)
- [Rendering Basics](rendering/basics.md)
- [PBR Pipeline](rendering/pbr-pipeline.md)
- [Image-Based Lighting](rendering/ibl.md)
- [Post-Processing](rendering/post-processing.md)
- [Shadows](rendering/shadows.md)
- [Materials](rendering/materials.md)

---

# Systems

- [Physics](systems/physics.md)
- [UI Framework](systems/ui.md)

---

# Reference

- [API Documentation](reference/api.md)

---

# Requirements

- [About Requirements](requirements/README.md)
- [Index](requirements/catalog.md)
- [Core runtime]()
  - [REQ-CORE-001: Transform propagation runs after simulation and before rendering](requirements/core/REQ-CORE-001.md)
  - [REQ-CORE-002: Fixed-timestep schedule](requirements/core/REQ-CORE-002.md)
  - [REQ-CORE-003: Startup schedule runs exactly once](requirements/core/REQ-CORE-003.md)
  - [REQ-CORE-004: Parent and child links stay consistent](requirements/core/REQ-CORE-004.md)
  - [REQ-CORE-005: Hierarchy traversal always terminates](requirements/core/REQ-CORE-005.md)
- [Input]()
  - [REQ-INPUT-001: Unmapped keys are not reported as another key](requirements/input/REQ-INPUT-001.md)
  - [REQ-INPUT-002: Mouse delta is the total movement in the frame](requirements/input/REQ-INPUT-002.md)
  - [REQ-INPUT-003: Raw mouse motion is available while the cursor is grabbed](requirements/input/REQ-INPUT-003.md)
  - [REQ-INPUT-004: Input is released when the window loses focus](requirements/input/REQ-INPUT-004.md)
  - [REQ-INPUT-005: A press and release within one frame is observable](requirements/input/REQ-INPUT-005.md)
- [Physics]()
  - [REQ-PHYS-001: The physics plugin registers its systems](requirements/physics/REQ-PHYS-001.md)
  - [REQ-PHYS-002: Persistent forces do not accumulate](requirements/physics/REQ-PHYS-002.md)
  - [REQ-PHYS-003: Simulation speed is independent of frame rate](requirements/physics/REQ-PHYS-003.md)
  - [REQ-PHYS-004: Changes to ECS components reach the physics world](requirements/physics/REQ-PHYS-004.md)
  - [REQ-PHYS-005: Colliders are created at the entity's pose and scale](requirements/physics/REQ-PHYS-005.md)
  - [REQ-PHYS-006: Physics results respect the entity hierarchy](requirements/physics/REQ-PHYS-006.md)
  - [REQ-PHYS-007: The 2D backend is built and tested](requirements/physics/REQ-PHYS-007.md)
- [Rendering]()
  - [REQ-RND-001: Camera view follows the camera's world transform](requirements/rendering/REQ-RND-001.md)
  - [REQ-RND-002: Meshes and lights are drawn at their world position](requirements/rendering/REQ-RND-002.md)
  - [REQ-RND-003: Light direction follows the entity's rotation](requirements/rendering/REQ-RND-003.md)
  - [REQ-RND-004: Normal maps follow the glTF convention](requirements/rendering/REQ-RND-004.md)
  - [REQ-RND-005: Detailed textures stay smooth in the distance](requirements/rendering/REQ-RND-005.md)
  - [REQ-RND-006: Directional shadows stay still while the camera moves](requirements/rendering/REQ-RND-006.md)
  - [REQ-RND-007: Debug views match the picture](requirements/rendering/REQ-RND-007.md)
  - [REQ-RND-008: Sky reflections use the full blur range](requirements/rendering/REQ-RND-008.md)
- [Scene]()
  - [REQ-SCENE-001: A scene is validated before anything is spawned](requirements/scene/REQ-SCENE-001.md)
  - [REQ-SCENE-002: A failed initial scene load is reported once](requirements/scene/REQ-SCENE-002.md)
  - [REQ-SCENE-003: Scene-authored physics components are spawned](requirements/scene/REQ-SCENE-003.md)
