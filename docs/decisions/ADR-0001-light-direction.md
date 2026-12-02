# ADR-0001: Light direction is local to its entity

| Field | Value |
|---|---|
| Status | Accepted |
| Date | 2026-12-03 |
| Serves | REQ-RND-003 (light direction follows the entity's rotation) |

## Context

`DirectionalLight` and `SpotLight` have a `direction` field. The renderer uses it as a direction in the world, and ignores the rotation of the light's entity and of its parents. The headlights of a car that turns keep shining the old way.

The direction has to take part in the entity's rotation. The question is what happens to the field.

## Options considered

### 1. Keep the field, and treat it as a direction in the entity's local space

The light shines along `world rotation * direction`.

- Lights on entities without rotation keep shining the way they do today, so existing scenes and code stay as they are.
- A light can be aimed in two ways, by its field and by its entity. That can confuse, and the editor has to show the combined result.

### 2. Remove the field, and shine along the entity's -Z axis

This is how cameras work in this engine, and how lights work in glTF.

- There is one way to aim a light, the same as for cameras.
- Every scene file and every `DirectionalLight::new` and `SpotLight::new` call has to change. Scene files have no format version yet, so old ones cannot be converted on load, and their lights would silently point somewhere else.

## Decision

Option 1. The `direction` field stays, and is interpreted in the local space of the entity.

The default stays `(0, -1, 0)`, straight down for an entity without rotation.

## Consequences

- Scene files and the constructors of the light components do not change.
- The meaning of the field changes for lights on rotated entities, or on children of rotated entities. No scene or example in this repository has one, so none of them looks different.
- The documentation of both components and the rendering guide have to say that the direction is local.
- An importer for glTF lights has to set `direction` to `(0, 0, -1)`, because glTF lights shine along -Z.
- Moving to option 2 later is still possible, once scene files have a version. It becomes harder with every scene that relies on the field.
