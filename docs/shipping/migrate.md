# Upgrade a project

This manual follows the development branch. A successful build on one commit gives no guarantee that a later editor can safely rewrite the same files. Rehearse upgrades in a separate copy.

## Capture a baseline

- Record the engine and game revisions with `git rev-parse HEAD` in each checkout. Keep both lockfiles, the Rust toolchain information, enabled features and target details.
- Save the project. Preserve the `.vproject` descriptor, configuration, source scenes, assets and their `.vmeta` files, including untracked content you need. Keep the last working package outside the project.
- Record an expected image and a short input sequence for the start scene. Check scene transitions, important component values and any saved data your game manages.

## Move the copy forward

1. Build the new editor and game against the same engine checkout. Update path dependencies together. Compare [API exports and features](../reference/api.md) with the old revision. Resolve warnings for deprecated names before removing old dependencies.
2. Check the descriptor and [scene format](../scenes/scene-format.md). A project file ends in `.vproject` and contains TOML. Scene files end in `.vscene` and contain JSON. When moving a legacy `.scene.json` file, update startup paths, scene instances, other scene references and code that loads it. Renaming a file cannot convert its contents.
3. Inspect the material fields. For example, a legacy `Material.color` should use `base_color` in the current scene. Keep `color` on lights and sprites. Compare old and new values in the scene JSON and the game.
4. Keep metadata with its corresponding asset. Current `.vmeta` files use JSON. If one fails to parse, preserve it and check its GUID and import settings before converting from the previous format. Deleting it can replace the asset's identity.
5. Open the copy, refresh the game's component definitions with **Update Game Components**, then inspect the Console before saving. Save, reopen and inspect a file diff. Check changes to IDs, version numbers and custom components. A newer unsupported scene version requires a compatible reader. Editing its version number by hand can hide incompatibilities.
6. Recreate the [whole package](package.md) with the updated executable. The scene pack is checked against the component registry. Do not mix the previous packs and the new game.

## Decide whether to distribute

Repeat the baseline checks on each intended target, including the standalone launch. Review licensing and record changes that players or project authors must make. A compiler success covers only the code path it checked.

If the test fails, keep the failed copy and log for diagnosis. Restore the original checkout, lockfiles, source project and matching package together. Avoid opening newly saved scenes in the old editor unless you have verified compatibility.
