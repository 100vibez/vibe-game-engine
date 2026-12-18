# REQ-EDITOR-275: A new project can play and build immediately

| Field | Value |
|---|---|
| ID | REQ-EDITOR-275 |
| Area | Editor |
| Priority | Medium |
| Status | Proposed |
| Source | Issue #825, editor trial #1091 |
| Crates | `vibe-editor` |

## Requirement

A project created from either template in New Project SHALL run its scene through Play and produce a runnable standalone build without the user writing code, editing files or connecting a program.

## Rationale

New Project saves a start scene, but the project names no game program. In the editor trial, Play locked the scene and displayed Playing without starting a game. Build stayed disabled. The user had to create a package and edit the project descriptor by hand.

## Acceptance criteria

1. With the documented development prerequisites installed, create each template in a fresh directory, including a project named `My Project`. Play immediately after creation starts a game process that loads the open scene. Empty loads zero scene entities without a scene error. Sun and Sky loads the sun, sky, camera and floor. A toolbar state alone does not count as a start.
2. Stop, close the project, reopen it and play again without setup. An unsaved change to the open scene reaches Play. Stopping and discarding the change leaves the saved start scene intact.
3. For each template, Build works before the first Play as well as after Stop. Run Build starts the saved scene. A copy of the complete build launched from a different working directory without arguments loads that scene from the packs with the source project unavailable.
4. An existing file or link in the way of the generated program is preserved. Creation reports the conflicting path, leaves no new project descriptor and keeps the previous project open. Correcting the conflict allows a retry.
5. Opening an existing project never adds or replaces its game program. A new project whose launcher the user edits keeps those edits across reopen, Play and Build.

## Verification

- Criteria 1–3. Add `req_editor_275_*` integration tests in `crates/vibe-editor/tests/new_project_game.rs`. Exercise both templates with the real generated executable, including one headless update from source and one from a relocated release build. Check the loaded scene and the absence of a load error. Run a display test for the first frame in the viewport.
- Criteria 4–5. Add session tests with sentinel files, a conflicting link where supported, a project without a program and a project with an edited launcher. Compare bytes before and after each operation.
- Report first and repeat Play times for both templates with the machine, build cache state and background build setting. Measure from Play to the first game frame in the viewport. Account separately for compilation before Play.

## Notes

[New Project](REQ-EDITOR-032.md) and [the two templates](REQ-EDITOR-203.md) define creation and scene contents. [Play](REQ-EDITOR-078.md), [Build](REQ-EDITOR-082.md) and [Run Build](REQ-EDITOR-083.md) define how an attached game runs. The template supplies no gameplay rules.
