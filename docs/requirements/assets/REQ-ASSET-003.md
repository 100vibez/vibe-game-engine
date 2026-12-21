# REQ-ASSET-003: An entity that names an asset gets its handle

| Field | Value |
|---|---|
| ID | REQ-ASSET-003 |
| Area | Assets |
| Priority | High |
| Status | Verified |
| Source | Issue #346; decision 4 of `docs/decisions/ADR-0013-assets.md` |
| Crates | `vibe-engine`, `vibe-assets` |

## Requirement

The engine SHALL give each entity that names an asset a derived component with the handle of that asset.

## Rationale

No part of the engine can ask which asset an entity uses, except by reading text and looking it up. Rule 4 of ADR-0012 asks that parts meet through data. The handle component is that data: the renderer, physics and a game read it with a query.

## Acceptance criteria

1. After one frame, an entity with a `Mesh` that names a model has a handle component with the handle of the model.
2. The same holds for each texture that a `Material` names, and for the picture of a `Skybox`. A texture field that is empty has no handle.
3. Two entities that name the same asset (REQ-ASSET-002) have equal handles. Two that name different assets have different handles.
4. When the name in the component changes, the handle component has the new handle after the next frame.
5. When the component is removed, the handle component is removed after the next frame.
6. A `Mesh` of a primitive shape has no handle component.
7. The entity gets its handle whether the file exists or not.
8. A system that runs in the phase `Collect` or later sees the handle in the frame in which the name was written.
9. When no name was added, changed or removed in a frame, the system that derives the handles writes to no entity.
10. The handle component is not written into a scene document.

## Verification

Tests named `req_asset_003_*` in `crates/vibe-engine/tests/asset_handles.rs`, with the `App` of a `Game` and no window. They spawn and change entities, run frames and read the handle components. Criterion 8 is tested with a system in `Update` that spawns and one in `Collect` that looks. Criterion 9 is tested with the change flag of the handle component. Criterion 10 is an inspection: the handle components have no text form and are not in the registry of scene components.

## Notes

**As built (issue #359).** The handle components are `MeshAssets`, `MaterialAssets` and `SkyboxAssets` in `crates/vibe-engine/src/asset_handles.rs`. One system for each runs in the phase `Derive`; `AssetPlugin` adds them, and it is one of the `DefaultPlugins`. The table from a name to a handle is the resource `AssetNames` of `vibe-assets`.

A handle is made from the name (REQ-ASSET-002), not from the file under the asset root. A `Material` that names no texture and a `Skybox` without a picture have no handle component, as a `Mesh` of a primitive shape has none.

The kinds of the handles are `Handle<Model>` for a model (`GltfScene` until issue #1226), `Handle<EncodedImage>` for a texture and `Handle<HdrImage>` for a sky picture. They are the kinds of the stores of REQ-ASSET-005. The kind of a texture was `Handle<Texture>` until issue #383: the store keeps the content of the picture file, not its pixels.

The renderer finds its copies by the same handles since REQ-ASSET-004. It asks the table of names for them and does not read these components.

A game does not write the handle component: its fields are private. A game can still remove it; what happens then is not stated.
