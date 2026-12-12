# REQ-SCENE-036: A built world has a header that is read alone

| Field | Value |
|---|---|
| ID | REQ-SCENE-036 |
| Area | Scene |
| Priority | Medium |
| Status | Proposed |
| Source | Issue #542; step 3 of `docs/decisions/ADR-0011-scenes-and-worlds.md` |
| Crates | `vibe-scene`, `vibe-engine` |

## Requirement

The pack of a built world SHALL have a header that says where the content of the world is, and the engine SHALL read it without reading a cell.

## Rationale

A runtime scene is one entry of a pack. To learn anything about it, the engine reads it whole. A game has to know which cells a world has, and where they are, before it loads one. If it had to read each cell to learn its place, it would read the world.

## Acceptance criteria

1. A built world is in the pack of scenes (REQ-SCENE-026), under the name of its text scene: a header, one entry for the always loaded part, and one entry for each cell and layer that has content.
2. The header has the settings of the grid: the side of a cell of level 0 and the number of levels.
3. The header has, for each entry of a cell: its level, its place in the grid, its layer when it has one, the box around its units, and the number of its entities.
4. The header has the names of the layers.
5. Opening a world reads the header and the always loaded part. It reads no entry of a cell.
6. The header has no data for each entity. Its size depends on the number of entries and on the names of the layers.
7. A cell that has no content has no entry, in the pack and in the header.
8. The header begins with the version of its form. A header of another version is refused with an error that says so. Nothing is migrated: the world is built again (ADR-0011, line 3).
9. The stamp of the pack (REQ-SCENE-029) covers the component types of a world as it covers those of a scene.
10. A pack can have scenes and worlds. A name is the one or the other.
11. The same input and settings give the same bytes (REQ-SCENE-026, criterion 7).

## Verification

Tests named `req_scene_036_*` in `vibe-engine`: a world is built and its header is read back and compared with the report of the build; a reader that counts what is read, by name, when a world is opened; the size of the header for two worlds with the same cells and ten times the entities; a header with another version; a pack with a scene and a world; two builds compared byte for byte.

## Notes

The box around the units of a cell can reach out of the cell: a unit is put by the centre of its box (REQ-SCENE-034). The header keeps the box so that a game measures the distance to the content and not to the square of the grid (REQ-SCENE-037).

The names of the entries and the encoding of the header are left to the design.

Whether a cell is what the build step builds again when something changed (REQ-SCENE-030) is left to the design. The pack has the same bytes either way, and the build of a pack already takes from the old pack an entry whose content did not change (REQ-ASSET-012).
