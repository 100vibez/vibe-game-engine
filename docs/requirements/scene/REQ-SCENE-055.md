# REQ-SCENE-055: The pack build shows which entities must appear together

| Field | Value |
|---|---|
| ID | REQ-SCENE-055 |
| Area | Scene |
| Priority | Medium |
| Status | Implemented |
| Source | Issue #716, the build report and authoring rule alternative, [maintainer acceptance, 21 December 2026](https://github.com/100vibez/vibe-game-engine/issues/716#issuecomment-7897074144) |
| Crates | `vibe-engine`, `vibe-scene` |

## Requirement

The scene pack build SHALL report the size and origin of the largest indivisible units of scenes and worlds. The author guide SHALL explain how to measure placement and reduce oversized units.

## Rationale

The engine checks elapsed time after placing a whole unit (`crates/vibe-engine/src/open_worlds/loading.rs`, `put_units`). A single tree of children or several trees joined by references can therefore use more than the frame allowance. REQ-SCENE-039 and REQ-SCENE-044 require systems to see a unit whole. The gradual removal in REQ-SCENE-054 would also finish a unit before yielding.

The world build already reports cell units and references that join them (REQ-SCENE-034 and REQ-SCENE-040). For an ordinary scene, `BuiltSceneReport` in `crates/vibe-engine/src/scene_pack.rs` gives the name, warnings, components kept as text and whether the scene was built. It does not show the author that one reference joined two large trees.

In the [measurement on #713](https://github.com/100vibez/vibe-game-engine/issues/713#issuecomment-7894293803), closing four cells of 1,560 entities and one always-loaded entity took a median 3.215 ms. This was removal of many units together. It gives no safe entity count for placing a single unit in 2 ms. No placement time was measured for a single unit in this study. Both approaches keep units whole for systems. The report leaves the runtime unchanged and avoids the work of staging and publishing a unit across frames. Authors would have to measure their own content on their target machines.

## Acceptance criteria

1. The report of a successful scene pack build gives a summary for each ordinary scene, each always-loaded part and each cell entry in the world header, distinguishing level, x, z and layer, including no layer. It gives the pack name of the scene or world, the number of units, total entities and largest unit size. An empty part gives three zeros.
2. Count the units that `RuntimeScene::into_units` gives for each part independently. Count an enabled instance's expanded runtime entities once, using their derived IDs. Excluded entities count zero. A parent outside the part does not bring its other children into the unit. Count every tree joined through references in the part, including indirect joins, exactly once.
3. For each nonempty part give details for its first largest unit in runtime unit order. Identify every root in the part that belongs to it by name and ID, with its tree size before joins. For every pair in the part's `together` that links distinct trees of that unit, give the referring and target IDs and the roots they join. For instance members named in these details give their source ID paths. An author can distinguish two instances of the same source with identical entity names.
4. Both writer and file forms of the scene pack build give the report. For a fixed input, order results by pack entry name and then by runtime unit order, with roots in part order and pairs in the order stored in the part. Unit size alone never stops a build, including one that treats warnings as errors. Keep the existing warning policy.
5. Fresh and reused ordinary scenes give identical unit results, including on a forced full build. Reporting leaves pack and index bytes unchanged for the same inputs.
6. Authors using `vibe-scene-pack` can ask for the report for ordinary scenes. By default its output stays as before. For games with their own components and worlds, `build_scene_pack` and `build_scene_pack_files` expose the results in the returned `ScenePackReport`.
7. The author guide shows how to measure a representative unit, trace a large unit and reduce it. Its example starts with two trees, joins them with a reference, then removes the unnecessary dependency and compares the reported sizes. It explains the limits of estimating time by entity count.

## Verification

The `req_scene_055_*` tests are in `crates/vibe-engine/tests/scene_unit_report.rs`, unless named otherwise. They need no GPU and no clock. The report's types are recorded in [ADR-0145](../../decisions/ADR-0145-the-units-of-a-pack-in-its-report.md).

- **1–3.**
  - `each_part_has_the_units_of_the_runtime` builds a menu and two worlds. For every part, it reads the part from the pack and compares the reported counts and roots with `RuntimeScene::into_units`. It also checks that every part has its entry, in the order of the names.
  - Hand-counted cases:
    - `an_empty_scene_gives_three_zeros`;
    - `a_deep_tree_is_one_unit_and_a_disabled_entity_counts_zero`;
    - `a_chain_of_references_joins_three_trees` (A to B to C);
    - `a_cycle_of_references_is_one_unit`;
    - `two_instances_are_told_apart`: two instances of one scene whose members have the same name, joined to a tree of the level, with their derived ids and `source_ids`;
    - `the_parts_of_a_world`: always loaded roots joined by a reference; a cell root whose parent is always loaded and does not join the cell's other content; two layers at the same coordinates.
  - The tests of the world's reference report (REQ-SCENE-034, REQ-SCENE-040) are unchanged and pass.
- **4–5.**
  - `the_files_give_the_report_of_the_writer_and_size_never_stops_a_build` compares the writer's report with the files' report for several entries. It builds a unit of 2,000 entities with warnings treated as errors.
  - `kept_scenes_give_the_units_of_a_build_from_nothing` covers a build that reuses kept scenes, a build of every scene, and a reference changed only in the source of an instance. Each result is compared with a build from nothing.
  - `assert_same_as` in `tests/kept_project` compares the units in every REQ-SCENE-030 test, together with the pack and index bytes.
- **6.** `req_scene_055_the_program_prints_the_units_when_asked` in `crates/vibe-engine/tests/scene_pack_program.rs`. Without `--units`, the output and the pack are as before. With `--units`, the program also prints the lines of the units.
- **7.** The section "How large a unit is" of [Scene-Driven Games](../../scenes/scene-driven-games.md#how-large-a-unit-is). `the_example_of_the_guide` builds its yard with and without the reference. It checks both trees, the joining pair, and the sizes before and after the reference is removed.

## Notes

**Scope.** The maintainer chose a pack report and an authoring rule for #716. Units stay whole, with no frame-time guarantee and no build limit until a project asks for one.

**Authoring rule for #716.** For content placed during play, measure main-thread placement of individual units in a release build on each target, including representative expensive components and joins. Isolate one ready unit per frame with a zero runtime allowance and profile the placement call itself, including bookkeeping. Compare repeated samples with the game's intended positive allowance, leaving room for other work. Check removal separately when gradual removal is available. Split independent subtrees into separate roots and avoid references that needlessly join them. Keep required dependencies intact. Remeasure after changing components, content or target. A small unit can still be expensive and a unit that starts near the end of the allowance can overrun it. A foreground load still places the whole scene at once.

Keep REQ-SCENE-026, 030, 036, 039, 040 and 044 intact. The report requires no new runtime pack data. Public report changes need design review before implementation.
