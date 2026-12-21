# REQ-SCENE-055: The pack build shows which entities must appear together

| Field | Value |
|---|---|
| ID | REQ-SCENE-055 |
| Area | Scene |
| Priority | Medium |
| Status | Accepted |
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

Planned `req_scene_055_*` tests in `crates/vibe-engine/tests/scene_unit_report.rs`, without a GPU or a clock threshold.

- **1–3.** Read the resulting pack and compare the reported sizes and IDs with the runtime units. Independently assert hand-counted cases for an empty scene, a deep tree, disabled descendants, two instances, equal largest units, an A to B to C chain and a cycle of references. Include an always-loaded parent above two cell roots, joined always-loaded roots and two layers at the same coordinates. Check that the existing world reference report is unchanged.
- **4–5.** Compare writer and file reports for several entries and ties. Check the order, strict warnings and an otherwise valid large unit. Build, reuse, then force a full build and compare unit results, build flags and output bytes. Change only a reference in an instance source and compare with a clean build.
- **6–7.** Extend `crates/vibe-engine/tests/scene_pack_program.rs` to check the default output and requested report. Follow the guide on a clean project and verify both trees, the joining pair and the sizes before and after the reference is removed.

## Notes

**Scope.** The maintainer chose a pack report and an authoring rule for #716. Units stay whole, with no frame-time guarantee and no build limit until a project asks for one.

**Authoring rule for #716.** For content placed during play, measure main-thread placement of individual units in a release build on each target, including representative expensive components and joins. Isolate one ready unit per frame with a zero runtime allowance and profile the placement call itself, including bookkeeping. Compare repeated samples with the game's intended positive allowance, leaving room for other work. Check removal separately when gradual removal is available. Split independent subtrees into separate roots and avoid references that needlessly join them. Keep required dependencies intact. Remeasure after changing components, content or target. A small unit can still be expensive and a unit that starts near the end of the allowance can overrun it. A foreground load still places the whole scene at once.

Keep REQ-SCENE-026, 030, 036, 039, 040 and 044 intact. The report requires no new runtime pack data. Public report changes need design review before implementation.
