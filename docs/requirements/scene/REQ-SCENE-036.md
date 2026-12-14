# REQ-SCENE-036: A built world has a header that is read alone

| Field | Value |
|---|---|
| ID | REQ-SCENE-036 |
| Area | Scene |
| Priority | Medium |
| Status | Verified |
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

### As built (issue #560)

A world in a pack, without layers: criteria 1, 2, 5 to 11, and criterion 3 without the layer. The layer of an entry (criterion 3) and the names of the layers (criterion 4) were open then. Issue #648 built them, with the layers of REQ-SCENE-035; see "As built (issue #648)" below. The form of the header changed for it, and its version with it.

**Naming a world.** The caller of the build step names the worlds in the settings of the build, `ScenePackSettings`: `worlds` has the names of the text scenes, `grid` the grid (REQ-SCENE-034), and `models` what gives the box of a model file (REQ-SCENE-033), which is `vibe_engine::model_boxes(root, reader)`. A name that is also among the scenes of the build is a world. A world with a mesh from a model file is not built while `models` is empty, and the error says so.

**The entries of a world** in the pack, for the text scene `worlds/town.vscene`:

| Name | What it is |
|---|---|
| `worlds/town.vscene` | The header |
| `worlds/town.vscene/always.vscene` | The part that is always loaded |
| `worlds/town.vscene/cells/1/4_-2.vscene` | The cell of level 1 at x 4 and z -2 |

A scene of the same build cannot have one of these names: the build stops with `ScenePackError::ReservedName`.

**A part** is a runtime scene (REQ-SCENE-026) with the id and the name of the text scene, and with the entities of the part in the order of the scene. The parts together have each entity of the runtime scene of the whole text scene once, unchanged. Since issue #604 a part also has the pairs of its entities whose units are put into a running world together (`RuntimeScene::together`, REQ-SCENE-040). An entity of a cell that has no parent in the cell has its parent in the part that is always loaded: the entity over a unit is always loaded (REQ-SCENE-034).

**The header** is a `WorldHeader`: the grid, and for each cell with content a `CellOfWorld` with the cell, the box around its units and the number of its entities. The cells are in the order of their level, then x, then z. Its bytes begin with the mark `VWLD`, the version of the form (`WORLD_HEADER_VERSION`, 1 then, 2 since issue #648 and 3 since issue #662), and the encoding with its version, as the bytes of a runtime scene do. A cell takes about 30 bytes. The number of the entities of a cell is written in one to five bytes, so a header can be a few bytes longer for the same cells with more entities; nothing else in it depends on the entities.

**Reading.** `ScenePack::world(name)` gives a `PackedWorld`: the header and the part that is always loaded. It reads these two entries and no other. `ScenePack::cell(world, cell)` reads one cell. A cell that the header does not have is not in the pack, and asking for it is an error of the kind "not found". `ScenePack::open(reader, registry)` opens a pack through any reader of assets; a test counts with it what is read, by name.

**A name is the one or the other.** Reading a world as a scene, or a scene as a world, is an error that says what the bytes are.

**The report** of the build, `ScenePackReport`, has for each world a `BuiltWorldReport`: its warnings, the header, and the `WorldParts` of REQ-SCENE-034 with each unit and each entity that is always loaded.

**Limits.**

- A world is built every time. The folder that keeps built scenes (REQ-SCENE-030) keeps nothing of a world. The pack still takes from the old pack each entry whose bytes did not change (REQ-ASSET-012).
- The text scene of a world is read and its instances are put in twice in a build: once for the boxes and once for the runtime scene.
- A component of an entity in one cell could refer to an entity in another cell. Since issue #604 the build step joins the units of the two (REQ-SCENE-040).
- The program `vibe-scene-pack` builds no world. A game opens one since issue #584 (REQ-SCENE-037).

Tests: `crates/vibe-engine/tests/world_pack.rs`, with the world of `crates/vibe-engine/tests/town_pack/mod.rs`.

### As built (issue #648)

The layers of REQ-SCENE-035 in the pack: criteria 3 and 4, and criteria 1 and 6 for the layers. With them every criterion is built, so the status is `Verified`.

**The header.** A `WorldHeader` has `layers`: the names of the layers that have content, in their order as texts. A `CellOfWorld` has `layer`: the place of its layer in that list, or `None` for the content of no layer. So a name is written once. The layer of a cell takes one byte when the cell has none, and two for one of the first 128 layers. `WorldHeader::layer_of(cell)` gives the name of the layer of a cell, and `WorldHeader::place_of_layer(name)` the place of a name.

A cell of the grid is in the header once for its content of no layer, and once for each layer that has content in it. The cells of no layer come first, and then those of each layer in the order of the names. Among these they are in the order of their level, then x, then z, as before. The box and the number of the entities are those of the one part.

**The form of the header changed: `WORLD_HEADER_VERSION` is 2.** A header of version 1 is refused, and the world is built again.

**The entries of a layer.** The content of a layer in a cell is an entry of its own, a runtime scene as every part is. Its name has the place of the layer in the header, and not the name of the layer:

| Name | What it is |
|---|---|
| `worlds/town.vscene/cells/1/4_-2.vscene` | The content of no layer in the cell of level 1 at x 4 and z -2 |
| `worlds/town.vscene/layers/0/cells/1/4_-2.vscene` | The content of the first layer of the header in that cell |

So the name of a layer can be any text, also one with `/` or `..` in it. When a layer is added or taken away, the layers after it in the order of the names get other places, and their entries other names.

**Reading.** `ScenePack::cell(world, cell)` reads the content of no layer of a cell, as before. `ScenePack::layer_cell(world, layer, cell)` reads what a layer has in a cell, by the place of the layer. Each reads one entry. `ScenePack::world(name)` still reads the header and the part that is always loaded, and nothing else.

Tests: `req_scene_036_the_header_has_the_layers_and_the_layer_of_each_cell`, `req_scene_036_the_pack_has_an_entry_for_each_cell_of_each_layer` and `req_scene_036_the_header_has_the_name_of_a_layer_once` in `crates/vibe-engine/tests/world_layers.rs`.
