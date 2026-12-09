# ADR-0003: A model uses the materials of its file unless its entity has a Material

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-03 |
| Serves | REQ-RND-009 (models are drawn with the materials of their file), REQ-RND-010, REQ-RND-011, REQ-RND-012 |

## Context

A model file has materials for its parts. An entity can have a `Material` component. Today the component is required: it is applied to the whole model, and an entity without one is not drawn.

When the materials of the file can be used, a scene needs a way to say which of the two it wants.

## Options considered

### 1. Use the file when the entity has no `Material`

With a `Material`, the model looks as it does today. Without one, every part uses its material from the file.

- Nothing changes for scenes that show a model today, because they all have a `Material`.
- The scene format does not change, and the simplest scene gives the expected result.
- It is all or nothing: a scene cannot change the material of one part.

### 2. Create a child entity for each part

Loading a model adds child entities to the world, each with its own mesh and `Material`.

- Every part can be changed, hidden or moved on its own.
- `Material` refers to textures by path, so images inside a `.glb` file need a new kind of reference.
- The world gets entities that are not in the scene file. Saving, the editor, despawning and physics all have to know about them.
- Models would have to be loaded when the scene is spawned, and no longer when they are first drawn.

### 3. Add a setting to `Mesh` or `Material`

For example `"use_file_materials": true`.

- The choice is explicit.
- It adds a field to the scene format while the editor and the engine do not yet agree on that format (issue #46).
- The simplest scene does not give the expected result.

## Decision

Option 1.

## Consequences

- `GltfMaterial` in `vibe-assets` is a public type and gets more fields. The editor's thumbnails use the loader too and have to keep working.
- The `Material` component and the scene format do not change.
- A model can need several draw calls. Parts that share a material can be merged, so that a model costs one draw call per material and not one per part.
- The editor adds a placeholder `Material` to every model dropped into a scene. It has to stop doing that, or the placeholder hides the materials of the file. This belongs to issue #46. Done: since #172 a dropped model gets no `Material` (`crates/vibe-editor/src/commands/asset.rs`).
- An entity with a model and no `Material`, which was invisible, becomes visible.
- The materials of the file are the lowest layer. Shared materials and a change to a single part can be added above it later, as the [Renderer Design](../rendering/design.md#materials) describes, without changing this rule.
- Option 2 stays possible later, for example as an explicit command that takes a model apart.
