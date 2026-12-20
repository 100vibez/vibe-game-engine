# REQ-SCENE-055: The pack build shows which entities must appear together and checks a size limit chosen by the game

| Field | Value |
|---|---|
| ID | REQ-SCENE-055 |
| Area | Scene |
| Priority | Medium |
| Status | Proposed |
| Source | Issue #716, the build report and authoring rule alternative |
| Crates | `vibe-engine`, `vibe-scene` |

## Requirement

The scene pack build SHALL report the size and origin of the largest indivisible units of scenes and worlds and, when the author sets a maximum number of entities per unit, refuse a pack that exceeds it.

## Rationale

The engine checks elapsed time after placing a whole unit (`crates/vibe-engine/src/open_worlds/loading.rs`, `put_units`). A single tree of children or several trees joined by references can therefore use more than the frame allowance. REQ-SCENE-039 and REQ-SCENE-044 require systems to see a unit whole. The gradual removal proposed in REQ-SCENE-054 would also finish a unit before yielding.

The world build already reports cell units and references that join them (REQ-SCENE-034 and REQ-SCENE-040). For an ordinary scene, `BuiltSceneReport` in `crates/vibe-engine/src/scene_pack.rs` gives the name, warnings, components kept as text and whether the scene was built. It does not show the author that one reference joined two large trees.

In the [measurement on #713](https://github.com/100vibez/vibe-game-engine/issues/713#issuecomment-7894293803), closing four cells of 1,560 entities and one always-loaded entity took a median 3.215 ms. This was removal of many units together. It gives no safe entity count for placing a single unit in 2 ms. No placement time was measured for a single unit in this study. Both approaches keep units whole for systems. The build rule leaves the runtime unchanged and avoids the work of staging and publishing a unit across frames. Authors would have to measure their own content on their target machines.

## Acceptance criteria

1. The report of a successful scene pack build gives a summary for each ordinary scene, each always-loaded part and each cell entry in the world header, distinguishing level, x, z and layer, including no layer. It gives the pack name of the scene or world, the number of units, total entities and largest unit size. An empty part gives three zeros.
2. Count the units that `RuntimeScene::into_units` gives for each part independently. Count an enabled instance's expanded runtime entities once, using their derived IDs. Excluded entities count zero. A parent outside the part does not bring its other children into the unit. Count every tree joined through references in the part, including indirect joins, exactly once.
3. For each nonempty part give details for its first largest unit in runtime unit order. Identify every root in the part that belongs to it by name and ID, with its tree size before joins. For every pair in the part's `together` that links distinct trees of that unit, give the referring and target IDs and the roots they join. For instance members named in these details give their source ID paths. An author can distinguish two instances of the same source with identical entity names.
4. Without a limit, unit size alone never stops a build, including one that treats warnings as errors. With one positive integer limit N for the whole pack, a unit of N is allowed. On otherwise valid input, any larger unit fails the build. Return the part, size, limit and details of criterion 3 for **every** oversized unit, including ties. Reject zero as an invalid limit before checking scenes, reserved names or warnings. The setting is independent of the runtime time allowance, where zero allows one whole unit per frame.
5. The checks apply to both the writer and file forms of the scene pack build. On a size failure or invalid limit, write nothing to either destination and leave any existing pack and index intact. For valid limit settings, invalid scenes and warnings that stop the build take precedence over size failures. Keep the existing warning policy. For a fixed input, order the results by pack entry name and then by runtime unit order, with roots in part order and pairs in the order stored in the part.
6. Changing only the limit rechecks ordinary scenes kept from an earlier build without rebuilding them. With the same limit, fresh and kept versions give identical unit results. The same holds for a forced full build. A successful build with or without a limit gives identical pack and index bytes for the same inputs.
7. Authors using `vibe-scene-pack` can ask for the report and set the limit for ordinary scenes. With neither option, its output stays as before. On a size failure it prints all offending units and exits with build failure (1). Invalid limit arguments give an argument error (2). For games with their own components and worlds, `build_scene_pack` and `build_scene_pack_files` expose the results in the returned `ScenePackReport` on success and the oversized units in the build error on size failure.
8. The author guide shows how to measure a representative unit, choose and apply a limit, trace an oversized unit and reduce it. Its example starts with two trees that each fit, joins them with a reference so the check fails, then removes the unnecessary dependency and passes with the same limit. It explains the limits of estimating time by entity count.

## Verification

Planned `req_scene_055_*` tests in `crates/vibe-engine/tests/scene_unit_report.rs`, without a GPU or a clock threshold.

- **1–3.** Read the resulting pack and compare the reported sizes and IDs with the runtime units. Independently assert hand-counted cases for an empty scene, a deep tree, disabled descendants, two instances, equal largest units, an A to B to C chain and a cycle of references. Include an always-loaded parent above two cell roots, joined always-loaded roots and two layers at the same coordinates. Check that the existing world reference report is unchanged.
- **4–5.** At N = 5 build units of sizes 4, 5, 6, 6 and 7. First build the sizes 4 and 5 alone and check success. Then check the three failures and their order in the full set. Repeat with zero, no limit, a limit of 7, strict warnings, an invalid scene and a scene with a warning. Combine zero separately with an invalid scene, a reserved name and a fatal warning and check that the invalid limit wins each time. Use writers that record every write and files holding a known earlier pack and index. Check both destinations after failure.
- **6.** Build, keep, lower the limit to fail, raise it again and force a rebuild. Compare unit results, build flags on success and exact bytes. Change only a reference in an instance source and compare with a clean build.
- **7–8.** Extend `crates/vibe-engine/tests/scene_pack_program.rs` for the default output, report, diagnostics and exit codes. Inspect the guide for the measurement and sizing instructions and the limits of entity counts. Follow the guide example on a clean project and verify both trees, the joining pair, failure and recovery.

## Notes

**Scope and maintainer choices.** Refs #716. Accepting this proposal would not meet the issue's stated outcome that a large unit does not cause a long frame. If the authoring rule suffices, the maintainer can restate the issue around the report and guide. Otherwise keep it open for dividing units. A separate choice is whether to include the optional build limit and its error as proposed, or provide the report alone. The limit lets a project enforce its own rule on later builds, including when it lowers the limit and reuses an unchanged scene.

**Authoring rule proposed for #716.** For content placed during play, measure main-thread placement of individual units in a release build on each target, including representative expensive components and joins. Isolate one ready unit per frame with a zero runtime allowance and profile the placement call itself, including bookkeeping. Compare repeated samples with the game's intended positive allowance, leaving room for other work. Check removal separately when gradual removal is available. Split independent subtrees into separate roots and avoid references that needlessly join them. Keep required dependencies intact. Remeasure after changing components, content or target. A small unit can still be expensive and a unit that starts near the end of the allowance can overrun it. A foreground load still places the whole scene at once.

**Alternative for the maintainer.** If the game needs an engine guarantee for arbitrary content, divide preparation across frames and expose the entire unit at once. This needs evidence that the final publication itself fits, including IDs, parents, references and registration with systems. Cancellation must discard hidden work and no query, physics step or extraction may observe a partial unit.

Keep REQ-SCENE-026, 030, 036, 039, 040 and 044 intact. The proposal requires no new runtime pack data. Public report and settings changes need design review before implementation.
