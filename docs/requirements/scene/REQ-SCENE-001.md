# REQ-SCENE-001: A scene is validated before anything is spawned

| Field | Value |
|---|---|
| ID | REQ-SCENE-001 |
| Area | Scene |
| Priority | Critical |
| Status | Proposed |
| Source | Finding #5, `devlog/research/engine-review-2026-12-02.md` |
| Crates | `vibe-scene` |

## Requirement

Scene spawning SHALL validate the whole document first and SHALL leave the world unchanged when validation fails.

## Rationale

The spawner creates entities and then resolves parents (`crates/vibe-scene/src/spawner.rs:102`). A scene with one dangling parent returns an error after its entities already exist.

## Acceptance criteria

1. Spawning a scene with a dangling parent reference returns an error and adds no entities to the world.
2. Spawning a scene with a parent cycle returns an error and adds no entities.
3. The error identifies the offending entity by id and name.

## Verification

Unit tests asserting the world's entity count is unchanged after a failed spawn.
