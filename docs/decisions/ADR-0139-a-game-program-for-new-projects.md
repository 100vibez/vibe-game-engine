# ADR-0139: A game program for new projects

| Field | Value |
|---|---|
| Status | Proposed |
| Date | 2026-12-19 |
| Serves | [REQ-EDITOR-275](../requirements/editor/REQ-EDITOR-275.md), issue #825 |

## Context

The editor already saves the scene selected in New Project. The missing step is connecting that scene to an executable. [Play](ADR-0033-play-starts-the-program-of-the-game.md) and [Build](ADR-0034-a-build-of-the-project.md) both know how to use a Cargo package. The [manual launcher](../getting-started/first-project.md#connect-the-game) exercised both paths in #1091.

A user should be able to press Play immediately, add rules later and ship the same program. Empty must stay useful for an author starting without a camera or any other entity.

## Options considered

- **Generate an editable Cargo package.** The current editor can build it, ask it for component types, play the open scene and write packs. The first compilation takes time and requires the Rust development tools.
- **Ship a shared player for scenes without code.** This avoids a first compile. Each distribution would need a matching runtime for every supported platform. Adding the first game system would also require switching the project to a different program and testing that both paths load scenes the same way.
- **Run the scene inside the editor.** This avoids starting another process but leaves Build without a program and loses the process boundary that isolates game crashes.

## Proposed decision

Generate one editable package per new project. Use the same launcher for Empty and Sun and Sky. Their saved scenes supply the difference.

### Files owned by the project

Write `Source/Cargo.toml` and `Source/src/main.rs`. Add this section to the new project descriptor.

```toml
[game]
package = "vibe-game"
manifest = "Source/Cargo.toml"
```

The fixed package name accepts display names such as `My Project` without turning them into Rust identifiers. The manifest declares its own workspace so creating a project inside another checkout does not add a member to that workspace. Keep Cargo output outside Content. Keep the generated lockfile with the project after the first build.

Check the engine location and destination before writing the descriptor. Reserve a fresh Source directory, refusing an existing file, directory or symbolic link at that path. Report the path in the creation page. Write the descriptor last, then open the project. On failure remove only files created by this attempt. Leave unrelated files and the current project alone. Opening a project never runs the generator.

### Engine version

Use a path dependency on `crates/vibe-engine` in the workspace that supplied the editor. A development build derives the path from the editor crate at compile time. An installed distribution must supply a matching, versioned source workspace beside the editor and use that copy instead of a build-machine path. Check for the expected engine manifest and package version. If the source is missing, report how to restore it before creating any files.

Write the resolved absolute path as a TOML string with proper escaping. This works from an unrelated project location and across drives. A development project follows edits in that checkout, including branch changes. A distributed SDK stays at its versioned location across editor upgrades. Opening the project in another editor never rewrites the dependency. To move to another machine or engine version, point the manifest at the intended workspace, rebuild and test. A lockfile alone cannot pin the contents of a path dependency.

A Git dependency pinned to a revision would travel better, but would need access to the repository on first use and would omit local engine changes. A registry dependency requires published, compatible versions of the whole dependency graph. Neither is required to start a project from a checkout.

### Launch and build

Open the project folder given as the first argument, falling back to the project beside the executable for a standalone launch. Hand it to `Game::new().project(project).run()`. Keep the engine's existing start-scene override, component export and pack writer. Do not construct another scene in the launcher. Empty may display only a clear frame.

Opening the project can start the existing [background build](../requirements/editor/REQ-EDITOR-274.md). Respect the user's setting. Play must also work with it off or while the first build is pending. Use the existing build progress and error reporting. A failed compile must leave the generated source available for correction.

## Consequences and verification

- Users need Cargo, the native development prerequisites and access to dependencies on first use. Each project pays for its own build cache. A copied release needs neither Cargo nor the engine checkout.
- The manual must distinguish newly generated projects from older projects that need a launcher. Check the first-project tutorial and its external consumer test against the generated source. Keep the manual steps for old projects.
- Test the actual generated launcher with an explicit headless smoke-test argument. Use the same game constructor, call `into_app` and update once. Fail on `InitialSceneError` and report the scene entities so an empty scene can be distinguished from a failed load. Run the release executable from a copied build with the source unavailable. Verify normal no-argument startup separately with a display.
- Measure both templates on the same host with fresh target directories, dependencies already downloaded and background compilation off. Record first Play through the first displayed game frame, then Stop and repeat twice without edits. Report each duration, machine and toolchain. Repeat with the default background setting, recording any compilation before Play. A headless update cannot measure time to the first picture.
