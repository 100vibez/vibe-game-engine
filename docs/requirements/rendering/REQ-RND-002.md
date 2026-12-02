# REQ-RND-002: Meshes and lights are drawn at their world transform

| Field | Value |
|---|---|
| ID | REQ-RND-002 |
| Area | Rendering |
| Priority | Critical |
| Status | Proposed |
| Source | Finding #2, `devlog/research/engine-review-2026-12-02.md` |
| Crates | `vibe-engine` |

## Requirement

Render extraction SHALL use each entity's `GlobalTransform` for meshes and lights, so that a child entity is drawn relative to its parent.

## Rationale

Extraction queries the local `Transform` (`crates/vibe-engine/src/render/extraction.rs:232`). `GlobalTransform` is computed every frame and read by nothing, so parenting has no visual effect.

## Acceptance criteria

1. A mesh that is a child of a translated parent is extracted with the combined world matrix.
2. Point, spot and directional lights use the world position and direction of their entity.
3. An entity without a parent is extracted with the same matrix as before this change.

## Verification

Unit tests on the extraction functions with a two-level hierarchy, asserting the extracted model matrices and light positions.

## Notes

Depends on REQ-CORE-001 for the transform to be up to date when extraction runs.
