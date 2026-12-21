# ADR-0145: The units of a pack in the report of its build

| Field | Value |
|---|---|
| Status | Accepted on 2026-12-21: the pull request that added this record (#1202) was merged, which this record named as the maintainer's acceptance |
| Date | 2026-12-21 |
| Serves | [REQ-SCENE-055](../requirements/scene/REQ-SCENE-055.md), issue #716 |

## Context

A unit appears whole in one frame (REQ-SCENE-039, REQ-SCENE-044). REQ-SCENE-055 asks the build of a pack of scenes to report, for each scene and each part of a world:

- the number of units and of entities, and the size of the largest unit;
- for the first largest unit, its trees and the references that join them.

A game with component types of its own builds its pack with `build_scene_pack` or `build_scene_pack_files`, so it reads the report from the `ScenePackReport` that these functions return. That is a change of a public API of `vibe-engine` (sdlc.md, section 4.3).

The units are those that `RuntimeScene::into_units` gives for a part. The build has each part as a `RuntimeScene` before it writes it, also a scene that it kept from an earlier build.

## Options considered

1. **A list of the parts in `ScenePackReport`.** Add `units: Vec<PartUnits>` to `ScenePackReport`. Each `PartUnits` names its scene and its entry in the pack, says which part it is (`UnitPart`: a scene, the always loaded part, or a cell with its layer), and gives the counts and the details of the largest unit. One list in the order of the entries gives one order for scenes and worlds together, as criterion 4 asks.
2. **Units in `BuiltSceneReport` and in `BuiltWorldReport`.** Each report of a scene gets its units, and each report of a world gets the units of its parts beside `WorldParts`. A game that wants every part reads two lists and joins them. The order of criterion 4 is then the reader's work. A world's report would hold a second list of parts in the order of its header, beside the cells of the header.
3. **A function of its own.** A function such as `pack_units(&ScenePack)` reads the built pack again and reports its units. The build stays as it is. A game pays a second read of every part. The program `vibe-scene-pack` would call it after the build. Criterion 4 asks that the build give the report.

## Decision

Option 1. `ScenePackReport` gets the field `units: Vec<PartUnits>`, sorted by the entry names of the parts in the pack. New public types in `vibe-engine`, re-exported at the root of the crate:

- `PartUnits`: `scene`, `entry`, `part`, `units`, `entities`, `largest` and `largest_unit: Option<LargestUnit>` (`None` for an empty part);
- `UnitPart`: `Scene`, `AlwaysLoaded`, and `Cell { cell, layer: Option<u32> }`, the layer by its place among the layers of the header, as the names of the entries have it;
- `LargestUnit`: `roots: Vec<UnitRoot>` in the order of the part, and `joins: Vec<UnitJoin>` in the order of `RuntimeScene::together`;
- `UnitRoot`: `entity: UnitEntity` and `tree`, the number of entities of its tree before joins;
- `UnitJoin`: `from` and `to` as `UnitEntity`, and the ids of their roots, `from_root` and `to_root`;
- `UnitEntity`: `id`, `name` and `source_ids`, as `RuntimeEntity` has them.

To give the same units as the runtime, the build calls `RuntimeScene::into_units` on a copy of each part with only the ids, the parents and `together`. It then finds the roots and the trees of the first largest unit. The program `vibe-scene-pack` prints the units of each scene only when it is given `--units`.

## Consequences

- A game that builds a struct literal of `ScenePackReport` must add the field. No code in the repository does.
- The report has no time and no limit. Unit size never stops a build, and the warnings keep their policy.
- The pack and its index are unchanged, and a pack needs no new data.
- A kept scene gives the units of a scene built anew, because both are the same `RuntimeScene`.
- The build does more work for each part: a copy of its ids and parents, and the units of that copy. It does not read anything again.
- The names that the report uses are plain words: unit, tree, root, join.
